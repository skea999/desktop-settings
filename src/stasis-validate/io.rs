// SPDX-License-Identifier: GPL-3.0-only
//! Bounded regular-file reads for the Stasis validator CLI.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::Path;

use crate::MAX_CONFIG_BYTES;

fn read_error(path: &Path, detail: impl std::fmt::Display) -> String {
    format!("cannot read {}: {detail}", path.display())
}

fn open_regular(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC);
    }
    match options.open(path) {
        Ok(file) => Ok(file),
        Err(error) if error.raw_os_error() == Some(libc::ENXIO) => {
            Err(format!("not a regular file: {}", path.display()))
        }
        Err(error) => Err(read_error(path, error)),
    }
}

fn check_handle(path: &Path, handle: &File) -> Result<u64, String> {
    let info = handle.metadata().map_err(|error| read_error(path, error))?;
    if !info.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    let length = info.len();
    if length > MAX_CONFIG_BYTES {
        return Err(format!("file is larger than 1 MiB: {}", path.display()));
    }
    Ok(length)
}

/// Read one regular file with a 1 MiB cap, opening non-blocking so a FIFO or
/// device can never stall the validator before `fstat` rejects it.
pub fn read_bounded_file(path: &Path) -> Result<Vec<u8>, String> {
    let mut handle = open_regular(path)?;
    check_handle(path, &handle)?;
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let count = handle
            .read(&mut chunk)
            .map_err(|error| read_error(path, error))?;
        if count == 0 {
            return Ok(bytes);
        }
        if bytes.len().saturating_add(count) > MAX_CONFIG_BYTES as usize {
            return Err(format!("file is larger than 1 MiB: {}", path.display()));
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
}
