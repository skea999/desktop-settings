//! External-change detection and path checks.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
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
        Err(source) if source.kind() == io::ErrorKind::NotFound => resolve_missing(path),
        Err(source) => Err(GuardError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Read a config file, treating a missing file as empty.
pub fn read(path: &Path) -> Result<Vec<u8>, GuardError> {
    Ok(read_optional(path)?.unwrap_or_default())
}

/// Read a bounded regular file, treating a missing file as `None`.
///
/// The opened descriptor is checked with fstat and read with a hard cap so a
/// file that grows or changes between checks cannot exceed 1 MiB.
pub fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, GuardError> {
    let Some(file) = open_read(path)? else {
        return Ok(None);
    };
    read_capped_file(path, file).map(Some)
}

/// Bounded read that refuses a symlink in the final path component.
///
/// Backup creation uses this so a swapped-in symlink or FIFO cannot bypass
/// the regular-file, size, and no-blocking guarantees.
pub(crate) fn read_optional_nofollow(path: &Path) -> Result<Option<Vec<u8>>, GuardError> {
    let Some(file) = open_read_nofollow(path)? else {
        return Ok(None);
    };
    read_capped_file(path, file).map(Some)
}

/// Check and read an already opened file without reopening the path.
pub(crate) fn read_capped_file(path: &Path, mut file: File) -> Result<Vec<u8>, GuardError> {
    let metadata = file.metadata().map_err(|source| GuardError::Io {
        path: path.to_path_buf(),
        source,
    })?;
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
    let mut bytes = Vec::new();
    file.by_ref()
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| GuardError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(GuardError::TooLarge {
            path: path.to_path_buf(),
            size: bytes.len() as u64,
        });
    }
    Ok(bytes)
}

fn open_read(path: &Path) -> Result<Option<File>, GuardError> {
    open_read_with(path, false)
}

#[cfg(unix)]
pub(crate) fn open_read_nofollow(path: &Path) -> Result<Option<File>, GuardError> {
    open_read_with(path, true)
}

#[cfg(not(unix))]
pub(crate) fn open_read_nofollow(path: &Path) -> Result<Option<File>, GuardError> {
    open_read_with(path, false)
}

fn open_read_with(path: &Path, nofollow: bool) -> Result<Option<File>, GuardError> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut flags = libc::O_NONBLOCK;
        if nofollow {
            flags |= libc::O_NOFOLLOW | libc::O_CLOEXEC;
        }
        options.custom_flags(flags);
    }
    #[cfg(not(unix))]
    let _ = nofollow;
    match options.open(path) {
        Ok(file) => Ok(Some(file)),
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    Err(GuardError::BrokenSymlink {
                        path: path.to_path_buf(),
                        source,
                    })
                }
                Ok(_) => Err(GuardError::Io {
                    path: path.to_path_buf(),
                    source,
                }),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if let Some((link, source)) = dangling_symlink_ancestor(path) {
                        Err(GuardError::BrokenSymlink { path: link, source })
                    } else {
                        Ok(None)
                    }
                }
                Err(error) => Err(GuardError::Io {
                    path: path.to_path_buf(),
                    source: error,
                }),
            }
        }
        Err(source)
            if source.raw_os_error() == Some(libc::ENXIO)
                || (nofollow && source.raw_os_error() == Some(libc::ELOOP)) =>
        {
            Err(GuardError::NotRegular {
                path: path.to_path_buf(),
            })
        }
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

fn resolve_missing(path: &Path) -> Result<PathBuf, GuardError> {
    let name = path.file_name().ok_or_else(|| GuardError::NotRegular {
        path: path.to_path_buf(),
    })?;
    let mut suffix = vec![name.to_os_string()];
    let mut ancestor = path.parent().unwrap_or_else(|| Path::new("."));
    if ancestor.as_os_str().is_empty() {
        ancestor = Path::new(".");
    }
    while !ancestor.exists() {
        if !ancestor.as_os_str().is_empty()
            && let Ok(metadata) = fs::symlink_metadata(ancestor)
            && metadata.file_type().is_symlink()
        {
            let source = fs::canonicalize(ancestor).err().unwrap_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "symlink target is missing")
            });
            return Err(GuardError::BrokenSymlink {
                path: ancestor.to_path_buf(),
                source,
            });
        }
        let Some(name) = ancestor.file_name() else {
            return Err(GuardError::Io {
                path: path.to_path_buf(),
                source: io::Error::new(io::ErrorKind::NotFound, "no existing ancestor"),
            });
        };
        suffix.push(name.to_os_string());
        ancestor = ancestor.parent().unwrap_or_else(|| Path::new("."));
    }
    let mut resolved = fs::canonicalize(ancestor).map_err(|source| GuardError::Io {
        path: ancestor.to_path_buf(),
        source,
    })?;
    for component in suffix.iter().rev() {
        resolved.push(component);
    }
    Ok(resolved)
}

fn dangling_symlink_ancestor(path: &Path) -> Option<(PathBuf, io::Error)> {
    let mut ancestor = path.parent();
    while let Some(current) = ancestor {
        if !current.as_os_str().is_empty()
            && let Ok(metadata) = fs::symlink_metadata(current)
            && metadata.file_type().is_symlink()
            && let Err(source) = fs::canonicalize(current)
        {
            return Some((current.to_path_buf(), source));
        }
        ancestor = current.parent();
    }
    None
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
