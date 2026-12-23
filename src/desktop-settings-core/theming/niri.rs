//! Niri color writer: merge the Ashell palette into managed KDL color fields.
//!
//! Existing comments, includes, unknown nodes, gradients, and per-output
//! overrides are preserved. The writer only touches root layout, overview, and
//! recent-windows color properties, plus cursor fields when the snapshot
//! carries a cursor.

use desktop_settings_model::niri::NiriConfig;
use desktop_settings_model::niri::apply::apply;

use super::apply::Applied;
use super::color::mix;
use super::write::{read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError};

/// Apply the palette colors to `<config_home>/niri/config.kdl`.
pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let path = roots.config_home.join("niri/config.kdl");
    let existing = read_under_home(&roots.config_home, &path)?;
    let config = NiriConfig::parse(existing).map_err(|error| {
        ThemingError::Invalid(format!("invalid niri config for theming: {error}"))
    })?;
    let current = config.values();
    let colors = &snap.colors;
    let shadow = mix(&colors.background, "#000000", 0.5);
    let shadow_inactive = mix(&colors.background, "#000000", 0.65);

    let mut values = current.clone();
    values.layout_background_color = Some(colors.background.clone());
    if current.layout_border_active_gradient.is_none() {
        values.layout_border_active_color = Some(colors.primary.clone());
    }
    if current.layout_border_inactive_gradient.is_none() {
        values.layout_border_inactive_color = Some(colors.outline.clone());
    }
    if current.layout_border_urgent_gradient.is_none() {
        values.layout_border_urgent_color = Some(colors.error.clone());
    }
    if current.layout_focus_ring_active_gradient.is_none() {
        values.layout_focus_ring_active_color = Some(colors.primary.clone());
    }
    if current.layout_focus_ring_inactive_gradient.is_none() {
        values.layout_focus_ring_inactive_color = Some(colors.outline.clone());
    }
    if current.layout_focus_ring_urgent_gradient.is_none() {
        values.layout_focus_ring_urgent_color = Some(colors.error.clone());
    }
    if current.layout_tab_indicator_active_gradient.is_none() {
        values.layout_tab_indicator_active_color = Some(colors.primary.clone());
    }
    if current.layout_tab_indicator_inactive_gradient.is_none() {
        values.layout_tab_indicator_inactive_color = Some(colors.outline.clone());
    }
    if current.layout_tab_indicator_urgent_gradient.is_none() {
        values.layout_tab_indicator_urgent_color = Some(colors.error.clone());
    }
    if current.layout_insert_hint_gradient.is_none() {
        values.layout_insert_hint_color = Some(colors.primary.clone());
    }
    values.layout_shadow_color = Some(shadow.clone());
    values.layout_shadow_inactive_color = Some(shadow_inactive.clone());
    values.overview_backdrop_color = Some(colors.surface.clone());
    let mut workspace_shadow = current
        .overview_workspace_shadow
        .clone()
        .unwrap_or_default();
    workspace_shadow.color = Some(shadow);
    values.overview_workspace_shadow = Some(workspace_shadow);
    values.recent_windows_highlight_active_color = Some(colors.primary.clone());
    values.recent_windows_highlight_urgent_color = Some(colors.error.clone());
    if let Some(cursor) = &snap.cursor {
        values.cursor_theme = Some(cursor.name.clone());
        values.cursor_size = Some(u32::from(cursor.size));
    }

    let rendered = apply(&config, &values)
        .map_err(|error| ThemingError::Invalid(format!("niri theming write rejected: {error}")))?;
    let changed = write_under_home(&roots.config_home, &path, rendered.as_bytes())?;
    let detail = if changed {
        "niri layout/overview/recent colors written".to_string()
    } else {
        "niri colors already up to date".to_string()
    };
    if changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}
