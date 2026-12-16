//! Atomic file replacement.

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::guard::{self, GuardError};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write `contents` to `path` through a sibling temporary file and rename.
///
/// Missing parent directories are created with mode `0700`. An existing file
/// keeps its mode; a new file uses `default_mode` (typically `0o600`).
pub fn write(path: &Path, contents: &[u8], default_mode: u32) -> Result<(), AtomicError> {
    write_inner(path, contents, default_mode, None)
}

/// Write `contents` only if the target still matches `expected` right before
/// the atomic rename.
pub fn write_if_unchanged(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
    expected: &[u8],
) -> Result<(), AtomicError> {
    write_inner(path, contents, default_mode, Some(expected))
}

fn write_inner(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
    expected: Option<&[u8]>,
) -> Result<(), AtomicError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    create_parent(parent)?;

    let temp = temp_path(path);
    let mode = existing_mode(path).unwrap_or(default_mode);
    if let Err(error) = write_temp(&temp, contents, mode) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Some(expected) = expected
        && let Err(error) = verify_unchanged(path, expected)
    {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(source) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(AtomicError::Rename {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(())
}

fn verify_unchanged(path: &Path, expected: &[u8]) -> Result<(), AtomicError> {
    match guard::read_optional_nofollow(path) {
        Ok(Some(current)) if current == expected => Ok(()),
        Ok(Some(_)) => Err(AtomicError::ExternalChange {
            path: path.to_path_buf(),
        }),
        Ok(None) if expected.is_empty() => Ok(()),
        Ok(None) => Err(AtomicError::ExternalChange {
            path: path.to_path_buf(),
        }),
        Err(error) => Err(AtomicError::Guard {
            path: path.to_path_buf(),
            error,
        }),
    }
}

fn create_parent(parent: &Path) -> Result<(), AtomicError> {
    let result = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)
        }
        #[cfg(not(unix))]
        {
            fs::create_dir_all(parent)
        }
    };
    result.map_err(|source| AtomicError::CreateDir {
        path: parent.to_path_buf(),
        source,
    })
}

fn write_temp(path: &Path, contents: &[u8], mode: u32) -> Result<(), AtomicError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    let mut file = options
        .open(path)
        .map_err(|source| AtomicError::CreateTemp {
            path: path.to_path_buf(),
            source,
        })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode))
            .map_err(|source| AtomicError::SetMode {
                path: path.to_path_buf(),
                source,
            })?;
    }
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|source| AtomicError::WriteTemp {
            path: path.to_path_buf(),
            source,
        })
}

fn existing_mode(path: &Path) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .ok()
            .map(|metadata| metadata.permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_else(|| OsStr::new("file")));
    name.push(format!(".{}.{}.tmp", std::process::id(), random_token()));
    path.with_file_name(name)
}

fn random_token() -> String {
    let mut bytes = [0_u8; 16];
    if rustix::rand::getrandom(&mut bytes, rustix::rand::GetRandomFlags::empty()).is_ok() {
        let mut token = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            use std::fmt::Write as _;
            let _ = write!(token, "{byte:02x}");
        }
        return token;
    }
    format!(
        "{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// Failure while replacing a file atomically.
#[derive(Debug, thiserror::Error)]
pub enum AtomicError {
    #[error("cannot create directory {path}: {source}")]
    CreateDir { path: PathBuf, source: io::Error },
    #[error("cannot create temporary file {path}: {source}")]
    CreateTemp { path: PathBuf, source: io::Error },
    #[error("cannot write temporary file {path}: {source}")]
    WriteTemp { path: PathBuf, source: io::Error },
    #[error("cannot set mode on temporary file {path}: {source}")]
    SetMode { path: PathBuf, source: io::Error },
    #[error("configuration changed on disk before replace: {path}")]
    ExternalChange { path: PathBuf },
    #[error("cannot verify {path} before replacement: {error}")]
    Guard { path: PathBuf, error: GuardError },
    #[error("cannot replace {path}: {source}")]
    Rename { path: PathBuf, source: io::Error },
}
