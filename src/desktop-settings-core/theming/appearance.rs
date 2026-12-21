//! Read COSMIC's standard generated theme and decoration configuration.
//!
//! The COSMIC theming target writes the same user-scoped RON files that
//! COSMIC reads (`com.system76.CosmicTheme.{Dark,Light}/v2/*`,
//! `com.system76.CosmicTheme.Mode/v1/is_dark`). This module reads a small
//! subset back for the desktop-settings GUI's own header bar and palette,
//! alongside COSMIC's standard decoration preference and GTK/KDE button layout.

use std::path::Path;

use super::color::normalize_hex;
use super::write::read_under_home;

const MODE_DIR: &str = "com.system76.CosmicTheme.Mode/v1";
const DARK_DIR: &str = "com.system76.CosmicTheme.Dark/v2";
const LIGHT_DIR: &str = "com.system76.CosmicTheme.Light/v2";
const COMP_DIR: &str = "com.system76.CosmicComp/v1";
/// Maximum RON nesting depth accepted by the appearance reader.
const MAX_RON_DEPTH: usize = 64;
/// Maximum RON values parsed from one appearance file.
const MAX_RON_NODES: usize = 4096;

/// COSMIC palette and radius read from the generated theme files.
#[derive(Debug, Clone, PartialEq)]
pub struct CosmicTheme {
    pub dark: bool,
    pub background: String,
    pub foreground: String,
    pub primary: String,
    pub success: String,
    pub warning: String,
    pub error: String,
    pub corner_radius: Option<f32>,
}

/// COSMIC's standard client/server decoration preference.
///
/// `ClientSide` is the application-specific fallback used by
/// [`read_decoration_preference`] when no valid value is present. COSMIC
/// upstream defaults to `ServerSide`, but this app renders its own header bar
/// for compositors without server-side decorations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DecorationPreference {
    #[default]
    ClientSide,
    ServerSide,
}

/// One standard titlebar/window button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

/// Parsed `gtk-decoration-layout` (standard GNOME/GTK/XDG layout syntax).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowButtonLayout {
    pub left: Vec<WindowButton>,
    pub right: Vec<WindowButton>,
}

impl Default for WindowButtonLayout {
    fn default() -> Self {
        Self {
            left: Vec::new(),
            right: vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ],
        }
    }
}

impl WindowButtonLayout {
    /// Parse a standard `left:right` decoration layout string.
    ///
    /// Unknown tokens (for example `menu` or `icon`) are ignored. Each
    /// recognized button appears at most once across both sides, keeping its
    /// first occurrence, so the result holds at most three buttons. Returns
    /// `None` when no recognized button remains or the separator is invalid.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim().trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let (left_text, right_text) = match trimmed.split_once(':') {
            Some((left, right)) => {
                if left.contains(':') || right.contains(':') {
                    return None;
                }
                (left, right)
            }
            None => ("", trimmed),
        };
        let mut seen = [false; 3];
        let left = parse_layout_buttons(left_text, &mut seen);
        let right = if seen.iter().all(|seen| *seen) {
            Vec::new()
        } else {
            parse_layout_buttons(right_text, &mut seen)
        };
        let layout = Self { left, right };
        if layout.left.is_empty() && layout.right.is_empty() {
            None
        } else {
            Some(layout)
        }
    }

    /// Whether a button appears on either side.
    #[must_use]
    pub fn contains(&self, button: WindowButton) -> bool {
        self.left.contains(&button) || self.right.contains(&button)
    }
}

fn parse_layout_buttons(text: &str, seen: &mut [bool; 3]) -> Vec<WindowButton> {
    let mut buttons = Vec::new();
    for token in text.split(',') {
        if seen.iter().all(|seen| *seen) {
            break;
        }
        let (button, index) = match token.trim() {
            "minimize" => (WindowButton::Minimize, 0),
            "maximize" => (WindowButton::Maximize, 1),
            "close" => (WindowButton::Close, 2),
            _ => continue,
        };
        if !seen[index] {
            seen[index] = true;
            buttons.push(button);
        }
    }
    buttons
}

/// Everything the app needs to style its own client-side header bar.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemAppearance {
    pub cosmic: Option<CosmicTheme>,
    pub decoration: DecorationPreference,
    pub buttons: WindowButtonLayout,
}

/// Read the generated COSMIC theme, decoration preference, and window button
/// layout under `config_home`.
#[must_use]
pub fn read_system_appearance(config_home: &Path) -> SystemAppearance {
    SystemAppearance {
        cosmic: read_cosmic_theme(config_home),
        decoration: read_decoration_preference(config_home),
        buttons: read_window_button_layout(config_home),
    }
}

/// Read COSMIC's generated theme files. Returns `None` when the mode or any
/// required palette file is missing or invalid; callers fall back to the
/// Ashell snapshot or the built-in dark theme.
#[must_use]
pub fn read_cosmic_theme(config_home: &Path) -> Option<CosmicTheme> {
    let cosmic = config_home.join("cosmic");
    let mode = read_file(config_home, &cosmic.join(MODE_DIR).join("is_dark"))?;
    let dark = match mode.trim() {
        "true" => true,
        "false" => false,
        _ => return None,
    };
    let theme_dir = if dark { DARK_DIR } else { LIGHT_DIR };
    let base = cosmic.join(theme_dir);

    let background_value = read_ron(config_home, &base.join("background"))?;
    let background = field_text(&background_value, "base")?;
    let foreground = field_text(&background_value, "on")?;
    let accent = read_ron(config_home, &base.join("accent"))?;
    let primary = field_text(&accent, "base")?;
    let success = field_text(&read_ron(config_home, &base.join("success"))?, "base")?;
    let warning = field_text(&read_ron(config_home, &base.join("warning"))?, "base")?;
    let error = field_text(&read_ron(config_home, &base.join("destructive"))?, "base")?;

    let corner_radius = read_ron(config_home, &base.join("corner_radii"))
        .and_then(|value| value.field("radius_s").and_then(first_number))
        .map(|value| value.round().clamp(0.0, 64.0) as f32);

    Some(CosmicTheme {
        dark,
        background: normalized(&background)?,
        foreground: normalized(&foreground)?,
        primary: normalized(&primary)?,
        success: normalized(&success)?,
        warning: normalized(&warning)?,
        error: normalized(&error)?,
        corner_radius,
    })
}

/// Read `com.system76.CosmicComp/v1/decoration_preference`.
///
/// Missing or invalid files default to [`DecorationPreference::ClientSide`].
/// This is an application-specific fallback for compositors without
/// server-side decorations; COSMIC upstream defaults to `ServerSide`.
#[must_use]
pub fn read_decoration_preference(config_home: &Path) -> DecorationPreference {
    let path = config_home
        .join("cosmic")
        .join(COMP_DIR)
        .join("decoration_preference");
    match read_file(config_home, &path).as_deref().map(str::trim) {
        Some("ServerSide") => DecorationPreference::ServerSide,
        _ => DecorationPreference::ClientSide,
    }
}

/// Read the standard GTK decoration layout from GTK3 then GTK4 settings.
///
/// When both GTK layouts are absent or invalid, fall back to the KDE
/// `[WM]` button layout in `kdeglobals`, then the built-in default.
#[must_use]
pub fn read_window_button_layout(config_home: &Path) -> WindowButtonLayout {
    for dir in ["gtk-3.0", "gtk-4.0"] {
        let path = config_home.join(dir).join("settings.ini");
        let raw = read_ini_value(config_home, &path, "Settings", "gtk-decoration-layout");
        if let Some(layout) = raw.as_deref().and_then(WindowButtonLayout::parse) {
            return layout;
        }
    }
    read_kde_button_layout(config_home).unwrap_or_default()
}

fn read_kde_button_layout(config_home: &Path) -> Option<WindowButtonLayout> {
    let path = config_home.join("kdeglobals");
    let left = read_ini_value(config_home, &path, "WM", "ButtonsOnLeft");
    let right = read_ini_value(config_home, &path, "WM", "ButtonsOnRight");
    if left.is_none() && right.is_none() {
        return None;
    }
    let mut seen = [false; 3];
    let left = match left {
        Some(value) => parse_kde_buttons(&value, &mut seen)?,
        None => Vec::new(),
    };
    let right = match right {
        Some(value) => parse_kde_buttons(&value, &mut seen)?,
        None => Vec::new(),
    };
    if left.is_empty() && right.is_empty() {
        None
    } else {
        Some(WindowButtonLayout { left, right })
    }
}

fn parse_kde_buttons(text: &str, seen: &mut [bool; 3]) -> Option<Vec<WindowButton>> {
    let mut buttons = Vec::new();
    for letter in text.chars() {
        let (button, index) = match letter {
            'I' => (WindowButton::Minimize, 0),
            'A' => (WindowButton::Maximize, 1),
            'X' => (WindowButton::Close, 2),
            _ => return None,
        };
        if !seen[index] {
            seen[index] = true;
            buttons.push(button);
        }
    }
    Some(buttons)
}

fn read_file(config_home: &Path, path: &Path) -> Option<String> {
    read_under_home(config_home, path).ok().and_then(|text| {
        if text.trim().is_empty() {
            None
        } else {
            Some(text)
        }
    })
}

fn read_ini_value(config_home: &Path, path: &Path, section: &str, key: &str) -> Option<String> {
    let text = read_file(config_home, path)?;
    let mut in_section = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            in_section = name == section;
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() == key {
            return Some(value.trim().to_owned());
        }
    }
    None
}

fn read_ron(config_home: &Path, path: &Path) -> Option<RonValue> {
    let text = read_file(config_home, path)?;
    let mut parser = RonParser::new(&text);
    parser.parse_complete()
}

fn field_text(value: &RonValue, name: &str) -> Option<String> {
    match value.field(name)? {
        RonValue::Str(text) | RonValue::Symbol(text) => Some(text.clone()),
        _ => None,
    }
}

fn first_number(value: &RonValue) -> Option<f64> {
    match value {
        RonValue::Number(number) => Some(*number),
        RonValue::Tuple(items) => items.iter().find_map(|item| match item {
            RonValue::Number(number) => Some(*number),
            _ => None,
        }),
        _ => None,
    }
}

fn normalized(value: &str) -> Option<String> {
    normalize_hex(value).ok()
}

#[derive(Debug)]
enum RonValue {
    Str(String),
    Number(f64),
    Symbol(String),
    Struct(Vec<(String, RonValue)>),
    Tuple(Vec<RonValue>),
}

impl RonValue {
    fn field(&self, name: &str) -> Option<&Self> {
        let Self::Struct(fields) = self else {
            return None;
        };
        fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value)
    }
}

struct RonParser<'a> {
    input: &'a [u8],
    pos: usize,
    nodes: usize,
}

impl<'a> RonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            pos: 0,
            nodes: 0,
        }
    }

    fn parse_complete(&mut self) -> Option<RonValue> {
        let value = self.parse_value()?;
        if !self.skip_space() || self.pos != self.input.len() {
            return None;
        }
        Some(value)
    }

    fn parse_value(&mut self) -> Option<RonValue> {
        self.parse_value_at(0)
    }

    fn parse_value_at(&mut self, depth: usize) -> Option<RonValue> {
        if depth > MAX_RON_DEPTH {
            return None;
        }
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > MAX_RON_NODES {
            return None;
        }
        if !self.skip_space() {
            return None;
        }
        match *self.input.get(self.pos)? {
            b'(' => self.parse_group(depth),
            b'"' => self.parse_string().map(RonValue::Str),
            b'-' | b'0'..=b'9' => self.parse_number().map(RonValue::Number),
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let ident = self.parse_ident()?;
                Some(RonValue::Symbol(ident))
            }
            _ => None,
        }
    }

    fn parse_group(&mut self, depth: usize) -> Option<RonValue> {
        self.bump(b'(')?;
        if !self.skip_space() {
            return None;
        }
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Some(RonValue::Struct(Vec::new()));
        }
        let saved = self.pos;
        if let Some(name) = self.parse_ident() {
            if !self.skip_space() {
                return None;
            }
            if self.peek() == Some(b':') {
                self.pos += 1;
                return self.parse_struct(depth, Some(name));
            }
        }
        self.pos = saved;
        self.parse_tuple(depth)
    }

    fn parse_struct(&mut self, depth: usize, first: Option<String>) -> Option<RonValue> {
        let mut fields = Vec::new();
        let mut name = first;
        loop {
            let name = match name.take() {
                Some(name) => name,
                None => {
                    if !self.skip_space() {
                        return None;
                    }
                    if self.peek() == Some(b')') {
                        self.pos += 1;
                        break;
                    }
                    let parsed = self.parse_ident()?;
                    if !self.skip_space() {
                        return None;
                    }
                    self.bump(b':')?;
                    parsed
                }
            };
            let value = self.parse_value_at(depth.saturating_add(1))?;
            fields.push((name, value));
            if !self.skip_space() {
                return None;
            }
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                }
                b')' => {
                    self.pos += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(RonValue::Struct(fields))
    }

    fn parse_tuple(&mut self, depth: usize) -> Option<RonValue> {
        let mut values = Vec::new();
        loop {
            if !self.skip_space() {
                return None;
            }
            if self.peek() == Some(b')') {
                self.pos += 1;
                break;
            }
            values.push(self.parse_value_at(depth.saturating_add(1))?);
            if !self.skip_space() {
                return None;
            }
            match self.peek()? {
                b',' => self.pos += 1,
                b')' => {
                    self.pos += 1;
                    break;
                }
                _ => return None,
            }
        }
        Some(RonValue::Tuple(values))
    }

    fn parse_string(&mut self) -> Option<String> {
        self.bump(b'"')?;
        let mut out = String::new();
        loop {
            let byte = *self.input.get(self.pos)?;
            self.pos += 1;
            match byte {
                b'"' => return Some(out),
                b'\\' => {
                    let escaped = *self.input.get(self.pos)?;
                    self.pos += 1;
                    match escaped {
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'0' => out.push('\0'),
                        b'\\' => out.push('\\'),
                        b'"' => out.push('"'),
                        b'u' => {
                            let end = self.input.get(self.pos..self.pos + 3)?;
                            let hex = std::str::from_utf8(end).ok()?;
                            let code = u32::from_str_radix(hex, 16).ok()?;
                            self.pos += 3;
                            out.push(char::from_u32(code)?);
                        }
                        other => out.push(char::from(other)),
                    }
                }
                byte => out.push(char::from(byte)),
            }
        }
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start = self.pos;
        while let Some(byte) = self.input.get(self.pos) {
            if byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(self.input.get(start..self.pos)?)
            .ok()?
            .parse()
            .ok()
    }

    fn parse_ident(&mut self) -> Option<String> {
        let start = self.pos;
        while let Some(byte) = self.input.get(self.pos) {
            if byte.is_ascii_alphanumeric() || *byte == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(self.input.get(start..self.pos)?)
            .ok()
            .map(str::to_owned)
    }

    /// Skip whitespace and comments. Returns false on an unterminated block
    /// comment.
    fn skip_space(&mut self) -> bool {
        loop {
            while self
                .input
                .get(self.pos)
                .is_some_and(u8::is_ascii_whitespace)
            {
                self.pos += 1;
            }
            if self.input.get(self.pos..self.pos + 2) == Some(b"//") {
                self.pos += 2;
                while self.input.get(self.pos).is_some_and(|byte| *byte != b'\n') {
                    self.pos += 1;
                }
                continue;
            }
            if self.input.get(self.pos..self.pos + 2) == Some(b"/*") {
                self.pos += 2;
                loop {
                    let end = self.input.get(self.pos..self.pos + 2);
                    if end == Some(b"*/") {
                        self.pos += 2;
                        break;
                    }
                    if self.input.get(self.pos).is_none() {
                        return false;
                    }
                    self.pos += 1;
                }
                continue;
            }
            return true;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn bump(&mut self, expected: u8) -> Option<()> {
        if self.peek() == Some(expected) {
            self.pos += 1;
            Some(())
        } else {
            None
        }
    }
}
