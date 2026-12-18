//! Apply orchestration: validate, back up, atomically replace.

use std::path::PathBuf;

use crate::validate::{ValidationError, ValidationReport};

use super::atomic::{self, AtomicError};
use super::backup::{self, BackupError};
use super::guard::{self, GuardError, MAX_CONFIG_BYTES};

/// Result of one successful apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOutcome {
    /// Canonical file that was written.
    pub target: PathBuf,
    /// Timestamped backup, when the file already existed.
    pub backup: Option<PathBuf>,
    /// Number of bytes written.
    pub written: usize,
}

/// Validate `proposed`, back up the current file, and replace it atomically.
///
/// `original` is the content that was loaded into the editor. When the file on
/// disk no longer matches it, Apply is blocked unless `overwrite` is true.
pub fn apply(
    path: &std::path::Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
    validate: impl FnOnce(&[u8]) -> Result<ValidationReport, ValidationError>,
) -> Result<ApplyOutcome, ApplyError> {
    let target = guard::resolve_target(path)?;
    if proposed.len() as u64 > MAX_CONFIG_BYTES {
        return Err(ApplyError::Guard(GuardError::TooLarge {
            path: target,
            size: proposed.len() as u64,
        }));
    }
    let current = guard::read(&target)?;
    if !overwrite && current != original {
        return Err(ApplyError::ExternalChange);
    }

    let report = validate(proposed)?;
    if !report.is_valid() {
        return Err(ApplyError::ValidationRejected(report));
    }
    if proposed == current {
        return Ok(ApplyOutcome {
            target,
            backup: None,
            written: 0,
        });
    }
    if !overwrite && guard::changed(&target, original)? {
        return Err(ApplyError::ExternalChange);
    }

    let backup = backup::create(&target)?;
    if overwrite {
        atomic::write(&target, proposed, 0o600)?;
    } else {
        atomic::write_if_unchanged(&target, proposed, 0o600, original).map_err(|error| {
            if matches!(error, AtomicError::ExternalChange { .. }) {
                ApplyError::ExternalChange
            } else {
                ApplyError::Atomic(error)
            }
        })?;
    }
    Ok(ApplyOutcome {
        target,
        backup,
        written: proposed.len(),
    })
}

/// Failure while applying a config.
#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    #[error(transparent)]
    Guard(#[from] GuardError),
    #[error("configuration changed on disk; reload or overwrite")]
    ExternalChange,
    #[error("validation rejected the proposed configuration")]
    ValidationRejected(ValidationReport),
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error(transparent)]
    Atomic(#[from] AtomicError),
}
