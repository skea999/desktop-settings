// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded read path for Raffi YAML files handed to the validator CLI.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::path::Path;

use crate::MAX_CONFIG_BYTES;

fn path_text(path: &Path) -> String {
    path.display().to_string()
}

fn failure(path: &Path, message: impl AsRef<str>) -> String {
    let detail = message.as_ref();
    match path.to_str() {
        Some(text) => format!("cannot read {text}: {detail}"),
        None => "cannot read configuration path".to_owned(),
    }
}

fn open_input(path: &Path) -> Result<File, String> {
    let mut builder = OpenOptions::new();
    builder.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        builder.custom_flags(libc::O_CLOEXEC | libc::O_NONBLOCK);
    }
    builder
        .open(path)
        .map_err(|error| match error.raw_os_error() {
            Some(libc::ENXIO) => format!("not a regular file: {}", path_text(path)),
            _ => failure(path, error.to_string()),
        })
}

fn bounded_size(path: &Path, file: &File) -> Result<usize, String> {
    let metadata = file
        .metadata()
        .map_err(|error| failure(path, error.to_string()))?;
    if !metadata.is_file() {
        return Err(format!("not a regular file: {}", path_text(path)));
    }
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(format!("file is larger than 1 MiB: {}", path_text(path)));
    }
    usize::try_from(metadata.len()).map_err(|_| format!("file is too large: {}", path_text(path)))
}

fn read_chunks(path: &Path, mut file: File) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error: io::Error| failure(path, error.to_string()))?;
        if read == 0 {
            break;
        }
        let next_len = data
            .len()
            .checked_add(read)
            .ok_or_else(|| format!("file is larger than 1 MiB: {}", path_text(path)))?;
        if next_len as u64 > MAX_CONFIG_BYTES {
            return Err(format!("file is larger than 1 MiB: {}", path_text(path)));
        }
        data.extend_from_slice(&buffer[..read]);
    }
    Ok(data)
}

/// Read one regular Raffi YAML file with a 1 MiB cap and non-blocking open.
///
/// The non-blocking flag makes FIFOs and devices fail during `open` or
/// `fstat`/regular-file checks instead of stalling the validator.
pub fn read_bounded_file(path: &Path) -> Result<Vec<u8>, String> {
    let file = open_input(path)?;
    bounded_size(path, &file)?;
    read_chunks(path, file)
}
