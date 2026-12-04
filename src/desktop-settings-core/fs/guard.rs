//! External-change detection and path checks.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Hard cap from DS-072.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Resolve a config path to the regular file that should be written.
///
/// Symlinks are followed so dotfile links stay intact. A missing final path is
/// returned with its parent canonicalized. Directories, devices, and sockets
/// are rejected.
pub fn resolve_target(path: &Path) -> Result<PathBuf, GuardError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            let target = fs::canonicalize(path).map_err(|source| GuardError::BrokenSymlink {
                path: path.to_path_buf(),
                source,
            })?;
            require_regular_file(&target)?;
            Ok(target)
        }
        Ok(metadata) if metadata.is_file() => {
            fs::canonicalize(path).map_err(|source| GuardError::Io {
                path: path.to_path_buf(),
                source,
            })
        }
        Ok(_) => Err(GuardError::NotRegular {
            path: path.to_path_buf(),
        }),
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            let parent = fs::canonicalize(parent).map_err(|source| GuardError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
            let name = path.file_name().ok_or_else(|| GuardError::NotRegular {
                path: path.to_path_buf(),
            })?;
            Ok(parent.join(name))
        }
        Err(source) => Err(GuardError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Read a config file, treating a missing file as empty.
pub fn read(path: &Path) -> Result<Vec<u8>, GuardError> {
    match fs::metadata(path) {
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err(GuardError::NotRegular {
                    path: path.to_path_buf(),
                });
            }
            if metadata.len() > MAX_CONFIG_BYTES {
                return Err(GuardError::TooLarge {
                    path: path.to_path_buf(),
                    size: metadata.len(),
                });
            }
            fs::read(path).map_err(|source| GuardError::Io {
                path: path.to_path_buf(),
                source,
            })
        }
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(source) => Err(GuardError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// True when the file no longer matches the bytes that were loaded.
pub fn changed(path: &Path, expected: &[u8]) -> Result<bool, GuardError> {
    Ok(read(path)? != expected)
}

fn require_regular_file(path: &Path) -> Result<(), GuardError> {
    let metadata = fs::metadata(path).map_err(|source| GuardError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if metadata.is_file() {
        Ok(())
    } else {
        Err(GuardError::NotRegular {
            path: path.to_path_buf(),
        })
    }
}

/// A path that cannot safely be read or written.
#[derive(Debug, thiserror::Error)]
pub enum GuardError {
    #[error("cannot access {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("not a regular file: {path}")]
    NotRegular { path: PathBuf },
    #[error("symlink cannot be resolved: {path}: {source}")]
    BrokenSymlink { path: PathBuf, source: io::Error },
    #[error("file is larger than 1 MiB: {path} ({size} bytes)")]
    TooLarge { path: PathBuf, size: u64 },
}
