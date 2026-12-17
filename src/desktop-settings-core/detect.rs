//! Component discovery. A section is available only when its binaries are on
//! `PATH`; config-file existence is deliberately ignored.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

/// Environment variable that opts into the legacy awww/Niri startup-entry
/// integration. The legacy section and CLI stay disabled by default.
pub const LEGACY_AWWW_ENV: &str = "DESKTOP_SETTINGS_LEGACY_AWWW";

/// A configurable component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Component {
    Ashell,
    Niri,
    Greetd,
    Regreet,
    Veila,
    Stasis,
    Raffi,
    Awww,
    AwwwSession,
}

impl Component {
    pub const ALL: [Self; 9] = [
        Self::Ashell,
        Self::Niri,
        Self::Greetd,
        Self::Regreet,
        Self::Veila,
        Self::Stasis,
        Self::Raffi,
        Self::Awww,
        Self::AwwwSession,
    ];

    #[must_use]
    pub const fn binary(self) -> &'static str {
        match self {
            Self::Ashell => "ashell",
            Self::Niri => "niri",
            Self::Greetd => "greetd",
            Self::Regreet => "regreet",
            Self::Veila => "veila",
            Self::Stasis => "stasis",
            Self::Raffi => "raffi",
            Self::Awww | Self::AwwwSession => "awww",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ashell => "Ashell",
            Self::Niri => "Niri",
            Self::Greetd => "greetd",
            Self::Regreet => "ReGreet",
            Self::Veila => "Veila",
            Self::Stasis => "Stasis",
            Self::Raffi => "Raffi",
            Self::Awww => "awww",
            Self::AwwwSession => "FeralOS awww",
        }
    }
}

/// True only when the legacy awww/Niri integration is explicitly opted in.
#[must_use]
pub fn legacy_awww_enabled() -> bool {
    env::var_os(LEGACY_AWWW_ENV).is_some_and(|value| value.to_str() == Some("1"))
}

/// Resolved binaries for this process.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detection {
    pub ashell: Option<PathBuf>,
    pub ashell_validate: Option<PathBuf>,
    pub niri: Option<PathBuf>,
    pub greetd: Option<PathBuf>,
    pub regreet: Option<PathBuf>,
    pub veila: Option<PathBuf>,
    pub veila_validate: Option<PathBuf>,
    pub stasis: Option<PathBuf>,
    pub stasis_validate: Option<PathBuf>,
    pub raffi: Option<PathBuf>,
    /// Legacy awww binary. Populated only when [`legacy_awww_enabled`] is
    /// true, so legacy UI/CLI treats awww as absent by default.
    pub awww: Option<PathBuf>,
    /// FeralOS awww-session binary, detected independently of the legacy
    /// integration opt-in.
    pub awww_session: Option<PathBuf>,
}

impl Detection {
    #[must_use]
    pub fn detect() -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        Self::from_path_var(path.as_os_str())
    }

    #[must_use]
    pub fn from_path_var(path: &OsStr) -> Self {
        Self::from_path_var_with_legacy(path, legacy_awww_enabled())
    }

    /// Detection with an explicit legacy opt-in, for deterministic tests.
    #[must_use]
    pub fn from_path_var_with_legacy(path: &OsStr, legacy_awww: bool) -> Self {
        let [
            ashell,
            ashell_validate,
            niri,
            greetd,
            regreet,
            veila,
            veila_validate,
            stasis,
            stasis_validate,
            raffi,
            awww,
        ] = find_executables(
            [
                Component::Ashell.binary(),
                "ashell-validate",
                Component::Niri.binary(),
                Component::Greetd.binary(),
                Component::Regreet.binary(),
                Component::Veila.binary(),
                "veila-validate",
                Component::Stasis.binary(),
                "stasis-validate",
                Component::Raffi.binary(),
                "awww",
            ],
            path,
        );
        let awww_session = awww.clone();
        Self {
            ashell,
            ashell_validate,
            niri,
            greetd,
            regreet,
            veila,
            veila_validate,
            stasis,
            stasis_validate,
            raffi,
            awww: legacy_awww.then_some(awww).flatten(),
            awww_session,
        }
    }

    /// A component is available only when every binary it needs is present.
    #[must_use]
    pub fn is_available(&self, component: Component) -> bool {
        match component {
            Component::Ashell => self.ashell.is_some() && self.ashell_validate.is_some(),
            Component::Niri => self.niri.is_some(),
            Component::Greetd => self.greetd.is_some(),
            Component::Regreet => self.regreet.is_some(),
            Component::Veila => self.veila.is_some() && self.veila_validate.is_some(),
            Component::Stasis => self.stasis.is_some() && self.stasis_validate.is_some(),
            Component::Raffi => self.raffi.is_some(),
            Component::Awww => self.awww.is_some(),
            Component::AwwwSession => self.awww_session.is_some(),
        }
    }

    #[must_use]
    pub fn binary(&self, component: Component) -> Option<&Path> {
        match component {
            Component::Ashell => self.ashell.as_deref(),
            Component::Niri => self.niri.as_deref(),
            Component::Greetd => self.greetd.as_deref(),
            Component::Regreet => self.regreet.as_deref(),
            Component::Veila => self.veila.as_deref(),
            Component::Stasis => self.stasis.as_deref(),
            Component::Raffi => self.raffi.as_deref(),
            Component::Awww => self.awww.as_deref(),
            Component::AwwwSession => self.awww_session.as_deref(),
        }
    }

    #[must_use]
    pub fn validator(&self, component: Component) -> Option<&Path> {
        match component {
            Component::Ashell => self.ashell_validate.as_deref(),
            Component::Veila => self.veila_validate.as_deref(),
            Component::Stasis => self.stasis_validate.as_deref(),
            _ => self.binary(component),
        }
    }
}

/// Find one executable in a `PATH` value.
#[must_use]
pub fn find_in_path(component: Component, path: &OsStr) -> Option<PathBuf> {
    find_executable(component.binary(), path)
}

/// Find a named executable in a `PATH` value.
#[must_use]
pub fn find_executable(binary: &str, path: &OsStr) -> Option<PathBuf> {
    env::split_paths(path)
        .map(|directory| directory.join(binary))
        .find(|candidate| is_executable(candidate))
}

/// Resolve several binaries while splitting `PATH` only once.
fn find_executables<const N: usize>(binaries: [&str; N], path: &OsStr) -> [Option<PathBuf>; N] {
    let mut found: [Option<PathBuf>; N] = std::array::from_fn(|_| None);
    if N == 0 {
        return found;
    }
    let mut remaining = N;
    for directory in env::split_paths(path) {
        for (index, binary) in binaries.iter().enumerate() {
            if found[index].is_some() {
                continue;
            }
            let candidate = directory.join(binary);
            if is_executable(&candidate) {
                found[index] = Some(candidate);
                remaining -= 1;
            }
        }
        if remaining == 0 {
            break;
        }
    }
    found
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}
