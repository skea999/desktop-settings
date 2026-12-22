//! iced theme conversion and header bar widget styles.

use iced::theme::Palette;
use iced::widget::{button, container};
use iced::{Border, Color, Theme};

use crate::gtk4::{Gtk4Appearance, Gtk4Colors};

/// Parse a normalized `#rgb`/`#rrggbb`/`#rrggbbaa` color into an iced color.
#[must_use]
pub fn parse_color(value: &str) -> Option<Color> {
    let digits = value.strip_prefix('#')?;
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        3 => {
            let short = |index: usize| -> Option<u8> {
                let nibble = u8::from_str_radix(digits.get(index..=index)?, 16).ok()?;
                Some(nibble * 17)
            };
            Some(Color::from_rgb8(short(0)?, short(1)?, short(2)?))
        }
        6 => Some(Color::from_rgb8(
            hex_byte(digits, 0)?,
            hex_byte(digits, 2)?,
            hex_byte(digits, 4)?,
        )),
        8 => Some(Color::from_rgba8(
            hex_byte(digits, 0)?,
            hex_byte(digits, 2)?,
            hex_byte(digits, 4)?,
            f32::from(hex_byte(digits, 6)?) / 255.0,
        )),
        _ => None,
    }
}

fn hex_byte(digits: &str, start: usize) -> Option<u8> {
    u8::from_str_radix(digits.get(start..start + 2)?, 16).ok()
}

/// Convert a complete GTK4 palette into the custom `gtk4` iced theme.
fn custom_theme(colors: &Gtk4Colors) -> Option<Theme> {
    let palette = Palette {
        background: parse_color(&colors.background)?,
        text: parse_color(&colors.foreground)?,
        primary: parse_color(&colors.primary)?,
        success: parse_color(&colors.success)?,
        warning: parse_color(&colors.warning)?,
        danger: parse_color(&colors.error)?,
    };
    Some(Theme::custom("gtk4", palette))
}

/// Select the iced theme for a GTK4 appearance.
///
/// A complete `gtk.css` palette wins. Otherwise a present GTK4 configuration
/// with `dark == false` uses [`Theme::Light`]; missing or dark configuration
/// uses [`Theme::Dark`].
#[must_use]
pub fn iced_theme(appearance: &Gtk4Appearance) -> Theme {
    if let Some(colors) = appearance.colors.as_ref()
        && let Some(theme) = custom_theme(colors)
    {
        return theme;
    }
    if appearance.present && !appearance.dark {
        Theme::Light
    } else {
        Theme::Dark
    }
}

/// Client-side header bar container style derived from the extended palette.
#[must_use]
pub fn header_bar_style(theme: &Theme, radius: f32) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.strong.color.into()),
        text_color: Some(palette.background.strong.text),
        border: Border {
            radius: radius.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// Header bar window-control button; close uses the danger accent on hover.
#[must_use]
pub fn header_button_style(
    theme: &Theme,
    status: button::Status,
    close: bool,
    radius: f32,
) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text_color) = if close {
        match status {
            button::Status::Hovered | button::Status::Pressed => {
                (Some(palette.danger.base.color), palette.danger.base.text)
            }
            button::Status::Active | button::Status::Disabled => {
                (None, palette.background.strong.text)
            }
        }
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => (
                Some(palette.background.weak.color),
                palette.background.weak.text,
            ),
            button::Status::Active | button::Status::Disabled => {
                (None, palette.background.strong.text)
            }
        }
    };
    button::Style {
        background: background.map(Into::into),
        text_color,
        border: Border {
            radius: radius.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}
