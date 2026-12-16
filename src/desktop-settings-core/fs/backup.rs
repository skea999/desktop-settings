//! Timestamped sibling backups with rotation.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::atomic::{self, AtomicError};
use super::guard::{self, GuardError};

/// Number of backups kept per config file.
pub const KEEP: usize = 5;

const SUFFIX: &str = ".desktop-settings-backup-";

/// Copy the current file to a timestamped sibling and prune old backups.
///
/// The source is opened without following symlinks and read through the
/// bounded regular-file reader so FIFOs, devices, and oversized files fail
/// before any backup is written.
pub fn create(path: &Path) -> Result<Option<PathBuf>, BackupError> {
    let contents = match guard::read_optional_nofollow(path)? {
        Some(contents) => contents,
        None => return Ok(None),
    };
    let stamp = timestamp();
    let mut backup = backup_path(path, &stamp);
    let mut counter = 0_u32;
    while backup.exists() {
        counter += 1;
        backup = backup_path(path, &format!("{stamp}-{counter}"));
    }
    atomic::write(&backup, &contents, 0o600)?;
    prune(path, KEEP)?;
    Ok(Some(backup))
}

/// Keep only the newest `keep` backups for `path`.
pub fn prune(path: &Path, keep: usize) -> Result<(), BackupError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let Some(file_name) = path.file_name() else {
        return Ok(());
    };
    let prefix = format!("{}{SUFFIX}", file_name.to_string_lossy());
    let mut backups = fs::read_dir(parent)
        .map_err(|source| BackupError::ReadDir {
            path: parent.to_path_buf(),
            source,
        })?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|file_type| file_type.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name();
            let key = backup_key(&name.to_string_lossy(), &prefix)?;
            Some((entry.path(), key))
        })
        .collect::<Vec<_>>();
    backups.sort_by(|left, right| left.1.cmp(&right.1));
    let remove = backups.len().saturating_sub(keep);
    for (old, _) in backups.into_iter().take(remove) {
        fs::remove_file(&old).map_err(|source| BackupError::Remove { path: old, source })?;
    }
    Ok(())
}

fn backup_key(name: &str, prefix: &str) -> Option<(String, u64)> {
    let suffix = name.strip_prefix(prefix)?;
    let stamp = suffix.get(..15)?;
    let stamp_bytes = stamp.as_bytes();
    if stamp_bytes[8] != b'T'
        || !stamp_bytes[..8].iter().all(u8::is_ascii_digit)
        || !stamp_bytes[9..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    let rest = &suffix[15..];
    let counter = if rest.is_empty() {
        0
    } else {
        let digits = rest.strip_prefix('-')?;
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        digits.parse::<u64>().ok()?
    };
    Some((stamp.to_owned(), counter))
}

fn backup_path(path: &Path, stamp: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default();
    let mut backup = name.to_os_string();
    backup.push(SUFFIX);
    backup.push(stamp);
    path.with_file_name(backup)
}

fn timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = time / 3600;
    let minute = (time % 3600) / 60;
    let second = time % 60;
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}")
}

// Howard Hinnant's days-from-civil inverse, valid for the Unix epoch range.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = (z - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Failure while creating or pruning a backup.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("cannot read {path} for backup: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Guard(#[from] GuardError),
    #[error("cannot list backups in {path}: {source}")]
    ReadDir { path: PathBuf, source: io::Error },
    #[error("cannot remove old backup {path}: {source}")]
    Remove { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Atomic(#[from] AtomicError),
}
