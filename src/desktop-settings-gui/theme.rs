//! Shared widget styles and color parsing.

use iced::theme::palette::{Background as PaletteBackground, Extended, Pair, Primary, Secondary};
use iced::theme::palette::{Danger, Success, Warning, is_dark, mix};
use iced::widget::{button, container, pick_list, text_input};
use iced::{Background, Border, Color, Font, Theme, border::Radius, font::Weight};
use iced_headerbar::{Gtk4Appearance, HEADER_RADIUS};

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

fn tinted_surface(background: Color, text: Color, primary: Color, lift: f32, tint: f32) -> Color {
    mix(mix(background, text, lift), primary, tint)
}

fn pair(color: Color, text: Color) -> Pair {
    Pair::new(color, text)
}

fn extended_palette(palette: iced::theme::Palette) -> Extended {
    let background = palette.background;
    let text = palette.text;
    let primary = palette.primary;
    let dark = is_dark(background);

    let primary_weak = mix(primary, background, 0.82);
    let primary_strong = mix(primary, text, 0.14);
    let secondary_base = tinted_surface(background, text, primary, 0.07, 0.08);
    let secondary_weak = mix(secondary_base, background, 0.55);
    let secondary_strong = mix(secondary_base, text, 0.12);

    Extended {
        background: PaletteBackground {
            base: pair(background, text),
            weakest: pair(
                tinted_surface(background, text, primary, 0.035, 0.025),
                text,
            ),
            weaker: pair(tinted_surface(background, text, primary, 0.055, 0.03), text),
            weak: pair(tinted_surface(background, text, primary, 0.08, 0.035), text),
            neutral: pair(
                tinted_surface(background, text, primary, 0.105, 0.035),
                text,
            ),
            strong: pair(tinted_surface(background, text, primary, 0.15, 0.025), text),
            stronger: pair(tinted_surface(background, text, primary, 0.19, 0.02), text),
            strongest: pair(tinted_surface(background, text, primary, 0.25, 0.015), text),
        },
        primary: Primary {
            base: pair(primary, text),
            weak: pair(primary_weak, text),
            strong: pair(primary_strong, text),
        },
        secondary: Secondary {
            base: pair(secondary_base, text),
            weak: pair(secondary_weak, text),
            strong: pair(secondary_strong, text),
        },
        success: Success::generate(palette.success, background, text),
        warning: Warning::generate(palette.warning, background, text),
        danger: Danger::generate(palette.danger, background, text),
        is_dark: dark,
    }
}

/// Build the app theme from the full GTK4 palette.
///
/// The six extracted GTK4 colors seed a wider surface hierarchy: surfaces are
/// subtly tinted toward the primary accent and keep readable text pairs. When
/// no complete GTK4 palette exists, fall back to the shared Light/Dark rule.
#[must_use]
pub fn theme_for_appearance(appearance: &Gtk4Appearance) -> Theme {
    if let Some(colors) = appearance.colors.as_ref()
        && let (
            Some(background),
            Some(text),
            Some(primary),
            Some(success),
            Some(warning),
            Some(danger),
        ) = (
            parse_color(&colors.background),
            parse_color(&colors.foreground),
            parse_color(&colors.primary),
            parse_color(&colors.success),
            parse_color(&colors.warning),
            parse_color(&colors.error),
        )
    {
        let palette = iced::theme::Palette {
            background,
            text,
            primary,
            success,
            warning,
            danger,
        };
        return Theme::custom_with_fn("gtk4", palette, extended_palette);
    }
    iced_headerbar::iced_theme(appearance)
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
    let surface = theme.palette().background;
    let accent = theme.palette().primary;
    let (background, text_color) = if selected {
        match status {
            button::Status::Hovered => {
                (Some(mix(accent, surface, 0.72)), palette.primary.weak.text)
            }
            button::Status::Pressed => {
                (Some(mix(accent, surface, 0.58)), palette.primary.weak.text)
            }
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

fn tinted_banner(theme: &Theme, accent: Color) -> container::Style {
    container::Style {
        background: Some(with_alpha(accent, 0.14).into()),
        text_color: Some(theme.palette().text),
        border: Border {
            color: with_alpha(accent, 0.5),
            width: 1.0,
            radius: CONTROL_RADIUS.into(),
        },
        ..container::Style::default()
    }
}

/// Tinted banner for error messages.
#[must_use]
pub fn error_banner(theme: &Theme) -> container::Style {
    tinted_banner(theme, theme.extended_palette().danger.base.color)
}

/// Tinted banner for success/notice messages.
#[must_use]
pub fn notice_banner(theme: &Theme) -> container::Style {
    tinted_banner(theme, theme.extended_palette().success.base.color)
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
