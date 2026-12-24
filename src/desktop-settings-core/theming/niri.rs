//! Niri color writer: merge the Ashell palette into managed KDL color fields.
//!
//! Existing comments, includes, unknown nodes, and non-color overrides are
//! preserved. Root layout, overview, recent-windows, existing output/workspace
//! color overrides, and existing rule color overrides are managed; gradient
//! shapes (angle/relative-to/interpolation) are preserved while their endpoint
//! colors are updated. Cursor fields are updated when the snapshot carries one.

use desktop_settings_model::niri::apply::apply;
use desktop_settings_model::niri::{
    NiriConfig, NiriGradient, NiriLayoutBorder, NiriLayoutInsertHint, NiriLayoutPart,
    NiriLayoutShadow, NiriLayoutTabIndicator, NiriOutput, NiriRuleShadow, NiriTabIndicatorRule,
    NiriWindowRule,
};

use super::apply::Applied;
use super::color::mix;
use super::write::{read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError};

struct Palette {
    background: String,
    active: String,
    inactive: String,
    urgent: String,
    active_gradient_end: String,
    inactive_gradient_end: String,
    urgent_gradient_end: String,
    shadow: String,
    shadow_inactive: String,
    backdrop: String,
    insert_hint: String,
    insert_hint_gradient_end: String,
}

impl Palette {
    fn new(snap: &ThemeSnapshot) -> Self {
        let colors = &snap.colors;
        let active_gradient_end = mix(&colors.primary, &colors.foreground, 0.25);
        let inactive_gradient_end = mix(&colors.outline, &colors.muted, 0.5);
        let urgent_gradient_end = mix(&colors.error, &colors.warning, 0.35);
        let shadow_base = mix(&colors.background, "#000000", 0.7);
        let shadow_inactive_base = mix(&colors.background, "#000000", 0.82);
        let (shadow_alpha, shadow_inactive_alpha) = if snap.dark {
            ("80", "54")
        } else {
            ("55", "38")
        };
        let insert_hint_gradient_end = with_alpha(&active_gradient_end, "80");
        Self {
            background: colors.background.clone(),
            active: colors.primary.clone(),
            inactive: colors.outline.clone(),
            urgent: colors.error.clone(),
            active_gradient_end,
            inactive_gradient_end,
            urgent_gradient_end,
            shadow: with_alpha(&shadow_base, shadow_alpha),
            shadow_inactive: with_alpha(&shadow_inactive_base, shadow_inactive_alpha),
            backdrop: mix(
                &colors.background,
                "#000000",
                if snap.dark { 0.4 } else { 0.15 },
            ),
            insert_hint: with_alpha(&colors.primary, "80"),
            insert_hint_gradient_end,
        }
    }
}

fn with_alpha(hex: &str, alpha: &str) -> String {
    let body = hex.trim_start_matches('#');
    if body.len() >= 6 && body.is_ascii() {
        format!("#{}{alpha}", &body[..6])
    } else {
        hex.to_owned()
    }
}

fn themed_gradient(gradient: &NiriGradient, from: &str, to: &str) -> NiriGradient {
    let mut themed = gradient.clone();
    themed.from = Some(from.to_owned());
    themed.to = Some(to.to_owned());
    themed
}

fn update_color(field: &mut Option<String>, color: &str) {
    if field.is_some() {
        *field = Some(color.to_owned());
    }
}

fn update_gradient(field: &mut Option<NiriGradient>, from: &str, to: &str) {
    if let Some(gradient) = field.as_mut() {
        *gradient = themed_gradient(gradient, from, to);
    }
}

fn theme_colors(fields: [&mut Option<String>; 3], palette: &Palette) {
    let mapped = [
        palette.active.as_str(),
        palette.inactive.as_str(),
        palette.urgent.as_str(),
    ];
    for (field, color) in fields.into_iter().zip(mapped) {
        update_color(field, color);
    }
}

fn theme_gradients(fields: [&mut Option<NiriGradient>; 3], palette: &Palette) {
    let mapped = [
        (
            palette.active.as_str(),
            palette.active_gradient_end.as_str(),
        ),
        (
            palette.inactive.as_str(),
            palette.inactive_gradient_end.as_str(),
        ),
        (
            palette.urgent.as_str(),
            palette.urgent_gradient_end.as_str(),
        ),
    ];
    for (field, (from, to)) in fields.into_iter().zip(mapped) {
        update_gradient(field, from, to);
    }
}

macro_rules! theme_tab_state {
    ($tab:expr, $palette:expr) => {{
        theme_colors(
            [
                &mut $tab.active_color,
                &mut $tab.inactive_color,
                &mut $tab.urgent_color,
            ],
            $palette,
        );
        theme_gradients(
            [
                &mut $tab.active_gradient,
                &mut $tab.inactive_gradient,
                &mut $tab.urgent_gradient,
            ],
            $palette,
        );
    }};
}

fn theme_border(border: &mut NiriLayoutBorder, palette: &Palette) {
    theme_colors(
        [
            &mut border.active_color,
            &mut border.inactive_color,
            &mut border.urgent_color,
        ],
        palette,
    );
    theme_gradients(
        [
            &mut border.active_gradient,
            &mut border.inactive_gradient,
            &mut border.urgent_gradient,
        ],
        palette,
    );
}

fn theme_layout_shadow(shadow: &mut NiriLayoutShadow, palette: &Palette) {
    update_color(&mut shadow.color, &palette.shadow);
    update_color(&mut shadow.inactive_color, &palette.shadow_inactive);
}

fn theme_tab_indicator(tab: &mut NiriLayoutTabIndicator, palette: &Palette) {
    theme_tab_state!(tab, palette);
}

fn theme_insert_hint(hint: &mut NiriLayoutInsertHint, palette: &Palette) {
    update_color(&mut hint.color, &palette.insert_hint);
    update_gradient(
        &mut hint.gradient,
        &palette.insert_hint,
        &palette.insert_hint_gradient_end,
    );
}

fn theme_layout_part(part: &mut NiriLayoutPart, palette: &Palette) {
    update_color(&mut part.background_color, &palette.background);
    if let Some(border) = part.border.as_mut() {
        theme_border(border, palette);
    }
    if let Some(focus_ring) = part.focus_ring.as_mut() {
        theme_border(focus_ring, palette);
    }
    if let Some(shadow) = part.shadow.as_mut() {
        theme_layout_shadow(shadow, palette);
    }
    if let Some(tab) = part.tab_indicator.as_mut() {
        theme_tab_indicator(tab, palette);
    }
    if let Some(hint) = part.insert_hint.as_mut() {
        theme_insert_hint(hint, palette);
    }
}

fn theme_tab_rule(tab: &mut NiriTabIndicatorRule, palette: &Palette) {
    theme_tab_state!(tab, palette);
}

fn theme_rule_shadow(shadow: &mut NiriRuleShadow, palette: &Palette) {
    update_color(&mut shadow.color, &palette.shadow);
}

fn theme_window_rule(rule: &mut NiriWindowRule, palette: &Palette) {
    theme_colors(
        [
            &mut rule.border_active_color,
            &mut rule.border_inactive_color,
            &mut rule.border_urgent_color,
        ],
        palette,
    );
    theme_gradients(
        [
            &mut rule.border_active_gradient,
            &mut rule.border_inactive_gradient,
            &mut rule.border_urgent_gradient,
        ],
        palette,
    );
    theme_colors(
        [
            &mut rule.focus_ring_active_color,
            &mut rule.focus_ring_inactive_color,
            &mut rule.focus_ring_urgent_color,
        ],
        palette,
    );
    theme_gradients(
        [
            &mut rule.focus_ring_active_gradient,
            &mut rule.focus_ring_inactive_gradient,
            &mut rule.focus_ring_urgent_gradient,
        ],
        palette,
    );
    if let Some(tab) = rule.tab_indicator.as_mut() {
        theme_tab_rule(tab, palette);
    }
    if let Some(shadow) = rule.shadow.as_mut() {
        theme_rule_shadow(shadow, palette);
    }
}

fn theme_output(output: &mut NiriOutput, palette: &Palette) {
    update_color(&mut output.background_color, &palette.background);
    update_color(&mut output.backdrop_color, &palette.backdrop);
    if let Some(layout) = output.layout.as_mut() {
        theme_layout_part(layout, palette);
    }
}

/// Apply the palette colors to `<config_home>/niri/config.kdl`.
pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let path = roots.config_home.join("niri/config.kdl");
    let existing = read_under_home(&roots.config_home, &path)?;
    let config = NiriConfig::parse(existing).map_err(|error| {
        ThemingError::Invalid(format!("invalid niri config for theming: {error}"))
    })?;
    let palette = Palette::new(snap);

    let mut values = config.values().clone();
    values.layout_background_color = Some(palette.background.clone());
    values.layout_border_active_color = Some(palette.active.clone());
    values.layout_border_inactive_color = Some(palette.inactive.clone());
    values.layout_border_urgent_color = Some(palette.urgent.clone());
    update_gradient(
        &mut values.layout_border_active_gradient,
        &palette.active,
        &palette.active_gradient_end,
    );
    update_gradient(
        &mut values.layout_border_inactive_gradient,
        &palette.inactive,
        &palette.inactive_gradient_end,
    );
    update_gradient(
        &mut values.layout_border_urgent_gradient,
        &palette.urgent,
        &palette.urgent_gradient_end,
    );
    values.layout_focus_ring_active_color = Some(palette.active.clone());
    values.layout_focus_ring_inactive_color = Some(palette.inactive.clone());
    values.layout_focus_ring_urgent_color = Some(palette.urgent.clone());
    update_gradient(
        &mut values.layout_focus_ring_active_gradient,
        &palette.active,
        &palette.active_gradient_end,
    );
    update_gradient(
        &mut values.layout_focus_ring_inactive_gradient,
        &palette.inactive,
        &palette.inactive_gradient_end,
    );
    update_gradient(
        &mut values.layout_focus_ring_urgent_gradient,
        &palette.urgent,
        &palette.urgent_gradient_end,
    );
    values.layout_tab_indicator_active_color = Some(palette.active.clone());
    values.layout_tab_indicator_inactive_color = Some(palette.inactive.clone());
    values.layout_tab_indicator_urgent_color = Some(palette.urgent.clone());
    update_gradient(
        &mut values.layout_tab_indicator_active_gradient,
        &palette.active,
        &palette.active_gradient_end,
    );
    update_gradient(
        &mut values.layout_tab_indicator_inactive_gradient,
        &palette.inactive,
        &palette.inactive_gradient_end,
    );
    update_gradient(
        &mut values.layout_tab_indicator_urgent_gradient,
        &palette.urgent,
        &palette.urgent_gradient_end,
    );
    values.layout_insert_hint_color = Some(palette.insert_hint.clone());
    update_gradient(
        &mut values.layout_insert_hint_gradient,
        &palette.insert_hint,
        &palette.insert_hint_gradient_end,
    );
    values.layout_shadow_color = Some(palette.shadow.clone());
    values.layout_shadow_inactive_color = Some(palette.shadow_inactive.clone());
    values.overview_backdrop_color = Some(palette.backdrop.clone());
    let mut workspace_shadow = config
        .values()
        .overview_workspace_shadow
        .clone()
        .unwrap_or_default();
    workspace_shadow.color = Some(palette.shadow.clone());
    values.overview_workspace_shadow = Some(workspace_shadow);
    values.recent_windows_highlight_active_color = Some(palette.active.clone());
    values.recent_windows_highlight_urgent_color = Some(palette.urgent.clone());
    for output in &mut values.outputs {
        theme_output(output, &palette);
    }
    for workspace in &mut values.workspaces {
        if let Some(layout) = workspace.layout.as_mut() {
            theme_layout_part(layout, &palette);
        }
    }
    for rule in &mut values.window_rules {
        theme_window_rule(rule, &palette);
    }
    for rule in &mut values.layer_rules {
        if let Some(shadow) = rule.shadow.as_mut() {
            theme_rule_shadow(shadow, &palette);
        }
    }
    if let Some(cursor) = &snap.cursor {
        values.cursor_theme = Some(cursor.name.clone());
        values.cursor_size = Some(u32::from(cursor.size));
    }

    let rendered = apply(&config, &values)
        .map_err(|error| ThemingError::Invalid(format!("niri theming write rejected: {error}")))?;
    let changed = write_under_home(&roots.config_home, &path, rendered.as_bytes())?;
    let detail = if changed {
        "niri layout/overview/recent/output/rule colors written".to_string()
    } else {
        "niri colors already up to date".to_string()
    };
    if changed {
        Ok(Applied::Wrote(detail))
    } else {
        Ok(Applied::Kept(detail))
    }
}
