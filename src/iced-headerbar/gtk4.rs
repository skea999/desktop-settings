//! Pure Rust GTK4 appearance reader.
//!
//! Reads `${config_home}/gtk-4.0/settings.ini` and
//! `${config_home}/gtk-4.0/gtk.css` with bounded, no-follow, nonblocking
//! regular-file reads. No GTK or C bindings are used.

use std::collections::BTreeMap;
use std::os::fd::OwnedFd;
use std::path::{Component, Path};

use rustix::fs::{FileType, Mode, OFlags, fstat, open, openat};
use rustix::io::Errno;

use crate::layout::WindowButtonLayout;

/// Maximum bytes accepted from each GTK4 configuration file.
const MAX_CONFIG_BYTES: usize = 1024 * 1024;

/// Resolution depth cap for `@name` color references.
const MAX_COLOR_REF_DEPTH: usize = 32;

const SETTINGS_DIR: &str = "gtk-4.0";
const SETTINGS_FILE: &str = "settings.ini";
const CSS_FILE: &str = "gtk.css";

/// Six-color palette extracted from GTK4 `@define-color` variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gtk4Colors {
    pub background: String,
    pub foreground: String,
    pub primary: String,
    pub success: String,
    pub warning: String,
    pub error: String,
}

/// GTK4 appearance state read from `settings.ini` and `gtk.css`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gtk4Appearance {
    pub present: bool,
    pub dark: bool,
    pub colors: Option<Gtk4Colors>,
    pub buttons: WindowButtonLayout,
    pub theme_name: Option<String>,
    pub font_name: Option<String>,
}

/// Read GTK4 appearance under `config_home`.
///
/// Missing files are absent. Invalid paths, symlinks, non-regular files,
/// oversized files, and read errors fall back to defaults or `None`.
#[must_use]
pub fn read_gtk4_appearance(config_home: &Path) -> Gtk4Appearance {
    let settings_text = read_config_file(config_home, &[SETTINGS_DIR, SETTINGS_FILE]);
    let css_text = read_config_file(config_home, &[SETTINGS_DIR, CSS_FILE]);
    let present = settings_text.is_some() || css_text.is_some();
    let settings = settings_text
        .as_deref()
        .map(parse_settings_ini)
        .unwrap_or_default();
    let (css_dark, colors) = css_text
        .as_deref()
        .map(parse_gtk_css)
        .unwrap_or((None, None));

    Gtk4Appearance {
        present,
        dark: css_dark.unwrap_or(settings.prefer_dark),
        colors,
        buttons: settings.layout.unwrap_or_default(),
        theme_name: settings.theme_name,
        font_name: settings.font_name,
    }
}

fn read_config_file(config_home: &Path, parts: &[&str]) -> Option<String> {
    let bytes = read_regular_file(config_home, parts)?;
    String::from_utf8(bytes).ok()
}

fn read_regular_file(config_home: &Path, parts: &[&str]) -> Option<Vec<u8>> {
    if !config_home.is_absolute() || parts.is_empty() {
        return None;
    }
    let (file_name, directories) = parts.split_last()?;
    if !valid_component(file_name) {
        return None;
    }
    let mut dir = open_config_root(config_home)?;
    for directory in directories {
        if !valid_component(directory) {
            return None;
        }
        dir = openat(
            &dir,
            *directory,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
    }
    let file = openat(
        &dir,
        *file_name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    let stat = fstat(&file).ok()?;
    if !matches!(FileType::from_raw_mode(stat.st_mode), FileType::RegularFile) {
        return None;
    }
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 8192];
    loop {
        match rustix::io::read(&file, &mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                if bytes.len().saturating_add(count) > MAX_CONFIG_BYTES {
                    return None;
                }
                bytes.extend_from_slice(&buffer[..count]);
            }
            Err(Errno::INTR) => continue,
            Err(_) => return None,
        }
    }
    Some(bytes)
}

fn open_config_root(config_home: &Path) -> Option<OwnedFd> {
    if !config_home.is_absolute() {
        return None;
    }
    let mut names = Vec::new();
    for component in config_home.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                let name = name.to_str()?;
                if !valid_component(name) {
                    return None;
                }
                names.push(name.to_owned());
            }
            _ => return None,
        }
    }
    let mut dir = open(
        "/",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    for name in names {
        dir = openat(
            &dir,
            name.as_str(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
    }
    Some(dir)
}

fn valid_component(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\0'])
}

#[derive(Default)]
struct ParsedSettings {
    layout: Option<WindowButtonLayout>,
    prefer_dark: bool,
    theme_name: Option<String>,
    font_name: Option<String>,
}

fn parse_settings_ini(contents: &str) -> ParsedSettings {
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(contents);
    let mut parsed = ParsedSettings::default();
    let mut in_settings = false;
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_settings = line.len() >= 2 && line[1..line.len() - 1].trim() == "Settings";
            continue;
        }
        if !in_settings {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = clean_ini_value(value);
        match key {
            "gtk-decoration-layout" => {
                parsed.layout = WindowButtonLayout::parse(value);
            }
            "gtk-application-prefer-dark-theme" => {
                parsed.prefer_dark = parse_bool(value).unwrap_or(false);
            }
            "gtk-theme-name" => {
                parsed.theme_name = non_empty(value);
            }
            "gtk-font-name" => {
                parsed.font_name = non_empty(value);
            }
            _ => {}
        }
    }
    parsed
}

fn clean_ini_value(value: &str) -> &str {
    let trimmed = value.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        let double = bytes.first() == Some(&b'"') && bytes.last() == Some(&b'"');
        let single = bytes.first() == Some(&b'\'') && bytes.last() == Some(&b'\'');
        if double || single {
            return trimmed[1..trimmed.len() - 1].trim();
        }
    }
    trimmed
}

fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_gtk_css(css: &str) -> (Option<bool>, Option<Gtk4Colors>) {
    let cleaned = strip_css_comments(css);
    let mut definitions = BTreeMap::new();
    let mut color_scheme = None;
    for statement in cleaned.split(';') {
        let statement = statement.trim();
        if statement.is_empty() {
            continue;
        }
        if let Some((name, value)) = parse_define_color(statement) {
            definitions.insert(name, value);
        }
        if let Some(dark) = parse_color_scheme(statement) {
            color_scheme = Some(dark);
        }
    }
    let colors = build_colors(&definitions);
    (color_scheme, colors)
}

fn strip_css_comments(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("/*") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("*/") {
            output.push(' ');
            rest = &after[end + 2..];
        } else {
            rest = "";
            break;
        }
    }
    output.push_str(rest);
    output
}

fn parse_define_color(statement: &str) -> Option<(String, String)> {
    let (_, rest) = statement.split_once("@define-color")?;
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let rest = rest.trim_start();
    let (name, value) = rest.split_once(char::is_whitespace)?;
    let name = name.trim();
    if name.is_empty() || !name.bytes().all(valid_color_ident) {
        return None;
    }
    let value = value.trim().trim_end_matches('}').trim();
    if value.is_empty() {
        return None;
    }
    Some((name.to_owned(), value.to_owned()))
}

fn valid_color_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

fn parse_color_scheme(statement: &str) -> Option<bool> {
    const KEYWORD: &str = "color-scheme";
    let mut offset = 0;
    let mut found = None;
    while let Some(index) = statement[offset..].find(KEYWORD) {
        let start = offset + index;
        let after_keyword = start + KEYWORD.len();
        let before_is_boundary = statement[..start]
            .chars()
            .next_back()
            .is_none_or(|ch| !(ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_')));
        if before_is_boundary
            && let Some(rest) = statement[after_keyword..].trim_start().strip_prefix(':')
        {
            let value = rest.trim_start();
            let token = value
                .split(|ch: char| ch.is_whitespace() || matches!(ch, '}' | '{' | ';'))
                .next()
                .unwrap_or_default();
            if token.eq_ignore_ascii_case("dark") {
                found = Some(true);
            } else if token.eq_ignore_ascii_case("light") {
                found = Some(false);
            }
        }
        offset = after_keyword;
    }
    found
}

fn build_colors(definitions: &BTreeMap<String, String>) -> Option<Gtk4Colors> {
    let background = first_color(
        definitions,
        &["headerbar_bg_color", "window_bg_color", "theme_bg_color"],
    )?;
    let foreground = first_color(
        definitions,
        &["headerbar_fg_color", "window_fg_color", "theme_fg_color"],
    )?;
    let primary = first_color(definitions, &["accent_bg_color", "theme_selected_bg_color"])?;
    let success = first_color(definitions, &["success_color"])?;
    let warning = first_color(definitions, &["warning_color"])?;
    let error = first_color(
        definitions,
        &["destructive_bg_color", "error_bg_color", "error_color"],
    )?;
    Some(Gtk4Colors {
        background,
        foreground,
        primary,
        success,
        warning,
        error,
    })
}

fn first_color(definitions: &BTreeMap<String, String>, names: &[&str]) -> Option<String> {
    for name in names {
        let mut stack = Vec::new();
        if let Some(color) = resolve_color(name, definitions, &mut stack) {
            return Some(color);
        }
    }
    None
}

fn resolve_color(
    name: &str,
    definitions: &BTreeMap<String, String>,
    stack: &mut Vec<String>,
) -> Option<String> {
    if stack.len() >= MAX_COLOR_REF_DEPTH || stack.iter().any(|item| item == name) {
        return None;
    }
    let raw = definitions.get(name)?.trim();
    if let Some(reference) = raw.strip_prefix('@') {
        let reference = reference.trim();
        if reference.is_empty() || !reference.bytes().all(valid_color_ident) {
            return None;
        }
        stack.push(name.to_owned());
        let resolved = resolve_color(reference, definitions, stack);
        stack.pop();
        return resolved;
    }
    normalize_color(raw)
}

fn normalize_color(value: &str) -> Option<String> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let body = match hex.len() {
            3 => {
                let mut expanded = String::with_capacity(6);
                for ch in hex.chars() {
                    expanded.push(ch);
                    expanded.push(ch);
                }
                expanded
            }
            6 | 8 => hex.to_owned(),
            _ => return None,
        };
        return Some(format!("#{}", body.to_ascii_lowercase()));
    }
    parse_rgb_function(value)
}

fn parse_rgb_function(value: &str) -> Option<String> {
    let open = value.find('(')?;
    let name = value[..open].trim();
    let inner = value[open + 1..].strip_suffix(')')?.trim();
    let is_rgba = if name.eq_ignore_ascii_case("rgb") {
        false
    } else if name.eq_ignore_ascii_case("rgba") {
        true
    } else {
        return None;
    };
    let args: Vec<&str> = inner.split(',').map(str::trim).collect();
    if (is_rgba && args.len() != 4) || (!is_rgba && args.len() != 3) {
        return None;
    }
    let red = parse_channel(args[0])?;
    let green = parse_channel(args[1])?;
    let blue = parse_channel(args[2])?;
    if !is_rgba {
        return Some(format!("#{red:02x}{green:02x}{blue:02x}"));
    }
    let alpha = parse_alpha(args[3])?;
    Some(format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}"))
}

fn parse_percent(text: &str) -> Option<f32> {
    let value = text.strip_suffix('%')?.trim().parse::<f32>().ok()?;
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return None;
    }
    Some(value)
}

fn parse_channel(text: &str) -> Option<u8> {
    if let Some(percent) = parse_percent(text) {
        return Some((percent * 2.55).round() as u8);
    }
    let value = text.parse::<f32>().ok()?;
    if !value.is_finite() || !(0.0..=255.0).contains(&value) {
        return None;
    }
    Some(value.round() as u8)
}

fn parse_alpha(text: &str) -> Option<u8> {
    let value = if let Some(percent) = parse_percent(text) {
        percent / 100.0
    } else {
        let value = text.parse::<f32>().ok()?;
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return None;
        }
        value
    };
    Some((value * 255.0).round() as u8)
}
