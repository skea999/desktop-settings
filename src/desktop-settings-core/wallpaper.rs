//! Wallpaper changes through `awww img`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Resolve an image path to a canonical absolute regular file.
pub fn resolve_image(image: &Path) -> Result<PathBuf, String> {
    let resolved = std::fs::canonicalize(image)
        .map_err(|error| format!("cannot resolve image {}: {error}", image.display()))?;
    let metadata = std::fs::metadata(&resolved)
        .map_err(|error| format!("cannot inspect image {}: {error}", resolved.display()))?;
    if !metadata.file_type().is_file() {
        return Err(format!("{} is not a regular file", image.display()));
    }
    Ok(resolved)
}

/// Run `awww img -- <image>` and report a readable failure.
pub fn set(awww: &Path, image: &Path) -> Result<(), String> {
    let image = resolve_image(image)?;
    let output = Command::new(awww)
        .arg("img")
        .arg("--")
        .arg(&image)
        .output()
        .map_err(|error| format!("cannot run {}: {error}", awww.display()))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    if stderr.is_empty() {
        Err(format!("awww img failed with {}", output.status))
    } else {
        Err(format!("awww img failed: {stderr}"))
    }
}
