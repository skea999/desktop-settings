//! Component discovery. A section is available only when its binaries are on
//! `PATH`; config-file existence is deliberately ignored.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::paths::default_settings_path;
use crate::system_config::{self, Feature, SystemConfig};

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
    LogNotify,
    Awww,
    AwwwSession,
}

impl Component {
    pub const ALL: [Self; 10] = [
        Self::Ashell,
        Self::Niri,
        Self::Greetd,
        Self::Regreet,
        Self::Veila,
        Self::Stasis,
        Self::Raffi,
        Self::LogNotify,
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
            Self::LogNotify => "log-notify",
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
            Self::LogNotify => "log-notify",
            Self::Awww => "awww",
            Self::AwwwSession => "FeralOS awww",
        }
    }

    /// Feature flag gating this component.
    #[must_use]
    pub const fn feature(self) -> Feature {
        match self {
            Self::Ashell => Feature::Ashell,
            Self::Niri => Feature::Niri,
            Self::Greetd => Feature::Greetd,
            Self::Regreet => Feature::Regreet,
            Self::Veila => Feature::Veila,
            Self::Stasis => Feature::Stasis,
            Self::Raffi => Feature::Raffi,
            Self::LogNotify => Feature::LogNotify,
            Self::Awww => Feature::LegacyAwww,
            Self::AwwwSession => Feature::AwwwSession,
        }
    }
}

/// Resolved binaries and feature flags for this process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub ashell: Option<PathBuf>,
    pub ashell_validate: Option<PathBuf>,
    pub niri: Option<PathBuf>,
    pub greetd: Option<PathBuf>,
    pub greetd_validate: Option<PathBuf>,
    pub regreet: Option<PathBuf>,
    pub veila: Option<PathBuf>,
    pub veila_validate: Option<PathBuf>,
    pub stasis: Option<PathBuf>,
    pub stasis_validate: Option<PathBuf>,
    pub raffi: Option<PathBuf>,
    pub raffi_validate: Option<PathBuf>,
    pub log_notify: Option<PathBuf>,
    /// Legacy awww binary, reported when found on `PATH`; availability is
    /// gated separately by `features.legacy_awww`.
    pub awww: Option<PathBuf>,
    /// FeralOS awww-session binary, detected independently of the legacy
    /// integration flag.
    pub awww_session: Option<PathBuf>,
    /// Feature flags loaded from the feature configuration (or safe defaults).
    pub system_config: SystemConfig,
    /// Feature configuration path used for this detection.
    pub system_config_path: PathBuf,
    /// Load or parse error; present-but-invalid configuration fails closed.
    pub system_config_error: Option<String>,
}

impl Default for Detection {
    fn default() -> Self {
        Self {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            greetd_validate: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            raffi_validate: None,
            log_notify: None,
            awww: None,
            awww_session: None,
            system_config: SystemConfig::defaults(),
            system_config_path: PathBuf::new(),
            system_config_error: None,
        }
    }
}

impl Detection {
    #[must_use]
    pub fn detect() -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        match default_settings_path() {
            Ok(settings) => Self::from_path_var_with_settings(path.as_os_str(), &settings),
            Err(error) => Self::from_path_var_and_state(
                path.as_os_str(),
                SystemConfig::disabled(),
                PathBuf::new(),
                Some(error.to_string()),
            ),
        }
    }

    /// Detect binaries and load feature flags from an explicit settings path.
    #[must_use]
    pub fn detect_with_settings(settings_path: &Path) -> Self {
        let path = env::var_os("PATH").unwrap_or_default();
        Self::from_path_var_with_settings(path.as_os_str(), settings_path)
    }

    #[must_use]
    pub fn from_path_var(path: &OsStr) -> Self {
        match default_settings_path() {
            Ok(settings) => Self::from_path_var_with_settings(path, &settings),
            Err(error) => Self::from_path_var_and_state(
                path,
                SystemConfig::disabled(),
                PathBuf::new(),
                Some(error.to_string()),
            ),
        }
    }

    /// Detection with an explicit settings configuration path.
    #[must_use]
    pub fn from_path_var_with_settings(path: &OsStr, settings_path: &Path) -> Self {
        match system_config::load_file(settings_path) {
            Ok(loaded) => Self::from_path_var_and_state(
                path,
                loaded.config,
                settings_path.to_path_buf(),
                None,
            ),
            Err(error) => Self::from_path_var_and_state(
                path,
                SystemConfig::disabled(),
                settings_path.to_path_buf(),
                Some(error.to_string()),
            ),
        }
    }

    /// Detection with an explicit in-memory feature configuration.
    #[must_use]
    pub fn from_path_var_and_config(path: &OsStr, config: SystemConfig) -> Self {
        Self::from_path_var_and_state(path, config, PathBuf::new(), None)
    }

    fn from_path_var_and_state(
        path: &OsStr,
        config: SystemConfig,
        settings_path: PathBuf,
        settings_error: Option<String>,
    ) -> Self {
        let [
            ashell,
            ashell_validate,
            niri,
            greetd,
            greetd_validate,
            regreet,
            veila,
            veila_validate,
            stasis,
            stasis_validate,
            raffi,
            raffi_validate,
            log_notify,
            awww,
        ] = find_executables(
            [
                Component::Ashell.binary(),
                "ashell-validate",
                Component::Niri.binary(),
                Component::Greetd.binary(),
                "greetd-validate",
                Component::Regreet.binary(),
                Component::Veila.binary(),
                "veila-validate",
                Component::Stasis.binary(),
                "stasis-validate",
                Component::Raffi.binary(),
                "raffi-validate",
                Component::LogNotify.binary(),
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
            greetd_validate,
            regreet,
            veila,
            veila_validate,
            stasis,
            stasis_validate,
            raffi,
            raffi_validate,
            log_notify,
            awww,
            awww_session,
            system_config: config,
            system_config_path: settings_path,
            system_config_error: settings_error,
        }
    }

    /// Replace the in-memory feature configuration for tests or tools.
    #[must_use]
    pub fn with_system_config(mut self, config: SystemConfig) -> Self {
        self.system_config = config;
        self
    }

    /// Toggle one feature in the in-memory configuration.
    #[must_use]
    pub fn with_feature(mut self, feature: Feature, enabled: bool) -> Self {
        self.system_config.set(feature, enabled);
        self
    }

    /// Reload feature flags from a settings path while keeping the detected
    /// binaries. Used after saving the feature configuration.
    #[must_use]
    pub fn reload_settings(mut self, settings_path: &Path) -> Self {
        match system_config::load_file(settings_path) {
            Ok(loaded) => {
                self.system_config = loaded.config;
                self.system_config_path = loaded.path;
                self.system_config_error = None;
            }
            Err(error) => {
                self.system_config = SystemConfig::disabled();
                self.system_config_path = settings_path.to_path_buf();
                self.system_config_error = Some(error.to_string());
            }
        }
        self
    }

    /// Whether a feature flag is enabled.
    #[must_use]
    pub fn feature_enabled(&self, feature: Feature) -> bool {
        self.system_config.enabled(feature)
    }

    /// Feature flags loaded for this detection.
    #[must_use]
    pub fn system_config(&self) -> &SystemConfig {
        &self.system_config
    }

    /// Feature configuration path used for feature flags.
    #[must_use]
    pub fn system_config_path(&self) -> &Path {
        &self.system_config_path
    }

    /// Feature configuration load error; present-but-invalid configuration is
    /// fail-closed with gated features disabled.
    #[must_use]
    pub fn system_config_error(&self) -> Option<&str> {
        self.system_config_error.as_deref()
    }

    /// A component is available only when its feature flag is enabled and
    /// every binary it needs is present.
    #[must_use]
    pub fn is_available(&self, component: Component) -> bool {
        if !self.feature_enabled(component.feature()) {
            return false;
        }
        match component {
            Component::Ashell => self.ashell.is_some() && self.ashell_validate.is_some(),
            Component::Niri => self.niri.is_some(),
            Component::Greetd => self.greetd.is_some() && self.greetd_validate.is_some(),
            Component::Regreet => self.regreet.is_some(),
            Component::Veila => self.veila.is_some() && self.veila_validate.is_some(),
            Component::Stasis => self.stasis.is_some() && self.stasis_validate.is_some(),
            Component::Raffi => self.raffi.is_some() && self.raffi_validate.is_some(),
            Component::LogNotify => self.log_notify.is_some(),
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
            Component::LogNotify => self.log_notify.as_deref(),
            Component::Awww => self.awww.as_deref(),
            Component::AwwwSession => self.awww_session.as_deref(),
        }
    }

    #[must_use]
    pub fn validator(&self, component: Component) -> Option<&Path> {
        match component {
            Component::Ashell => self.ashell_validate.as_deref(),
            Component::Greetd => self.greetd_validate.as_deref(),
            Component::Veila => self.veila_validate.as_deref(),
            Component::Stasis => self.stasis_validate.as_deref(),
            Component::Raffi => self.raffi_validate.as_deref(),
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
        .filter(|directory| directory.is_absolute() && !directory.as_os_str().is_empty())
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
    for directory in env::split_paths(path)
        .filter(|directory| directory.is_absolute() && !directory.as_os_str().is_empty())
    {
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
        rustix::fs::accessat(
            rustix::fs::CWD,
            path,
            rustix::fs::Access::EXEC_OK,
            rustix::fs::AtFlags::EACCESS,
        )
        .is_ok()
    }
    #[cfg(not(unix))]
    {
        true
    }
}
