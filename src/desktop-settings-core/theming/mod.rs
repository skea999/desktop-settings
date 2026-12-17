//! Uniform desktop theming: read the Ashell `[appearance]` palette and
//! propagate one normalized theme to every toolkit and application.
//!
//! The Ashell configuration is a read-only source — never written here. All
//! writes are user-scoped under the resolved home directory, atomic, backup-
//! rotated, marker-protected, and reported per target.
//!
//! Adapted from Ursine's theming module (ISC, see NOTICE/UPSTREAM.toml) with
//! the palette source replaced by Ashell and writes scoped to the current
//! user's home instead of a root daemon's target uid/gid.

use std::env;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs::guard;
use crate::paths::{ConfigPaths, PathError, PathOverrides};
use color::{normalize_hex, sane_label};

mod apply;
mod apps;
mod ashell;
mod color;
mod cosmic;
mod libreoffice;
mod write;

/// Stable source name for the Ashell palette.
pub const SOURCE_NAME: &str = "ashell";

/// Which shell config the snapshot came from. Ashell is the only source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSource {
    Ashell,
}

impl ThemeSource {
    /// Stable wire/audit name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ashell => SOURCE_NAME,
        }
    }
}

/// One propagation destination. The full list is fixed so every frontend
/// renders the same target rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemingTarget {
    Gtk3,
    Gtk4,
    Gtk2,
    Qt5,
    Qt6,
    Kde,
    Flatpak,
    Cosmic,
    Environment,
    Portal,
    Firefox,
    Vscodium,
    Alacritty,
    Kitty,
    Ghostty,
    Foot,
    Wezterm,
    Cava,
    Electron,
    Galculator,
    Libreoffice,
}

impl ThemingTarget {
    /// Every target, in display order.
    pub const ALL: [Self; 21] = [
        Self::Gtk3,
        Self::Gtk4,
        Self::Gtk2,
        Self::Qt5,
        Self::Qt6,
        Self::Kde,
        Self::Flatpak,
        Self::Cosmic,
        Self::Environment,
        Self::Portal,
        Self::Firefox,
        Self::Vscodium,
        Self::Alacritty,
        Self::Kitty,
        Self::Ghostty,
        Self::Foot,
        Self::Wezterm,
        Self::Cava,
        Self::Electron,
        Self::Galculator,
        Self::Libreoffice,
    ];

    /// Stable wire/audit name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gtk3 => "gtk3",
            Self::Gtk4 => "gtk4",
            Self::Gtk2 => "gtk2",
            Self::Qt5 => "qt5",
            Self::Qt6 => "qt6",
            Self::Kde => "kde",
            Self::Flatpak => "flatpak",
            Self::Cosmic => "cosmic",
            Self::Environment => "environment",
            Self::Portal => "portal",
            Self::Firefox => "firefox",
            Self::Vscodium => "vscodium",
            Self::Alacritty => "alacritty",
            Self::Kitty => "kitty",
            Self::Ghostty => "ghostty",
            Self::Foot => "foot",
            Self::Wezterm => "wezterm",
            Self::Cava => "cava",
            Self::Electron => "electron",
            Self::Galculator => "galculator",
            Self::Libreoffice => "libreoffice",
        }
    }
}

/// Availability of one target for the current user (detected, not applied).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetStatus {
    pub target: ThemingTarget,
    pub available: bool,
    /// Why unavailable / where it will write (human string).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl TargetStatus {
    /// Mark a target as available with a short detail string.
    pub fn available(target: ThemingTarget, detail: impl Into<String>) -> Self {
        Self {
            target,
            available: true,
            detail: Some(detail.into()),
        }
    }

    /// Mark a target as unavailable with a short reason.
    pub fn unavailable(target: ThemingTarget, detail: impl Into<String>) -> Self {
        Self {
            target,
            available: false,
            detail: Some(detail.into()),
        }
    }
}

/// Result of status detection: is theming active, which source applies, and
/// what can be written for this user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemingStatus {
    /// False when the Ashell config is missing (feature inactive).
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ThemeSource>,
    /// Per-target availability for the target user's home.
    pub targets: Vec<TargetStatus>,
    /// Whether the three-button baseline currently includes minimize
    /// (initialized from the written settings.ini; GUI checkbox source).
    #[serde(default = "default_show_minimize")]
    pub show_minimize: bool,
}

/// Wire default: the classic trio starts enabled.
fn default_show_minimize() -> bool {
    true
}

/// Palette shared by every toolkit (`#rrggbb`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub background: String,
    pub foreground: String,
    pub primary: String,
    pub secondary: String,
    pub surface: String,
    pub error: String,
    pub success: String,
    pub warning: String,
    pub outline: String,
    /// Derived muted foreground (`mix(background, foreground, 0.55)`).
    #[serde(default)]
    pub muted: String,
}

/// Fonts shared by every toolkit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeFonts {
    pub ui: String,
    pub mono: String,
    pub weight: u16,
    pub scale: f64,
}

/// Cursor theme + size (GTK, env, KDE). Ashell does not expose one, so the
/// snapshot leaves it `None` and writers skip cursor keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorTheme {
    pub name: String,
    pub size: u16,
}

/// Normalized theme from the Ashell config.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeSnapshot {
    pub source: ThemeSource,
    /// Source name (`ashell`).
    pub name: String,
    pub dark: bool,
    pub colors: ThemeColors,
    pub fonts: ThemeFonts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<CursorTheme>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workspace_colors: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special_workspace_colors: Vec<String>,
}

/// What happened to one target during `apply`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplyOutcome {
    /// Written (or rewritten identically).
    Written,
    /// Skipped: tool/config absent, foreign file preserved, or derivation-only.
    Skipped,
    /// Failed: IO/parse error (detail carries the reason).
    Failed,
}

/// Per-target apply result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetResult {
    pub target: ThemingTarget,
    pub outcome: ApplyOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Result of `apply` (every target reported exactly once).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeApplyReport {
    pub results: Vec<TargetResult>,
}

/// Failure while reading the Ashell palette or writing a theming target.
#[derive(Debug, thiserror::Error)]
pub enum ThemingError {
    #[error("invalid theming configuration: {0}")]
    Invalid(String),
    #[error("theming unavailable: {0}")]
    Unavailable(String),
    #[error(transparent)]
    Path(#[from] PathError),
    #[error("theming I/O error: {0}")]
    Io(String),
    #[error(transparent)]
    Guard(#[from] crate::fs::guard::GuardError),
    #[error(transparent)]
    Atomic(#[from] crate::fs::atomic::AtomicError),
    #[error(transparent)]
    Backup(#[from] crate::fs::backup::BackupError),
}

/// Parse an Ashell TOML config (or a partial config with no `[appearance]`)
/// into a normalized theme snapshot. Omitted fields mirror the Ashell
/// defaults from the pinned upstream `config.rs`.
pub fn snapshot_from_str(source: &str) -> Result<ThemeSnapshot, ThemingError> {
    ashell::snapshot(source)
}

/// Read the resolved Ashell config read-only and return its snapshot.
pub fn snapshot_in(ashell_config: &Path) -> Result<ThemeSnapshot, ThemingError> {
    let source = read_ashell_source(ashell_config)?;
    snapshot_from_str(&source)
}

/// Detect theming availability and target statuses for `home` and the
/// resolved Ashell config path. The Ashell config is only checked for
/// existence here; status never writes anything.
pub fn status_in(home: &Path, ashell_config: &Path) -> ThemingStatus {
    status_in_with(home, ashell_config, &system_exists)
}

/// Test seam for [`status_in`]: `exists` decides system tool/file probes.
#[doc(hidden)]
pub fn status_in_with(
    home: &Path,
    ashell_config: &Path,
    exists: &dyn Fn(&str) -> bool,
) -> ThemingStatus {
    let available = ashell_config.is_file();
    let source = available.then_some(ThemeSource::Ashell);
    ThemingStatus {
        available,
        source,
        targets: if available {
            target_statuses_with(home, exists)
        } else {
            Vec::new()
        },
        show_minimize: baseline_show_minimize(home),
    }
}

/// Per-target availability for `home` using real filesystem probes.
pub fn target_statuses_in(home: &Path) -> Vec<TargetStatus> {
    target_statuses_with(home, &system_exists)
}

/// True when `qt5ct`/`qt6ct` is installed or already configured for `home`.
pub(super) fn qtct_ready(home: &Path, exists: &dyn Fn(&str) -> bool, dir_name: &str) -> bool {
    exists(&format!("/usr/bin/{dir_name}"))
        || exists(&format!("/usr/local/bin/{dir_name}"))
        || home.join(".config").join(dir_name).is_dir()
}

/// Per-target availability with an injectable system-path probe (test seam).
#[doc(hidden)]
pub fn target_statuses_with(home: &Path, exists: &dyn Fn(&str) -> bool) -> Vec<TargetStatus> {
    let has = |rel: &str| home.join(rel).exists();
    let firefox = has(".mozilla/firefox/profiles.ini")
        || has(".var/app/org.mozilla.firefox/.mozilla/firefox/profiles.ini")
        || has(".thunderbird/profiles.ini")
        || has(".var/app/org.mozilla.Thunderbird/.thunderbird/profiles.ini");
    let mut statuses = vec![
        TargetStatus::available(ThemingTarget::Gtk3, "settings.ini + gtk.css"),
        TargetStatus::available(ThemingTarget::Gtk4, "settings.ini + gtk.css"),
        TargetStatus::available(ThemingTarget::Gtk2, "~/.gtkrc-2.0"),
        if qtct_ready(home, exists, "qt5ct") {
            TargetStatus::available(ThemingTarget::Qt5, "~/.config/qt5ct")
        } else {
            TargetStatus::unavailable(ThemingTarget::Qt5, "qt5ct not installed")
        },
        if qtct_ready(home, exists, "qt6ct") || has(".config/obs-studio") {
            TargetStatus::available(ThemingTarget::Qt6, "~/.config/qt6ct + OBS Studio themes")
        } else {
            TargetStatus::unavailable(ThemingTarget::Qt6, "qt6ct not installed")
        },
        if exists("/usr/bin/kwriteconfig5")
            || exists("/usr/bin/kwriteconfig6")
            || has(".config/kdeglobals")
            || has(".local/share/color-schemes")
            || has(".local/share/konsole")
            || has(".config/konsolerc")
        {
            TargetStatus::available(ThemingTarget::Kde, "kdeglobals + color scheme + Konsole")
        } else {
            TargetStatus::unavailable(ThemingTarget::Kde, "KDE not detected")
        },
        if exists("/usr/bin/flatpak") {
            TargetStatus::available(ThemingTarget::Flatpak, "flatpak overrides/global")
        } else {
            TargetStatus::unavailable(ThemingTarget::Flatpak, "flatpak not installed")
        },
        TargetStatus::available(
            ThemingTarget::Cosmic,
            "~/.config/cosmic (RON themes + mode)",
        ),
        TargetStatus::available(ThemingTarget::Environment, "~/.config/environment.d"),
        if has(".config/xdg-desktop-portal") || exists("/usr/share/xdg-desktop-portal") {
            TargetStatus::available(ThemingTarget::Portal, "settings portal reads GTK/Qt config")
        } else {
            TargetStatus::unavailable(ThemingTarget::Portal, "no xdg portal")
        },
        if firefox {
            TargetStatus::available(
                ThemingTarget::Firefox,
                "Firefox/Thunderbird chrome/userChrome.css + user.js",
            )
        } else {
            TargetStatus::unavailable(
                ThemingTarget::Firefox,
                "no Firefox profile (or Thunderbird profile) yet",
            )
        },
        if has(".config/VSCodium") {
            TargetStatus::available(ThemingTarget::Vscodium, "User/settings.json")
        } else if has(".config/Code") {
            TargetStatus::available(ThemingTarget::Vscodium, "Code User/settings.json")
        } else {
            TargetStatus::unavailable(ThemingTarget::Vscodium, "VSCode family not configured")
        },
        if has(".config/alacritty")
            || exists("/usr/bin/alacritty")
            || exists("/usr/local/bin/alacritty")
        {
            TargetStatus::available(ThemingTarget::Alacritty, "alacritty.toml")
        } else {
            TargetStatus::unavailable(ThemingTarget::Alacritty, "alacritty not installed")
        },
        if has(".config/kitty") || exists("/usr/bin/kitty") {
            TargetStatus::available(ThemingTarget::Kitty, "kitty.conf")
        } else {
            TargetStatus::unavailable(ThemingTarget::Kitty, "kitty not installed")
        },
        if has(".config/ghostty") || exists("/usr/bin/ghostty") {
            TargetStatus::available(ThemingTarget::Ghostty, "ghostty config")
        } else {
            TargetStatus::unavailable(ThemingTarget::Ghostty, "ghostty not installed")
        },
        if has(".config/foot") || exists("/usr/bin/foot") {
            TargetStatus::available(ThemingTarget::Foot, "foot.ini")
        } else {
            TargetStatus::unavailable(ThemingTarget::Foot, "foot not installed")
        },
        if has(".config/wezterm") || has(".wezterm.lua") || exists("/usr/bin/wezterm") {
            TargetStatus::available(ThemingTarget::Wezterm, "wezterm.lua")
        } else {
            TargetStatus::unavailable(ThemingTarget::Wezterm, "wezterm not installed")
        },
        if has(".config/cava/config") || has(".config/cava") {
            TargetStatus::available(ThemingTarget::Cava, "cava config [color]")
        } else {
            TargetStatus::unavailable(ThemingTarget::Cava, "cava not configured")
        },
        if has(".config/electron-flags.conf")
            || has(".var/app/com.logseq.Logseq")
            || exists("/usr/bin/electron")
            || exists("/usr/bin/electron30")
            || exists("/usr/bin/electron28")
        {
            TargetStatus::available(ThemingTarget::Electron, "electron-flags.conf + Logseq")
        } else {
            TargetStatus::unavailable(ThemingTarget::Electron, "no Electron app detected")
        },
        if exists("/usr/bin/galculator") || has(".config/galculator/galculator.conf") {
            TargetStatus::available(ThemingTarget::Galculator, "galculator display colors")
        } else {
            TargetStatus::unavailable(ThemingTarget::Galculator, "galculator not installed")
        },
        {
            let native = has(libreoffice::PROFILE_DIRS[0]);
            let flatpak = has(libreoffice::PROFILE_DIRS[1]);
            if native && flatpak {
                TargetStatus::available(
                    ThemingTarget::Libreoffice,
                    "~/.config/libreoffice/4/user + Flatpak registrymodifications.xcu",
                )
            } else if native {
                TargetStatus::available(
                    ThemingTarget::Libreoffice,
                    "~/.config/libreoffice/4/user/registrymodifications.xcu",
                )
            } else if flatpak {
                TargetStatus::available(
                    ThemingTarget::Libreoffice,
                    "~/.var/app/org.libreoffice.LibreOffice/.config/libreoffice/4/user/registrymodifications.xcu",
                )
            } else {
                TargetStatus::unavailable(
                    ThemingTarget::Libreoffice,
                    "no LibreOffice profile (~/.config/libreoffice/4/user)",
                )
            }
        },
    ];
    statuses.sort_by_key(|status| {
        ThemingTarget::ALL
            .iter()
            .position(|target| *target == status.target)
            .unwrap_or(usize::MAX)
    });
    statuses
}

const MAX_CORNER_RADIUS: u32 = 256;
const MAX_CURSOR_SIZE: u16 = 256;
const MAX_COLOR_LIST: usize = 256;

/// Validate and normalize a snapshot at the public apply boundary.
///
/// Writers only ever receive normalized lowercase hex colors and bounded,
/// injection-free labels, even when a caller builds a `ThemeSnapshot` by hand.
pub fn normalize_snapshot(snapshot: &ThemeSnapshot) -> Result<ThemeSnapshot, ThemingError> {
    let normalize_color = |value: &str, label: &str| -> Result<String, ThemingError> {
        let strict = value.starts_with('#')
            && value.trim() == value
            && !value.bytes().any(|b| b.is_ascii_control());
        if !strict {
            return Err(ThemingError::Invalid(format!("invalid {label} color")));
        }
        let normalized = normalize_hex(value)
            .map_err(|_| ThemingError::Invalid(format!("invalid {label} color")))?;
        if !matches!(normalized.len(), 7 | 9) {
            return Err(ThemingError::Invalid(format!("invalid {label} color")));
        }
        Ok(normalized)
    };
    let normalize_list = |values: &[String], label: &str| -> Result<Vec<String>, ThemingError> {
        if values.len() > MAX_COLOR_LIST {
            return Err(ThemingError::Invalid(format!("too many {label} colors")));
        }
        values
            .iter()
            .enumerate()
            .map(|(index, value)| normalize_color(value, &format!("{label}[{index}]")))
            .collect()
    };
    let normalize_optional_label = |value: &str, label: &str| -> Result<String, ThemingError> {
        if value.is_empty() {
            return Ok(String::new());
        }
        if !sane_label(value) {
            return Err(ThemingError::Invalid(format!("invalid {label} label")));
        }
        Ok(value.to_owned())
    };
    if !sane_label(&snapshot.name) {
        return Err(ThemingError::Invalid(
            "invalid theme name label".to_string(),
        ));
    }
    let colors = ThemeColors {
        background: normalize_color(&snapshot.colors.background, "colors.background")?,
        foreground: normalize_color(&snapshot.colors.foreground, "colors.foreground")?,
        primary: normalize_color(&snapshot.colors.primary, "colors.primary")?,
        secondary: normalize_color(&snapshot.colors.secondary, "colors.secondary")?,
        surface: normalize_color(&snapshot.colors.surface, "colors.surface")?,
        error: normalize_color(&snapshot.colors.error, "colors.error")?,
        success: normalize_color(&snapshot.colors.success, "colors.success")?,
        warning: normalize_color(&snapshot.colors.warning, "colors.warning")?,
        outline: normalize_color(&snapshot.colors.outline, "colors.outline")?,
        muted: normalize_color(&snapshot.colors.muted, "colors.muted")?,
    };
    if !(1..=1000).contains(&snapshot.fonts.weight) {
        return Err(ThemingError::Invalid("invalid fonts.weight".to_string()));
    }
    if !snapshot.fonts.scale.is_finite()
        || snapshot.fonts.scale <= 0.0
        || snapshot.fonts.scale > 4.0
    {
        return Err(ThemingError::Invalid("invalid fonts.scale".to_string()));
    }
    let fonts = ThemeFonts {
        ui: normalize_optional_label(&snapshot.fonts.ui, "fonts.ui")?,
        mono: normalize_optional_label(&snapshot.fonts.mono, "fonts.mono")?,
        weight: snapshot.fonts.weight,
        scale: snapshot.fonts.scale,
    };
    let icon_theme = match &snapshot.icon_theme {
        Some(icon) => {
            if !sane_label(icon) {
                return Err(ThemingError::Invalid(
                    "invalid icon_theme label".to_string(),
                ));
            }
            Some(icon.clone())
        }
        None => None,
    };
    let cursor = match &snapshot.cursor {
        Some(cursor) => {
            if !sane_label(&cursor.name) {
                return Err(ThemingError::Invalid(
                    "invalid cursor name label".to_string(),
                ));
            }
            if cursor.size == 0 || cursor.size > MAX_CURSOR_SIZE {
                return Err(ThemingError::Invalid("invalid cursor size".to_string()));
            }
            Some(cursor.clone())
        }
        None => None,
    };
    if snapshot
        .corner_radius
        .is_some_and(|radius| radius > MAX_CORNER_RADIUS)
    {
        return Err(ThemingError::Invalid("invalid corner_radius".to_string()));
    }
    Ok(ThemeSnapshot {
        source: snapshot.source,
        name: snapshot.name.clone(),
        dark: snapshot.dark,
        colors,
        fonts,
        corner_radius: snapshot.corner_radius,
        icon_theme,
        cursor,
        workspace_colors: normalize_list(&snapshot.workspace_colors, "workspace_colors")?,
        special_workspace_colors: normalize_list(
            &snapshot.special_workspace_colors,
            "special_workspace_colors",
        )?,
    })
}

/// Apply the Ashell palette from `ashell_config` into `home`.
pub fn apply_in(
    home: &Path,
    ashell_config: &Path,
    show_minimize: bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_in_with(home, ashell_config, show_minimize, &system_exists)
}

/// Apply with an injectable system-path probe (test seam).
#[doc(hidden)]
pub fn apply_in_with(
    home: &Path,
    ashell_config: &Path,
    show_minimize: bool,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    let snapshot = normalize_snapshot(&snapshot_in(ashell_config)?)?;
    apply_snapshot_with(home, &snapshot, show_minimize, exists)
}

/// Apply a pre-built snapshot into `home` using real probes.
pub fn apply_snapshot_in(
    home: &Path,
    snapshot: &ThemeSnapshot,
    show_minimize: bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_snapshot_with(home, snapshot, show_minimize, &system_exists)
}

/// Apply a pre-built snapshot with an injectable system-path probe.
#[doc(hidden)]
pub fn apply_snapshot_with(
    home: &Path,
    snapshot: &ThemeSnapshot,
    show_minimize: bool,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    let snapshot = normalize_snapshot(snapshot)?;
    Ok(apply::run_blocking(home, &snapshot, show_minimize, exists))
}

/// Lua single-quoted string escaping, exposed for tests.
#[doc(hidden)]
#[must_use]
pub fn escape_lua_string_for_test(value: &str) -> String {
    apps::escape_lua_single(value)
}

/// RON string escaping, exposed for tests.
#[doc(hidden)]
#[must_use]
pub fn escape_ron_string_for_test(value: &str) -> String {
    cosmic::escape_ron(value)
}

/// XML text/attribute escaping, exposed for tests.
#[doc(hidden)]
#[must_use]
pub fn escape_xml_for_test(value: &str) -> String {
    libreoffice::escape_xml(value)
}

/// Resolve and validate the current user's home directory.
///
/// Theming writes are confined under this directory; reject missing, relative,
/// or root homes so a misconfigured process cannot write across the system.
pub fn user_home() -> Result<PathBuf, ThemingError> {
    let home = env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| ThemingError::Invalid("HOME is not set".to_string()))?;
    crate::paths::validate_home_path(&home).map_err(ThemingError::Invalid)?;
    Ok(home)
}

/// Resolve the current user's home and Ashell config path via core paths.
pub fn current_paths() -> Result<(PathBuf, PathBuf), ThemingError> {
    current_paths_with(&PathOverrides::default())
}

/// Resolve the current user's home and Ashell config path with overrides.
pub fn current_paths_with(overrides: &PathOverrides) -> Result<(PathBuf, PathBuf), ThemingError> {
    let home = user_home()?;
    let paths = ConfigPaths::resolve(overrides)?;
    Ok((home, paths.ashell))
}

/// Status wrapper for the real user using core path resolution.
pub fn current_status() -> Result<ThemingStatus, ThemingError> {
    current_status_with(&PathOverrides::default())
}

/// Status wrapper with Ashell config path overrides.
pub fn current_status_with(overrides: &PathOverrides) -> Result<ThemingStatus, ThemingError> {
    let (home, ashell) = current_paths_with(overrides)?;
    Ok(status_in(&home, &ashell))
}

/// Snapshot wrapper for the real user using core path resolution.
pub fn current_snapshot() -> Result<ThemeSnapshot, ThemingError> {
    current_snapshot_with(&PathOverrides::default())
}

/// Snapshot wrapper with Ashell config path overrides.
pub fn current_snapshot_with(overrides: &PathOverrides) -> Result<ThemeSnapshot, ThemingError> {
    let (_home, ashell) = current_paths_with(overrides)?;
    snapshot_in(&ashell)
}

/// Apply wrapper for the real user using core path resolution.
pub fn apply_current(show_minimize: bool) -> Result<ThemeApplyReport, ThemingError> {
    apply_current_with(&PathOverrides::default(), show_minimize)
}

/// Apply wrapper with Ashell config path overrides.
pub fn apply_current_with(
    overrides: &PathOverrides,
    show_minimize: bool,
) -> Result<ThemeApplyReport, ThemingError> {
    let (home, ashell) = current_paths_with(overrides)?;
    apply_in(&home, &ashell, show_minimize)
}

fn read_ashell_source(ashell_config: &Path) -> Result<String, ThemingError> {
    if !ashell_config.is_file() {
        return Err(ThemingError::Unavailable(format!(
            "Ashell config not found at {}",
            ashell_config.display()
        )));
    }
    let bytes = guard::read(ashell_config)?;
    String::from_utf8(bytes).map_err(|_| {
        ThemingError::Invalid(format!(
            "Ashell config is not UTF-8: {}",
            ashell_config.display()
        ))
    })
}

/// Current state of the minimize toggle: read back from the written
/// settings.ini (our source of truth); absent key = trio on.
fn baseline_show_minimize(home: &Path) -> bool {
    for rel in [
        ".config/gtk-4.0/settings.ini",
        ".config/gtk-3.0/settings.ini",
    ] {
        let text = write::read_under_home(home, &home.join(rel)).unwrap_or_default();
        if let Some(line) = text
            .lines()
            .find(|line| line.starts_with("gtk-decoration-layout="))
        {
            let value = line
                .split_once('=')
                .map(|(_, value)| value)
                .unwrap_or_default();
            return value.contains("minimize");
        }
    }
    true
}

fn system_exists(path: &str) -> bool {
    Path::new(path).exists()
}
