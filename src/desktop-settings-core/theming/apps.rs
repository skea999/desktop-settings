//! Per-application theme writers (the shells do not cover these):
//! Firefox, VSCodium/VSCode, terminals, cava, Electron flags, galculator.
//!
//! Every directory creation goes through `mkdir_under_home`; every merge is
//! idempotent; hand-edited files without our marker are preserved.

use std::path::{Component, Path, PathBuf};

use serde_json::json;

use super::apply::{Applied, BEGIN, CSS_MARKER, END, MARKER};
use super::color::{contrast_on, mix, without_alpha};
use super::write::{
    merge_ini, merge_json, mkdir_under_home, read_under_home, replace_block, replace_ini_section,
    write_under_home,
};
use super::{
    ThemeRoots, ThemeSnapshot, ThemingError, ThemingTarget, font_enabled, font_point, font_px,
    mono_font,
};

/// Route an application target (availability already checked by `apply`).
pub(super) fn write_target(
    target: ThemingTarget,
    roots: &ThemeRoots,
    snap: &ThemeSnapshot,
) -> Result<Applied, ThemingError> {
    match target {
        ThemingTarget::Firefox => firefox(roots, snap),
        ThemingTarget::Vscodium => vscodium(roots, snap),
        ThemingTarget::Alacritty => alacritty(roots, snap),
        ThemingTarget::Kitty => kitty(roots, snap),
        ThemingTarget::Ghostty => ghostty(roots, snap),
        ThemingTarget::Foot => foot(roots, snap),
        ThemingTarget::Wezterm => wezterm(roots, snap),
        ThemingTarget::Cava => cava(roots, snap),
        ThemingTarget::Galculator => galculator(roots, snap),
        ThemingTarget::Wayle => wayle(roots, snap),
        ThemingTarget::Dms => dms(roots, snap),
        ThemingTarget::Electron => electron(roots, snap),
        _ => Err(ThemingError::Invalid(
            "not an application target".to_string(),
        )),
    }
}

// -- Firefox / Thunderbird -------------------------------------------------

/// Resolve a profile path from `profiles.ini` strictly inside `home` (the
/// profile root for relative entries, or the user home for absolute entries):
/// `..` escapes, prefixes, and absolute paths outside home are rejected.
fn resolve_profile(home: &Path, base: &Path, rel: &str, is_relative: bool) -> Option<PathBuf> {
    let trimmed = rel.trim();
    if trimmed.is_empty() {
        return None;
    }
    if is_relative {
        let relative = Path::new(trimmed);
        let mut depth = 0usize;
        for component in relative.components() {
            match component {
                Component::Normal(_) => depth += 1,
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
            }
        }
        if depth == 0 {
            return None;
        }
        Some(base.join(relative))
    } else {
        let candidate = PathBuf::from(trimmed);
        if !candidate.is_absolute() || !candidate.starts_with(home) || candidate == home {
            return None;
        }
        for component in candidate.components() {
            if matches!(component, Component::ParentDir | Component::Prefix(_)) {
                return None;
            }
        }
        Some(candidate)
    }
}

fn flush_profile(
    home: &Path,
    base: &Path,
    path: &mut Option<String>,
    relative: bool,
    out: &mut Vec<PathBuf>,
) {
    if let Some(value) = path.take()
        && let Some(resolved) = resolve_profile(home, base, &value, relative)
        && resolved.is_dir()
        && !out.contains(&resolved)
    {
        out.push(resolved);
    }
}

/// Profiles listed in `<root>/profiles.ini`, parsed per section so `Path=` /
/// `IsRelative=` order never matters.
fn profiles_from_root(
    home: &Path,
    root: &Path,
    out: &mut Vec<PathBuf>,
) -> Result<(), ThemingError> {
    let ini = root.join("profiles.ini");
    if ini.is_file() {
        let text = read_under_home(home, &ini)?;
        let mut current_path: Option<String> = None;
        let mut current_relative = true;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                flush_profile(home, root, &mut current_path, current_relative, out);
                current_relative = true;
                continue;
            }
            if let Some(value) = line.strip_prefix("Path=") {
                current_path = Some(value.trim().to_string());
            } else if let Some(value) = line.strip_prefix("IsRelative=") {
                current_relative = value.trim() == "1";
            }
        }
        flush_profile(home, root, &mut current_path, current_relative, out);
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let file_type = entry.file_type().ok()?;
                (file_type.is_dir() && path.join("prefs.js").is_file()).then_some(path)
            })
            .collect();
        candidates.sort();
        for profile in candidates {
            if !out.contains(&profile) {
                out.push(profile);
            }
        }
    }
    Ok(())
}

fn firefox_family_profile_roots(roots: &ThemeRoots) -> Vec<PathBuf> {
    let home = &roots.home;
    let config = &roots.config_home;
    vec![
        home.join(".mozilla/firefox"),
        home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"),
        home.join(".waterfox"),
        config.join("waterfox"),
        config.join("waterfox/waterfox"),
        home.join(".var/app/net.waterfox.waterfox/.waterfox"),
        home.join(".var/app/net.waterfox.waterfox/config/waterfox"),
        home.join(".var/app/net.waterfox.waterfox/config/waterfox/waterfox"),
        home.join(".var/app/net.waterfox.waterfox/.config/waterfox"),
        home.join(".librewolf"),
        config.join("librewolf"),
        config.join("librewolf/librewolf"),
        home.join(".var/app/io.gitlab.librewolf-community/.librewolf"),
        home.join(".var/app/io.gitlab.librewolf-community/config/librewolf"),
        home.join(".var/app/io.gitlab.librewolf-community/config/librewolf/librewolf"),
        home.join(".floorp"),
        config.join("floorp"),
        home.join(".var/app/one.ablaze.floorp/.floorp"),
        home.join(".zen"),
        config.join("zen"),
        home.join(".var/app/app.zen_browser.zen/.zen"),
    ]
}

fn thunderbird_profile_roots(roots: &ThemeRoots) -> Vec<PathBuf> {
    let home = &roots.home;
    vec![
        home.join(".thunderbird"),
        roots.config_home.join("thunderbird"),
        home.join(".var/app/org.mozilla.Thunderbird/.thunderbird"),
        home.join(".var/app/org.mozilla.Thunderbird/config/thunderbird"),
        home.join(".var/app/org.mozilla.thunderbird/.thunderbird"),
        home.join(".var/app/org.mozilla.thunderbird/config/thunderbird"),
    ]
}

fn firefox_profiles(roots: &ThemeRoots) -> Result<Vec<PathBuf>, ThemingError> {
    let mut profiles = Vec::new();
    for root in firefox_family_profile_roots(roots) {
        profiles_from_root(&roots.home, &root, &mut profiles)?;
    }
    Ok(profiles)
}

fn thunderbird_profiles(roots: &ThemeRoots) -> Result<Vec<PathBuf>, ThemingError> {
    let mut profiles = Vec::new();
    for root in thunderbird_profile_roots(roots) {
        profiles_from_root(&roots.home, &root, &mut profiles)?;
    }
    Ok(profiles)
}

/// Whether any supported Firefox-family or Thunderbird profile root exists.
pub(super) fn mozilla_profiles_exist(roots: &ThemeRoots) -> bool {
    firefox_family_profile_roots(roots)
        .into_iter()
        .chain(thunderbird_profile_roots(roots))
        .any(|root| {
            root.join("profiles.ini").is_file()
                || std::fs::read_dir(&root).is_ok_and(|entries| {
                    entries.flatten().any(|entry| {
                        entry.file_type().is_ok_and(|file_type| file_type.is_dir())
                            && entry.path().join("prefs.js").is_file()
                    })
                })
        })
}

fn mozilla_css(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let scheme = if snap.dark { "dark" } else { "light" };
    let on_primary = contrast_on(&c.primary);
    let hover = mix(&c.primary, &c.foreground, 0.15);
    let active = mix(&c.primary, &c.background, 0.25);
    let hover_surface = mix(&c.surface, &c.foreground, 0.10);
    let layout_3 = mix(&c.surface, &c.foreground, 0.12);
    let layout_4 = mix(&c.surface, &c.foreground, 0.22);
    let border_1 = mix(&c.outline, &c.background, 0.35);
    // User-origin chrome.css declarations lose to browser author rules without
    // !important; every token is pinned so both Firefox-family browsers and
    // Thunderbird's light-dark() layout tokens resolve to the shell palette.
    let mut lines = vec![
        CSS_MARKER.to_string(),
        "/* Uniform Firefox/Thunderbird colors from the Ashell palette. */".to_string(),
        format!(":root {{ color-scheme: {scheme} !important;"),
        format!(
            "  --lwt-accent-color: {} !important; --lwt-text-color: {} !important;",
            c.background, c.foreground
        ),
        format!(
            "  --lwt-accent-color-inactive: {} !important; --lwt-tab-text: {} !important;",
            c.background, c.foreground
        ),
        format!(
            "  --lwt-selected-tab-background-color: {} !important;",
            c.surface
        ),
        format!(
            "  --toolbar-bgcolor: {} !important; --toolbar-color: {} !important;",
            c.surface, c.foreground
        ),
        format!(
            "  --toolbar-field-background-color: {} !important; --toolbar-field-color: {} !important;",
            c.surface, c.foreground
        ),
        format!(
            "  --toolbar-field-border-color: {} !important; --toolbar-field-focus-background-color: {} !important;",
            c.outline, c.surface
        ),
        format!(
            "  --toolbar-field-focus-color: {} !important; --toolbar-field-focus-border-color: {} !important;",
            c.foreground, c.primary
        ),
        format!(
            "  --toolbarbutton-icon-fill: {} !important; --toolbarbutton-hover-background: {} !important;",
            c.foreground, hover_surface
        ),
        format!(
            "  --toolbarbutton-active-background: {} !important;",
            mix(&c.surface, &c.foreground, 0.20)
        ),
        format!(
            "  --tab-selected-bgcolor: {} !important; --tab-selected-textcolor: {} !important;",
            c.surface, c.foreground
        ),
        format!(
            "  --tab-bgcolor: {} !important; --tab-text-color: {} !important;",
            c.background, c.foreground
        ),
        format!(
            "  --panel-background: {} !important; --panel-color: {} !important; --panel-border-color: {} !important;",
            c.surface, c.foreground, c.outline
        ),
        format!(
            "  --arrowpanel-background: {} !important; --arrowpanel-color: {} !important; --arrowpanel-border-color: {} !important;",
            c.surface, c.foreground, c.outline
        ),
        format!(
            "  --sidebar-background-color: {} !important; --sidebar-text-color: {} !important;",
            c.background, c.foreground
        ),
        format!("  --sidebar-border-color: {} !important;", c.outline),
        format!(
            "  --sidebar-highlight-background-color: {} !important; --sidebar-highlight-text-color: {} !important;",
            c.primary, on_primary
        ),
        format!(
            "  --chrome-content-separator-color: {} !important;",
            c.outline
        ),
        format!(
            "  --focus-outline-color: {} !important; --link-color: {} !important; --link-color-hover: {} !important;",
            c.primary, c.primary, hover
        ),
        format!(
            "  --button-bgcolor: {} !important; --button-hover-bgcolor: {} !important; --button-active-bgcolor: {} !important;",
            c.surface, hover_surface, active
        ),
        format!(
            "  --button-color: {} !important; --button-primary-bgcolor: {} !important; --button-primary-hover-bgcolor: {} !important;",
            c.foreground, c.primary, hover
        ),
        format!(
            "  --button-primary-color: {} !important; --button-primary-active-bgcolor: {} !important;",
            on_primary, active
        ),
        format!(
            "  --in-content-page-background: {} !important; --in-content-page-color: {} !important;",
            c.background, c.foreground
        ),
        format!(
            "  --in-content-primary-button-background: {} !important; --in-content-primary-button-text: {} !important;",
            c.primary, on_primary
        ),
        format!(
            "  --in-content-box-background: {} !important; --in-content-box-border-color: {} !important;",
            c.surface, c.outline
        ),
        format!(
            "  --in-content-border-color: {} !important; --in-content-focus-outline-color: {} !important;",
            c.outline, c.primary
        ),
        format!(
            "  --in-content-link-color: {} !important; --in-content-link-color-hover: {} !important;",
            c.primary, hover
        ),
        format!(
            "  --in-content-accent-color: {} !important; --in-content-item-selected: {} !important;",
            c.primary, c.primary
        ),
        format!(
            "  --in-content-item-selected-text: {} !important; --in-content-success-color: {} !important;",
            on_primary, c.success
        ),
        format!(
            "  --in-content-warning-color: {} !important; --in-content-error-color: {} !important;",
            c.warning, c.error
        ),
        // Thunderbird 115+/151 layout tokens and light-dark() defaults.
        format!(
            "  --layout-background-0: {} !important; --layout-background-1: {} !important;",
            c.background, c.surface
        ),
        format!(
            "  --layout-background-2: {} !important; --layout-background-3: {} !important; --layout-background-4: {} !important;",
            mix(&c.surface, &c.background, 0.5),
            layout_3,
            layout_4
        ),
        format!(
            "  --layout-color-0: {} !important; --layout-color-1: {} !important;",
            c.foreground, c.foreground
        ),
        format!(
            "  --layout-color-2: {} !important; --layout-color-3: {} !important;",
            c.muted, c.muted
        ),
        format!(
            "  --layout-border-0: {} !important; --layout-border-1: {} !important; --layout-border-2: {} !important;",
            c.outline, border_1, c.outline
        ),
        format!(
            "  --tree-view-bg: {} !important; --tree-view-color: {} !important; --unread-color: {} !important;",
            c.background, c.foreground, c.primary
        ),
        format!(
            "  --selected-item-color: {} !important; --selected-item-text-color: {} !important;",
            c.primary, on_primary
        ),
        format!(
            "  --listbox-focused-selected-bg: {} !important; --listbox-selected-color: {} !important;",
            c.primary, on_primary
        ),
        format!(
            "  --tabs-toolbar-background-color: {} !important; --tabline-color: {} !important;",
            c.background, c.primary
        ),
        format!(
            "  --button-background-color: {} !important; --button-text-color: {} !important;",
            c.surface, c.foreground
        ),
        format!(
            "  --button-hover-background-color: {} !important; --button-hover-text-color: {} !important;",
            hover_surface, c.foreground
        ),
        format!(
            "  --button-border-color: {} !important; --input-border-color: {} !important;",
            c.outline, c.outline
        ),
        format!(
            "  --button-primary-background-color: {} !important; --button-primary-text-color: {} !important;",
            c.primary, on_primary
        ),
        format!(
            "  --search-bar-background: {} !important; --search-bar-color: {} !important;",
            c.surface, c.foreground
        ),
        "}".to_string(),
        "@-moz-document url-prefix(\"about:\") {".to_string(),
        format!(
            "  :root {{ --in-content-page-background: {} !important; --in-content-page-color: {} !important;",
            c.background, c.foreground
        ),
        format!(
            "    --in-content-primary-button-background: {} !important;",
            c.primary
        ),
        format!("    --in-content-primary-button-text: {on_primary} !important;"),
        format!("    --in-content-box-background: {} !important;", c.surface),
        format!(
            "    --in-content-border-color: {} !important; }}",
            c.outline
        ),
        "}".to_string(),
    ];
    // Belt-and-braces chrome rules for Thunderbird's XUL surfaces.
    lines.extend([
        "#messengerWindow, #mail-toolbox, #navigation-toolbox, #tabmail {".to_string(),
        format!("  background-color: {} !important;", c.background),
        format!("  color: {} !important;", c.foreground),
        "}".to_string(),
        "#tabmail .tabmail-tab[selected=\"true\"] {".to_string(),
        format!("  background-color: {} !important;", c.surface),
        format!("  color: {} !important;", c.foreground),
        "}".to_string(),
        "#folderPane, #threadPane, #messagePane {".to_string(),
        format!("  background-color: {} !important;", c.background),
        format!("  color: {} !important;", c.foreground),
        "}".to_string(),
    ]);
    format!("{}\n", lines.join("\n"))
}

fn mozilla_prefs(snap: &ThemeSnapshot) -> Vec<(&'static str, String)> {
    let theme = if snap.dark { "0" } else { "1" }.to_string();
    let mut prefs = vec![
        (
            "toolkit.legacyUserProfileCustomizations.stylesheets",
            "true".to_string(),
        ),
        (
            "ui.systemUsesDarkTheme",
            if snap.dark { "1" } else { "0" }.to_string(),
        ),
        ("browser.theme.content-theme", theme.clone()),
        ("browser.theme.toolbar-theme", theme),
    ];
    if font_enabled(snap) {
        let quote =
            |value: &str| serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string());
        prefs.push(("font.name.sans-serif.x-western", quote(&snap.fonts.ui)));
        prefs.push(("font.name.monospace.x-western", quote(mono_font(snap))));
        prefs.push((
            "font.size.variable.x-western",
            font_px(16, snap.fonts.scale).to_string(),
        ));
        prefs.push((
            "font.size.monospace.x-western",
            font_px(13, snap.fonts.scale).to_string(),
        ));
    }
    prefs
}

fn apply_mozilla_profiles(
    roots: &ThemeRoots,
    profiles: &[PathBuf],
    css: &str,
    prefs: &[(&str, String)],
) -> Result<(usize, usize), ThemingError> {
    let mut touched = 0;
    let mut preserved = 0;
    for profile in profiles {
        let root = if profile.starts_with(&roots.home) {
            &roots.home
        } else {
            &roots.config_home
        };
        let chrome = profile.join("chrome");
        mkdir_under_home(root, &chrome)?;
        let user_chrome = chrome.join("userChrome.css");
        let existing = read_under_home(root, &user_chrome)?;
        if existing.is_empty() || existing.contains(CSS_MARKER) {
            write_under_home(root, &user_chrome, css.as_bytes())?;
            touched += 1;
        } else {
            preserved += 1;
        }
        let user_js = profile.join("user.js");
        let existing_js = read_under_home(root, &user_js)?;
        let merged = merge_user_prefs(&existing_js, prefs);
        write_under_home(root, &user_js, merged.as_bytes())?;
    }
    Ok((touched, preserved))
}

fn firefox(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let firefox = firefox_profiles(roots)?;
    let thunderbird = thunderbird_profiles(roots)?;
    if firefox.is_empty() && thunderbird.is_empty() {
        return Ok(Applied::Kept(
            "no Firefox profile (or Thunderbird profile) yet; skipped".to_string(),
        ));
    }
    let css = mozilla_css(snap);
    let prefs = mozilla_prefs(snap);
    let (firefox_touched, firefox_preserved) =
        apply_mozilla_profiles(roots, &firefox, &css, &prefs)?;
    let (thunderbird_touched, thunderbird_preserved) =
        apply_mozilla_profiles(roots, &thunderbird, &css, &prefs)?;
    let preserved = firefox_preserved + thunderbird_preserved;
    let note = if preserved > 0 {
        format!(", {preserved} custom userChrome.css preserved")
    } else {
        String::new()
    };
    Ok(Applied::Wrote(format!(
        "{firefox_touched} Firefox-family profile(s), {thunderbird_touched} Thunderbird profile(s): \
        chrome/userChrome.css + user.js prefs{note}"
    )))
}

/// Merge our `user_pref` lines into `user.js`, preserving every other pref
/// and comment. Lines inside `//` or `/* ... */` comments are never treated as
/// active preferences, and an existing inline suffix after `);` is kept.
fn merge_user_prefs(existing: &str, updates: &[(&str, String)]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut matched: Vec<&str> = Vec::new();
    if existing.trim().is_empty() {
        out.push(format!("/* {MARKER} */"));
    } else {
        let mut in_block = false;
        for line in existing.lines() {
            let trimmed = line.trim_start();
            if in_block {
                if trimmed.contains("*/") {
                    in_block = false;
                }
                out.push(line.to_string());
                continue;
            }
            if trimmed.starts_with("/*") {
                if !trimmed.contains("*/") {
                    in_block = true;
                }
                out.push(line.to_string());
                continue;
            }
            let mut replaced = false;
            if !trimmed.starts_with("//") {
                for &(key, ref value) in updates {
                    let needle = format!("user_pref(\"{key}\"");
                    if trimmed.starts_with(&needle) {
                        let indent = &line[..line.len() - trimmed.len()];
                        let suffix = trimmed
                            .find(");")
                            .map_or("", |end| trimmed.get(end + 2..).unwrap_or(""));
                        out.push(format!("{indent}user_pref(\"{key}\", {value});{suffix}"));
                        matched.push(key);
                        replaced = true;
                        break;
                    }
                }
            }
            if !replaced {
                out.push(line.to_string());
            }
        }
    }
    for &(key, ref value) in updates {
        if !matched.contains(&key) {
            out.push(format!("user_pref(\"{key}\", {value});"));
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

// -- VSCodium / VSCode -----------------------------------------------------

fn vscodium(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let (rel, label) = if roots.config_home.join("VSCodium").is_dir() {
        ("VSCodium/User/settings.json", "VSCodium")
    } else {
        ("Code/User/settings.json", "VSCode")
    };
    let path = roots.config_home.join(rel);
    let parent = path
        .parent()
        .ok_or_else(|| ThemingError::Invalid("vscodium settings path has no parent".to_string()))?;
    if !parent.is_dir() {
        return Ok(Applied::Kept(format!("{label}: no config dir; skipped")));
    }
    let c = &snap.colors;
    let on_primary = contrast_on(&c.primary);
    let ansi = |index: u8| -> String {
        match index {
            0 => without_alpha(&c.background),
            1 => c.error.clone(),
            2 => c.success.clone(),
            3 => c.warning.clone(),
            4 => mix(&c.primary, &c.foreground, 0.35),
            5 => mix(&c.primary, &c.error, 0.5),
            6 => mix(&c.primary, &c.success, 0.5),
            8 => mix(&c.background, &c.foreground, 0.3),
            9 => mix(&c.error, &c.foreground, 0.3),
            10 => mix(&c.success, &c.foreground, 0.3),
            11 => mix(&c.warning, &c.foreground, 0.3),
            12 => mix(&c.primary, &c.foreground, 0.6),
            13 => mix(&c.primary, &c.error, 0.75),
            14 => mix(&c.primary, &c.success, 0.75),
            _ => c.foreground.clone(),
        }
    };
    // Built as a pair list: 40+ keys exceed the json! macro recursion limit.
    let pairs: Vec<(&str, serde_json::Value)> = vec![
        ("editor.background", json!(c.background)),
        ("editor.foreground", json!(c.foreground)),
        ("editorCursor.foreground", json!(c.primary)),
        ("activityBar.background", json!(c.background)),
        ("activityBar.foreground", json!(c.foreground)),
        ("sideBar.background", json!(c.surface)),
        ("sideBar.foreground", json!(c.foreground)),
        ("titleBar.activeBackground", json!(c.background)),
        ("titleBar.activeForeground", json!(c.foreground)),
        ("titleBar.inactiveBackground", json!(c.background)),
        (
            "titleBar.inactiveForeground",
            json!(mix(&c.foreground, &c.background, 0.4)),
        ),
        (
            "statusBar.background",
            json!(mix(&c.background, &c.primary, 0.15)),
        ),
        ("statusBar.foreground", json!(c.foreground)),
        ("panel.background", json!(c.surface)),
        ("panel.border", json!(c.outline)),
        ("tab.activeBackground", json!(c.background)),
        ("tab.activeForeground", json!(c.foreground)),
        ("tab.activeBorderTop", json!(c.primary)),
        ("list.activeSelectionBackground", json!(c.primary)),
        ("list.activeSelectionForeground", json!(on_primary)),
        (
            "list.hoverBackground",
            json!(mix(&c.surface, &c.foreground, 0.08)),
        ),
        ("button.background", json!(c.primary)),
        ("button.foreground", json!(on_primary)),
        (
            "input.background",
            json!(mix(&c.background, &c.foreground, 0.06)),
        ),
        ("input.foreground", json!(c.foreground)),
        ("input.border", json!(c.outline)),
        ("terminal.background", json!(c.background)),
        ("terminal.foreground", json!(c.foreground)),
        ("terminalCursor.foreground", json!(c.primary)),
        ("terminal.ansiBlack", json!(ansi(0))),
        ("terminal.ansiRed", json!(ansi(1))),
        ("terminal.ansiGreen", json!(ansi(2))),
        ("terminal.ansiYellow", json!(ansi(3))),
        ("terminal.ansiBlue", json!(ansi(4))),
        ("terminal.ansiMagenta", json!(ansi(5))),
        ("terminal.ansiCyan", json!(ansi(6))),
        ("terminal.ansiWhite", json!(ansi(7))),
        ("terminal.ansiBrightBlack", json!(ansi(8))),
        ("terminal.ansiBrightRed", json!(ansi(9))),
        ("terminal.ansiBrightGreen", json!(ansi(10))),
        ("terminal.ansiBrightYellow", json!(ansi(11))),
        ("terminal.ansiBrightBlue", json!(ansi(12))),
        ("terminal.ansiBrightMagenta", json!(ansi(13))),
        ("terminal.ansiBrightCyan", json!(ansi(14))),
        ("terminal.ansiBrightWhite", json!(ansi(15))),
    ];
    let mut color_overrides = serde_json::Map::new();
    for (key, value) in pairs {
        color_overrides.insert(key.to_string(), value);
    }
    color_overrides.insert(
        "editorLineNumber.foreground".to_string(),
        json!(mix(&c.foreground, &c.background, 0.5)),
    );
    let color_overrides = serde_json::Value::Object(color_overrides);
    let mut updates: Vec<(&str, serde_json::Value)> =
        vec![("workbench.colorCustomizations", color_overrides)];
    if font_enabled(snap) {
        let point = font_point(snap.fonts.scale);
        updates.push((
            "editor.fontFamily",
            json!(format!("'{}', monospace", snap.fonts.ui)),
        ));
        updates.push((
            "terminal.integrated.fontFamily",
            json!(format!("'{}', monospace", mono_font(snap))),
        ));
        updates.push(("editor.fontSize", json!(point)));
        updates.push(("terminal.integrated.fontSize", json!(point)));
        updates.push(("editor.fontWeight", json!(snap.fonts.weight.to_string())));
    }
    // Only colorCustomizations + the terminal palette + propagated fonts; the
    // user's chosen workbench colorTheme stays untouched.
    let existing = read_under_home(&roots.config_home, &path)?;
    let merged = merge_json(&existing, &updates)?;
    write_under_home(&roots.config_home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(format!(
        "{label}: workbench.colorCustomizations + terminal palette + fonts merged"
    )))
}

// -- Terminals -------------------------------------------------------------

/// Alacritty: write our own generated color file and add its import.
fn alacritty(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("alacritty");
    mkdir_under_home(&roots.config_home, &dir)?;
    let name = format!("desktop-settings-{}.toml", snap.source.as_str());
    write_under_home(
        &roots.config_home,
        &dir.join(&name),
        alacritty_colors(snap).as_bytes(),
    )?;

    let config = dir.join("alacritty.toml");
    let existing = read_under_home(&roots.config_home, &config)?;
    let mut document: toml_edit::DocumentMut = if existing.trim().is_empty() {
        toml_edit::DocumentMut::new()
    } else {
        existing
            .parse()
            .map_err(|error| ThemingError::Invalid(format!("parse alacritty.toml: {error}")))?
    };
    let general = document.entry("general").or_insert_with(toml_edit::table);
    let general_table = general
        .as_table_mut()
        .ok_or_else(|| ThemingError::Invalid("alacritty [general] is not a table".to_string()))?;
    let import = general_table.entry("import").or_insert_with(|| {
        toml_edit::Item::Value(toml_edit::Value::Array(toml_edit::Array::new()))
    });
    let array = import.as_array_mut().ok_or_else(|| {
        ThemingError::Invalid("alacritty general.import is not an array".to_string())
    })?;
    let present = array
        .iter()
        .any(|value| value.as_str().is_some_and(|value| value == name));
    if !present {
        array.push(name.clone());
    }
    let rendered = document.to_string();
    write_under_home(&roots.config_home, &config, rendered.as_bytes())?;
    Ok(Applied::Wrote(format!("alacritty.toml imports {name}")))
}

/// Derived terminal accents shared by the terminal writers.
pub(super) struct TerminalAccents {
    pub(super) selected: String,
    pub(super) magenta: String,
    pub(super) cyan: String,
    pub(super) dim: String,
}

fn terminal_accents(snap: &ThemeSnapshot) -> TerminalAccents {
    let c = &snap.colors;
    TerminalAccents {
        selected: mix(&c.primary, &c.background, 0.6),
        magenta: mix(&c.primary, &c.error, 0.5),
        cyan: mix(&c.primary, &c.success, 0.5),
        dim: mix(&c.background, &c.foreground, 0.3),
    }
}

/// Terminal ANSI normal + bright palette derived from the snapshot.
pub(super) fn ansi_palette(snap: &ThemeSnapshot) -> ([String; 8], [String; 8]) {
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let normal = [
        c.background.clone(),
        c.error.clone(),
        c.success.clone(),
        c.warning.clone(),
        c.primary.clone(),
        accents.magenta,
        accents.cyan,
        c.foreground.clone(),
    ];
    let bright = [
        accents.dim,
        normal[1].clone(),
        normal[2].clone(),
        normal[3].clone(),
        normal[4].clone(),
        normal[5].clone(),
        normal[6].clone(),
        normal[7].clone(),
    ];
    (normal, bright)
}

fn alacritty_colors(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let mut lines = vec![MARKER.to_string()];
    if font_enabled(snap) {
        let point = font_point(snap.fonts.scale);
        lines.push(String::new());
        lines.push("[font]".to_string());
        lines.push(format!("size = {point}.0"));
        lines.push(String::new());
        lines.push("[font.normal]".to_string());
        lines.push(format!("family = '{}'", snap.fonts.ui));
    }
    lines.extend([
        String::new(),
        "[colors.primary]".to_string(),
        format!("background = '{}'", c.background),
        format!("foreground = '{}'", c.foreground),
        String::new(),
        "[colors.cursor]".to_string(),
        format!("text = '{}'", c.background),
        format!("cursor = '{}'", c.primary),
        String::new(),
        "[colors.selection]".to_string(),
        format!("text = '{}'", c.foreground),
        format!("background = '{}'", accents.selected),
        String::new(),
    ]);
    let normal = [
        ("black", c.background.as_str()),
        ("red", c.error.as_str()),
        ("green", c.success.as_str()),
        ("yellow", c.warning.as_str()),
        ("blue", c.primary.as_str()),
        ("magenta", accents.magenta.as_str()),
        ("cyan", accents.cyan.as_str()),
        ("white", c.foreground.as_str()),
    ];
    lines.push("[colors.normal]".to_string());
    for (name, value) in normal {
        lines.push(format!("{name} = '{value}'"));
    }
    lines.push(String::new());
    lines.push("[colors.bright]".to_string());
    for (name, value) in normal {
        let value = if name == "black" {
            accents.dim.as_str()
        } else {
            value
        };
        lines.push(format!("{name} = '{value}'"));
    }
    // sctk-adwaita's Wayland CSD header bar only offers the Adwaita
    // light/dark variants; pin the variant to the snapshot mode so the top
    // bar never follows a stale or missing settings portal.
    let variant = if snap.dark { "Dark" } else { "Light" };
    lines.push(String::new());
    lines.push("[window]".to_string());
    lines.push(format!("decorations_theme_variant = '{variant}'"));
    format!("{}\n", lines.join("\n"))
}

/// Kitty: colors in our own file + an uncommented exact `include` line.
fn kitty(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("kitty");
    mkdir_under_home(&roots.config_home, &dir)?;
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let mut lines = vec![
        MARKER.to_string(),
        format!("background {}", c.background),
        format!("foreground {}", c.foreground),
        format!("cursor {}", c.primary),
        format!("selection_background {}", accents.selected),
        format!("selection_foreground {}", c.foreground),
    ];
    if font_enabled(snap) {
        lines.push(format!("font_family {}", snap.fonts.ui));
        lines.push(format!("font_size {}", font_point(snap.fonts.scale)));
    }
    let normal = [
        c.background.as_str(),
        c.error.as_str(),
        c.success.as_str(),
        c.warning.as_str(),
        c.primary.as_str(),
        accents.magenta.as_str(),
        accents.cyan.as_str(),
        c.foreground.as_str(),
    ];
    for (index, value) in normal.iter().enumerate() {
        lines.push(format!("color{index} {value}"));
    }
    for (index, value) in normal.iter().enumerate() {
        let value = if index == 0 {
            accents.dim.as_str()
        } else {
            *value
        };
        lines.push(format!("color{} {value}", index + 8));
    }
    lines.push(format!("active_border_color {}", c.primary));
    lines.push(format!("inactive_border_color {}", c.outline));
    let colors = format!("{}\n", lines.join("\n"));
    let theme_name = "desktop-settings-theme.conf";
    let changed = write_under_home(&roots.config_home, &dir.join(theme_name), colors.as_bytes())?;
    let conf = dir.join("kitty.conf");
    let existing = read_under_home(&roots.config_home, &conf)?;
    let include_line = format!("include {theme_name}");
    let included = existing.lines().any(|line| {
        let line = line.trim();
        !line.starts_with('#') && !line.starts_with(';') && line == include_line
    });
    if included {
        if changed {
            return Ok(Applied::Wrote(
                "kitty: theme updated; include already present".to_string(),
            ));
        }
        return Ok(Applied::Kept(
            "kitty.conf already includes desktop-settings-theme.conf".to_string(),
        ));
    }
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(&include_line);
    updated.push('\n');
    write_under_home(&roots.config_home, &conf, updated.as_bytes())?;
    Ok(Applied::Wrote(
        "kitty: desktop-settings-theme.conf written + included".to_string(),
    ))
}

/// WezTerm: write a complete config only when no user config exists yet;
/// any foreign config (WEZTERM_CONFIG_FILE, XDG config, legacy host config,
/// or `~/.wezterm.lua`) stays untouched.
fn wezterm(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    const LUA_MARKER: &str = "-- Written by desktop-settings (uniform theming)";
    let default_path = roots.config_home.join("wezterm/wezterm.lua");
    if let Some(env_path) = roots
        .wezterm_config_file
        .as_ref()
        .filter(|path| !path.as_os_str().is_empty())
    {
        return Ok(Applied::Kept(format!(
            "existing WezTerm config preserved: {}",
            env_path.display()
        )));
    }
    let legacy_path = roots.home.join(".config/wezterm/wezterm.lua");
    if legacy_path != default_path && std::fs::symlink_metadata(&legacy_path).is_ok() {
        return Ok(Applied::Kept(format!(
            "existing WezTerm config preserved: {}",
            legacy_path.display()
        )));
    }
    let root_config = roots.home.join(".wezterm.lua");
    if std::fs::symlink_metadata(&root_config).is_ok() {
        return Ok(Applied::Kept(
            "existing ~/.wezterm.lua preserved".to_string(),
        ));
    }
    let existing = read_under_home(&roots.config_home, &default_path)?;
    let exists = std::fs::symlink_metadata(&default_path).is_ok();
    if exists && !existing.contains(LUA_MARKER) {
        return Ok(Applied::Kept(format!(
            "existing WezTerm config preserved: {}",
            default_path.display()
        )));
    }
    let content = wezterm_lua(snap, LUA_MARKER);
    write_under_home(&roots.config_home, &default_path, content.as_bytes())?;
    Ok(Applied::Wrote("wezterm.lua: colors written".to_string()))
}

pub(super) fn escape_lua_single(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ctrl if ctrl.is_control() => out.push_str(&format!("\\{:03}", u32::from(ctrl))),
            normal => out.push(normal),
        }
    }
    out
}

fn wezterm_lua(snap: &ThemeSnapshot, marker: &str) -> String {
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let (normal, bright) = ansi_palette(snap);
    let lua = escape_lua_single;
    let mut lines = vec![
        marker.to_string(),
        "local wezterm = require 'wezterm'".to_string(),
        "return {".to_string(),
    ];
    if font_enabled(snap) {
        lines.push(format!("  font = wezterm.font('{}'),", lua(&snap.fonts.ui)));
        lines.push(format!("  font_size = {}.0,", font_point(snap.fonts.scale)));
    }
    lines.extend([
        "  colors = {".to_string(),
        format!("    background = '{}',", lua(&c.background)),
        format!("    foreground = '{}',", lua(&c.foreground)),
        format!("    cursor_bg = '{}',", lua(&c.primary)),
        format!("    cursor_fg = '{}',", lua(&c.background)),
        format!("    cursor_border = '{}',", lua(&c.primary)),
        format!("    selection_bg = '{}',", lua(&accents.selected)),
        format!("    selection_fg = '{}',", lua(&c.foreground)),
        format!("    scrollbar_thumb = '{}',", lua(&accents.dim)),
        format!("    split = '{}',", lua(&c.outline)),
        "    ansi = {".to_string(),
    ]);
    for color in &normal {
        lines.push(format!("      '{}',", lua(color)));
    }
    lines.push("    },".to_string());
    lines.push("    brights = {".to_string());
    for color in &bright {
        lines.push(format!("      '{}',", lua(color)));
    }
    lines.push("    },".to_string());
    lines.push("  },".to_string());
    lines.push("}".to_string());
    format!("{}\n", lines.join("\n"))
}

/// Ghostty: marked block in `<config>/ghostty/config`.
fn ghostty(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("ghostty");
    mkdir_under_home(&roots.config_home, &dir)?;
    let path = dir.join("config");
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let mut lines = vec![
        format!("background = {}", c.background),
        format!("foreground = {}", c.foreground),
        format!("cursor-color = {}", c.primary),
        format!("selection-background = {}", accents.selected),
        format!("palette = 0={}", c.background),
        format!("palette = 1={}", c.error),
        format!("palette = 2={}", c.success),
        format!("palette = 3={}", c.warning),
        format!("palette = 4={}", c.primary),
        format!("palette = 7={}", c.foreground),
    ];
    if font_enabled(snap) {
        lines.push(format!("font-family = \"{}\"", snap.fonts.ui));
        lines.push(format!("font-size = {}", font_point(snap.fonts.scale)));
    }
    let body = format!("{}\n", lines.join("\n"));
    let existing = read_under_home(&roots.config_home, &path)?;
    let merged = replace_block(&existing, BEGIN, END, &body);
    write_under_home(&roots.config_home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "ghostty config: desktop-settings-theme block written".to_string(),
    ))
}

/// foot: replace the `[colors]` section only when absent or marker-owned.
fn foot(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("foot");
    mkdir_under_home(&roots.config_home, &dir)?;
    let path = dir.join("foot.ini");
    let existing = read_under_home(&roots.config_home, &path)?;
    if let Some(body) = section_bodies(&existing).get("colors")
        && !body.contains(MARKER)
    {
        return Ok(Applied::Kept(
            "custom foot [colors] preserved (no marker)".to_string(),
        ));
    }
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let selected = no_hash(&accents.selected);
    let dim = no_hash(&accents.dim);
    let lines = [
        MARKER.to_string(),
        format!("background={}", no_hash(&c.background)),
        format!("foreground={}", no_hash(&c.foreground)),
        format!("cursor={}", no_hash(&c.primary)),
        format!("selection-foreground={}", no_hash(&c.foreground)),
        format!("selection-background={selected}"),
        format!("regular0={}", no_hash(&c.background)),
        format!("regular1={}", no_hash(&c.error)),
        format!("regular2={}", no_hash(&c.success)),
        format!("regular3={}", no_hash(&c.warning)),
        format!("regular4={}", no_hash(&c.primary)),
        format!("regular7={}", no_hash(&c.foreground)),
        format!("bright0={dim}"),
        format!("bright7={}", no_hash(&c.foreground)),
    ];
    let body = format!("{}\n", lines.join("\n"));
    let mut merged = replace_ini_section(&existing, "colors", &body);
    if font_enabled(snap) {
        let font = format!("{}:size={}", snap.fonts.ui, font_point(snap.fonts.scale));
        merged = merge_foot_main_font(&merged, &font);
    }
    write_under_home(&roots.config_home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "foot.ini: [colors] section + font written".to_string(),
    ))
}

/// Merge `[main] font=` in foot.ini. Foot's FontConfig syntax contains `=`
/// (`Family:size=14`), so it cannot pass the stricter generic INI validator.
fn merge_foot_main_font(existing: &str, value: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut in_main = false;
    let mut main_seen = false;
    let mut replaced = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_main && !replaced {
                out.push(format!("font={value}"));
                replaced = true;
            }
            in_main = trimmed == "[main]";
            if in_main {
                main_seen = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_main
            && !replaced
            && let Some(rest) = line.trim_start().strip_prefix("font")
            && rest.trim_start().starts_with('=')
        {
            out.push(format!("font={value}"));
            replaced = true;
            continue;
        }
        out.push(line.to_string());
    }
    if in_main && !replaced {
        out.push(format!("font={value}"));
        replaced = true;
    }
    if !replaced && !main_seen {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push("[main]".to_string());
        out.push(format!("font={value}"));
    }
    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// cava: replace the `[color]` section only when absent or marker-owned.
fn cava(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("cava");
    mkdir_under_home(&roots.config_home, &dir)?;
    let path = dir.join("config");
    let existing = read_under_home(&roots.config_home, &path)?;
    if let Some(body) = section_bodies(&existing).get("color")
        && !body.contains(MARKER)
    {
        return Ok(Applied::Kept(
            "custom cava [color] preserved (no marker)".to_string(),
        ));
    }
    let c = &snap.colors;
    let lines = [
        MARKER.to_string(),
        format!("foreground='{}'", no_hash(&c.foreground)),
        format!("background='{}'", no_hash(&c.background)),
        format!("gradient_color_1='{}'", no_hash(&c.primary)),
        format!("gradient_color_2='{}'", no_hash(&c.secondary)),
    ];
    let body = format!("{}\n", lines.join("\n"));
    let merged = replace_ini_section(&existing, "color", &body);
    write_under_home(&roots.config_home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote("cava: [color] section written".to_string()))
}

/// Collect INI section bodies (header → concatenated content).
fn section_bodies(existing: &str) -> std::collections::HashMap<String, String> {
    let mut map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut current: Option<String> = None;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let name = trimmed.trim_matches(['[', ']']).to_string();
            current = Some(name.clone());
            map.entry(name).or_default();
            continue;
        }
        if let Some(name) = &current
            && let Some(entry) = map.get_mut(name)
        {
            entry.push_str(line);
            entry.push('\n');
        }
    }
    map
}

/// galculator paints its display from its OWN config (`display_bkg_color`
/// etc.) — the shell theme never reaches it. Merge the five display colors
/// from the palette; everything else in the file is preserved.
fn galculator(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("galculator");
    mkdir_under_home(&roots.config_home, &dir)?;
    let path = dir.join("galculator.conf");
    let existing = read_under_home(&roots.config_home, &path)?;
    let c = &snap.colors;
    let (bg, fg) = (c.background.as_str(), c.foreground.as_str());
    let mut updates: Vec<(&str, String)> = vec![
        ("display_bkg_color", format!("\"{bg}\"")),
        ("display_result_color", format!("\"{fg}\"")),
        ("display_stack_color", format!("\"{}\"", mix(fg, bg, 0.65))),
        ("display_module_active_color", format!("\"{}\"", c.primary)),
        (
            "display_module_inactive_color",
            format!("\"{}\"", mix(fg, bg, 0.45)),
        ),
    ];
    if font_enabled(snap) {
        let font = format!("\"{} {}\"", snap.fonts.ui, font_point(snap.fonts.scale));
        for key in [
            "display_result_font",
            "display_stack_font",
            "display_module_font",
            "button_font",
        ] {
            updates.push((key, font.clone()));
        }
    }
    let refs: Vec<(&str, &str)> = updates
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let merged = merge_ini(&existing, "general", &refs)?;
    write_under_home(&roots.config_home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "galculator display colors + fonts from Ashell palette".to_string(),
    ))
}

/// Wayle shell: merge the uniform palette into `config.toml` and switch the
/// active theme provider from matugen to Wayle's own palette table.
fn wayle(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("wayle");
    mkdir_under_home(&roots.config_home, &dir)?;
    let path = dir.join("config.toml");
    let existing = read_under_home(&roots.config_home, &path)?;
    let mut document: toml_edit::DocumentMut = if existing.trim().is_empty() {
        toml_edit::DocumentMut::new()
    } else {
        existing
            .parse()
            .map_err(|error| ThemingError::Invalid(format!("parse wayle config.toml: {error}")))?
    };
    let styling = document.entry("styling").or_insert_with(toml_edit::table);
    let styling = styling
        .as_table_mut()
        .ok_or_else(|| ThemingError::Invalid("wayle [styling] is not a table".to_string()))?;
    styling["theme-provider"] = toml_edit::Item::Value(toml_edit::Value::from("wayle"));
    let palette = styling.entry("palette").or_insert_with(toml_edit::table);
    let palette = palette.as_table_mut().ok_or_else(|| {
        ThemingError::Invalid("wayle [styling.palette] is not a table".to_string())
    })?;
    let c = &snap.colors;
    let entries = [
        ("bg", c.background.clone()),
        ("surface", c.surface.clone()),
        ("elevated", mix(&c.surface, &c.foreground, 0.08)),
        ("fg", c.foreground.clone()),
        ("fg-muted", c.muted.clone()),
        ("primary", c.primary.clone()),
        ("red", c.error.clone()),
        ("yellow", c.warning.clone()),
        ("green", c.success.clone()),
        ("blue", c.secondary.clone()),
    ];
    for (key, value) in entries {
        palette[key] = toml_edit::Item::Value(toml_edit::Value::from(value));
    }
    let rendered = document.to_string();
    let changed = write_under_home(&roots.config_home, &path, rendered.as_bytes())?;
    let detail = if changed {
        "wayle config.toml palette + theme-provider written".to_string()
    } else {
        "wayle palette already up to date".to_string()
    };
    if changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}

/// DankMaterialShell: write a custom theme JSON and point settings.json at it.
fn dms(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = roots.config_home.join("DankMaterialShell");
    mkdir_under_home(&roots.config_home, &dir)?;
    let theme_path = dir.join("desktop-settings-ashell.json");
    let theme = dms_theme(snap);
    let theme_text = serde_json::to_string_pretty(&theme)
        .map_err(|error| ThemingError::Invalid(format!("encode DMS theme: {error}")))?;
    let theme_changed = write_under_home(
        &roots.config_home,
        &theme_path,
        format!("{theme_text}\n").as_bytes(),
    )?;
    let settings_path = dir.join("settings.json");
    let existing = read_under_home(&roots.config_home, &settings_path)?;
    let theme_path_text = theme_path
        .to_str()
        .ok_or_else(|| ThemingError::Invalid("DMS theme path is not UTF-8".to_string()))?;
    let merged = merge_json(
        &existing,
        &[
            ("currentThemeName", json!("custom")),
            ("customThemeFile", json!(theme_path_text)),
        ],
    )?;
    let settings_changed = write_under_home(&roots.config_home, &settings_path, merged.as_bytes())?;
    let detail = if theme_changed || settings_changed {
        "DankMaterialShell custom theme + settings.json written".to_string()
    } else {
        "DankMaterialShell theme already up to date".to_string()
    };
    if theme_changed || settings_changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}

fn dms_variant(name: &str, c: &super::ThemeColors) -> serde_json::Value {
    let surface_variant = mix(&c.surface, &c.background, 0.35);
    let surface_container = mix(&c.background, &c.surface, 0.55);
    let surface_container_high = mix(&c.background, &c.surface, 0.75);
    json!({
        "name": name,
        "primary": c.primary,
        "primaryText": contrast_on(&c.primary),
        "primaryContainer": mix(&c.primary, &c.background, 0.4),
        "secondary": c.secondary,
        "surface": c.surface,
        "surfaceText": c.foreground,
        "surfaceVariant": surface_variant,
        "surfaceVariantText": c.foreground,
        "surfaceTint": c.primary,
        "background": c.background,
        "backgroundText": c.foreground,
        "outline": c.outline,
        "surfaceContainer": surface_container,
        "surfaceContainerHigh": surface_container_high,
        "surfaceContainerHighest": c.surface,
        "error": c.error,
        "warning": c.warning,
        "info": c.secondary,
        "matugen_type": "scheme-tonal-spot"
    })
}

fn dms_theme(snap: &ThemeSnapshot) -> serde_json::Value {
    let c = &snap.colors;
    json!({
        "dark": dms_variant("desktop-settings-ashell-dark", c),
        "light": dms_variant("desktop-settings-ashell-light", c)
    })
}

/// Electron: keep Chromium on GTK4 so the GTK layers drive its colors.
/// Electron: keep Chromium on GTK4 so the GTK layers drive its colors.
/// Also covers the flatpak Logseq app when its config directory exists.
fn electron(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let mut paths = vec![(
        roots.config_home.clone(),
        roots.config_home.join("electron-flags.conf"),
    )];
    if roots.home.join(".var/app/com.logseq.Logseq").is_dir() {
        paths.push((
            roots.home.clone(),
            roots
                .home
                .join(".var/app/com.logseq.Logseq/config/electron-flags.conf"),
        ));
    }
    let mut wrote = false;
    let mut notes = Vec::new();
    let count = paths.len();
    for (root, path) in &paths {
        let existing = read_under_home(root, path)?;
        if existing
            .lines()
            .any(|line| line.trim() == "--gtk-version=4")
        {
            continue;
        }
        let mut text = existing;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{MARKER}\n--gtk-version=4\n"));
        write_under_home(root, path, text.as_bytes())?;
        wrote = true;
    }
    if count > 1 {
        notes.push("electron-flags.conf: --gtk-version=4 (+ Logseq flatpak)".to_string());
    } else {
        notes.push("electron-flags.conf: --gtk-version=4".to_string());
    }
    match super::logseq::write(roots, snap)? {
        super::logseq::Outcome::Wrote(note) => {
            wrote = true;
            notes.push(note);
        }
        super::logseq::Outcome::Kept(note) => notes.push(note),
        super::logseq::Outcome::Absent => {}
    }
    if wrote {
        Ok(Applied::Wrote(notes.join("; ")))
    } else {
        Ok(Applied::Kept(format!(
            "{} already requests GTK4",
            notes.join("; ")
        )))
    }
}

// -- OBS Studio ------------------------------------------------------------

const OBS_THEME_ID: &str = "com.desktop-settings.ashell";

/// OBS Studio: marker-owned `.ovt` variant extending the bundled Yami base,
/// selected through `user.ini` `[Appearance] Theme=<id>`.
pub(super) fn obs(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let obs_dir = roots.config_home.join("obs-studio");
    if !obs_dir.is_dir() {
        return Ok(Applied::Kept(
            "OBS Studio config dir absent; skipped".to_string(),
        ));
    }
    let themes_dir = obs_dir.join("themes");
    mkdir_under_home(&roots.config_home, &themes_dir)?;
    let theme_path = themes_dir.join("desktop-settings.ovt");
    let existing_theme = read_under_home(&roots.config_home, &theme_path)?;
    if std::fs::symlink_metadata(&theme_path).is_ok() && !existing_theme.contains(CSS_MARKER) {
        return Ok(Applied::Kept(
            "foreign OBS theme file preserved (no marker)".to_string(),
        ));
    }
    write_under_home(&roots.config_home, &theme_path, obs_theme(snap).as_bytes())?;
    let ini_path = obs_dir.join("user.ini");
    let existing_ini = read_under_home(&roots.config_home, &ini_path)?;
    let merged = merge_ini(&existing_ini, "Appearance", &[("Theme", OBS_THEME_ID)])?;
    write_under_home(&roots.config_home, &ini_path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "OBS Studio theme variant + user.ini [Appearance] Theme".to_string(),
    ))
}

fn obs_theme(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let bg = c.background.as_str();
    let fg = c.foreground.as_str();
    let primary = c.primary.as_str();
    let mut vars: Vec<(String, String)> = vec![
        ("--bg_window".to_string(), bg.to_string()),
        ("--bg_base".to_string(), c.surface.clone()),
        ("--bg_preview".to_string(), mix(bg, fg, 0.04)),
        ("--primary".to_string(), primary.to_string()),
        ("--primary_light".to_string(), mix(primary, fg, 0.20)),
        ("--primary_lighter".to_string(), mix(primary, fg, 0.35)),
        ("--primary_dark".to_string(), mix(primary, bg, 0.20)),
        ("--primary_darker".to_string(), mix(primary, bg, 0.35)),
        ("--text".to_string(), fg.to_string()),
        ("--text_light".to_string(), fg.to_string()),
        ("--text_muted".to_string(), c.muted.clone()),
        ("--text_disabled".to_string(), c.muted.clone()),
        ("--text_inactive".to_string(), fg.to_string()),
        ("--border_color".to_string(), c.outline.clone()),
        ("--grey1".to_string(), mix(bg, fg, 0.55)),
        ("--grey2".to_string(), mix(bg, fg, 0.45)),
        ("--grey3".to_string(), mix(bg, fg, 0.36)),
        ("--grey4".to_string(), mix(bg, fg, 0.27)),
        ("--grey5".to_string(), mix(bg, fg, 0.20)),
        ("--grey6".to_string(), c.surface.clone()),
        ("--grey7".to_string(), bg.to_string()),
        ("--grey8".to_string(), mix(bg, "#000000", 0.25)),
    ];
    let families = [
        ("blue", primary.to_string()),
        ("red", c.error.clone()),
        ("green", c.success.clone()),
        ("yellow", c.warning.clone()),
        ("pink", mix(primary, &c.error, 0.5)),
        ("teal", mix(primary, &c.success, 0.5)),
        ("purple", mix(primary, &c.error, 0.75)),
    ];
    for (name, base) in families {
        for step in 1..=6_u8 {
            #[allow(clippy::cast_precision_loss)] // 0..=5 shade index
            let weight = f64::from(step - 1) * 0.12;
            vars.push((format!("--{name}{step}"), mix(&base, bg, weight)));
        }
    }
    let dark = if snap.dark { "true" } else { "false" };
    let mut lines = vec![
        CSS_MARKER.to_string(),
        String::new(),
        "@OBSThemeMeta {".to_string(),
        format!("    name: 'desktop-settings ({})';", snap.source.as_str()),
        format!("    id: '{OBS_THEME_ID}';"),
        "    extends: 'com.obsproject.Yami';".to_string(),
        "    author: 'desktop-settings';".to_string(),
        format!("    dark: '{dark}';"),
        "}".to_string(),
        String::new(),
        "@OBSThemeVars {".to_string(),
    ];
    for (name, value) in vars {
        lines.push(format!("    {name}: {value};"));
    }
    lines.push("}".to_string());
    format!("{}\n", lines.join("\n"))
}

/// Hex without the leading `#` (foot/cava color syntax).
fn no_hash(hex: &str) -> String {
    without_alpha(hex).trim_start_matches('#').to_string()
}

// -- Flatpak-specific application configs ----------------------------------

/// Per-app Flatpak configs for apps that do not inherit host GTK/Qt settings.
pub(super) fn apply_flatpak_apps(
    roots: &ThemeRoots,
    snap: &ThemeSnapshot,
) -> Result<Vec<String>, ThemingError> {
    let mut notes = Vec::new();
    for result in [
        localsend(roots, snap),
        organic_maps(roots, snap),
        rclone_manager(roots, snap),
    ] {
        if let Some(note) = result? {
            notes.push(note);
        }
    }
    Ok(notes)
}

fn localsend(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Option<String>, ThemingError> {
    let mode = if snap.dark { "dark" } else { "light" };
    let custom = without_alpha(&snap.colors.primary);
    let custom = custom.trim_start_matches('#').to_ascii_lowercase();
    let updates = [
        ("flutter.ls_theme", json!(mode)),
        ("flutter.ls_color", json!("custom")),
        ("flutter.ls_custom_color", json!(custom)),
    ];
    let mut notes = Vec::new();
    let flatpak_app = roots.home.join(".var/app/org.localsend.localsend_app");
    let flatpak_installed = flatpak_app.is_dir()
        || roots
            .data_home
            .join("flatpak/app/org.localsend.localsend_app")
            .is_dir()
        || Path::new("/var/lib/flatpak/app/org.localsend.localsend_app").is_dir();
    if flatpak_installed {
        let dir = flatpak_app.join("data/org.localsend.localsend_app");
        mkdir_under_home(&roots.home, &dir)?;
        let path = dir.join("shared_preferences.json");
        let existing = read_under_home(&roots.home, &path)?;
        let merged = merge_json(&existing, &updates)?;
        write_under_home(&roots.home, &path, merged.as_bytes())?;
        notes.push("LocalSend flatpak shared_preferences.json".to_string());
    }
    let native_dir = roots.data_home.join("org.localsend.localsend_app");
    if native_dir.is_dir() {
        let path = native_dir.join("shared_preferences.json");
        let existing = read_under_home(&roots.data_home, &path)?;
        let merged = merge_json(&existing, &updates)?;
        write_under_home(&roots.data_home, &path, merged.as_bytes())?;
        notes.push("LocalSend shared_preferences.json".to_string());
    }
    Ok((!notes.is_empty()).then(|| notes.join(", ")))
}

fn organic_maps(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Option<String>, ThemingError> {
    let night_mode = if snap.dark { "1" } else { "0" };
    let mut notes = Vec::new();
    let flatpak_app = roots.home.join(".var/app/app.organicmaps.desktop");
    if flatpak_app.is_dir() {
        let dir = flatpak_app.join("config/OrganicMaps");
        mkdir_under_home(&roots.home, &dir)?;
        let path = dir.join("settings.ini");
        let existing = read_under_home(&roots.home, &path)?;
        let merged = merge_key_value(&existing, "NightMode", night_mode);
        write_under_home(&roots.home, &path, merged.as_bytes())?;
        notes.push("Organic Maps flatpak settings.ini".to_string());
    }
    let native_dir = roots.config_home.join("OrganicMaps");
    if native_dir.is_dir() {
        let path = native_dir.join("settings.ini");
        let existing = read_under_home(&roots.config_home, &path)?;
        let merged = merge_key_value(&existing, "NightMode", night_mode);
        write_under_home(&roots.config_home, &path, merged.as_bytes())?;
        notes.push("Organic Maps settings.ini".to_string());
    }
    Ok((!notes.is_empty()).then(|| notes.join(", ")))
}

fn rclone_manager(
    roots: &ThemeRoots,
    snap: &ThemeSnapshot,
) -> Result<Option<String>, ThemingError> {
    let mode = if snap.dark { "dark" } else { "light" };
    let updates = [("runtime", json!({ "theme": mode }))];
    let mut notes = Vec::new();
    let flatpak_app = roots
        .home
        .join(".var/app/io.github.zarestia_dev.rclone-manager");
    if flatpak_app.is_dir() {
        let dir = flatpak_app.join("data/com.rclone.manager");
        mkdir_under_home(&roots.home, &dir)?;
        let path = dir.join("settings.json");
        let existing = read_under_home(&roots.home, &path)?;
        let merged = merge_json(&existing, &updates)?;
        write_under_home(&roots.home, &path, merged.as_bytes())?;
        notes.push("Rclone Manager flatpak settings.json".to_string());
    }
    let native_dir = roots.data_home.join("com.rclone.manager");
    if native_dir.is_dir() {
        let path = native_dir.join("settings.json");
        let existing = read_under_home(&roots.data_home, &path)?;
        let merged = merge_json(&existing, &updates)?;
        write_under_home(&roots.data_home, &path, merged.as_bytes())?;
        notes.push("Rclone Manager settings.json".to_string());
    }
    Ok((!notes.is_empty()).then(|| notes.join(", ")))
}

fn merge_key_value(existing: &str, key: &str, value: &str) -> String {
    let mut out = Vec::new();
    let mut matched = false;
    for line in existing.lines() {
        if let Some((current, _)) = line.split_once('=')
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
    if !matched {
        out.push(format!("{key}={value}"));
    }
    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}
