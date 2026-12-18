//! Wallpaper changes through `awww img`.

use std::fs::{DirBuilder, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::paths::validate_home_path;
use crate::subprocess::{self, Limits, SubprocessError};

/// Default timeout for one `awww img` runtime update.
pub const AWWW_TIMEOUT: Duration = Duration::from_secs(10);
const AWWW_OUTPUT_LIMIT: usize = 64 * 1024;

/// FeralOS awww-session seed guard marker relative to `$HOME`.
pub const SEED_MARKER_RELATIVE: &str = ".config/wayle/.wallpaper-seeded";

/// Resolve an image path to a canonical absolute regular file.
pub fn resolve_image(image: &Path) -> Result<PathBuf, String> {
    let resolved = std::fs::canonicalize(image)
        .map_err(|error| format!("cannot resolve image {}: {error}", image.display()))?;
    let metadata = std::fs::metadata(&resolved)
        .map_err(|error| format!("cannot inspect image {}: {error}", resolved.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!("{} is not a regular file", resolved.display()));
    }
    Ok(resolved)
}

/// Run `awww img -- <image>` and report a readable failure.
pub fn set(awww: &Path, image: &Path) -> Result<(), String> {
    set_with_timeout(awww, image, AWWW_TIMEOUT)
}

/// Run `awww img -- <image>` with an explicit timeout.
#[doc(hidden)]
pub fn set_with_timeout(awww: &Path, image: &Path, timeout: Duration) -> Result<(), String> {
    let image = resolve_image(image)?;
    let mut command = Command::new(awww);
    command.arg("img").arg("--").arg(&image);
    let captured = subprocess::run(
        &mut command,
        Limits {
            timeout,
            output_limit: AWWW_OUTPUT_LIMIT,
        },
    )
    .map_err(|error| match error {
        SubprocessError::Timeout { timeout } => {
            format!("{} timed out after {timeout:?}", awww.display())
        }
        SubprocessError::Spawn { source, .. } => {
            format!("cannot run {}: {source}", awww.display())
        }
        SubprocessError::Io(source) => {
            format!("cannot read output from {}: {source}", awww.display())
        }
    })?;
    if captured.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&captured.stderr);
    let stderr = stderr.trim();
    if stderr.is_empty() {
        Err(format!("awww img failed with {}", captured.status))
    } else {
        Err(format!("awww img failed: {stderr}"))
    }
}

/// Ensure the FeralOS awww-session seed guard marker exists and is empty.
///
/// The parent directory is created when missing. Existing marker contents are
/// preserved; callers treat marker errors as best effort after wallpaper set.
pub fn ensure_seed_marker(home: &Path) -> Result<PathBuf, String> {
    validate_home_path(home)?;
    let marker = home.join(SEED_MARKER_RELATIVE);
    let config_dir = home.join(".config");
    let parent = config_dir.join("wayle");
    for dir in [&config_dir, &parent] {
        ensure_private_dir(dir)?;
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
        options.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK);
    }
    let handle = options
        .open(&marker)
        .map_err(|error| match error.raw_os_error() {
            Some(libc::ELOOP) => {
                format!("refusing symlinked wallpaper marker: {}", marker.display())
            }
            Some(libc::ENXIO) => format!(
                "wallpaper marker is not a regular file: {}",
                marker.display()
            ),
            _ => format!("cannot create {}: {error}", marker.display()),
        })?;
    let metadata = handle
        .metadata()
        .map_err(|error| format!("cannot inspect {}: {error}", marker.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "wallpaper marker is not a regular file: {}",
            marker.display()
        ));
    }
    Ok(marker)
}

fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "refusing symlinked wallpaper path {}",
            dir.display()
        )),
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(format!(
            "wallpaper path is not a directory: {}",
            dir.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut builder = DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder
                .create(dir)
                .map_err(|error| format!("cannot create {}: {error}", dir.display()))
        }
        Err(error) => Err(format!("cannot inspect {}: {error}", dir.display())),
    }
}
