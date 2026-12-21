//! Shared widget styles and the global theme derived from Ashell colors.

use desktop_settings_core::theming::{CosmicTheme, ThemeSnapshot};
use iced::theme::Palette;
use iced::widget::{button, container};
use iced::{Border, Color, Theme};

/// Parse a normalized `#rgb`/`#rrggbb`/`#rrggbbaa` color into an iced color.
#[must_use]
pub fn parse_color(value: &str) -> Option<Color> {
    let raw = value.strip_prefix('#')?;
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(raw.get(range)?, 16).ok();
    let (r, g, b) = match raw.len() {
        3 => {
            let digit = |index: usize| -> Option<u8> {
                let part = raw.get(index..index + 1)?;
                let value = u8::from_str_radix(part, 16).ok()?;
                Some(value * 17)
            };
            (digit(0)?, digit(1)?, digit(2)?)
        }
        6 | 8 => (channel(0..2)?, channel(2..4)?, channel(4..6)?),
        _ => return None,
    };
    if raw.len() == 8 {
        let alpha = f32::from(channel(6..8)?) / 255.0;
        return Some(Color::from_rgba8(r, g, b, alpha));
    }
    Some(Color::from_rgb8(r, g, b))
}

/// Convert an Ashell theming snapshot into the GUI's custom iced theme.
///
/// Returns `None` when any palette field is not a valid hex color; callers
/// fall back to [`Theme::Dark`].
#[must_use]
pub fn from_theming_snapshot(snapshot: &ThemeSnapshot) -> Option<Theme> {
    let colors = &snapshot.colors;
    let palette = Palette {
        background: parse_color(&colors.background)?,
        text: parse_color(&colors.foreground)?,
        primary: parse_color(&colors.primary)?,
        success: parse_color(&colors.success)?,
        warning: parse_color(&colors.warning)?,
        danger: parse_color(&colors.error)?,
    };
    Some(Theme::custom("ashell", palette))
}

/// Convert the COSMIC generated palette into the GUI's custom iced theme.
#[must_use]
pub fn from_cosmic_theme(cosmic: &CosmicTheme) -> Option<Theme> {
    let palette = Palette {
        background: parse_color(&cosmic.background)?,
        text: parse_color(&cosmic.foreground)?,
        primary: parse_color(&cosmic.primary)?,
        success: parse_color(&cosmic.success)?,
        warning: parse_color(&cosmic.warning)?,
        danger: parse_color(&cosmic.error)?,
    };
    Some(Theme::custom("cosmic", palette))
}

/// Sidebar and secondary buttons.
pub fn sidebar_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => palette.background.strong.color,
        button::Status::Active | button::Status::Disabled => palette.background.weak.color,
    };
    button::Style {
        background: Some(background.into()),
        text_color: palette.background.weak.text,
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Primary confirmation buttons.
pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => palette.primary.strong.color,
        button::Status::Active | button::Status::Disabled => palette.primary.base.color,
    };
    button::Style {
        background: Some(background.into()),
        text_color: palette.primary.base.text,
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Destructive confirmation buttons.
pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => palette.danger.strong.color,
        button::Status::Active | button::Status::Disabled => palette.danger.base.color,
    };
    button::Style {
        background: Some(background.into()),
        text_color: palette.danger.base.text,
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Client-side header bar container style derived from the active palette.
pub fn header_bar(theme: &Theme, radius: f32) -> container::Style {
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
pub fn header_button(theme: &Theme, status: button::Status, close: bool) -> button::Style {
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
            radius: 5.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}
