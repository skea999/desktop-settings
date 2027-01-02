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
use color::{mix, normalize_hex, sane_label};

mod apply;
mod apps;
mod ashell;
mod color;
mod cosmic;
mod libreoffice;
mod logseq;
mod niri;
mod raffi;
mod veila;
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
    Niri,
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
    Raffi,
    Veila,
    Wayle,
    Dms,
}

impl ThemingTarget {
    /// Every target, in display order.
    pub const ALL: [Self; 26] = [
        Self::Gtk3,
        Self::Gtk4,
        Self::Gtk2,
        Self::Qt5,
        Self::Qt6,
        Self::Kde,
        Self::Flatpak,
        Self::Cosmic,
        Self::Niri,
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
        Self::Raffi,
        Self::Veila,
        Self::Wayle,
        Self::Dms,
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
            Self::Niri => "niri",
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
            Self::Raffi => "raffi",
            Self::Veila => "veila",
            Self::Wayle => "wayle",
            Self::Dms => "dms",
        }
    }
}

/// The supported window controls, always rendered on the right in this fixed
/// order: minimize, maximize, close.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowButtons {
    pub minimize: bool,
    pub maximize: bool,
    pub close: bool,
}

impl Default for WindowButtons {
    fn default() -> Self {
        Self {
            minimize: true,
            maximize: true,
            close: true,
        }
    }
}

impl WindowButtons {
    /// GTK3/GTK4 `gtk-decoration-layout` value (right side only).
    #[must_use]
    pub fn gtk_layout(self) -> String {
        let mut tokens = Vec::with_capacity(3);
        if self.minimize {
            tokens.push("minimize");
        }
        if self.maximize {
            tokens.push("maximize");
        }
        if self.close {
            tokens.push("close");
        }
        format!(":{}", tokens.join(","))
    }

    /// KDE `kdeglobals` `[WM] ButtonsOnRight` letters (`I`, `A`, `X`).
    #[must_use]
    pub fn kde_buttons(self) -> String {
        let mut letters = String::new();
        if self.minimize {
            letters.push('I');
        }
        if self.maximize {
            letters.push('A');
        }
        if self.close {
            letters.push('X');
        }
        letters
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
    /// Whether the COSMIC-style window-control baseline includes minimize
    /// (read from GTK4 `gtk-decoration-layout`; GUI checkbox source).
    #[serde(default = "default_show_button")]
    pub show_minimize: bool,
    /// Whether the COSMIC-style window-control baseline includes maximize.
    #[serde(default = "default_show_button")]
    pub show_maximize: bool,
    /// Whether the COSMIC-style window-control baseline includes close.
    #[serde(default = "default_show_button")]
    pub show_close: bool,
}

impl ThemingStatus {
    /// Selected window-control toggles derived from the status fields.
    #[must_use]
    pub const fn window_buttons(&self) -> WindowButtons {
        WindowButtons {
            minimize: self.show_minimize,
            maximize: self.show_maximize,
            close: self.show_close,
        }
    }
}

/// Wire default: each window-control toggle starts enabled.
const fn default_show_button() -> bool {
    true
}

/// Resolved filesystem roots for theming probes and writes.
///
/// `config_home`/`data_home` follow XDG: an absolute non-empty
/// `XDG_CONFIG_HOME`/`XDG_DATA_HOME` wins; otherwise `home/.config` and
/// `home/.local/share`. Every write is confined to the root that owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeRoots {
    pub home: PathBuf,
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    /// Explicit WezTerm config path from `WEZTERM_CONFIG_FILE` (preserved,
    /// never written).
    pub wezterm_config_file: Option<PathBuf>,
}

impl ThemeRoots {
    /// Resolve and validate roots from explicit values (no process env).
    pub fn resolve(
        home: &Path,
        xdg_config_home: Option<&Path>,
        xdg_data_home: Option<&Path>,
        wezterm_config_file: Option<&Path>,
    ) -> Result<Self, ThemingError> {
        let home = home.to_path_buf();
        crate::paths::validate_home_path(&home).map_err(ThemingError::Invalid)?;
        let config_home = resolve_xdg_dir(xdg_config_home, &home, ".config");
        let data_home = resolve_xdg_dir(xdg_data_home, &home, ".local/share");
        crate::paths::validate_home_path(&config_home)
            .map_err(|error| ThemingError::Invalid(format!("config root: {error}")))?;
        crate::paths::validate_home_path(&data_home)
            .map_err(|error| ThemingError::Invalid(format!("data root: {error}")))?;
        let wezterm_config_file = wezterm_config_file
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_path_buf);
        Ok(Self {
            home,
            config_home,
            data_home,
            wezterm_config_file,
        })
    }

    fn fallback(home: &Path) -> Self {
        let home = home.to_path_buf();
        let config_home = home.join(".config");
        let data_home = home.join(".local/share");
        Self {
            home,
            config_home,
            data_home,
            wezterm_config_file: None,
        }
    }

    /// Resolve roots from the real process environment.
    pub fn from_env(home: &Path) -> Result<Self, ThemingError> {
        let config = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
        let data = env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        let wezterm = env::var_os("WEZTERM_CONFIG_FILE").map(PathBuf::from);
        Self::resolve(home, config.as_deref(), data.as_deref(), wezterm.as_deref())
    }

    fn validate(&self) -> Result<(), ThemingError> {
        crate::paths::validate_home_path(&self.home).map_err(ThemingError::Invalid)?;
        crate::paths::validate_home_path(&self.config_home)
            .map_err(|error| ThemingError::Invalid(format!("config root: {error}")))?;
        crate::paths::validate_home_path(&self.data_home)
            .map_err(|error| ThemingError::Invalid(format!("data root: {error}")))?;
        Ok(())
    }
}

fn resolve_xdg_dir(value: Option<&Path>, home: &Path, fallback: &str) -> PathBuf {
    match value {
        Some(path) if path.is_absolute() && !path.as_os_str().is_empty() => path.to_path_buf(),
        _ => home.join(fallback),
    }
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

/// True when Ashell supplied a UI font family to propagate. Existing target
/// fonts stay untouched when the source leaves `font_name` unset.
pub(super) fn font_enabled(snapshot: &ThemeSnapshot) -> bool {
    !snapshot.fonts.ui.is_empty()
}

/// Point size for propagated fonts: scaled 11pt, clamped to sane bounds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped 6..=32
pub(super) fn font_point(scale: f64) -> u32 {
    (11.0 * scale).round().clamp(6.0, 32.0) as u32
}

/// Pixel size for web/UI preferences: scaled base, clamped to sane bounds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped 6..=96
pub(super) fn font_px(base: u32, scale: f64) -> u32 {
    (f64::from(base) * scale).round().clamp(6.0, 96.0) as u32
}

/// Monospace family fallback when the snapshot did not carry one.
pub(super) fn mono_font(snapshot: &ThemeSnapshot) -> &str {
    if snapshot.fonts.mono.is_empty() {
        "Monospace"
    } else {
        snapshot.fonts.mono.as_str()
    }
}

/// Qt 5/6 legacy weight scale accepted by 10-field `QFont` strings.
pub(super) fn qt_legacy_weight(weight: u16) -> u16 {
    match weight {
        0..=149 => 0,
        150..=249 => 12,
        250..=349 => 25,
        350..=449 => 50,
        450..=549 => 57,
        550..=649 => 63,
        650..=749 => 75,
        750..=849 => 81,
        _ => 87,
    }
}

/// Ten-field `QFont` description valid for Qt 5 and Qt 6 configs.
pub(super) fn qt_font_string(family: &str, scale: f64, weight: u16) -> String {
    format!(
        "{family},{},-1,5,{},0,0,0,0,0",
        font_point(scale),
        qt_legacy_weight(weight)
    )
}

/// Iced/COSMIC weight enum variant for a numeric CSS weight.
pub(super) fn iced_weight_name(weight: u16) -> &'static str {
    match weight {
        0..=149 => "Thin",
        150..=249 => "ExtraLight",
        250..=349 => "Light",
        350..=449 => "Normal",
        450..=549 => "Medium",
        550..=649 => "Semibold",
        650..=749 => "Bold",
        750..=849 => "ExtraBold",
        _ => "Black",
    }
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
    /// The non-deprecated GTK4 dark channel: the
    /// `org.gnome.desktop.interface color-scheme` GSetting applied after the
    /// targets. `None` = the caller skipped the apply. A FAILED note = the
    /// gsettings step could not run (no session bus) — visible, never
    /// silent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<String>,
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
    match ThemeRoots::from_env(home) {
        Ok(roots) => status_in_with_roots(&roots, ashell_config, &system_exists),
        Err(_) => unavailable_status(),
    }
}

fn unavailable_status() -> ThemingStatus {
    ThemingStatus {
        available: false,
        source: None,
        targets: Vec::new(),
        show_minimize: true,
        show_maximize: true,
        show_close: true,
    }
}

fn unavailable_target_statuses(error: &ThemingError) -> Vec<TargetStatus> {
    let detail = format!("invalid theming roots: {error}");
    ThemingTarget::ALL
        .iter()
        .map(|target| TargetStatus::unavailable(*target, detail.clone()))
        .collect()
}

/// Test seam for [`status_in`]: `exists` decides system tool/file probes.
///
/// Niri presence uses `exists("niri")`; all other probes are absolute paths.
/// Deterministic: roots are always `home/.config` and `home/.local/share`;
/// process environment is only read by [`ThemeRoots::from_env`] wrappers.
#[doc(hidden)]
pub fn status_in_with(
    home: &Path,
    ashell_config: &Path,
    exists: &dyn Fn(&str) -> bool,
) -> ThemingStatus {
    let roots = ThemeRoots::fallback(home);
    status_in_with_roots(&roots, ashell_config, exists)
}

/// Root-aware status wrapper using real filesystem probes.
pub fn status_in_roots(roots: &ThemeRoots, ashell_config: &Path) -> ThemingStatus {
    status_in_with_roots(roots, ashell_config, &system_exists)
}

/// Root-aware status test seam.
#[doc(hidden)]
pub fn status_in_with_roots(
    roots: &ThemeRoots,
    ashell_config: &Path,
    exists: &dyn Fn(&str) -> bool,
) -> ThemingStatus {
    if roots.validate().is_err() {
        return unavailable_status();
    }
    let available = ashell_config.is_file();
    let source = available.then_some(ThemeSource::Ashell);
    ThemingStatus {
        available,
        source,
        targets: if available {
            target_statuses_with_roots(roots, exists)
        } else {
            Vec::new()
        },
        show_minimize: baseline_window_buttons(roots).minimize,
        show_maximize: baseline_window_buttons(roots).maximize,
        show_close: baseline_window_buttons(roots).close,
    }
}

/// Per-target availability for `home` using real filesystem probes.
pub fn target_statuses_in(home: &Path) -> Vec<TargetStatus> {
    match ThemeRoots::from_env(home) {
        Ok(roots) => target_statuses_with_roots(&roots, &system_exists),
        Err(error) => unavailable_target_statuses(&error),
    }
}

/// True when the `qt5ct`/`qt6ct` platform-theme tool binary is installed.
///
/// Generated config directories do not count: theming now always creates
/// `qt5ct`/`qt6ct` defaults, so environment readiness must not change between
/// the first and second apply.
pub(super) fn qtct_tool_installed(exists: &dyn Fn(&str) -> bool, dir_name: &str) -> bool {
    exists(&format!("/usr/bin/{dir_name}")) || exists(&format!("/usr/local/bin/{dir_name}"))
}

/// Per-target availability with an injectable system-path probe (test seam).
///
/// Deterministic: roots are always `home/.config` and `home/.local/share`.
#[doc(hidden)]
pub fn target_statuses_with(home: &Path, exists: &dyn Fn(&str) -> bool) -> Vec<TargetStatus> {
    let roots = ThemeRoots::fallback(home);
    target_statuses_with_roots(&roots, exists)
}

/// Root-aware per-target availability probe seam.
#[doc(hidden)]
pub fn target_statuses_with_roots(
    roots: &ThemeRoots,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<TargetStatus> {
    if let Err(error) = roots.validate() {
        return unavailable_target_statuses(&error);
    }
    let has_config = |rel: &str| roots.config_home.join(rel).exists();
    let has_home = |rel: &str| roots.home.join(rel).exists();
    let firefox = apps::mozilla_profiles_exist(roots);
    let mut statuses = vec![
        TargetStatus::available(ThemingTarget::Gtk3, "settings.ini + gtk.css"),
        TargetStatus::available(ThemingTarget::Gtk4, "settings.ini + gtk.css"),
        TargetStatus::available(ThemingTarget::Gtk2, "~/.gtkrc-2.0"),
        TargetStatus::available(ThemingTarget::Qt5, "~/.config/qt5ct"),
        TargetStatus::available(ThemingTarget::Qt6, "~/.config/qt6ct + OBS Studio themes"),
        TargetStatus::available(ThemingTarget::Kde, "kdeglobals + color scheme + Konsole"),
        TargetStatus::available(ThemingTarget::Flatpak, "flatpak overrides/global"),
        TargetStatus::available(
            ThemingTarget::Cosmic,
            "~/.config/cosmic (RON themes + mode)",
        ),
        if exists("niri") {
            TargetStatus::available(
                ThemingTarget::Niri,
                "~/.config/niri/config.kdl (Niri color edits are overwritten by theming apply)",
            )
        } else {
            TargetStatus::unavailable(ThemingTarget::Niri, "niri not found on PATH")
        },
        TargetStatus::available(ThemingTarget::Environment, "~/.config/environment.d"),
        TargetStatus::available(ThemingTarget::Portal, "settings portal reads GTK/Qt config"),
        if firefox {
            TargetStatus::available(
                ThemingTarget::Firefox,
                "Firefox-family/Thunderbird chrome/userChrome.css + user.js",
            )
        } else {
            TargetStatus::unavailable(
                ThemingTarget::Firefox,
                "no Firefox profile (or Thunderbird profile) yet",
            )
        },
        if has_config("VSCodium") {
            TargetStatus::available(ThemingTarget::Vscodium, "User/settings.json")
        } else if has_config("Code") {
            TargetStatus::available(ThemingTarget::Vscodium, "Code User/settings.json")
        } else {
            TargetStatus::unavailable(ThemingTarget::Vscodium, "VSCode family not configured")
        },
        if has_config("alacritty")
            || exists("/usr/bin/alacritty")
            || exists("/usr/local/bin/alacritty")
        {
            TargetStatus::available(ThemingTarget::Alacritty, "alacritty.toml")
        } else {
            TargetStatus::unavailable(ThemingTarget::Alacritty, "alacritty not installed")
        },
        if has_config("kitty") || exists("/usr/bin/kitty") {
            TargetStatus::available(ThemingTarget::Kitty, "kitty.conf")
        } else {
            TargetStatus::unavailable(ThemingTarget::Kitty, "kitty not installed")
        },
        if has_config("ghostty") || exists("/usr/bin/ghostty") {
            TargetStatus::available(ThemingTarget::Ghostty, "ghostty config")
        } else {
            TargetStatus::unavailable(ThemingTarget::Ghostty, "ghostty not installed")
        },
        if has_config("foot") || exists("/usr/bin/foot") {
            TargetStatus::available(ThemingTarget::Foot, "foot.ini")
        } else {
            TargetStatus::unavailable(ThemingTarget::Foot, "foot not installed")
        },
        if has_config("wezterm")
            || has_home(".wezterm.lua")
            || roots
                .wezterm_config_file
                .as_ref()
                .is_some_and(|path| path.exists())
            || exists("/usr/bin/wezterm")
        {
            TargetStatus::available(ThemingTarget::Wezterm, "wezterm.lua")
        } else {
            TargetStatus::unavailable(ThemingTarget::Wezterm, "wezterm not installed")
        },
        if has_config("cava/config") || has_config("cava") {
            TargetStatus::available(ThemingTarget::Cava, "cava config [color]")
        } else {
            TargetStatus::unavailable(ThemingTarget::Cava, "cava not configured")
        },
        if has_config("electron-flags.conf")
            || has_config("Logseq")
            || has_home(".logseq")
            || has_home(".var/app/com.logseq.Logseq")
            || has_home(".local/share/flatpak/app/com.logseq.Logseq")
            || exists("/var/lib/flatpak/app/com.logseq.Logseq")
            || exists("/usr/bin/electron")
            || exists("/usr/bin/electron30")
            || exists("/usr/bin/electron28")
        {
            TargetStatus::available(
                ThemingTarget::Electron,
                "electron-flags.conf + Logseq custom CSS",
            )
        } else {
            TargetStatus::unavailable(ThemingTarget::Electron, "no Electron app detected")
        },
        if exists("/usr/bin/galculator") || has_config("galculator/galculator.conf") {
            TargetStatus::available(ThemingTarget::Galculator, "galculator display colors")
        } else {
            TargetStatus::unavailable(ThemingTarget::Galculator, "galculator not installed")
        },
        {
            let native = libreoffice::native_profile_dir(roots).is_dir();
            let flatpak = libreoffice::flatpak_profile_dir(roots).is_dir();
            if native && flatpak {
                TargetStatus::available(
                    ThemingTarget::Libreoffice,
                    "~/.config/libreoffice/4/user + Flatpak config/libreoffice/4/user registrymodifications.xcu",
                )
            } else if native {
                TargetStatus::available(
                    ThemingTarget::Libreoffice,
                    "~/.config/libreoffice/4/user/registrymodifications.xcu",
                )
            } else if flatpak {
                TargetStatus::available(
                    ThemingTarget::Libreoffice,
                    "~/.var/app/org.libreoffice.LibreOffice/config/libreoffice/4/user/registrymodifications.xcu",
                )
            } else {
                TargetStatus::unavailable(
                    ThemingTarget::Libreoffice,
                    "no LibreOffice profile (~/.config/libreoffice/4/user)",
                )
            }
        },
        if exists("raffi") || has_config("raffi") {
            TargetStatus::available(
                ThemingTarget::Raffi,
                "~/.config/raffi/raffi.yaml (theme + theme_colors/text colors + preview colors/fonts; Raffi theme edits are overwritten by theming apply)",
            )
        } else {
            TargetStatus::unavailable(ThemingTarget::Raffi, "Raffi not detected")
        },
        if exists("veila") || has_config("veila") {
            TargetStatus::available(
                ThemingTarget::Veila,
                "~/.config/veila/config.toml (background + palette + widget colors; Veila theme edits are overwritten by theming apply)",
            )
        } else {
            TargetStatus::unavailable(ThemingTarget::Veila, "Veila not detected")
        },
        if exists("wayle") || has_config("wayle") {
            TargetStatus::available(
                ThemingTarget::Wayle,
                "~/.config/wayle/config.toml (palette + theme-provider; Wayle theme edits are overwritten by theming apply)",
            )
        } else {
            TargetStatus::unavailable(ThemingTarget::Wayle, "Wayle not detected")
        },
        if exists("dms") || has_config("DankMaterialShell") {
            TargetStatus::available(
                ThemingTarget::Dms,
                "~/.config/DankMaterialShell/desktop-settings-ashell.json + settings.json (DankMaterialShell theme edits are overwritten by theming apply)",
            )
        } else {
            TargetStatus::unavailable(ThemingTarget::Dms, "DankMaterialShell not detected")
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
    let background = normalize_color(&snapshot.colors.background, "colors.background")?;
    let foreground = normalize_color(&snapshot.colors.foreground, "colors.foreground")?;
    let muted = if snapshot.colors.muted.is_empty() {
        mix(&background, &foreground, 0.55)
    } else {
        normalize_color(&snapshot.colors.muted, "colors.muted")?
    };
    let colors = ThemeColors {
        background,
        foreground,
        primary: normalize_color(&snapshot.colors.primary, "colors.primary")?,
        secondary: normalize_color(&snapshot.colors.secondary, "colors.secondary")?,
        surface: normalize_color(&snapshot.colors.surface, "colors.surface")?,
        error: normalize_color(&snapshot.colors.error, "colors.error")?,
        success: normalize_color(&snapshot.colors.success, "colors.success")?,
        warning: normalize_color(&snapshot.colors.warning, "colors.warning")?,
        outline: normalize_color(&snapshot.colors.outline, "colors.outline")?,
        muted,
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
    apply_in_buttons(
        home,
        ashell_config,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
    )
}

/// Apply with explicit window-control toggles.
pub fn apply_in_buttons(
    home: &Path,
    ashell_config: &Path,
    buttons: WindowButtons,
) -> Result<ThemeApplyReport, ThemingError> {
    let roots = ThemeRoots::from_env(home)?;
    apply_in_with_roots_buttons(&roots, ashell_config, buttons, &system_exists)
}

/// Apply with an injectable system-path probe (test seam).
///
/// Deterministic: roots are always `home/.config` and `home/.local/share`;
/// process environment is only read by [`ThemeRoots::from_env`] wrappers.
#[doc(hidden)]
pub fn apply_in_with(
    home: &Path,
    ashell_config: &Path,
    show_minimize: bool,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_in_with_buttons(
        home,
        ashell_config,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
        exists,
    )
}

/// Apply with explicit toggles and an injectable system-path probe.
#[doc(hidden)]
pub fn apply_in_with_buttons(
    home: &Path,
    ashell_config: &Path,
    buttons: WindowButtons,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    let roots = ThemeRoots::resolve(home, None, None, None)?;
    apply_in_with_roots_buttons(&roots, ashell_config, buttons, exists)
}

/// Root-aware apply with an injectable system-path probe (test seam).
#[doc(hidden)]
pub fn apply_in_with_roots(
    roots: &ThemeRoots,
    ashell_config: &Path,
    show_minimize: bool,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_in_with_roots_buttons(
        roots,
        ashell_config,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
        exists,
    )
}

/// Root-aware apply with explicit window-control toggles.
#[doc(hidden)]
pub fn apply_in_with_roots_buttons(
    roots: &ThemeRoots,
    ashell_config: &Path,
    buttons: WindowButtons,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    roots.validate()?;
    let snapshot = snapshot_in(ashell_config)?;
    apply_snapshot_with_roots_buttons(roots, &snapshot, buttons, exists)
}

/// Apply a pre-built snapshot into `home` using real probes.
pub fn apply_snapshot_in(
    home: &Path,
    snapshot: &ThemeSnapshot,
    show_minimize: bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_snapshot_in_buttons(
        home,
        snapshot,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
    )
}

/// Apply a pre-built snapshot with explicit window-control toggles.
pub fn apply_snapshot_in_buttons(
    home: &Path,
    snapshot: &ThemeSnapshot,
    buttons: WindowButtons,
) -> Result<ThemeApplyReport, ThemingError> {
    let roots = ThemeRoots::from_env(home)?;
    apply_snapshot_with_roots_buttons(&roots, snapshot, buttons, &system_exists)
}

/// Apply a pre-built snapshot with an injectable system-path probe.
#[doc(hidden)]
pub fn apply_snapshot_with(
    home: &Path,
    snapshot: &ThemeSnapshot,
    show_minimize: bool,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_snapshot_with_buttons(
        home,
        snapshot,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
        exists,
    )
}

/// Apply a pre-built snapshot with explicit toggles and injectable probe.
#[doc(hidden)]
pub fn apply_snapshot_with_buttons(
    home: &Path,
    snapshot: &ThemeSnapshot,
    buttons: WindowButtons,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    let roots = ThemeRoots::resolve(home, None, None, None)?;
    apply_snapshot_with_roots_buttons(&roots, snapshot, buttons, exists)
}

/// Root-aware apply of a pre-built snapshot with an injectable probe seam.
#[doc(hidden)]
pub fn apply_snapshot_with_roots(
    roots: &ThemeRoots,
    snapshot: &ThemeSnapshot,
    show_minimize: bool,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    apply_snapshot_with_roots_buttons(
        roots,
        snapshot,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
        exists,
    )
}

/// Root-aware apply of a pre-built snapshot with explicit toggles.
#[doc(hidden)]
pub fn apply_snapshot_with_roots_buttons(
    roots: &ThemeRoots,
    snapshot: &ThemeSnapshot,
    buttons: WindowButtons,
    exists: &dyn Fn(&str) -> bool,
) -> Result<ThemeApplyReport, ThemingError> {
    roots.validate()?;
    let snapshot = normalize_snapshot(snapshot)?;
    Ok(apply::run_blocking(roots, &snapshot, buttons, exists))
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
    let _roots = ThemeRoots::from_env(&home)?;
    let paths = ConfigPaths::resolve(overrides)?;
    Ok((home, paths.ashell))
}

/// Status wrapper for the real user using core path resolution.
pub fn current_status() -> Result<ThemingStatus, ThemingError> {
    current_status_with(&PathOverrides::default())
}

/// Status wrapper with Ashell config path overrides.
pub fn current_status_with(overrides: &PathOverrides) -> Result<ThemingStatus, ThemingError> {
    let home = user_home()?;
    let roots = ThemeRoots::from_env(&home)?;
    let paths = ConfigPaths::resolve(overrides)?;
    Ok(status_in_with_roots(&roots, &paths.ashell, &system_exists))
}

/// Snapshot wrapper for the real user using core path resolution.
pub fn current_snapshot() -> Result<ThemeSnapshot, ThemingError> {
    current_snapshot_with(&PathOverrides::default())
}

/// Snapshot wrapper with Ashell config path overrides.
pub fn current_snapshot_with(overrides: &PathOverrides) -> Result<ThemeSnapshot, ThemingError> {
    let home = user_home()?;
    let _roots = ThemeRoots::from_env(&home)?;
    let paths = ConfigPaths::resolve(overrides)?;
    snapshot_in(&paths.ashell)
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
    apply_current_with_buttons(
        overrides,
        WindowButtons {
            minimize: show_minimize,
            ..WindowButtons::default()
        },
    )
}

/// Apply wrapper with explicit window-control toggles.
pub fn apply_current_with_buttons(
    overrides: &PathOverrides,
    buttons: WindowButtons,
) -> Result<ThemeApplyReport, ThemingError> {
    let home = user_home()?;
    let roots = ThemeRoots::from_env(&home)?;
    let paths = ConfigPaths::resolve(overrides)?;
    apply_in_with_roots_buttons(&roots, &paths.ashell, buttons, &system_exists)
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

/// Current window-control toggles: read back from GTK4 settings.ini
/// (`gtk-decoration-layout`) so the app uses the same GTK4-only appearance
/// source as its header bar; absent or invalid layout = trio on.
fn baseline_window_buttons(roots: &ThemeRoots) -> WindowButtons {
    let buttons = iced_headerbar::read_gtk4_appearance(&roots.config_home).buttons;
    WindowButtons {
        minimize: buttons.contains(iced_headerbar::WindowButton::Minimize),
        maximize: buttons.contains(iced_headerbar::WindowButton::Maximize),
        close: buttons.contains(iced_headerbar::WindowButton::Close),
    }
}

/// Real filesystem/PATH probe used by the public theming wrappers.
///
/// Niri/Raffi/Veila/Wayle/DMS presence uses `"niri"`/`"raffi"`/`"veila"`/
/// `"wayle"`/`"dms"` and resolves executables through `PATH`; all other probes
/// are absolute paths.
#[doc(hidden)]
pub fn system_exists(path: &str) -> bool {
    if matches!(path, "niri" | "raffi" | "veila" | "wayle" | "dms") {
        return env::var_os("PATH")
            .is_some_and(|paths| crate::detect::find_executable(path, &paths).is_some());
    }
    Path::new(path).exists()
}
