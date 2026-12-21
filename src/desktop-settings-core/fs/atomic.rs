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
/// keeps its mode, owner, group, and extended attributes (best effort for
/// xattrs); a new file uses `default_mode` (typically `0o600`).
pub fn write(path: &Path, contents: &[u8], default_mode: u32) -> Result<(), AtomicError> {
    write_inner(path, contents, default_mode, None, 0o700)
}

/// Write `contents` only if the target still matches `expected` right before
/// the atomic rename.
pub fn write_if_unchanged(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
    expected: &[u8],
) -> Result<(), AtomicError> {
    write_inner(path, contents, default_mode, Some(expected), 0o700)
}

/// Write `contents` through a sibling temporary file, creating missing parent
/// directories with `parent_mode`.
pub fn write_with_parent_mode(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
    parent_mode: u32,
) -> Result<(), AtomicError> {
    write_inner(path, contents, default_mode, None, parent_mode)
}

/// Write `contents` only if the target still matches `expected` right before
/// the atomic rename, creating missing parent directories with `parent_mode`.
pub fn write_if_unchanged_with_parent_mode(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
    expected: &[u8],
    parent_mode: u32,
) -> Result<(), AtomicError> {
    write_inner(path, contents, default_mode, Some(expected), parent_mode)
}

fn write_inner(
    path: &Path,
    contents: &[u8],
    default_mode: u32,
    expected: Option<&[u8]>,
    parent_mode: u32,
) -> Result<(), AtomicError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    create_parent(parent, parent_mode)?;

    let existing = existing_metadata(path)?;
    let mode = existing
        .as_ref()
        .and_then(existing_mode)
        .unwrap_or(default_mode);
    let temp = temp_path(path);
    let file = match write_temp(&temp, contents, mode) {
        Ok(file) => file,
        Err(error) => {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
    };
    if let Some(metadata) = &existing
        && let Err(error) = preserve_existing(path, metadata, &file)
    {
        drop(file);
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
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

fn create_parent(parent: &Path, mode: u32) -> Result<(), AtomicError> {
    let existed = parent.exists();
    let result = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new()
                .recursive(true)
                .mode(mode)
                .create(parent)
        }
        #[cfg(not(unix))]
        {
            let _ = mode;
            fs::create_dir_all(parent)
        }
    };
    result.map_err(|source| AtomicError::CreateDir {
        path: parent.to_path_buf(),
        source,
    })?;
    #[cfg(unix)]
    if !existed {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(parent, fs::Permissions::from_mode(mode)).map_err(|source| {
            AtomicError::CreateDir {
                path: parent.to_path_buf(),
                source,
            }
        })?;
    }
    Ok(())
}

fn write_temp(path: &Path, contents: &[u8], mode: u32) -> Result<fs::File, AtomicError> {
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
        })?;
    Ok(file)
}

fn existing_metadata(path: &Path) -> Result<Option<fs::Metadata>, AtomicError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(AtomicError::Inspect {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    if metadata.file_type().is_symlink() {
        return Err(AtomicError::Symlink {
            path: path.to_path_buf(),
        });
    }
    if !metadata.file_type().is_file() {
        return Err(AtomicError::NotRegular {
            path: path.to_path_buf(),
        });
    }
    #[cfg(unix)]
    {
        Ok(Some(metadata))
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        Ok(None)
    }
}

fn existing_mode(metadata: &fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(metadata.permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        None
    }
}

fn preserve_existing(
    path: &Path,
    metadata: &fs::Metadata,
    temp: &fs::File,
) -> Result<(), AtomicError> {
    #[cfg(unix)]
    {
        use rustix::fs::{Gid, Uid};
        use std::os::unix::fs::MetadataExt;

        let temp_metadata = temp
            .metadata()
            .map_err(|source| AtomicError::PreserveOwner {
                path: path.to_path_buf(),
                source,
            })?;
        if temp_metadata.uid() != metadata.uid() || temp_metadata.gid() != metadata.gid() {
            rustix::fs::fchown(
                temp,
                Some(Uid::from_raw(metadata.uid())),
                Some(Gid::from_raw(metadata.gid())),
            )
            .map_err(|error| AtomicError::PreserveOwner {
                path: path.to_path_buf(),
                source: io::Error::from(error),
            })?;
        }
        copy_xattrs(path, temp);
    }
    #[cfg(not(unix))]
    {
        let _ = (path, metadata, temp);
    }
    Ok(())
}

#[cfg(unix)]
fn copy_xattrs(source_path: &Path, destination: &fs::File) {
    use std::os::unix::fs::OpenOptionsExt;

    let mut options = OpenOptions::new();
    options.read(true);
    options.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK);
    let Ok(source) = options.open(source_path) else {
        return;
    };
    let Ok(metadata) = source.metadata() else {
        return;
    };
    if !metadata.file_type().is_file() {
        return;
    }
    let Ok(list_size) = rustix::fs::flistxattr_query(&source) else {
        return;
    };
    if list_size == 0 {
        return;
    }
    let mut names = vec![0_u8; list_size];
    let Ok(list_len) = rustix::fs::flistxattr(&source, names.as_mut_slice()) else {
        return;
    };
    for raw_name in names[..list_len].split(|byte| *byte == 0) {
        if raw_name.is_empty() {
            continue;
        }
        let Ok(name) = std::str::from_utf8(raw_name) else {
            continue;
        };
        let Ok(value_size) = rustix::fs::fgetxattr_query(&source, name) else {
            continue;
        };
        if value_size == 0 {
            // Best-effort copy: empty xattrs still need to be preserved.
            let _ = rustix::fs::fsetxattr(destination, name, &[], rustix::fs::XattrFlags::empty());
            continue;
        }
        let mut value = vec![0_u8; value_size];
        let Ok(value_len) = rustix::fs::fgetxattr(&source, name, value.as_mut_slice()) else {
            continue;
        };
        // Best-effort copy: unsupported or denied attributes (e.g. SELinux
        // label without policy permissions) must not block the replacement.
        let _ = rustix::fs::fsetxattr(
            destination,
            name,
            &value[..value_len],
            rustix::fs::XattrFlags::empty(),
        );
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
    #[error("cannot inspect existing target {path}: {source}")]
    Inspect { path: PathBuf, source: io::Error },
    #[error("cannot replace non-regular file: {path}")]
    NotRegular { path: PathBuf },
    #[error("cannot replace symlink: {path}")]
    Symlink { path: PathBuf },
    #[error("cannot preserve ownership on {path}: {source}")]
    PreserveOwner { path: PathBuf, source: io::Error },
    #[error("configuration changed on disk before replace: {path}")]
    ExternalChange { path: PathBuf },
    #[error("cannot verify {path} before replacement: {error}")]
    Guard { path: PathBuf, error: GuardError },
    #[error("cannot replace {path}: {source}")]
    Rename { path: PathBuf, source: io::Error },
}
