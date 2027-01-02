//! Propagation writers: one pass over every target, each result reported.

use std::path::PathBuf;

use super::apps;
use super::color::{contrast_on, mix, rgb_decimal, without_alpha};
use super::cosmic;
use super::libreoffice;
use super::niri;
use super::raffi;
use super::veila;
use super::write::{
    merge_filesystems, merge_ini, mkdir_under_home, read_under_home, write_under_home,
};
use super::{
    ApplyOutcome, TargetResult, TargetStatus, ThemeApplyReport, ThemeRoots, ThemeSnapshot,
    ThemingError, ThemingTarget, WindowButtons, font_enabled, font_point, qt_font_string,
    qtct_tool_installed, target_statuses_with_roots,
};
use crate::subprocess::{self, Limits};

/// Marker line: files we own carry it so a hand-edited file is never stomped.
pub(super) const MARKER: &str = "# Written by desktop-settings (uniform theming)";

/// CSS files need a real `/* … */` comment: a leading `#` line is parsed as
/// an id selector and GTK discards the whole stylesheet.
pub(super) const CSS_MARKER: &str = "/* Written by desktop-settings (uniform theming) */";
pub(super) const BEGIN: &str = "# desktop-settings-theme begin";
pub(super) const END: &str = "# desktop-settings-theme end";

/// User icon theme that overlays COSMIC-style window controls on the active
/// icon theme through `Inherits`.
pub(super) const WINDOW_ICON_THEME: &str = "desktop-settings-cosmic";

pub(super) fn run_blocking(
    roots: &ThemeRoots,
    snapshot: &ThemeSnapshot,
    buttons: WindowButtons,
    exists: &dyn Fn(&str) -> bool,
) -> ThemeApplyReport {
    let statuses = target_statuses_with_roots(roots, exists);
    let qt5_ready = qtct_tool_installed(exists, "qt5ct");
    let qt6_ready = qtct_tool_installed(exists, "qt6ct");
    let icon_theme_result = write_window_icon_theme(roots, snapshot);
    let icon_theme_error = icon_theme_result.as_ref().err().map(ToString::to_string);
    let icon_theme = if icon_theme_result.is_ok() {
        Some(WINDOW_ICON_THEME)
    } else {
        snapshot.icon_theme.as_deref()
    };
    let mut results = Vec::with_capacity(statuses.len());
    for status in &statuses {
        results.push(write_target(
            status,
            roots,
            buttons,
            snapshot,
            icon_theme,
            icon_theme_error.as_deref(),
            qt5_ready,
            qt6_ready,
            exists,
        ));
    }
    let color_scheme = color_scheme_gsetting(snapshot.dark);
    let color_scheme = match color_scheme {
        Ok(note) => note,
        Err(note) => note,
    };
    ThemeApplyReport {
        results,
        color_scheme: Some(color_scheme),
    }
}

/// The non-deprecated GTK4/libadwaita dark channel: the GNOME interface
/// `color-scheme` GSetting (libadwaita and xdg-desktop-portal read it
/// natively; the settings.ini key for GTK4 is the deprecated channel that
/// libadwaita rejects — see `gtk_settings`). Runs in the CALLER's session
/// (the apply = in-session for dsctl and the GUI); best-effort with a LOUD
/// note in the report — a missing session bus must not fail the other ten
/// targets, but the note must be visible either way.
fn color_scheme_gsetting(dark: bool) -> Result<String, String> {
    let scheme = if dark { "prefer-dark" } else { "default" };
    let mut command = std::process::Command::new("gsettings");
    command
        .arg("set")
        .arg("org.gnome.desktop.interface")
        .arg("color-scheme")
        .arg(scheme);
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        command.env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!(
                "unix:path={}",
                std::path::Path::new(&runtime).join("bus").display()
            ),
        );
    }
    match subprocess::run(&mut command, Limits::default()) {
        Ok(captured) if captured.status.success() => {
            Ok(format!("color-scheme GSetting set to {scheme}"))
        }
        Ok(captured) => Err(format!(
            "color-scheme GSetting FAILED (gsettings exit {}): {}",
            captured.status,
            String::from_utf8_lossy(&captured.stderr).trim()
        )),
        Err(error) => Err(format!(
            "color-scheme GSetting FAILED (gsettings unavailable): {error}"
        )),
    }
}

/// What one writer did: `Wrote` (files changed) or `Kept` (nothing touched —
/// foreign content preserved, tool absent, or derivation-only target).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Applied {
    Wrote(String),
    Kept(String),
}

#[allow(clippy::too_many_arguments)]
fn write_target(
    status: &TargetStatus,
    roots: &ThemeRoots,
    buttons: WindowButtons,
    snap: &ThemeSnapshot,
    icon_theme: Option<&str>,
    icon_theme_error: Option<&str>,
    qt5_ready: bool,
    qt6_ready: bool,
    exists: &dyn Fn(&str) -> bool,
) -> TargetResult {
    let target = status.target;
    if !status.available {
        return TargetResult {
            target,
            outcome: ApplyOutcome::Skipped,
            detail: status.detail.clone(),
        };
    }
    let outcome = match target {
        ThemingTarget::Gtk3 => gtk_settings(roots, buttons, snap, icon_theme, "gtk-3.0", exists),
        ThemingTarget::Gtk4 => gtk_settings(roots, buttons, snap, icon_theme, "gtk-4.0", exists),
        ThemingTarget::Gtk2 => gtk2(roots, snap),
        ThemingTarget::Qt5 => qtct(roots, snap, icon_theme, "qt5ct"),
        ThemingTarget::Qt6 => qt6(roots, snap, icon_theme),
        ThemingTarget::Kde => kde(roots, buttons, snap, icon_theme),
        ThemingTarget::Flatpak => flatpak(roots, snap),
        ThemingTarget::Cosmic => cosmic::write(roots, snap),
        ThemingTarget::Niri => niri::write(roots, snap),
        ThemingTarget::Libreoffice => libreoffice::write(roots, snap),
        ThemingTarget::Raffi => raffi::write(roots, snap),
        ThemingTarget::Veila => veila::write(roots, snap),
        ThemingTarget::Environment => match icon_theme_error {
            Some(error) => Err(ThemingError::Io(error.to_owned())),
            None => environment(roots, snap, icon_theme, qt5_ready, qt6_ready),
        },
        ThemingTarget::Portal => Ok(Applied::Kept(
            "settings portal derives color/font from the GTK/Qt/KDE layers".to_string(),
        )),
        ThemingTarget::Electron
        | ThemingTarget::Firefox
        | ThemingTarget::Vscodium
        | ThemingTarget::Alacritty
        | ThemingTarget::Kitty
        | ThemingTarget::Ghostty
        | ThemingTarget::Foot
        | ThemingTarget::Wezterm
        | ThemingTarget::Cava
        | ThemingTarget::Galculator
        | ThemingTarget::Wayle
        | ThemingTarget::Dms => apps::write_target(target, roots, snap),
    };
    match outcome {
        Ok(Applied::Wrote(detail)) => TargetResult {
            target,
            outcome: ApplyOutcome::Written,
            detail: Some(detail),
        },
        Ok(Applied::Kept(detail)) => TargetResult {
            target,
            outcome: ApplyOutcome::Skipped,
            detail: Some(detail),
        },
        Err(error) => TargetResult {
            target,
            outcome: ApplyOutcome::Failed,
            detail: Some(error.to_string()),
        },
    }
}

/// Every config-directory target starts the same way: resolve
/// `<config>/<dir>` and create it.
fn config_dir(roots: &ThemeRoots, dir_name: &str) -> Result<PathBuf, ThemingError> {
    let dir = roots.config_home.join(dir_name);
    mkdir_under_home(&roots.config_home, &dir)?;
    Ok(dir)
}

fn ini_value(existing: &str, section: &str, key: &str) -> Option<String> {
    let header = format!("[{section}]");
    let mut in_section = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == header;
            continue;
        }
        if in_section
            && let Some((current, value)) = trimmed.split_once('=')
            && current.trim() == key
        {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

fn safe_theme_inherit(value: &str) -> bool {
    super::color::sane_label(value) && !value.contains(',') && value != WINDOW_ICON_THEME
}

fn base_icon_theme(roots: &ThemeRoots, snap: &ThemeSnapshot) -> String {
    if let Some(icon) = snap
        .icon_theme
        .as_deref()
        .filter(|icon| safe_theme_inherit(icon))
    {
        return icon.to_owned();
    }
    let configs = [
        ("gtk-4.0/settings.ini", "Settings", "gtk-icon-theme-name"),
        ("gtk-3.0/settings.ini", "Settings", "gtk-icon-theme-name"),
        ("kdeglobals", "Icons", "Theme"),
        ("qt6ct/qt6ct.conf", "Appearance", "icon"),
        ("qt5ct/qt5ct.conf", "Appearance", "icon"),
    ];
    for (relative, section, key) in configs {
        let path = roots.config_home.join(relative);
        let existing = read_under_home(&roots.config_home, &path).unwrap_or_default();
        if let Some(value) = ini_value(&existing, section, key)
            && safe_theme_inherit(&value)
        {
            return value;
        }
    }
    let index = roots
        .data_home
        .join("icons")
        .join(WINDOW_ICON_THEME)
        .join("index.theme");
    let existing = read_under_home(&roots.data_home, &index).unwrap_or_default();
    if let Some(inherits) = ini_value(&existing, "Icon Theme", "Inherits")
        && let Some(first) = inherits.split(',').next()
        && safe_theme_inherit(first)
    {
        return first.to_owned();
    }
    "Adwaita".to_string()
}

fn window_icon_svg(kind: &str, foreground: &str) -> String {
    let head = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"{foreground}\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\">"
    );
    let body = match kind {
        "minimize" => "<path d=\"M4.5 11.5h7\"/>",
        "maximize" => "<rect x=\"4.75\" y=\"4.75\" width=\"6.5\" height=\"6.5\" rx=\"1.25\"/>",
        "restore" => {
            "<rect x=\"3.5\" y=\"6.5\" width=\"6\" height=\"6\" rx=\"1.25\"/><path d=\"M6.5 3.5h4.75A1.25 1.25 0 0 1 12.5 4.75V9.5\"/>"
        }
        "close" => "<path d=\"M4.5 4.5l7 7M11.5 4.5l-7 7\"/>",
        _ => "",
    };
    format!("{head}{body}</svg>\n")
}

fn write_window_icon_theme(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<(), ThemingError> {
    let base = base_icon_theme(roots, snap);
    let icons_root = roots.data_home.join("icons");
    let theme_dir = icons_root.join(WINDOW_ICON_THEME);
    mkdir_under_home(&roots.data_home, &theme_dir)?;
    let index = format!(
        "[Icon Theme]\nName=Desktop Settings COSMIC\nComment=COSMIC-style window controls from desktop-settings\nInherits={base},hicolor\nDirectories=scalable/actions,actions/16\n\n[scalable/actions]\nSize=16\nContext=Actions\nType=Scalable\nMinSize=8\nMaxSize=512\n\n[actions/16]\nSize=16\nContext=Actions\nType=Fixed\n"
    );
    write_under_home(
        &roots.data_home,
        &theme_dir.join("index.theme"),
        index.as_bytes(),
    )?;
    let foreground = without_alpha(&snap.colors.foreground);
    for directory in ["scalable/actions", "actions/16"] {
        let dir = theme_dir.join(directory);
        mkdir_under_home(&roots.data_home, &dir)?;
        // Canonical GTK/libadwaita names first, then the alias names the
        // Qt/KDE/Breeze channels request so every headerbar resolves the
        // same COSMIC glyphs from one icon theme.
        for (name, kind) in [
            ("window-minimize-symbolic", "minimize"),
            ("window-minimize", "minimize"),
            ("window-maximize-symbolic", "maximize"),
            ("window-maximize", "maximize"),
            ("window-restore-symbolic", "restore"),
            ("window-restore", "restore"),
            ("window-close-symbolic", "close"),
            ("window-close", "close"),
            ("minimize", "minimize"),
            ("minimize-symbolic", "minimize"),
            ("maximize", "maximize"),
            ("maximize-symbolic", "maximize"),
            ("restore", "restore"),
            ("restore-symbolic", "restore"),
            ("unmaximize", "restore"),
            ("unmaximize-symbolic", "restore"),
            ("close", "close"),
            ("close-symbolic", "close"),
            ("draw-minimize", "minimize"),
            ("draw-minimize-symbolic", "minimize"),
            ("draw-maximize", "maximize"),
            ("draw-maximize-symbolic", "maximize"),
            ("draw-restore", "restore"),
            ("draw-restore-symbolic", "restore"),
            ("draw-unmaximize", "restore"),
            ("draw-unmaximize-symbolic", "restore"),
            ("draw-close", "close"),
            ("draw-close-symbolic", "close"),
        ] {
            let path = dir.join(format!("{name}.svg"));
            write_under_home(
                &roots.data_home,
                &path,
                window_icon_svg(kind, &foreground).as_bytes(),
            )?;
        }
    }
    Ok(())
}

/// GTK3/GTK4: `settings.ini` (theme/font/icon/cursor) + colors CSS./// GTK3/GTK4: `settings.ini` (theme/font/icon/cursor) + colors CSS.
/// An existing `gtk.css` without our marker (shell or hand-written) is never
/// clobbered.
fn gtk_settings(
    roots: &ThemeRoots,
    buttons: WindowButtons,
    snap: &ThemeSnapshot,
    icon_theme: Option<&str>,
    dir_name: &str,
    exists: &dyn Fn(&str) -> bool,
) -> Result<Applied, ThemingError> {
    let dir = config_dir(roots, dir_name)?;

    // adw-gtk3-dark consumes the window_*/accent_* names our CSS overrides.
    let gtk3_theme = if dir_name == "gtk-3.0" && exists("/usr/share/themes/adw-gtk3-dark/gtk-3.0") {
        "adw-gtk3-dark"
    } else {
        "Adwaita"
    };
    let mut updates: Vec<(&str, String)> = vec![
        ("gtk-theme-name", gtk3_theme.to_string()),
        ("gtk-decoration-layout", buttons.gtk_layout()),
    ];
    // The dark switch = ONLY for GTK3: the key is valid there (adw-gtk3 and
    // the GTK3 apps honor it). In a gtk-4.0 settings.ini the key is the
    // DEPRECATED channel libadwaita REJECTS — every libadwaita app start
    // logs "Using GtkSettings:gtk-application-prefer-dark-theme with
    // libadwaita is unsupported" (key-rack, flatseal — the
    // 2026-12-25T01-49-35Z sweep). The GTK4 dark channel = the
    // org.gnome.desktop.interface color-scheme GSetting applied by
    // run_blocking (the non-deprecated key, libadwaita reads it natively).
    if dir_name == "gtk-3.0" {
        updates.push((
            "gtk-application-prefer-dark-theme",
            if snap.dark { "true" } else { "false" }.to_string(),
        ));
    }
    // Empty family = "leave fonts as configured" (Ashell exposes none by default).
    if !snap.fonts.ui.is_empty() {
        let font = format!("{} {}", snap.fonts.ui, font_point(snap.fonts.scale));
        updates.push(("gtk-font-name", font));
    }
    if let Some(icon) = icon_theme {
        updates.push(("gtk-icon-theme-name", icon.to_string()));
    }
    if let Some(cursor) = &snap.cursor {
        updates.push(("gtk-cursor-theme-name", cursor.name.clone()));
        updates.push(("gtk-cursor-size", cursor.size.to_string()));
    }
    let updates: Vec<(&str, &str)> = updates
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let ini_path = dir.join("settings.ini");
    let existing_ini = read_under_home(&roots.config_home, &ini_path)?;
    let mut merged = merge_ini(&existing_ini, "Settings", &updates)?;
    if dir_name == "gtk-4.0" {
        // merge_ini = update/insert only: strip the deprecated key a
        // previous apply left behind (hand-written copies too — the key is
        // deprecated, keeping it keeps the warning).
        merged = merged
            .lines()
            .filter(|line| {
                !line
                    .trim_start()
                    .starts_with("gtk-application-prefer-dark-theme=")
            })
            .collect::<Vec<_>>()
            .join("\n");
        merged.push('\n');
    }
    write_under_home(&roots.config_home, &ini_path, merged.as_bytes())?;

    let css_path = dir.join("gtk.css");
    let gtk4 = dir_name == "gtk-4.0";
    let existing_css = read_under_home(&roots.config_home, &css_path)?;
    let note = if !existing_css.trim().is_empty() && !existing_css.contains(CSS_MARKER) {
        "settings.ini written; custom gtk.css preserved (no marker)".to_string()
    } else {
        let css_body = gtk_css(snap, gtk4);
        write_under_home(&roots.config_home, &css_path, css_body.as_bytes())?;
        "settings.ini + gtk.css written".to_string()
    };
    Ok(Applied::Wrote(note))
}

/// Generated CSS: the complete palette for GTK3/GTK4 applications (all
/// libadwaita named colors + GTK3 legacy aliases) plus the uniform
/// window-control restyle (`gtk4` selects the `windowcontrols` element, GTK3
/// the `.titlebutton` classes). The file is self-contained: apps never fall
/// back to theme defaults for a missing token.
fn gtk_css(snap: &ThemeSnapshot, gtk4: bool) -> String {
    let mut lines = vec![
        CSS_MARKER.to_string(),
        format!("/* Palette source: {} */", snap.source.as_str()),
    ];
    lines.extend(
        gtk_palette_tokens(snap)
            .into_iter()
            .map(|(name, value)| format!("@define-color {name} {value};")),
    );
    lines.extend(control_rules(gtk4));
    format!("{}\n", lines.join("\n"))
}

/// Every named color GTK3/libadwaita applications read, derived from the
/// normalized shell snapshot. Keep in sync with Ursine's palette generator.
fn gtk_palette_tokens(snap: &ThemeSnapshot) -> Vec<(&'static str, String)> {
    let c = &snap.colors;
    let on_primary = contrast_on(&c.primary);
    let on_error = contrast_on(&c.error);
    let on_success = contrast_on(&c.success);
    let on_warning = contrast_on(&c.warning);
    let muted = c.muted.clone();
    let shade = if snap.dark {
        "rgba(0, 0, 6, 0.25)"
    } else {
        "rgba(0, 0, 6, 0.07)"
    };
    let headerbar_shade = if snap.dark {
        "rgba(0, 0, 6, 0.36)"
    } else {
        "rgba(0, 0, 6, 0.12)"
    };
    let headerbar_darker_shade = if snap.dark {
        "rgba(0, 0, 12, 0.9)"
    } else {
        "rgba(0, 0, 6, 0.12)"
    };
    let card_shade = if snap.dark {
        "rgba(0, 0, 6, 0.36)"
    } else {
        "rgba(0, 0, 6, 0.07)"
    };
    let scrollbar_outline = if snap.dark {
        "rgba(0, 0, 12, 0.95)"
    } else {
        "#ffffff"
    };
    vec![
        ("accent_color", c.primary.clone()),
        ("accent_bg_color", c.primary.clone()),
        ("accent_fg_color", on_primary.clone()),
        ("destructive_color", c.error.clone()),
        ("destructive_bg_color", c.error.clone()),
        ("destructive_fg_color", on_error.clone()),
        ("success_color", c.success.clone()),
        ("success_bg_color", c.success.clone()),
        ("success_fg_color", on_success),
        ("warning_color", c.warning.clone()),
        ("warning_bg_color", c.warning.clone()),
        ("warning_fg_color", on_warning),
        ("error_color", c.error.clone()),
        ("error_bg_color", c.error.clone()),
        ("error_fg_color", on_error),
        ("window_bg_color", c.background.clone()),
        ("window_fg_color", c.foreground.clone()),
        ("view_bg_color", c.surface.clone()),
        ("view_fg_color", c.foreground.clone()),
        ("headerbar_bg_color", c.background.clone()),
        ("headerbar_fg_color", c.foreground.clone()),
        ("headerbar_border_color", c.outline.clone()),
        ("headerbar_backdrop_color", c.background.clone()),
        ("headerbar_shade_color", headerbar_shade.to_string()),
        (
            "headerbar_darker_shade_color",
            headerbar_darker_shade.to_string(),
        ),
        ("sidebar_bg_color", c.surface.clone()),
        ("sidebar_fg_color", c.foreground.clone()),
        ("sidebar_backdrop_color", c.surface.clone()),
        ("sidebar_shade_color", shade.to_string()),
        ("sidebar_border_color", c.outline.clone()),
        ("secondary_sidebar_bg_color", c.background.clone()),
        ("secondary_sidebar_fg_color", c.foreground.clone()),
        ("secondary_sidebar_backdrop_color", c.background.clone()),
        ("secondary_sidebar_shade_color", shade.to_string()),
        ("secondary_sidebar_border_color", c.outline.clone()),
        ("card_bg_color", c.surface.clone()),
        ("card_fg_color", c.foreground.clone()),
        ("card_shade_color", card_shade.to_string()),
        ("dialog_bg_color", c.surface.clone()),
        ("dialog_fg_color", c.foreground.clone()),
        ("popover_bg_color", c.surface.clone()),
        ("popover_fg_color", c.foreground.clone()),
        ("popover_shade_color", shade.to_string()),
        ("thumbnail_bg_color", c.surface.clone()),
        ("thumbnail_fg_color", c.foreground.clone()),
        ("overview_bg_color", c.surface.clone()),
        ("overview_fg_color", c.foreground.clone()),
        ("shade_color", shade.to_string()),
        ("scrollbar_outline_color", scrollbar_outline.to_string()),
        ("theme_bg_color", c.background.clone()),
        ("theme_fg_color", c.foreground.clone()),
        ("theme_base_color", c.surface.clone()),
        ("theme_text_color", c.foreground.clone()),
        ("theme_selected_bg_color", c.primary.clone()),
        ("theme_selected_fg_color", on_primary),
        ("theme_unfocused_bg_color", c.background.clone()),
        ("theme_unfocused_fg_color", muted.clone()),
        ("theme_unfocused_base_color", c.surface.clone()),
        ("theme_unfocused_text_color", muted.clone()),
        ("theme_unfocused_selected_bg_color", c.outline.clone()),
        ("theme_unfocused_selected_fg_color", c.foreground.clone()),
        ("borders", c.outline.clone()),
        ("unfocused_borders", c.outline.clone()),
        ("insensitive_bg_color", c.background.clone()),
        ("insensitive_fg_color", muted.clone()),
        ("insensitive_base_color", c.surface.clone()),
        ("unfocused_insensitive_color", muted.clone()),
        ("content_view_bg", c.surface.clone()),
        ("text_view_bg", c.surface.clone()),
        ("panel_bg_color", c.background.clone()),
        ("panel_fg_color", c.foreground.clone()),
        ("link_color", c.primary.clone()),
        ("link_visited_color", mix(&c.primary, &c.secondary, 0.5)),
        ("wm_bg_a", c.background.clone()),
        ("wm_bg_b", mix(&c.background, &c.foreground, 0.06)),
        ("wm_border", c.outline.clone()),
        ("wm_borders_edge", mix(&c.background, &c.foreground, 0.5)),
        ("wm_title", c.foreground.clone()),
        ("wm_unfocused_title", muted),
        ("wm_unfocused_border", c.outline.clone()),
        ("wm_highlight", c.primary.clone()),
        ("wm_shadow", shade.to_string()),
        (
            "wm_button_hover_color_a",
            mix(&c.background, &c.foreground, 0.12),
        ),
        (
            "wm_button_hover_color_b",
            mix(&c.background, &c.foreground, 0.16),
        ),
        (
            "wm_button_active_color_a",
            mix(&c.background, &c.foreground, 0.2),
        ),
        (
            "wm_button_active_color_b",
            mix(&c.background, &c.foreground, 0.26),
        ),
        (
            "wm_button_active_color_c",
            mix(&c.background, &c.foreground, 0.32),
        ),
    ]
}

/// Uniform window-control restyle.
fn control_rules(gtk4: bool) -> Vec<String> {
    let mut lines =
        vec!["/* Uniform window controls: same size, radius and palette alpha */".to_string()];
    if !gtk4 {
        // Flatpak runtimes often do not ship adw-gtk3-dark, so the GTK3
        // fallback theme (Default/Adwaita) needs explicit palette surfaces.
        lines.extend(
            [
                "/* Palette chrome for GTK3 themes that lack adw-gtk3 */",
                "window.background, window.csd, .background {",
                "  background-color: @window_bg_color;",
                "  color: @window_fg_color;",
                "}",
                "headerbar, headerbar.titlebar, .titlebar {",
                "  background-image: none;",
                "  background-color: @headerbar_bg_color;",
                "  color: @headerbar_fg_color;",
                "  border-color: @headerbar_border_color;",
                "  box-shadow: none;",
                "}",
                "headerbar:backdrop, .titlebar:backdrop {",
                "  background-image: none;",
                "  background-color: @headerbar_backdrop_color;",
                "}",
                "headerbar label, headerbar .title, .titlebar .title {",
                "  color: @headerbar_fg_color;",
                "}",
                "headerbar button, .titlebar button {",
                "  background-image: none;",
                "  background-color: transparent;",
                "  color: @headerbar_fg_color;",
                "  border-color: transparent;",
                "  box-shadow: none;",
                "}",
                "headerbar button:hover, .titlebar button:hover {",
                "  background-color: @wm_button_hover_color_a;",
                "}",
                "button {",
                "  background-image: none;",
                "  background-color: @theme_bg_color;",
                "  color: @theme_fg_color;",
                "  border-color: @borders;",
                "}",
                "button:hover {",
                "  background-color: @wm_button_hover_color_a;",
                "}",
                "entry {",
                "  background-image: none;",
                "  background-color: @theme_base_color;",
                "  color: @theme_text_color;",
                "  border-color: @borders;",
                "}",
                "menu, .menu, .context-menu {",
                "  background-color: @popover_bg_color;",
                "  color: @popover_fg_color;",
                "  border-color: @borders;",
                "}",
                "menuitem:hover {",
                "  background-color: @theme_selected_bg_color;",
                "  color: @theme_selected_fg_color;",
                "}",
                "tooltip {",
                "  background-color: @popover_bg_color;",
                "  color: @popover_fg_color;",
                "  border-color: @borders;",
                "}",
            ]
            .into_iter()
            .map(ToString::to_string),
        );
    }
    let controls = [
        "  min-width: 24px;",
        "  min-height: 24px;",
        "  padding: 4px;",
        "  border-radius: 999px;",
        "  color: @window_fg_color;",
        "  background-color: alpha(@window_fg_color, 0.10);",
    ];
    let states = [
        (":hover", "background-color: alpha(@window_fg_color, 0.20);"),
        (
            ":active",
            "background-color: alpha(@window_fg_color, 0.30);",
        ),
    ];
    if gtk4 {
        lines.push("windowcontrols > button {".to_string());
        lines.extend(controls.iter().map(ToString::to_string));
        lines.push("}".to_string());
        for (state, body) in states {
            lines.push(format!("windowcontrols > button{state} {{"));
            lines.push(format!("  {body}"));
            lines.push("}".to_string());
        }
    } else {
        lines.push(".titlebar .titlebutton, headerbar .titlebutton {".to_string());
        lines.extend(controls.iter().map(ToString::to_string));
        lines.push("}".to_string());
        for (state, body) in states {
            lines.push(format!(".titlebar .titlebutton{state} {{"));
            lines.push(format!("  {body}"));
            lines.push("}".to_string());
        }
    }
    lines
}

/// GTK2: one color-scheme line (guarded by our marker so hand-edited
/// `.gtkrc-2.0` files are preserved).
fn gtk2(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let path = roots.home.join(".gtkrc-2.0");
    let existing = read_under_home(&roots.home, &path)?;
    if !existing.is_empty() && !existing.contains(MARKER) {
        return Ok(Applied::Kept(
            "custom ~/.gtkrc-2.0 preserved (no marker)".to_string(),
        ));
    }
    let c = &snap.colors;
    let on_primary = contrast_on(&c.primary);
    let body = format!(
        "{MARKER}\ngtk-color-scheme = \"bg:{bg}:fg:{fg}:base:{surface}:text:{fg}:selected_bg:{primary}:selected_fg:{on_primary}\"\n",
        bg = c.background,
        fg = c.foreground,
        surface = c.surface,
        primary = c.primary,
    );
    let font_line = font_enabled(snap).then(|| {
        format!(
            "gtk-font-name = \"{} {}\"\n",
            snap.fonts.ui,
            font_point(snap.fonts.scale)
        )
    });
    let content = format!(
        "# desktop-settings uniform theme ({})\n{body}{}",
        snap.source.as_str(),
        font_line.unwrap_or_default()
    );
    write_under_home(&roots.home, &path, content.as_bytes())?;
    Ok(Applied::Wrote(".gtkrc-2.0 written".to_string()))
}

/// qt5ct/qt6ct: scheme file + `color_scheme=` selection.
fn qtct(
    roots: &ThemeRoots,
    snap: &ThemeSnapshot,
    icon_theme: Option<&str>,
    dir_name: &str,
) -> Result<Applied, ThemingError> {
    let dir = config_dir(roots, dir_name)?;
    let scheme = format!("desktop-settings-{}", snap.source.as_str());
    let colors_path = dir.join("colors").join(format!("{scheme}.conf"));
    let colors_dir = colors_path
        .parent()
        .ok_or_else(|| ThemingError::Invalid("qtct colors path has no parent".to_string()))?;
    mkdir_under_home(&roots.config_home, colors_dir)?;
    write_under_home(
        &roots.config_home,
        &colors_path,
        qtct_colors(snap).as_bytes(),
    )?;

    let conf_path = dir.join(format!("{dir_name}.conf"));
    // Never reset an icon selection the snapshot does not carry.
    let mut updates: Vec<(&str, &str)> = vec![("color_scheme", scheme.as_str())];
    if let Some(icon) = icon_theme {
        updates.push(("icon", icon));
    }
    let existing = read_under_home(&roots.config_home, &conf_path)?;
    let mut merged = merge_ini(&existing, "Appearance", &updates)?;
    if font_enabled(snap) {
        // QSettings INI quotes QFont strings because they contain commas.
        let general = format!(
            "\"{}\"",
            qt_font_string(&snap.fonts.ui, snap.fonts.scale, snap.fonts.weight)
        );
        let fixed = format!(
            "\"{}\"",
            qt_font_string(super::mono_font(snap), snap.fonts.scale, snap.fonts.weight)
        );
        merged = merge_ini(
            &merged,
            "Fonts",
            &[("general", &general), ("fixed", &fixed)],
        )?;
    }
    write_under_home(&roots.config_home, &conf_path, merged.as_bytes())?;
    Ok(Applied::Wrote(format!(
        "{dir_name}: colors/{scheme}.conf selected (qtct palette best-effort)"
    )))
}

/// Qt6 target: qt6ct config always generated, plus OBS Studio themes when
/// its config directory exists.
fn qt6(
    roots: &ThemeRoots,
    snap: &ThemeSnapshot,
    icon_theme: Option<&str>,
) -> Result<Applied, ThemingError> {
    let mut notes: Vec<String> = Vec::new();
    match qtct(roots, snap, icon_theme, "qt6ct")? {
        Applied::Wrote(detail) => notes.push(detail),
        Applied::Kept(detail) => notes.push(detail),
    }
    if roots.config_home.join("obs-studio").is_dir() {
        match apps::obs(roots, snap)? {
            Applied::Wrote(detail) => notes.push(detail),
            Applied::Kept(detail) => notes.push(detail),
        }
    }
    Ok(Applied::Wrote(notes.join("; ")))
}

/// qtct positional palette (`QPalette` role order, best-effort mapping).
fn qtct_colors(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let bg = c.background.as_str();
    let fg = c.foreground.as_str();
    let roles: Vec<String> = vec![
        fg.to_string(),           // WindowText
        bg.to_string(),           // Window
        c.surface.clone(),        // Base
        mix(&c.surface, bg, 0.5), // AlternateBase
        c.surface.clone(),        // ToolTipBase
        fg.to_string(),           // ToolTipText
        fg.to_string(),           // Text
        bg.to_string(),           // Button
        contrast_on(bg),          // BrightText
        mix(bg, fg, 0.15),        // Light
        mix(bg, fg, 0.08),        // Midlight
        mix(bg, fg, 0.35),        // Dark
        mix(bg, fg, 0.25),        // Mid
        mix(bg, fg, 0.5),         // Shadow
        c.primary.clone(),        // Highlight
        contrast_on(&c.primary),  // HighlightedText
        c.primary.clone(),        // Link
        mix(&c.primary, fg, 0.4), // LinkVisited
        fg.to_string(),           // LinkOverrideText
        fg.to_string(),           // ButtonText
        mix(fg, bg, 0.5),         // PlaceholderText
        mix(bg, fg, 0.02),        // AlternateBase (alt slot)
        fg.to_string(),           // (extra) text
        bg.to_string(),           // (extra) window
        mix(bg, fg, 0.4),         // (extra) disabled body
        fg.to_string(),           // (extra) disabled text
    ];
    let list = roles.join(", ");
    format!(
        "[ColorScheme]\nColorSchemeName=desktop-settings-{}\nactive_colors={list}\ninactive_colors={list}\ndisabled_colors={list}\n",
        snap.source.as_str()
    )
}

/// KDE: write our `.colors` scheme and select it in `kdeglobals` (merged).
fn kde(
    roots: &ThemeRoots,
    buttons: WindowButtons,
    snap: &ThemeSnapshot,
    icon_theme: Option<&str>,
) -> Result<Applied, ThemingError> {
    let scheme = format!("desktop-settings-{}", snap.source.as_str());
    let colors_dir = roots.data_home.join("color-schemes");
    let konsole_active = true;
    mkdir_under_home(&roots.data_home, &colors_dir)?;
    write_under_home(
        &roots.data_home,
        &colors_dir.join(format!("{scheme}.colors")),
        kde_colors(snap, &scheme).as_bytes(),
    )?;

    let globals = roots.config_home.join("kdeglobals");
    let existing = read_under_home(&roots.config_home, &globals)?;
    let mut merged = replace_section_value(&existing, "General", "ColorScheme", &scheme)?;
    // Classic set on kwin titlebars (KDecoration letters: I=minimize,
    // A=maximize, X=close); left side emptied for right-aligned uniformity.
    merged = replace_section_value(&merged, "WM", "ButtonsOnLeft", "")?;
    let right_buttons = buttons.kde_buttons();
    merged = replace_section_value(&merged, "WM", "ButtonsOnRight", &right_buttons)?;
    if let Some(icon) = icon_theme {
        merged = replace_section_value(&merged, "Icons", "Theme", icon)?;
    }
    if let Some(cursor) = &snap.cursor {
        merged = replace_section_value(&merged, "Mouse", "cursorTheme", &cursor.name)?;
        merged = replace_section_value(&merged, "Mouse", "cursorSize", &cursor.size.to_string())?;
    }
    // Empty family = leave the configured font alone.
    if font_enabled(snap) {
        let font = qt_font_string(&snap.fonts.ui, snap.fonts.scale, snap.fonts.weight);
        let fixed = qt_font_string(super::mono_font(snap), snap.fonts.scale, snap.fonts.weight);
        for key in ["Font", "MenuFont", "ToolBarFont", "SmallestReadableFont"] {
            merged = replace_section_value(&merged, "General", key, &font)?;
        }
        merged = replace_section_value(&merged, "General", "FixedFont", &fixed)?;
    }
    write_under_home(&roots.config_home, &globals, merged.as_bytes())?;
    let konsole_note = konsole(roots, snap, konsole_active)?;
    Ok(Applied::Wrote(format!(
        "kdeglobals + color-schemes/{scheme}.colors{konsole_note}"
    )))
}

/// Konsole: marker-owned color scheme + profile, minimal `konsolerc` merge.
fn konsole(roots: &ThemeRoots, snap: &ThemeSnapshot, active: bool) -> Result<String, ThemingError> {
    if !active {
        return Ok(String::new());
    }
    let konsole_dir = roots.data_home.join("konsole");
    mkdir_under_home(&roots.data_home, &konsole_dir)?;
    let scheme_path = konsole_dir.join("desktop-settings.colorscheme");
    let existing_scheme = read_under_home(&roots.data_home, &scheme_path)?;
    if std::fs::symlink_metadata(&scheme_path).is_ok() && !existing_scheme.contains(MARKER) {
        return Ok("; custom Konsole color scheme preserved (no marker)".to_string());
    }
    write_under_home(
        &roots.data_home,
        &scheme_path,
        konsole_colorscheme(snap).as_bytes(),
    )?;

    let profile_path = konsole_dir.join("desktop-settings.profile");
    let existing_profile = read_under_home(&roots.data_home, &profile_path)?;
    if std::fs::symlink_metadata(&profile_path).is_ok() && !existing_profile.contains(MARKER) {
        return Ok("; foreign Konsole profile preserved (no marker)".to_string());
    }
    let mut profile = format!(
        "{MARKER}\n[General]\nName=desktop-settings-{}\nParent=default\n\n\
        [Appearance]\nColorScheme=desktop-settings\n",
        snap.source.as_str()
    );
    if font_enabled(snap) {
        let font = qt_font_string(&snap.fonts.ui, snap.fonts.scale, snap.fonts.weight);
        profile.push_str(&format!("Font={font}\n"));
    }
    write_under_home(&roots.data_home, &profile_path, profile.as_bytes())?;

    let rc_path = roots.config_home.join("konsolerc");
    let existing_rc = read_under_home(&roots.config_home, &rc_path)?;
    let merged = merge_ini(
        &existing_rc,
        "Desktop Entry",
        &[("DefaultProfile", "desktop-settings.profile")],
    )?;
    write_under_home(&roots.config_home, &rc_path, merged.as_bytes())?;
    Ok("; Konsole colorscheme + profile + konsolerc".to_string())
}

fn konsole_colorscheme(snap: &ThemeSnapshot) -> String {
    let (normal, bright) = apps::ansi_palette(snap);
    let mut lines = vec![
        MARKER.to_string(),
        "[Background]".to_string(),
        format!("Color={}", rgb_decimal(&snap.colors.background)),
        String::new(),
        "[Foreground]".to_string(),
        format!("Color={}", rgb_decimal(&snap.colors.foreground)),
        String::new(),
    ];
    for (index, color) in normal.iter().enumerate() {
        lines.push(format!("[Color{index}]"));
        lines.push(format!("Color={}", rgb_decimal(color)));
        lines.push(String::new());
    }
    for (index, color) in bright.iter().enumerate() {
        lines.push(format!("[Color{index}Intense]"));
        lines.push(format!("Color={}", rgb_decimal(color)));
        lines.push(String::new());
    }
    lines.push("[General]".to_string());
    lines.push(format!(
        "Description=desktop-settings-{}",
        snap.source.as_str()
    ));
    format!("{}\n", lines.join("\n"))
}

/// KDE color value format: decimal `r,g,b` triplet (KConfig `QColor` format).
fn kde_rgb(hex: &str) -> String {
    let normalized = without_alpha(hex);
    let body = normalized.trim_start_matches('#');
    let channel = |range: std::ops::Range<usize>| {
        u8::from_str_radix(body.get(range).unwrap_or("00"), 16).unwrap_or(0)
    };
    format!("{},{},{}", channel(0..2), channel(2..4), channel(4..6))
}

fn kde_colors(snap: &ThemeSnapshot, scheme: &str) -> String {
    let c = &snap.colors;
    let section = |name: &str, background: &str, foreground: &str, alternate: &str| -> String {
        let selection = name == "Selection";
        let link = if selection {
            foreground
        } else {
            c.primary.as_str()
        };
        let visited = if selection {
            foreground.to_string()
        } else {
            mix(&c.primary, foreground, 0.4)
        };
        let mut lines = vec![
            format!("[Colors:{name}]"),
            format!("BackgroundNormal={}", kde_rgb(background)),
            format!("BackgroundAlternate={}", kde_rgb(alternate)),
            format!("ForegroundNormal={}", kde_rgb(foreground)),
            format!("ForegroundInactive={}", kde_rgb(&c.muted)),
            format!("ForegroundActive={}", kde_rgb(foreground)),
            format!("ForegroundLink={}", kde_rgb(link)),
            format!("ForegroundVisited={}", kde_rgb(&visited)),
            format!("ForegroundNegative={}", kde_rgb(&c.error)),
            format!("ForegroundNeutral={}", kde_rgb(&c.warning)),
            format!("ForegroundPositive={}", kde_rgb(&c.success)),
            format!("DecorationFocus={}", kde_rgb(&c.primary)),
            format!("DecorationHover={}", kde_rgb(&c.primary)),
            // Legacy KDE4 keys kept for older clients.
            format!("Color={}", kde_rgb(background)),
            format!("Foreground={}", kde_rgb(foreground)),
            format!("AlternateBackground={}", kde_rgb(alternate)),
        ];
        lines.push(String::new());
        lines.join("\n")
    };
    let on_primary = contrast_on(&c.primary);
    let alternate_window = mix(&c.background, &c.foreground, 0.15);
    let alternate_surface = mix(&c.surface, &c.foreground, 0.15);
    let mut lines = vec![
        "[General]".to_string(),
        format!("ColorSchemeName={scheme}"),
        format!("Name={scheme}"),
        "shadeSortColumn=true".to_string(),
        String::new(),
        "[ColorEffects:Disabled]".to_string(),
        format!("Color={}", kde_rgb(&mix(&c.background, &c.foreground, 0.5))),
        "ColorAmount=0".to_string(),
        "ColorEffect=0".to_string(),
        "ContrastAmount=0.65".to_string(),
        "ContrastEffect=1".to_string(),
        "IntensityAmount=0.1".to_string(),
        "IntensityEffect=2".to_string(),
        String::new(),
        "[ColorEffects:Inactive]".to_string(),
        "ChangeSelectionColor=true".to_string(),
        format!("Color={}", kde_rgb(&c.muted)),
        "ColorAmount=0.025".to_string(),
        "ColorEffect=2".to_string(),
        "ContrastAmount=0.1".to_string(),
        "ContrastEffect=2".to_string(),
        "Enable=false".to_string(),
        "IntensityAmount=0".to_string(),
        "IntensityEffect=0".to_string(),
        String::new(),
    ];
    lines.push(section(
        "Button",
        &c.background,
        &c.foreground,
        &alternate_window,
    ));
    lines.push(section(
        "Complementary",
        &c.surface,
        &c.foreground,
        &alternate_surface,
    ));
    lines.push(section(
        "Header",
        &c.background,
        &c.foreground,
        &alternate_window,
    ));
    lines.push(section(
        "Header][Inactive",
        &c.background,
        &c.foreground,
        &alternate_window,
    ));
    lines.push(section(
        "Selection",
        &c.primary,
        &on_primary,
        &mix(&c.primary, &on_primary, 0.15),
    ));
    lines.push(section(
        "Tooltip",
        &c.surface,
        &c.foreground,
        &alternate_surface,
    ));
    lines.push(section(
        "View",
        &c.surface,
        &c.foreground,
        &alternate_surface,
    ));
    lines.push(section(
        "Window",
        &c.background,
        &c.foreground,
        &alternate_window,
    ));
    lines.push(format!(
        "[WM]\nactiveBackground={}\nactiveBlend={}\nactiveForeground={}\ninactiveBackground={}\ninactiveBlend={}\ninactiveForeground={}\n",
        kde_rgb(&c.background),
        kde_rgb(&mix(&c.background, &c.primary, 0.15)),
        kde_rgb(&c.foreground),
        kde_rgb(&mix(&c.background, &c.foreground, 0.05)),
        kde_rgb(&mix(&c.background, &c.foreground, 0.1)),
        kde_rgb(&c.muted),
    ));
    lines.join("\n")
}

/// Set `key=value` inside INI `section` (created when missing).
fn replace_section_value(
    existing: &str,
    section: &str,
    key: &str,
    value: &str,
) -> Result<String, ThemingError> {
    let header = format!("[{section}]");
    let updates = [(key, value)];
    if existing.contains(&header) {
        merge_ini(existing, section, &updates)
    } else {
        if !super::color::sane_ini_value(value) {
            return Err(ThemingError::Invalid(format!(
                "unsafe INI value for `{key}`"
            )));
        }
        let mut text = existing.to_string();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        if !text.trim().is_empty() {
            text.push('\n');
        }
        text.push_str(&header);
        text.push('\n');
        text.push_str(key);
        text.push('=');
        text.push_str(value);
        text.push('\n');
        Ok(text)
    }
}

/// Flatpak: read-only mounts of the host theme config into every sandbox,
/// KDE platform-theme env for KDE/Qt Flatpaks, and per-app configs for
/// Flatpak apps that persist their own theme keys.
fn flatpak(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let path = roots.data_home.join("flatpak/overrides/global");
    let parent = path
        .parent()
        .ok_or_else(|| ThemingError::Invalid("flatpak override path has no parent".to_string()))?;
    mkdir_under_home(&roots.data_home, parent)?;
    let existing = read_under_home(&roots.data_home, &path)?;
    let merged = merge_flatpak_context(
        &existing,
        &[
            "xdg-config/gtk-3.0:ro",
            "xdg-config/gtk-4.0:ro",
            "xdg-config/kdeglobals:ro",
            "xdg-config/qt5ct:ro",
            "xdg-config/qt6ct:ro",
            "xdg-data/color-schemes:ro",
            "xdg-data/icons:ro",
        ],
    );
    let merged = merge_flatpak_environment(&merged, "QT_QPA_PLATFORMTHEME", "kde");
    write_under_home(&roots.data_home, &path, merged.as_bytes())?;
    let app_notes = apps::apply_flatpak_apps(roots, snap)?;
    let detail = if app_notes.is_empty() {
        "flatpak overrides/global: host theme dirs mounted ro (KDE platform theme env)".to_string()
    } else {
        format!(
            "flatpak overrides/global: host theme dirs mounted ro (KDE platform theme env); {}",
            app_notes.join("; ")
        )
    };
    Ok(Applied::Wrote(detail))
}

fn merge_flatpak_context(existing: &str, add: &[&str]) -> String {
    let header = "[Context]";
    let mut out: Vec<String> = Vec::new();
    let mut in_context = false;
    let mut merged = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_context && !merged {
                out.push(format!("filesystems={}", merge_filesystems("", add)));
                merged = true;
            }
            in_context = trimmed == header;
            out.push(line.to_string());
            continue;
        }
        if in_context && trimmed.starts_with("filesystems=") {
            let current = trimmed.trim_start_matches("filesystems=");
            out.push(format!("filesystems={}", merge_filesystems(current, add)));
            merged = true;
            continue;
        }
        out.push(line.to_string());
    }
    if in_context && !merged {
        out.push(format!("filesystems={}", merge_filesystems("", add)));
    }
    if !in_context && !merged {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(header.to_string());
        out.push(format!("filesystems={}", merge_filesystems("", add)));
    }
    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn merge_flatpak_environment(existing: &str, key: &str, value: &str) -> String {
    let header = "[Environment]";
    let mut out: Vec<String> = Vec::new();
    let mut in_env = false;
    let mut matched = false;
    let mut inserted = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_env && !matched {
                out.push(format!("{key}={value}"));
                matched = true;
                inserted = true;
            }
            in_env = trimmed == header;
            out.push(line.to_string());
            continue;
        }
        if in_env
            && let Some((current, _)) = trimmed.split_once('=')
            && current.trim() == key
        {
            if !matched {
                out.push(format!("{key}={value}"));
                matched = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if in_env && !matched {
        out.push(format!("{key}={value}"));
        inserted = true;
    }
    if !inserted && !matched {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(header.to_string());
        out.push(format!("{key}={value}"));
    }
    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Session environment: cursor/icon/platform theme for every login.
fn environment(
    roots: &ThemeRoots,
    snap: &ThemeSnapshot,
    icon_theme: Option<&str>,
    qt5_ready: bool,
    qt6_ready: bool,
) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("environment.d");
    mkdir_under_home(&roots.config_home, &dir)?;
    let mut lines = vec![MARKER.to_string()];
    if let Some(cursor) = &snap.cursor {
        if !super::color::sane_ini_value(&cursor.name) {
            return Err(ThemingError::Invalid(
                "unsafe XCURSOR_THEME value".to_string(),
            ));
        }
        lines.push(format!("XCURSOR_THEME={}", cursor.name));
        lines.push(format!("XCURSOR_SIZE={}", cursor.size));
    }
    if let Some(icon) = icon_theme {
        if !super::color::sane_ini_value(icon) {
            return Err(ThemingError::Invalid("unsafe ICON_THEME value".to_string()));
        }
        lines.push(format!("ICON_THEME={icon}"));
    }
    if qt6_ready {
        lines.push("QT_QPA_PLATFORMTHEME=qt6ct".to_string());
    } else if qt5_ready {
        lines.push("QT_QPA_PLATFORMTHEME=qt5ct".to_string());
    }
    let content = format!("{}\n", lines.join("\n"));
    write_under_home(
        &roots.config_home,
        &dir.join("95-desktop-settings-theme.conf"),
        content.as_bytes(),
    )?;
    Ok(Applied::Wrote(
        "environment.d/95-desktop-settings-theme.conf written (relogin to apply)".to_string(),
    ))
}
