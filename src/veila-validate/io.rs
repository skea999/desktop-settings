// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared bounded regular-file reader for the Veila validator.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::path::Path;

use crate::MAX_CONFIG_BYTES;

fn io_failure(action: &str, path: &Path, error: io::Error) -> String {
    format!("cannot {action} {}: {error}", path.display())
}

fn too_large(path: &Path) -> String {
    format!("file is larger than 1 MiB: {}", path.display())
}

fn open_read(path: &Path, nofollow: bool) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut flags = libc::O_NONBLOCK | libc::O_CLOEXEC;
        if nofollow {
            flags |= libc::O_NOFOLLOW;
        }
        options.custom_flags(flags);
    }
    #[cfg(not(unix))]
    let _ = nofollow;
    options.open(path).map_err(|error| {
        if error.raw_os_error() == Some(libc::ENXIO) {
            format!("not a regular file: {}", path.display())
        } else if nofollow && error.raw_os_error() == Some(libc::ELOOP) {
            format!("refusing symlinked path: {}", path.display())
        } else {
            io_failure("read", path, error)
        }
    })
}

fn read_handle(path: &Path, mut handle: File) -> Result<Vec<u8>, String> {
    let info = handle
        .metadata()
        .map_err(|error| io_failure("read", path, error))?;
    if !info.is_file() {
        return Err(format!("not a regular file: {}", path.display()));
    }
    if info.len() > MAX_CONFIG_BYTES {
        return Err(too_large(path));
    }
    let mut data = Vec::new();
    let mut block = [0_u8; 4096];
    loop {
        match handle.read(&mut block) {
            Ok(0) => return Ok(data),
            Ok(count) => {
                if data.len().saturating_add(count) > MAX_CONFIG_BYTES as usize {
                    return Err(too_large(path));
                }
                data.extend_from_slice(&block[..count]);
            }
            Err(error) => return Err(io_failure("read", path, error)),
        }
    }
}

/// Read a regular file while enforcing the 1 MiB input cap.
pub fn read_bounded_file(path: &Path) -> Result<Vec<u8>, String> {
    read_handle(path, open_read(path, false)?)
}

/// Read a resolved layer file, refusing a symlink in the final component.
pub(crate) fn read_bounded_file_nofollow(path: &Path) -> Result<Vec<u8>, String> {
    read_handle(path, open_read(path, true)?)
}
