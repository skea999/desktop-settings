//! Read COSMIC's standard generated theme and decoration configuration.
//!
//! The COSMIC theming target writes the same user-scoped RON files that
//! COSMIC reads (`com.system76.CosmicTheme.{Dark,Light}/v2/*`,
//! `com.system76.CosmicTheme.Mode/v1/is_dark`). This module reads a small
//! subset back for the desktop-settings GUI's own header bar and palette,
//! alongside COSMIC's standard decoration preference and GTK button layout.

use std::path::Path;

use super::color::normalize_hex;
use super::write::read_under_home;

const MODE_DIR: &str = "com.system76.CosmicTheme.Mode/v1";
const DARK_DIR: &str = "com.system76.CosmicTheme.Dark/v2";
const LIGHT_DIR: &str = "com.system76.CosmicTheme.Light/v2";
const COMP_DIR: &str = "com.system76.CosmicComp/v1";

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
    /// Unknown tokens (for example `menu` or `icon`) are ignored. Returns
    /// `None` when no recognized button remains or the separator is invalid.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim().trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let (left_text, right_text) = match trimmed.split_once(':') {
            Some(parts) => parts,
            None => ("", trimmed),
        };
        let parse_side = |text: &str| {
            text.split(',')
                .filter_map(|token| match token.trim() {
                    "minimize" => Some(WindowButton::Minimize),
                    "maximize" => Some(WindowButton::Maximize),
                    "close" => Some(WindowButton::Close),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let layout = Self {
            left: parse_side(left_text),
            right: parse_side(right_text),
        };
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

/// Everything the app needs to style its own client-side header bar.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SystemAppearance {
    pub cosmic: Option<CosmicTheme>,
    pub decoration: DecorationPreference,
    pub buttons: WindowButtonLayout,
}

/// Read the generated COSMIC theme, decoration preference, and GTK button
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
/// Missing/invalid files default to client-side decorations.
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
#[must_use]
pub fn read_window_button_layout(config_home: &Path) -> WindowButtonLayout {
    for dir in ["gtk-3.0", "gtk-4.0"] {
        let path = config_home.join(dir).join("settings.ini");
        if let Some(value) = read_ini_value(config_home, &path, "gtk-decoration-layout")
            && let Some(layout) = WindowButtonLayout::parse(&value)
        {
            return layout;
        }
    }
    WindowButtonLayout::default()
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

fn read_ini_value(config_home: &Path, path: &Path, key: &str) -> Option<String> {
    let text = read_file(config_home, path)?;
    for line in text.lines() {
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
    parser.parse_value()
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
}

impl<'a> RonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            pos: 0,
        }
    }

    fn parse_value(&mut self) -> Option<RonValue> {
        self.skip_space();
        match *self.input.get(self.pos)? {
            b'(' => self.parse_group(),
            b'"' => self.parse_string().map(RonValue::Str),
            b'-' | b'0'..=b'9' => self.parse_number().map(RonValue::Number),
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let ident = self.parse_ident()?;
                Some(RonValue::Symbol(ident))
            }
            _ => None,
        }
    }

    fn parse_group(&mut self) -> Option<RonValue> {
        self.bump(b'(')?;
        self.skip_space();
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Some(RonValue::Struct(Vec::new()));
        }
        let saved = self.pos;
        if let Some(name) = self.parse_ident() {
            self.skip_space();
            if self.peek() == Some(b':') {
                self.pos += 1;
                return self.parse_struct(Some(name));
            }
        }
        self.pos = saved;
        self.parse_tuple()
    }

    fn parse_struct(&mut self, first: Option<String>) -> Option<RonValue> {
        let mut fields = Vec::new();
        let mut name = first;
        loop {
            let name = match name.take() {
                Some(name) => name,
                None => {
                    self.skip_space();
                    if self.peek() == Some(b')') {
                        self.pos += 1;
                        break;
                    }
                    let parsed = self.parse_ident()?;
                    self.skip_space();
                    self.bump(b':')?;
                    parsed
                }
            };
            let value = self.parse_value()?;
            fields.push((name, value));
            self.skip_space();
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

    fn parse_tuple(&mut self) -> Option<RonValue> {
        let mut values = Vec::new();
        loop {
            self.skip_space();
            if self.peek() == Some(b')') {
                self.pos += 1;
                break;
            }
            values.push(self.parse_value()?);
            self.skip_space();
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

    fn skip_space(&mut self) {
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
                while self.input.get(self.pos..self.pos + 2) != Some(b"*/") {
                    if self.pos >= self.input.len() {
                        return;
                    }
                    self.pos += 1;
                }
                self.pos += 2;
                continue;
            }
            break;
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
