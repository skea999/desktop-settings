// SPDX-License-Identifier: GPL-3.0-only
//! Bounded regular-file loader for greetd-validate.

use std::fs::OpenOptions;
use std::io::Read;
use std::path::Path;

use crate::MAX_CONFIG_BYTES;

fn label(path: &Path) -> String {
    path.display().to_string()
}

fn describe_io(path: &Path, action: &str, error: &std::io::Error) -> String {
    format!("cannot {action} {}: {error}", label(path))
}

/// Load one regular greetd config without following FIFOs or devices into a
/// blocking open. The descriptor is opened with `O_NONBLOCK | O_CLOEXEC`, then
/// `fstat` checks regular-file type and the byte cap before reading.
pub(crate) fn load_bounded(path: &Path) -> Result<Vec<u8>, String> {
    let mut open = OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.custom_flags(libc::O_CLOEXEC | libc::O_NONBLOCK);
    }
    let mut file = open.open(path).map_err(|error| {
        if error.raw_os_error() == Some(libc::ENXIO) {
            format!("not a regular file: {}", label(path))
        } else {
            describe_io(path, "open", &error)
        }
    })?;

    let info = file
        .metadata()
        .map_err(|error| describe_io(path, "stat", &error))?;
    if !info.is_file() {
        return Err(format!("not a regular file: {}", label(path)));
    }
    if info.len() > MAX_CONFIG_BYTES {
        return Err(format!("file exceeds 1 MiB: {}", label(path)));
    }
    let expected = usize::try_from(info.len()).unwrap_or(0);
    let mut buffer = Vec::with_capacity(expected);
    let mut chunk = [0_u8; 8192];
    loop {
        let count = file
            .read(&mut chunk)
            .map_err(|error| describe_io(path, "read", &error))?;
        if count == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..count]);
        if buffer.len() as u64 > MAX_CONFIG_BYTES {
            return Err(format!("file exceeds 1 MiB: {}", label(path)));
        }
    }
    Ok(buffer)
}
