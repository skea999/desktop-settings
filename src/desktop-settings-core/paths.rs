//! Config path resolution from explicit overrides or XDG defaults.

use std::env;
use std::path::{Component, Path, PathBuf};

/// Relative path of the ashell config under the XDG config directory.
pub const ASHELL_CONFIG: &str = "ashell/config.toml";

/// Relative path of the Niri config under the XDG config directory.
pub const NIRI_CONFIG: &str = "niri/config.kdl";

/// Relative path of the Veila config under the XDG config directory.
pub const VEILA_CONFIG: &str = "veila/config.toml";

/// Relative path of the Stasis config under the XDG config directory.
pub const STASIS_CONFIG: &str = "stasis/stasis.rune";

/// Relative path of the Raffi config under the XDG config directory.
pub const RAFFI_CONFIG: &str = "raffi/raffi.yaml";

/// Relative path of the user log-notify config under the XDG config directory.
pub const LOG_NOTIFY_CONFIG: &str = "log-notify/log-notify.toml";

/// System log-notify config used only as a copy source.
pub const LOG_NOTIFY_SYSTEM_CONFIG: &str = "/etc/log-notify/log-notify.toml";

/// Relative path of the preferences file under the XDG config directory.
pub const PREFERENCES_FILE: &str = "desktop-settings/preferences.toml";

/// Relative path of the feature configuration under the XDG config directory.
pub const SETTINGS_CONFIG: &str = "desktop-settings/config.yaml";

/// Explicit config path overrides from the command line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathOverrides {
    pub ashell: Option<PathBuf>,
    pub niri: Option<PathBuf>,
    pub stasis: Option<PathBuf>,
    pub greetd: Option<PathBuf>,
    pub regreet: Option<PathBuf>,
    pub veila: Option<PathBuf>,
    pub raffi: Option<PathBuf>,
    pub log_notify: Option<PathBuf>,
    pub settings_config: Option<PathBuf>,
}

/// Resolved config and preferences paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPaths {
    pub ashell: PathBuf,
    pub niri: PathBuf,
    pub greetd: PathBuf,
    pub regreet: PathBuf,
    pub veila: PathBuf,
    pub stasis: PathBuf,
    pub raffi: PathBuf,
    pub log_notify: PathBuf,
    pub mimeapps: PathBuf,
    pub preferences: PathBuf,
    pub settings_config: PathBuf,
}

/// Resolve the default user feature configuration path from the environment.
///
/// # Errors
///
/// Returns `NoConfigHome` when neither `XDG_CONFIG_HOME` nor `HOME` is usable.
pub fn default_settings_path() -> Result<PathBuf, PathError> {
    Ok(ConfigPaths::resolve(&PathOverrides::default())?.settings_config)
}

impl ConfigPaths {
    /// Resolve paths from the process environment and explicit overrides.
    ///
    /// Returns an error when neither `XDG_CONFIG_HOME` nor `HOME` is usable.
    pub fn resolve(overrides: &PathOverrides) -> Result<Self, PathError> {
        let xdg = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
        let home = env::var_os("HOME").map(PathBuf::from);
        Self::from_dirs(xdg.as_deref(), home.as_deref(), overrides)
    }

    /// Resolve paths from supplied directory values. Testable without env.
    pub fn from_dirs(
        xdg_config_home: Option<&Path>,
        home: Option<&Path>,
        overrides: &PathOverrides,
    ) -> Result<Self, PathError> {
        let config_home = config_home(xdg_config_home, home).ok_or(PathError::NoConfigHome)?;
        Ok(Self {
            ashell: overrides
                .ashell
                .clone()
                .unwrap_or_else(|| config_home.join(ASHELL_CONFIG)),
            niri: overrides
                .niri
                .clone()
                .unwrap_or_else(|| config_home.join(NIRI_CONFIG)),
            greetd: overrides
                .greetd
                .clone()
                .unwrap_or_else(|| PathBuf::from("/etc/greetd/config.toml")),
            regreet: overrides
                .regreet
                .clone()
                .unwrap_or_else(|| PathBuf::from("/etc/greetd/regreet.toml")),
            veila: overrides
                .veila
                .clone()
                .unwrap_or_else(|| config_home.join(VEILA_CONFIG)),
            stasis: overrides
                .stasis
                .clone()
                .unwrap_or_else(|| config_home.join(STASIS_CONFIG)),
            raffi: overrides
                .raffi
                .clone()
                .unwrap_or_else(|| config_home.join(RAFFI_CONFIG)),
            log_notify: overrides
                .log_notify
                .clone()
                .unwrap_or_else(|| config_home.join(LOG_NOTIFY_CONFIG)),
            mimeapps: config_home.join("mimeapps.list"),
            preferences: config_home.join(PREFERENCES_FILE),
            settings_config: overrides
                .settings_config
                .clone()
                .unwrap_or_else(|| config_home.join(SETTINGS_CONFIG)),
        })
    }
}

/// Resolve the XDG config directory.
///
/// A relative `XDG_CONFIG_HOME` is invalid per the XDG spec and is ignored in
/// favor of `$HOME/.config`.
#[must_use]
pub fn config_home(xdg_config_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    match xdg_config_home {
        Some(path) if path.is_absolute() && !path.as_os_str().is_empty() => {
            Some(path.to_path_buf())
        }
        _ => home
            .filter(|home| home.is_absolute() && !home.as_os_str().is_empty())
            .map(|home| home.join(".config")),
    }
}

/// Validate a user home path used as a write containment root.
///
/// Rejects relative/root paths, lexical `.`/`..` components, and paths whose
/// canonical target is `/` (such as `HOME=/./` or `HOME=/tmp/..`).
pub fn validate_home_path(home: &Path) -> Result<(), String> {
    if !home.is_absolute() {
        return Err(format!("home is not absolute: {}", home.display()));
    }
    let raw = home.as_os_str().as_encoded_bytes();
    if let Some(rest) = raw.strip_prefix(b"/")
        && rest
            .split(|byte| *byte == b'/')
            .any(|part| part == b"." || part == b"..")
    {
        return Err(format!(
            "home contains a non-normal path component: {}",
            home.display()
        ));
    }
    let mut normal_components = 0usize;
    for (index, component) in home.components().enumerate() {
        match component {
            Component::RootDir if index == 0 => {}
            Component::Normal(_) => normal_components += 1,
            _ => {
                return Err(format!(
                    "home contains a non-normal path component: {}",
                    home.display()
                ));
            }
        }
    }
    if normal_components == 0 {
        return Err("refusing to use / as the home directory".to_string());
    }
    if let Ok(canonical) = std::fs::canonicalize(home)
        && canonical == Path::new("/")
    {
        return Err(format!("home canonicalizes to /: {}", home.display()));
    }
    Ok(())
}

/// A path that cannot be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    #[error("cannot resolve the XDG config directory: neither XDG_CONFIG_HOME nor HOME is set")]
    NoConfigHome,
}
