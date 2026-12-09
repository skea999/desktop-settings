//! Wallpaper changes through `awww img`.

use std::path::Path;
use std::process::Command;

/// Run `awww img <image>` and report a readable failure.
pub fn set(awww: &Path, image: &Path) -> Result<(), String> {
    let output = Command::new(awww)
        .arg("img")
        .arg(image)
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
