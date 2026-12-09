//! Component discovery. A section is available only when its binaries are on
//! `PATH`; config-file existence is deliberately ignored.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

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
}

impl Component {
    pub const ALL: [Self; 8] = [
        Self::Ashell,
        Self::Niri,
        Self::Greetd,
        Self::Regreet,
        Self::Veila,
        Self::Stasis,
        Self::Raffi,
        Self::Awww,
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
            Self::Awww => "awww",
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
        }
    }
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
    pub stasis: Option<PathBuf>,
    pub raffi: Option<PathBuf>,
    pub awww: Option<PathBuf>,
}

impl Detection {
    #[must_use]
    pub fn detect() -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        Self::from_path_var(path.as_os_str())
    }

    #[must_use]
    pub fn from_path_var(path: &OsStr) -> Self {
        Self {
            ashell: find_in_path(Component::Ashell, path),
            ashell_validate: find_executable("ashell-validate", path),
            niri: find_in_path(Component::Niri, path),
            greetd: find_in_path(Component::Greetd, path),
            regreet: find_in_path(Component::Regreet, path),
            veila: find_in_path(Component::Veila, path),
            stasis: find_in_path(Component::Stasis, path),
            raffi: find_in_path(Component::Raffi, path),
            awww: find_in_path(Component::Awww, path),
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
            Component::Veila => self.veila.is_some(),
            Component::Stasis => self.stasis.is_some(),
            Component::Raffi => self.raffi.is_some(),
            Component::Awww => self.awww.is_some(),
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
        }
    }

    #[must_use]
    pub fn validator(&self, component: Component) -> Option<&Path> {
        match component {
            Component::Ashell => self.ashell_validate.as_deref(),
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
