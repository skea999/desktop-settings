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
use super::{ThemeSnapshot, ThemingError, ThemingTarget};

/// Route an application target (availability already checked by `apply`).
pub(super) fn write_target(
    target: ThemingTarget,
    home: &Path,
    snap: &ThemeSnapshot,
) -> Result<Applied, ThemingError> {
    match target {
        ThemingTarget::Firefox => firefox(home, snap),
        ThemingTarget::Vscodium => vscodium(home, snap),
        ThemingTarget::Alacritty => alacritty(home, snap),
        ThemingTarget::Kitty => kitty(home, snap),
        ThemingTarget::Ghostty => ghostty(home, snap),
        ThemingTarget::Foot => foot(home, snap),
        ThemingTarget::Wezterm => Ok(Applied::Kept(
            "wezterm.lua has no safe merge point; colors left to the user (see SPEC)".to_string(),
        )),
        ThemingTarget::Cava => cava(home, snap),
        ThemingTarget::Galculator => galculator(home, snap),
        ThemingTarget::Electron => electron(home),
        _ => Err(ThemingError::Invalid(
            "not an application target".to_string(),
        )),
    }
}

// -- Firefox ---------------------------------------------------------------

/// Resolve a profile path from `profiles.ini` strictly inside `base` (the
/// profiles directory, itself under home): absolute paths and `..` escapes
/// are rejected.
fn resolve_profile(base: &Path, rel: &str, is_relative: bool) -> Option<PathBuf> {
    if !is_relative {
        return None;
    }
    let candidate = base.join(rel);
    let mut depth = 0usize;
    for component in candidate.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir | Component::RootDir => {}
            Component::ParentDir | Component::Prefix(_) => return None,
        }
    }
    if depth == 0 {
        return None;
    }
    Some(candidate)
}

/// Firefox profiles from `profiles.ini` (host + flatpak layouts), parsed
/// per section so `Path=`/`IsRelative=` order never matters.
fn firefox_profiles(home: &Path) -> Result<Vec<PathBuf>, ThemingError> {
    let roots = [
        home.join(".mozilla/firefox"),
        home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"),
    ];
    let mut profiles = Vec::new();
    for root in roots {
        let ini = root.join("profiles.ini");
        if !ini.is_file() {
            continue;
        }
        let text = read_under_home(home, &ini)?;
        let mut current_path: Option<String> = None;
        let mut current_relative = true;
        let flush = |path: &mut Option<String>, relative: bool, out: &mut Vec<PathBuf>| {
            if let Some(value) = path.take()
                && let Some(resolved) = resolve_profile(&root, &value, relative)
                && resolved.is_dir()
            {
                out.push(resolved);
            }
        };
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                flush(&mut current_path, current_relative, &mut profiles);
                current_relative = true;
                continue;
            }
            if let Some(value) = line.strip_prefix("Path=") {
                current_path = Some(value.trim().to_string());
            } else if let Some(value) = line.strip_prefix("IsRelative=") {
                current_relative = value.trim() == "1";
            }
        }
        flush(&mut current_path, current_relative, &mut profiles);
    }
    Ok(profiles)
}

fn firefox(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let profiles = firefox_profiles(home)?;
    if profiles.is_empty() {
        return Ok(Applied::Kept("no Firefox profile yet; skipped".to_string()));
    }
    let c = &snap.colors;
    let scheme = if snap.dark { "dark" } else { "light" };
    let on_primary = contrast_on(&c.primary);
    let css_lines = [
        CSS_MARKER.to_string(),
        "/* Uniform Firefox colors from the Ashell palette. */".to_string(),
        format!(":root {{ color-scheme: {scheme}; }}"),
        "@-moz-document url-prefix(\"about:\") {".to_string(),
        format!(
            "  :root {{ --in-content-page-background: {}; --in-content-page-color: {};",
            c.background, c.foreground
        ),
        format!("    --in-content-primary-button-background: {};", c.primary),
        format!("    --in-content-primary-button-text: {on_primary};"),
        format!("    --in-content-box-background: {};", c.surface),
        format!("    --in-content-border-color: {}; }}", c.outline),
        "}".to_string(),
    ];
    let css = format!("{}\n", css_lines.join("\n"));
    let prefs: Vec<(&str, &str)> = vec![
        (
            "toolkit.legacyUserProfileCustomizations.stylesheets",
            "true",
        ),
        ("ui.systemUsesDarkTheme", if snap.dark { "1" } else { "0" }),
        (
            "browser.theme.content-theme",
            if snap.dark { "0" } else { "1" },
        ),
    ];
    let mut touched = 0;
    let mut preserved = 0;
    for profile in &profiles {
        let chrome = profile.join("chrome");
        mkdir_under_home(home, &chrome)?;
        let user_chrome = chrome.join("userChrome.css");
        let existing = read_under_home(home, &user_chrome)?;
        if existing.is_empty() || existing.contains(CSS_MARKER) {
            write_under_home(home, &user_chrome, css.as_bytes())?;
            touched += 1;
        } else {
            preserved += 1;
        }
        let user_js = profile.join("user.js");
        let existing_js = read_under_home(home, &user_js)?;
        let merged = merge_user_prefs(&existing_js, &prefs);
        write_under_home(home, &user_js, merged.as_bytes())?;
    }
    let note = if preserved > 0 {
        format!(", {preserved} custom userChrome.css preserved")
    } else {
        String::new()
    };
    Ok(Applied::Wrote(format!(
        "{touched} Firefox profile(s): chrome/userChrome.css + user.js prefs{note}"
    )))
}

/// Merge our `user_pref` lines into `user.js`, preserving every other pref.
fn merge_user_prefs(existing: &str, updates: &[(&str, &str)]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut matched: Vec<&str> = Vec::new();
    if existing.trim().is_empty() {
        out.push(format!("/* {MARKER} */"));
    } else {
        for line in existing.lines() {
            let mut replaced = false;
            for &(key, value) in updates {
                let needle = format!("user_pref(\"{key}\"");
                if line.contains(&needle) {
                    out.push(format!("user_pref(\"{key}\", {value});"));
                    matched.push(key);
                    replaced = true;
                    break;
                }
            }
            if !replaced {
                out.push(line.to_string());
            }
        }
    }
    for &(key, value) in updates {
        if !matched.contains(&key) {
            out.push(format!("user_pref(\"{key}\", {value});"));
        }
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

// -- VSCodium / VSCode -----------------------------------------------------

fn vscodium(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let (rel, label) = if home.join(".config/VSCodium").is_dir() {
        (".config/VSCodium/User/settings.json", "VSCodium")
    } else {
        (".config/Code/User/settings.json", "VSCode")
    };
    let path = home.join(rel);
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
    let mut color_overrides = serde_json::Value::Object(color_overrides);
    if !snap.dark
        && let Some(map) = color_overrides.as_object_mut()
    {
        map.insert(
            "editorLineNumber.foreground".to_string(),
            json!(mix(&c.foreground, &c.background, 0.5)),
        );
    }
    // Only colorCustomizations + the terminal palette; the user's chosen
    // workbench colorTheme stays untouched.
    let existing = read_under_home(home, &path)?;
    let merged = merge_json(
        &existing,
        &[("workbench.colorCustomizations", color_overrides)],
    )?;
    write_under_home(home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(format!(
        "{label}: workbench.colorCustomizations + terminal palette merged"
    )))
}

// -- Terminals -------------------------------------------------------------

/// Alacritty: write our own generated color file and add its import.
fn alacritty(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = home.join(".config/alacritty");
    mkdir_under_home(home, &dir)?;
    let name = format!("desktop-settings-{}.toml", snap.source.as_str());
    write_under_home(home, &dir.join(&name), alacritty_colors(snap).as_bytes())?;

    let config = dir.join("alacritty.toml");
    let existing = read_under_home(home, &config)?;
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
    write_under_home(home, &config, rendered.as_bytes())?;
    Ok(Applied::Wrote(format!("alacritty.toml imports {name}")))
}

/// Derived terminal accents shared by the terminal writers.
struct TerminalAccents {
    selected: String,
    magenta: String,
    cyan: String,
    dim: String,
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

fn alacritty_colors(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let mut lines = vec![
        MARKER.to_string(),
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
    ];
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
    format!("{}\n", lines.join("\n"))
}

/// Kitty: colors in our own file + an uncommented exact `include` line.
fn kitty(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = home.join(".config/kitty");
    mkdir_under_home(home, &dir)?;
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
    let changed = write_under_home(home, &dir.join(theme_name), colors.as_bytes())?;
    let conf = dir.join("kitty.conf");
    let existing = read_under_home(home, &conf)?;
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
    write_under_home(home, &conf, updated.as_bytes())?;
    Ok(Applied::Wrote(
        "kitty: desktop-settings-theme.conf written + included".to_string(),
    ))
}

/// Ghostty: marked block in `~/.config/ghostty/config`.
fn ghostty(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = home.join(".config/ghostty");
    mkdir_under_home(home, &dir)?;
    let path = dir.join("config");
    let c = &snap.colors;
    let accents = terminal_accents(snap);
    let lines = [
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
    let body = format!("{}\n", lines.join("\n"));
    let existing = read_under_home(home, &path)?;
    let merged = replace_block(&existing, BEGIN, END, &body);
    write_under_home(home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "ghostty config: desktop-settings-theme block written".to_string(),
    ))
}

/// foot: replace the `[colors]` section only when absent or marker-owned.
fn foot(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = home.join(".config/foot");
    mkdir_under_home(home, &dir)?;
    let path = dir.join("foot.ini");
    let existing = read_under_home(home, &path)?;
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
    let merged = replace_ini_section(&existing, "colors", &body);
    write_under_home(home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "foot.ini: [colors] section written".to_string(),
    ))
}

/// cava: replace the `[color]` section only when absent or marker-owned.
fn cava(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = home.join(".config/cava");
    mkdir_under_home(home, &dir)?;
    let path = dir.join("config");
    let existing = read_under_home(home, &path)?;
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
    write_under_home(home, &path, merged.as_bytes())?;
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
fn galculator(home: &Path, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let dir = home.join(".config/galculator");
    mkdir_under_home(home, &dir)?;
    let path = dir.join("galculator.conf");
    let existing = read_under_home(home, &path)?;
    let c = &snap.colors;
    let (bg, fg) = (c.background.as_str(), c.foreground.as_str());
    let updates = [
        ("display_bkg_color", format!("\"{bg}\"")),
        ("display_result_color", format!("\"{fg}\"")),
        ("display_stack_color", format!("\"{}\"", mix(fg, bg, 0.65))),
        ("display_module_active_color", format!("\"{}\"", c.primary)),
        (
            "display_module_inactive_color",
            format!("\"{}\"", mix(fg, bg, 0.45)),
        ),
    ];
    let refs: Vec<(&str, &str)> = updates
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    let merged = merge_ini(&existing, "general", &refs);
    write_under_home(home, &path, merged.as_bytes())?;
    Ok(Applied::Wrote(
        "galculator display colors from Ashell palette".to_string(),
    ))
}

/// Electron: keep Chromium on GTK4 so the GTK layers drive its colors.
fn electron(home: &Path) -> Result<Applied, ThemingError> {
    let path = home.join(".config/electron-flags.conf");
    let existing = read_under_home(home, &path)?;
    if existing
        .lines()
        .any(|line| line.trim() == "--gtk-version=4")
    {
        return Ok(Applied::Kept(
            "electron-flags.conf already requests GTK4".to_string(),
        ));
    }
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{MARKER}\n--gtk-version=4\n"));
    write_under_home(home, &path, text.as_bytes())?;
    Ok(Applied::Wrote(
        "electron-flags.conf: --gtk-version=4 appended".to_string(),
    ))
}

/// Hex without the leading `#` (foot/cava color syntax).
fn no_hash(hex: &str) -> String {
    without_alpha(hex).trim_start_matches('#').to_string()
}
