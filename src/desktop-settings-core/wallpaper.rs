//! Wallpaper changes through `awww img`.

use std::fmt;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::paths::validate_home_path;
use crate::subprocess::{self, Limits, SubprocessError};

/// Default timeout for one `awww img` runtime update.
pub const AWWW_TIMEOUT: Duration = Duration::from_secs(10);
const AWWW_OUTPUT_LIMIT: usize = 64 * 1024;

/// FeralOS awww-session seed guard marker relative to `$HOME`.
pub const SEED_MARKER_RELATIVE: &str = ".config/wayle/.wallpaper-seeded";

/// How `awww img` resizes the wallpaper to the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResizeMode {
    /// Keep the original image size and center it.
    No,
    /// Fill the screen, cropping overflow.
    #[default]
    Crop,
    /// Fit inside the screen while preserving aspect ratio.
    Fit,
    /// Fill the screen without preserving aspect ratio.
    Stretch,
}

impl ResizeMode {
    /// Dropdown order exposed by the GUI.
    pub const ALL: [Self; 4] = [Self::Crop, Self::Fit, Self::Stretch, Self::No];

    /// Upstream `awww img --resize` value.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Crop => "crop",
            Self::Fit => "fit",
            Self::Stretch => "stretch",
        }
    }

    /// Parse an upstream `--resize` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "no" => Some(Self::No),
            "crop" => Some(Self::Crop),
            "fit" => Some(Self::Fit),
            "stretch" => Some(Self::Stretch),
            _ => None,
        }
    }
}

impl fmt::Display for ResizeMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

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

/// Run `awww img --resize <mode> -- <image>` and report a readable failure.
pub fn set(awww: &Path, image: &Path, resize: ResizeMode) -> Result<(), String> {
    set_with_timeout(awww, image, resize, AWWW_TIMEOUT)
}

/// Run `awww img --resize <mode> -- <image>` with an explicit timeout.
#[doc(hidden)]
pub fn set_with_timeout(
    awww: &Path,
    image: &Path,
    resize: ResizeMode,
    timeout: Duration,
) -> Result<(), String> {
    let image = resolve_image(image)?;
    let mut command = Command::new(awww);
    command
        .arg("img")
        .arg("--resize")
        .arg(resize.as_str())
        .arg("--")
        .arg(&image);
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
    #[cfg(unix)]
    let expected_uid = rustix::process::geteuid().as_raw();
    #[cfg(not(unix))]
    let expected_uid = 0;
    ensure_seed_marker_for_uid(home, expected_uid)
}

/// Testable marker setup with an explicit owner expectation.
#[doc(hidden)]
pub fn ensure_seed_marker_for_uid(home: &Path, expected_uid: u32) -> Result<PathBuf, String> {
    validate_home_path(home)?;
    let marker = home.join(SEED_MARKER_RELATIVE);
    let config_dir = home.join(".config");
    let parent = config_dir.join("wayle");
    for dir in [&config_dir, &parent] {
        ensure_private_dir(dir, expected_uid)?;
    }
    let handle = acquire_marker(&marker)?;
    let metadata = handle
        .metadata()
        .map_err(|error| format!("cannot inspect {}: {error}", marker.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "wallpaper marker is not a regular file: {}",
            marker.display()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        ensure_current_user_owner("wallpaper marker", &marker, &metadata, expected_uid)?;
        let mode = metadata.mode() & 0o777;
        if mode != 0o600 {
            handle
                .set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|error| {
                    format!(
                        "cannot set mode 0600 on wallpaper marker {}: {error}",
                        marker.display()
                    )
                })?;
        }
    }
    #[cfg(not(unix))]
    let _ = expected_uid;
    Ok(marker)
}

fn marker_open_error(marker: &Path, error: io::Error) -> String {
    match error.raw_os_error() {
        Some(libc::ELOOP) => {
            format!("refusing symlinked wallpaper marker: {}", marker.display())
        }
        Some(libc::ENXIO) => format!(
            "wallpaper marker is not a regular file: {}",
            marker.display()
        ),
        _ => format!("cannot open {}: {error}", marker.display()),
    }
}

fn marker_open_options(read: bool) -> OpenOptions {
    let mut options = OpenOptions::new();
    if read {
        options.read(true);
    } else {
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK);
    }
    options
}

fn open_existing_marker(marker: &Path) -> io::Result<Option<File>> {
    match marker_open_options(true).open(marker) {
        Ok(handle) => Ok(Some(handle)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn create_marker(marker: &Path) -> io::Result<File> {
    marker_open_options(false).open(marker)
}

fn acquire_marker(marker: &Path) -> Result<File, String> {
    for attempt in 0..2 {
        match open_existing_marker(marker) {
            Ok(Some(handle)) => return Ok(handle),
            Ok(None) => match create_marker(marker) {
                Ok(handle) => return Ok(handle),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && attempt == 0 => {
                    continue;
                }
                Err(error) => return Err(marker_open_error(marker, error)),
            },
            Err(error) => return Err(marker_open_error(marker, error)),
        }
    }
    Err(format!("cannot create {}", marker.display()))
}

#[cfg(unix)]
fn ensure_current_user_owner(
    label: &str,
    path: &Path,
    metadata: &std::fs::Metadata,
    expected_uid: u32,
) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if metadata.uid() != expected_uid {
        return Err(format!(
            "{label} {} must be owned by the current user",
            path.display()
        ));
    }
    Ok(())
}

fn ensure_private_dir(dir: &Path, expected_uid: u32) -> Result<(), String> {
    match std::fs::symlink_metadata(dir) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "refusing symlinked wallpaper path {}",
            dir.display()
        )),
        Ok(metadata) if metadata.is_dir() => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                ensure_current_user_owner("wallpaper path", dir, &metadata, expected_uid)?;
                let mode = metadata.mode() & 0o777;
                if mode & 0o022 != 0 {
                    return Err(format!(
                        "wallpaper path {} must not be group- or world-writable (mode {mode:o})",
                        dir.display()
                    ));
                }
                if mode != 0o700 {
                    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(
                        |error| {
                            format!(
                                "cannot set mode 0700 on wallpaper path {}: {error}",
                                dir.display()
                            )
                        },
                    )?;
                }
            }
            #[cfg(not(unix))]
            let _ = expected_uid;
            Ok(())
        }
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
            #[cfg(not(unix))]
            let _ = expected_uid;
            builder
                .create(dir)
                .map_err(|error| format!("cannot create {}: {error}", dir.display()))
        }
        Err(error) => Err(format!("cannot inspect {}: {error}", dir.display())),
    }
}
