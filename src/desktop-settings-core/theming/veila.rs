//! Veila color writer: merge the Ashell palette into managed Veila TOML fields.
//!
//! Uses the lossless Veila model applier so comments, includes, unknown keys,
//! and unrelated lock/idle/battery/visual settings stay intact.

use desktop_settings_model::veila::{Color, PaletteVisual, VeilaConfig, apply::apply};

use super::apply::Applied;
use super::write::{read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError, font_enabled, font_point};

fn color(value: &str) -> Result<Color, ThemingError> {
    Color::parse_string(value)
        .map_err(|error| ThemingError::Invalid(format!("invalid Veila theme color: {error}")))
}

/// Apply the palette colors to `<config_home>/veila/config.toml`.
pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let path = roots.config_home.join("veila/config.toml");
    let existing = read_under_home(&roots.config_home, &path)?;
    let config = VeilaConfig::parse(existing).map_err(|error| {
        ThemingError::Invalid(format!("invalid veila config for theming: {error}"))
    })?;

    let c = &snap.colors;
    let primary = color(&c.primary)?;
    let foreground = color(&c.foreground)?;
    let muted = color(&c.muted)?;
    let background = color(&c.background)?;
    let surface = color(&c.surface)?;
    let outline = color(&c.outline)?;
    let warning = color(&c.warning)?;
    let error = color(&c.error)?;
    let fonts_enabled = font_enabled(snap);
    let font_family = fonts_enabled.then(|| snap.fonts.ui.clone());
    let font_weight = snap.fonts.weight;
    #[allow(clippy::cast_possible_truncation)] // clamped 6..=32
    let font_size = font_point(snap.fonts.scale) as u16;

    let mut values = config.values().clone();
    values.background.get_or_insert_with(Default::default).color = Some(background.clone());

    let visuals = values.visuals.get_or_insert_with(Default::default);
    visuals.palette = Some(PaletteVisual {
        foreground: Some(foreground.clone()),
        muted: Some(muted),
        pending: Some(warning.clone()),
        rejected: Some(error.clone()),
    });

    let input = visuals.input.get_or_insert_with(Default::default);
    input.background_color = Some(surface.clone());
    input.border_color = Some(outline.clone());
    input.mask_color = Some(foreground.clone());
    if fonts_enabled {
        input.font_family = font_family.clone();
        input.font_weight = Some(font_weight);
        input.font_size = Some(font_size);
    }

    let avatar = visuals.avatar.get_or_insert_with(Default::default);
    avatar.background_color = Some(surface.clone());
    avatar.ring_color = Some(primary.clone());
    avatar.icon_color = Some(foreground.clone());

    let username = visuals.username.get_or_insert_with(Default::default);
    username.color = Some(foreground.clone());
    if fonts_enabled {
        username.font_family = font_family.clone();
        username.font_weight = Some(font_weight);
        username.font_size = Some(font_size);
    }
    let clock = visuals.clock.get_or_insert_with(Default::default);
    clock.color = Some(foreground.clone());
    if fonts_enabled {
        clock.font_family = font_family.clone();
        clock.font_weight = Some(font_weight);
        clock.font_size = Some(font_size);
    }
    let date = visuals.date.get_or_insert_with(Default::default);
    date.color = Some(foreground.clone());
    if fonts_enabled {
        date.font_family = font_family.clone();
        date.font_weight = Some(font_weight);
        date.font_size = Some(font_size);
    }
    visuals
        .placeholder
        .get_or_insert_with(Default::default)
        .color = Some(foreground.clone());
    let reveal = visuals.reveal.get_or_insert_with(Default::default);
    reveal.color = Some(foreground.clone());
    if fonts_enabled {
        reveal.font_family = font_family.clone();
        reveal.font_weight = Some(font_weight);
        reveal.font_size = Some(font_size);
    }
    let status = visuals.status.get_or_insert_with(Default::default);
    status.color = Some(foreground.clone());
    status.pending_color = Some(warning.clone());
    status.rejected_color = Some(error.clone());
    visuals.eye.get_or_insert_with(Default::default).color = Some(foreground.clone());
    visuals.caps_lock.get_or_insert_with(Default::default).color = Some(foreground.clone());
    let keyboard = visuals.keyboard.get_or_insert_with(Default::default);
    keyboard.background_color = Some(surface.clone());
    keyboard.color = Some(foreground.clone());
    let battery = visuals.battery.get_or_insert_with(Default::default);
    battery.background_color = Some(surface.clone());
    battery.color = Some(foreground.clone());

    let power = visuals.power.get_or_insert_with(Default::default);
    for button in [
        power.suspend.get_or_insert_with(Default::default),
        power.reboot.get_or_insert_with(Default::default),
        power.poweroff.get_or_insert_with(Default::default),
    ] {
        button.background_color = Some(surface.clone());
        button.color = Some(foreground.clone());
    }

    let grid = visuals.grid.get_or_insert_with(Default::default);
    grid.color = Some(outline.clone());
    grid.major_color = Some(primary);

    let weather = visuals.weather.get_or_insert_with(Default::default);
    let temperature = weather.temperature.get_or_insert_with(Default::default);
    temperature.color = Some(foreground.clone());
    if fonts_enabled {
        temperature.font_family = font_family.clone();
        temperature.font_weight = Some(font_weight);
        temperature.font_size = Some(font_size);
    }
    let location = weather.location.get_or_insert_with(Default::default);
    location.color = Some(foreground.clone());
    if fonts_enabled {
        location.font_family = font_family.clone();
        location.font_weight = Some(font_weight);
        location.font_size = Some(font_size);
    }

    let now_playing = visuals.now_playing.get_or_insert_with(Default::default);
    for text in [
        now_playing.artist.get_or_insert_with(Default::default),
        now_playing.title.get_or_insert_with(Default::default),
    ] {
        text.color = Some(foreground.clone());
        if fonts_enabled {
            text.font_family = font_family.clone();
            text.font_weight = Some(font_weight);
            text.font_size = Some(font_size);
        }
    }
    if fonts_enabled {
        for layer in &mut visuals.layer {
            layer.font_family = font_family.clone();
            layer.font_weight = Some(font_weight);
            layer.font_size = Some(font_size);
        }
    }

    let rendered = apply(&config, &values)
        .map_err(|error| ThemingError::Invalid(format!("veila theming write rejected: {error}")))?;
    let changed = write_under_home(&roots.config_home, &path, rendered.as_bytes())?;
    let detail = if changed {
        "veila theme colors + palette + widget colors + fonts written".to_string()
    } else {
        "veila theme colors already up to date".to_string()
    };
    if changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}
