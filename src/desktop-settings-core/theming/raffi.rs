//! Raffi color writer: merge the Ashell palette into managed Raffi YAML fields.
//!
//! The writer uses the lossless Raffi model applier so comments, addons,
//! launchers, unknown keys, and unrelated general settings stay intact.

use desktop_settings_model::raffi::{PreviewColors, RaffiConfig, ThemeColors, apply::apply};

use super::apply::Applied;
use super::color::mix;
use super::write::{read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError, font_enabled, font_point, mono_font};

/// Raffi preview text defaults to 0.8 of the UI point size; keep the same
/// ratio when propagating Ashell fonts.
fn preview_font_point(point: u32) -> u32 {
    ((point * 4 + 2) / 5).clamp(6, 32)
}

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
    // Selected rows use text_main on selection_bg; tint the elevated surface
    // with the accent instead of using the bright accent itself so text stays
    // readable in both dark and light palettes.
    let selection_bg = mix(&colors.surface, &colors.primary, 0.2);
    // Approximate Raffi's translucent preview backdrop over the window base
    // with an opaque palette blend, keeping the pane visibly elevated.
    let preview_bg = mix(&colors.background, &colors.surface, 0.25);
    let mut values = config.values().clone();
    values.general.theme = Some(if snap.dark { "dark" } else { "light" }.to_owned());
    if font_enabled(snap) {
        let point = font_point(snap.fonts.scale);
        let preview_point = preview_font_point(point);
        values.general.font_family = Some(snap.fonts.ui.clone());
        values.general.font_size = Some(u64::from(point));
        let mut preview = values.general.preview.clone().unwrap_or_default();
        preview.font_family = Some(snap.fonts.ui.clone());
        preview.font_size = Some(u64::from(preview_point));
        preview.mono_font_family = Some(mono_font(snap).to_string());
        values.general.preview = Some(preview);
    }
    values.general.theme_colors = Some(ThemeColors {
        bg_base: Some(colors.background.clone()),
        bg_input: Some(colors.surface.clone()),
        accent: Some(colors.primary.clone()),
        accent_hover: Some(accent_hover),
        text_main: Some(colors.foreground.clone()),
        text_muted: Some(colors.muted.clone()),
        selection_bg: Some(selection_bg),
        border: Some(colors.outline.clone()),
    });
    let mut preview = values.general.preview.clone().unwrap_or_default();
    preview.colors = Some(PreviewColors {
        bg: Some(preview_bg),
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
        "raffi theme + theme_colors (text/selection colors) + preview colors + fonts written"
            .to_string()
    } else {
        "raffi theme colors already up to date".to_string()
    };
    if changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}
