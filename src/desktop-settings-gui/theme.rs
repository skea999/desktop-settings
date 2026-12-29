//! Shared widget styles and color parsing.

use iced::widget::{button, container, pick_list, text_input};
use iced::{Background, Border, Color, Font, Theme, border::Radius, font::Weight};
use iced_headerbar::HEADER_RADIUS;

const CONTROL_RADIUS: f32 = 8.0;
const CARD_RADIUS: f32 = 12.0;
const MUTED_TEXT_ALPHA: f32 = 0.72;
const DISABLED_ALPHA: f32 = 0.45;

/// Semibold font used for page and section headings.
pub const HEADING_FONT: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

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

/// Sidebar navigation surface.
///
/// Uses the palette's weak background so the sidebar reads as a distinct
/// navigation rail without adding borders or shadows.
#[must_use]
pub fn sidebar_panel(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: Some(palette.background.weak.text),
        ..container::Style::default()
    }
}

/// Elevated content card used for the main settings page.
#[must_use]
pub fn content_card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weakest.color.into()),
        text_color: Some(palette.background.weakest.text),
        border: Border {
            color: with_alpha(palette.background.stronger.color, 0.65),
            width: 1.0,
            radius: CARD_RADIUS.into(),
        },
        ..container::Style::default()
    }
}

/// Bottom status bar surface.
#[must_use]
pub fn status_bar(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weakest.color.into()),
        text_color: Some(muted_text_color(theme)),
        ..container::Style::default()
    }
}

/// Subtle horizontal divider line.
#[must_use]
pub fn divider(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.strong.color.into()),
        ..container::Style::default()
    }
}

/// Muted color for subtitles, captions, and secondary metadata.
#[must_use]
pub fn muted_text_color(theme: &Theme) -> Color {
    with_alpha(theme.palette().text, MUTED_TEXT_ALPHA)
}

/// Muted text style for subtitles, captions, and secondary metadata.
#[must_use]
pub fn muted_text_style(theme: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(muted_text_color(theme)),
    }
}

/// Sidebar navigation item.
///
/// Selected items use the palette primary accent; unselected items stay
/// transparent until hovered or pressed.
#[must_use]
pub fn nav_button(theme: &Theme, status: button::Status, selected: bool) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text_color) = if selected {
        match status {
            button::Status::Hovered => {
                (Some(palette.primary.base.color), palette.primary.base.text)
            }
            button::Status::Pressed => (
                Some(palette.primary.strong.color),
                palette.primary.strong.text,
            ),
            button::Status::Active => (Some(palette.primary.weak.color), palette.primary.weak.text),
            button::Status::Disabled => (
                Some(with_alpha(palette.primary.weak.color, DISABLED_ALPHA)),
                with_alpha(palette.primary.weak.text, DISABLED_ALPHA),
            ),
        }
    } else {
        match status {
            button::Status::Hovered => (
                Some(palette.background.strong.color),
                palette.background.strong.text,
            ),
            button::Status::Pressed => (
                Some(palette.background.stronger.color),
                palette.background.stronger.text,
            ),
            button::Status::Active => (None, palette.background.weak.text),
            button::Status::Disabled => (
                None,
                with_alpha(palette.background.weak.text, DISABLED_ALPHA),
            ),
        }
    };
    button::Style {
        background: background.map(Background::Color),
        text_color,
        border: Border {
            radius: CONTROL_RADIUS.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Sidebar and secondary buttons.
pub fn sidebar_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text_color) = match status {
        button::Status::Hovered => (
            palette.background.strong.color,
            palette.background.strong.text,
        ),
        button::Status::Pressed => (
            palette.background.stronger.color,
            palette.background.stronger.text,
        ),
        button::Status::Active => (palette.background.weak.color, palette.background.weak.text),
        button::Status::Disabled => (
            palette.background.weakest.color,
            with_alpha(palette.background.weakest.text, DISABLED_ALPHA),
        ),
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: Border {
            color: with_alpha(palette.background.stronger.color, 0.75),
            width: 1.0,
            radius: CONTROL_RADIUS.into(),
        },
        ..button::Style::default()
    }
}

/// Shared accent button style for primary and destructive actions.
fn accent_button_style(
    background: Color,
    text_color: Color,
    strong_background: Color,
    status: button::Status,
) -> button::Style {
    let (background, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (strong_background, text_color),
        button::Status::Active => (background, text_color),
        button::Status::Disabled => (
            with_alpha(background, DISABLED_ALPHA),
            with_alpha(text_color, DISABLED_ALPHA),
        ),
    };
    button::Style {
        background: Some(background.into()),
        text_color,
        border: Border {
            radius: CONTROL_RADIUS.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Primary confirmation buttons.
pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    accent_button_style(
        palette.primary.base.color,
        palette.primary.base.text,
        palette.primary.strong.color,
        status,
    )
}

/// Destructive confirmation buttons.
pub fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    accent_button_style(
        palette.danger.base.color,
        palette.danger.base.text,
        palette.danger.strong.color,
        status,
    )
}

/// Rounded text input with a primary focus border.
#[must_use]
pub fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let palette = theme.extended_palette();
    let active = text_input::Style {
        background: palette.background.base.color.into(),
        border: Border {
            radius: 6.0.into(),
            width: 1.0,
            color: palette.background.strong.color,
        },
        icon: palette.background.weak.text,
        placeholder: with_alpha(palette.background.base.text, 0.55),
        value: palette.background.base.text,
        selection: palette.primary.weak.color,
    };
    match status {
        text_input::Status::Active => active,
        text_input::Status::Hovered => text_input::Style {
            border: Border {
                color: palette.background.base.text,
                ..active.border
            },
            ..active
        },
        text_input::Status::Focused { .. } => text_input::Style {
            border: Border {
                color: palette.primary.base.color,
                ..active.border
            },
            ..active
        },
        text_input::Status::Disabled => text_input::Style {
            background: palette.background.weak.color.into(),
            value: with_alpha(active.value, DISABLED_ALPHA),
            placeholder: with_alpha(active.placeholder, DISABLED_ALPHA),
            ..active
        },
    }
}

/// Rounded pick list with a primary active border.
#[must_use]
pub fn pick_list_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let palette = theme.extended_palette();
    let active = pick_list::Style {
        text_color: palette.background.base.text,
        background: palette.background.base.color.into(),
        placeholder_color: with_alpha(palette.background.base.text, 0.55),
        handle_color: muted_text_color(theme),
        border: Border {
            radius: 6.0.into(),
            width: 1.0,
            color: palette.background.strong.color,
        },
    };
    match status {
        pick_list::Status::Active => active,
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => pick_list::Style {
            border: Border {
                color: palette.primary.base.color,
                ..active.border
            },
            ..active
        },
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
