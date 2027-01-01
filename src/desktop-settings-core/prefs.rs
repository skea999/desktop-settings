//! Application preferences, stored under the XDG config directory.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs::atomic::{self, AtomicError};
use crate::fs::guard::{self, GuardError};
use crate::wallpaper::ResizeMode;

/// User preferences that survive restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Interface language tag, such as `en-US` or `it-IT`.
    pub language: Option<String>,
    /// Selected `awww img --resize` mode; absent uses the default (`crop`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awww_resize: Option<ResizeMode>,
}

impl Preferences {
    /// Selected awww resize mode, defaulting to `crop`.
    #[must_use]
    pub fn resize(&self) -> ResizeMode {
        self.awww_resize.unwrap_or_default()
    }

    /// Load preferences from `path`. A missing file loads defaults.
    pub fn load(path: &Path) -> Result<Self, PrefsError> {
        let Some(bytes) = guard::read_optional(path)? else {
            return Ok(Self::default());
        };
        let contents = String::from_utf8(bytes).map_err(|_| PrefsError::Read {
            path: path.to_path_buf(),
            source: io::Error::new(io::ErrorKind::InvalidData, "preferences are not UTF-8"),
        })?;
        toml::from_str(&contents).map_err(|source| PrefsError::Parse {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Write preferences atomically, creating private `0700` directories.
    pub fn save(&self, path: &Path) -> Result<(), PrefsError> {
        let contents = toml::to_string_pretty(self)?;
        if contents.len() as u64 > guard::MAX_CONFIG_BYTES {
            return Err(PrefsError::Guard(GuardError::TooLarge {
                path: path.to_path_buf(),
                size: contents.len() as u64,
            }));
        }
        let target = guard::resolve_target(path)?;
        atomic::write(&target, contents.as_bytes(), 0o600)?;
        Ok(())
    }
}

/// Failure while loading or saving preferences.
#[derive(Debug, thiserror::Error)]
pub enum PrefsError {
    #[error("cannot read preferences at {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Guard(#[from] GuardError),
    #[error("cannot parse preferences at {path}: {source}")]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("cannot serialize preferences: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error(transparent)]
    Atomic(#[from] AtomicError),
}
