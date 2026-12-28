//! Shared widget styles and color parsing.

use iced::widget::{button, container};
use iced::{Border, Color, Theme, border::Radius};
use iced_headerbar::HEADER_RADIUS;

/// Rounded window background painted behind the transparent header bar.
///
/// Top corners match the header bar radius; the bottom corners stay square,
/// mirroring COSMIC's window container.
#[must_use]
pub fn window_background_style(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.palette().background.into()),
        text_color: Some(theme.palette().text),
        border: Border {
            radius: Radius {
                top_left: HEADER_RADIUS,
                top_right: HEADER_RADIUS,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
            ..Border::default()
        },
        ..container::Style::default()
    }
}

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
