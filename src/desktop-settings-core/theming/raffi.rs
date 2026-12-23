//! Raffi color writer: merge the Ashell palette into managed Raffi YAML fields.
//!
//! The writer uses the lossless Raffi model applier so comments, addons,
//! launchers, unknown keys, and unrelated general settings stay intact.

use desktop_settings_model::raffi::{PreviewColors, RaffiConfig, ThemeColors, apply::apply};

use super::apply::Applied;
use super::color::mix;
use super::write::{read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError, font_enabled, font_point, mono_font};

/// Apply the palette colors to `<config_home>/raffi/raffi.yaml`.
pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let path = roots.config_home.join("raffi/raffi.yaml");
    let existing = read_under_home(&roots.config_home, &path)?;
    let config = RaffiConfig::parse(if existing.trim().is_empty() {
        "general:\n".to_owned()
    } else {
        existing
    })
    .map_err(|error| ThemingError::Invalid(format!("invalid raffi config for theming: {error}")))?;

    let colors = &snap.colors;
    let accent_hover = mix(&colors.primary, &colors.foreground, 0.2);
    let mut values = config.values().clone();
    values.general.theme = Some(if snap.dark { "dark" } else { "light" }.to_owned());
    if font_enabled(snap) {
        let point = u64::from(font_point(snap.fonts.scale));
        values.general.font_family = Some(snap.fonts.ui.clone());
        values.general.font_size = Some(point);
    }
    values.general.theme_colors = Some(ThemeColors {
        bg_base: Some(colors.background.clone()),
        bg_input: Some(colors.surface.clone()),
        accent: Some(colors.primary.clone()),
        accent_hover: Some(accent_hover),
        text_main: Some(colors.foreground.clone()),
        text_muted: Some(colors.muted.clone()),
        selection_bg: Some(colors.primary.clone()),
        border: Some(colors.outline.clone()),
    });
    let mut preview = values.general.preview.clone().unwrap_or_default();
    if font_enabled(snap) {
        preview.font_family = Some(snap.fonts.ui.clone());
        preview.font_size = Some(u64::from(font_point(snap.fonts.scale)));
        preview.mono_font_family = Some(mono_font(snap).to_string());
    }
    preview.colors = Some(PreviewColors {
        bg: Some(colors.background.clone()),
        bg_block: Some(colors.surface.clone()),
        text_main: Some(colors.foreground.clone()),
        text_muted: Some(colors.muted.clone()),
        accent: Some(colors.primary.clone()),
        border: Some(colors.outline.clone()),
    });
    values.general.preview = Some(preview);

    let rendered = apply(&config, &values)
        .map_err(|error| ThemingError::Invalid(format!("raffi theming write rejected: {error}")))?;
    let changed = write_under_home(&roots.config_home, &path, rendered.as_bytes())?;
    let detail = if changed {
        "raffi theme + theme_colors + preview colors + fonts written".to_string()
    } else {
        "raffi theme colors already up to date".to_string()
    };
    if changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}
