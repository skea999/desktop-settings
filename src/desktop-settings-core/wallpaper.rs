//! Wallpaper changes through `awww img`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::subprocess::{self, Limits, SubprocessError};

/// Default timeout for one `awww img` runtime update.
pub const AWWW_TIMEOUT: Duration = Duration::from_secs(10);
const AWWW_OUTPUT_LIMIT: usize = 64 * 1024;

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
