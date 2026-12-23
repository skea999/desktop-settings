//! COSMIC target: write the user-scoped cosmic-config RON tree directly.
//!
//! cosmic-config stores one pretty-printed RON file per `Theme` field under
//! `~/.config/cosmic/com.system76.CosmicTheme.{Dark,Light}/v2/<field>` and
//! one boolean file per `ThemeMode` field under
//! `~/.config/cosmic/com.system76.CosmicTheme.Mode/v1/<field>`. The crates
//! that would encode these structs are git-only (disallowed by `deny.toml`),
//! so this module renders the same schema by hand with `ColorRepr`-valid
//! eight-digit hex strings (`#rrggbbaa`).

use super::apply::Applied;
use super::color::{contrast_on, mix, normalize_hex};
use super::write::{mkdir_under_home, read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError, font_enabled, iced_weight_name, mono_font};

const DARK_ID: &str = "com.system76.CosmicTheme.Dark";
const LIGHT_ID: &str = "com.system76.CosmicTheme.Light";
const MODE_ID: &str = "com.system76.CosmicTheme.Mode";
/// Alpha suffix for the transparent_* containers (frosted surfaces).
const TRANSPARENT_ALPHA: &str = "d9";

const NEUTRAL_FIELDS: [&str; 11] = [
    "neutral_0",
    "neutral_1",
    "neutral_2",
    "neutral_3",
    "neutral_4",
    "neutral_5",
    "neutral_6",
    "neutral_7",
    "neutral_8",
    "neutral_9",
    "neutral_10",
];

const SPACING_FIELDS: [(&str, u16); 10] = [
    ("space_none", 0),
    ("space_xxxs", 4),
    ("space_xxs", 8),
    ("space_xs", 12),
    ("space_s", 16),
    ("space_m", 24),
    ("space_l", 32),
    ("space_xl", 48),
    ("space_xxl", 64),
    ("space_xxxl", 128),
];

const ALPHA_MAP_FIELDS: [(&str, f32); 14] = [
    ("extremely_low", 0.90),
    ("extremely_low_2", 0.87692),
    ("very_low", 0.85385),
    ("very_low_2", 0.83076),
    ("low", 0.80769),
    ("low_2", 0.78461),
    ("medium", 0.76154),
    ("medium_2", 0.73846),
    ("high", 0.71538),
    ("high_2", 0.69231),
    ("very_high", 0.66023),
    ("very_high_2", 0.64615),
    ("extremely_high", 0.62308),
    ("extremely_high_2", 0.60),
];

/// Unmodified palette fields taken from libcosmic's built-in dark/light
/// palettes; the rest are derived from the Ashell snapshot.
const PALETTE_DARK_DEFAULTS: [(&str, &str); 11] = [
    ("accent_indigo", "#a1c0eb"),
    ("accent_purple", "#e79cfe"),
    ("accent_pink", "#ff9cb1"),
    ("accent_orange", "#ffad00"),
    ("ext_warm_grey", "#9b8e8a"),
    ("ext_orange", "#ffad00"),
    ("ext_yellow", "#fedb40"),
    ("ext_blue", "#48b9c7"),
    ("ext_purple", "#cf7dff"),
    ("ext_pink", "#f93a83"),
    ("ext_indigo", "#3e88ff"),
];

const PALETTE_LIGHT_DEFAULTS: [(&str, &str); 11] = [
    ("accent_indigo", "#2e496d"),
    ("accent_purple", "#68217c"),
    ("accent_pink", "#86043a"),
    ("accent_orange", "#624000"),
    ("ext_warm_grey", "#9b8e8a"),
    ("ext_orange", "#fbb86c"),
    ("ext_yellow", "#f7e062"),
    ("ext_blue", "#6acad8"),
    ("ext_purple", "#d58cff"),
    ("ext_pink", "#ff9cdd"),
    ("ext_indigo", "#95c4fc"),
];

#[derive(Clone)]
enum Ron {
    Str(String),
    Bool(bool),
    Number(String),
    Symbol(&'static str),
    Struct(Vec<(&'static str, Self)>),
    Tuple(Vec<Self>),
}

impl Ron {
    fn render(&self, depth: usize) -> String {
        match self {
            Self::Str(value) => format!("\"{}\"", escape_ron(value)),
            Self::Bool(value) => value.to_string(),
            Self::Number(value) => value.clone(),
            Self::Symbol(value) => (*value).to_string(),
            Self::Tuple(items) => {
                let rendered: Vec<String> = items.iter().map(|item| item.render(depth)).collect();
                format!("({})", rendered.join(", "))
            }
            Self::Struct(fields) => {
                let pad = "    ".repeat(depth);
                let child_pad = "    ".repeat(depth + 1);
                let mut out = String::from("(\n");
                for (key, value) in fields {
                    out.push_str(&child_pad);
                    out.push_str(key);
                    out.push_str(": ");
                    out.push_str(&value.render(depth + 1));
                    out.push_str(",\n");
                }
                out.push_str(&pad);
                out.push(')');
                out
            }
        }
    }
}

pub(super) fn escape_ron(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            ctrl if ctrl.is_control() => out.push_str(&format!("\\u{{{:x}}}", u32::from(ctrl))),
            normal => out.push(normal),
        }
    }
    out
}

/// Eight-digit `#rrggbbaa` string: six-digit input gets `alpha`, existing
/// eight-digit input keeps its alpha.
fn hex_with_alpha(hex: &str, alpha: &str) -> String {
    let normalized = normalize_hex(hex).unwrap_or_else(|_| "#000000".to_string());
    let body = normalized.trim_start_matches('#');
    if body.len() == 6 {
        format!("#{body}{alpha}")
    } else {
        format!("#{body}")
    }
}

fn color(hex: &str, alpha: &str) -> Ron {
    Ron::Str(hex_with_alpha(hex, alpha))
}

fn ron_f32(value: f32) -> String {
    let mut text = format!("{value}");
    if !text.chars().any(|ch| matches!(ch, '.' | 'e' | 'E')) {
        text.push_str(".0");
    }
    text
}

fn radii(values: [f32; 4]) -> Ron {
    Ron::Tuple(
        values
            .iter()
            .map(|value| Ron::Number(ron_f32(*value)))
            .collect(),
    )
}

/// Neutral widget component derived from `base`/`on`, with `primary` accents.
fn neutral(base: &str, on: &str, primary: &str, alpha: &str) -> Ron {
    Ron::Struct(vec![
        ("base", color(&mix(base, on, 0.08), alpha)),
        ("hover", color(&mix(base, on, 0.12), alpha)),
        ("pressed", color(&mix(base, on, 0.16), alpha)),
        ("selected", color(primary, alpha)),
        ("selected_text", color(&contrast_on(primary), alpha)),
        ("focus", color(primary, alpha)),
        ("divider", color(&mix(base, on, 0.20), alpha)),
        ("on", color(on, alpha)),
        ("disabled", color(&mix(base, on, 0.10), alpha)),
        ("on_disabled", color(&mix(on, base, 0.5), alpha)),
        ("border", color(&mix(base, on, 0.25), alpha)),
        ("disabled_border", color(&mix(base, on, 0.12), alpha)),
    ])
}

fn accented(hex: &str, alpha: &str) -> Ron {
    let on = contrast_on(hex);
    Ron::Struct(vec![
        ("base", color(hex, alpha)),
        ("hover", color(&mix(hex, &on, 0.12), alpha)),
        ("pressed", color(&mix(hex, &on, 0.22), alpha)),
        ("selected", color(hex, alpha)),
        ("selected_text", color(&on, alpha)),
        ("focus", color(hex, alpha)),
        ("divider", color(&mix(hex, &on, 0.35), alpha)),
        ("on", color(&on, alpha)),
        ("disabled", color(&mix(hex, &on, 0.45), alpha)),
        ("on_disabled", color(&mix(&on, hex, 0.30), alpha)),
        ("border", color(&mix(hex, &on, 0.40), alpha)),
        ("disabled_border", color(&mix(hex, &on, 0.20), alpha)),
    ])
}

fn container(base: &str, on: &str, primary: &str, alpha: &str) -> Ron {
    Ron::Struct(vec![
        ("base", color(base, alpha)),
        ("component", neutral(base, on, primary, alpha)),
        ("divider", color(&mix(base, on, 0.25), alpha)),
        ("on", color(on, alpha)),
        ("small_widget", color(&mix(base, on, 0.06), alpha)),
    ])
}

fn palette(snap: &ThemeSnapshot, dark_theme: bool) -> Ron {
    let colors = &snap.colors;
    let background = colors.background.as_str();
    let foreground = colors.foreground.as_str();
    let name = format!("desktop-settings-{}", snap.source.as_str());
    let defaults = if dark_theme {
        &PALETTE_DARK_DEFAULTS
    } else {
        &PALETTE_LIGHT_DEFAULTS
    };
    let default = |key: &str| -> &str {
        defaults
            .iter()
            .find(|(name, _)| *name == key)
            .map_or("#000000", |(_, value)| *value)
    };
    let mut fields: Vec<(&'static str, Ron)> = vec![
        ("name", Ron::Str(name)),
        ("bright_red", color(&colors.error, "ff")),
        ("bright_green", color(&colors.success, "ff")),
        ("bright_orange", color(&colors.warning, "ff")),
        ("gray_1", color(&colors.surface, "ff")),
        (
            "gray_2",
            color(&mix(&colors.surface, foreground, 0.15), "ff"),
        ),
    ];
    for (index, key) in NEUTRAL_FIELDS.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)] // palette ramp is 0..=10
        let weight = index as f64 / 10.0;
        fields.push((*key, color(&mix(background, foreground, weight), "ff")));
    }
    fields.extend([
        ("accent_blue", color(&colors.secondary, "ff")),
        ("accent_indigo", color(default("accent_indigo"), "ff")),
        ("accent_purple", color(default("accent_purple"), "ff")),
        ("accent_pink", color(default("accent_pink"), "ff")),
        ("accent_red", color(&colors.error, "ff")),
        ("accent_orange", color(default("accent_orange"), "ff")),
        ("accent_yellow", color(&colors.warning, "ff")),
        ("accent_green", color(&colors.success, "ff")),
        ("accent_warm_grey", color(&colors.outline, "ff")),
        ("ext_warm_grey", color(default("ext_warm_grey"), "ff")),
        ("ext_orange", color(default("ext_orange"), "ff")),
        ("ext_yellow", color(default("ext_yellow"), "ff")),
        ("ext_blue", color(default("ext_blue"), "ff")),
        ("ext_purple", color(default("ext_purple"), "ff")),
        ("ext_pink", color(default("ext_pink"), "ff")),
        ("ext_indigo", color(default("ext_indigo"), "ff")),
    ]);
    Ron::Struct(fields)
}

fn corner_radii(snap: &ThemeSnapshot) -> Ron {
    let (radius_0, xs, s, m, l, xl) = snap.corner_radius.map_or(
        (
            [0.0; 4], [4.0; 4], [8.0; 4], [16.0; 4], [32.0; 4], [160.0; 4],
        ),
        |radius| {
            #[allow(clippy::cast_precision_loss)] // small UI radius
            let value = [radius as f32; 4];
            (value, value, value, value, value, value)
        },
    );
    Ron::Struct(vec![
        ("radius_0", radii(radius_0)),
        ("radius_xs", radii(xs)),
        ("radius_s", radii(s)),
        ("radius_m", radii(m)),
        ("radius_l", radii(l)),
        ("radius_xl", radii(xl)),
    ])
}

fn spacing() -> Ron {
    Ron::Struct(
        SPACING_FIELDS
            .iter()
            .map(|(key, value)| (*key, Ron::Number(value.to_string())))
            .collect(),
    )
}

fn font_config(family: &str, weight: u16) -> Ron {
    Ron::Struct(vec![
        ("family", Ron::Str(family.to_string())),
        ("weight", Ron::Symbol(iced_weight_name(weight))),
        ("stretch", Ron::Symbol("Normal")),
        ("style", Ron::Symbol("Normal")),
    ])
}

fn alpha_map() -> Ron {
    Ron::Struct(
        ALPHA_MAP_FIELDS
            .iter()
            .map(|(key, value)| (*key, Ron::Number(ron_f32(*value))))
            .collect(),
    )
}

fn theme_fields(snap: &ThemeSnapshot, dark_theme: bool) -> Vec<(&'static str, Ron)> {
    let colors = &snap.colors;
    let background = colors.background.as_str();
    let foreground = colors.foreground.as_str();
    let primary = colors.primary.as_str();
    let plain = neutral(background, foreground, primary, "ff");
    let primary_base = mix(background, foreground, 0.10);
    let secondary_base = mix(background, foreground, 0.14);
    let mut fields: Vec<(&'static str, Ron)> = vec![
        (
            "name",
            Ron::Str(format!("desktop-settings-{}", snap.source.as_str())),
        ),
        (
            "background",
            container(background, foreground, primary, "ff"),
        ),
        (
            "primary",
            container(&primary_base, foreground, primary, "ff"),
        ),
        (
            "secondary",
            container(&secondary_base, foreground, primary, "ff"),
        ),
        (
            "transparent_background",
            container(background, foreground, primary, TRANSPARENT_ALPHA),
        ),
        (
            "transparent_primary",
            container(&primary_base, foreground, primary, TRANSPARENT_ALPHA),
        ),
        (
            "transparent_secondary",
            container(&secondary_base, foreground, primary, TRANSPARENT_ALPHA),
        ),
        ("button", plain.clone()),
        ("accent", accented(primary, "ff")),
        ("success", accented(&colors.success, "ff")),
        ("destructive", accented(&colors.error, "ff")),
        ("warning", accented(&colors.warning, "ff")),
        ("accent_button", accented(primary, "ff")),
        ("success_button", accented(&colors.success, "ff")),
        ("destructive_button", accented(&colors.error, "ff")),
        ("warning_button", accented(&colors.warning, "ff")),
        ("icon_button", plain.clone()),
        ("link_button", plain.clone()),
        ("list_button", plain.clone()),
        ("text_button", plain),
        ("palette", palette(snap, dark_theme)),
        ("spacing", spacing()),
        ("corner_radii", corner_radii(snap)),
        ("is_dark", Ron::Bool(dark_theme)),
        ("is_high_contrast", Ron::Bool(false)),
        (
            "gaps",
            Ron::Tuple(vec![
                Ron::Number("0".to_string()),
                Ron::Number("8".to_string()),
            ]),
        ),
        ("active_hint", Ron::Number("3".to_string())),
        ("window_hint", Ron::Symbol("None")),
        ("frosted", Ron::Symbol("Medium")),
        ("frosted_windows", Ron::Bool(false)),
        ("frosted_system_interface", Ron::Bool(false)),
        ("frosted_panel", Ron::Bool(false)),
        ("frosted_applets", Ron::Bool(false)),
        ("frosted_maximized_apps", Ron::Bool(false)),
        ("alpha_map", alpha_map()),
        ("shade", color(&mix(background, "#000000", 0.45), "ff")),
        ("accent_text", Ron::Symbol("None")),
        ("control_tint", Ron::Symbol("None")),
        ("text_tint", Ron::Symbol("None")),
    ];
    if font_enabled(snap) {
        fields.push(("font", font_config(&snap.fonts.ui, snap.fonts.weight)));
        fields.push(("mono_font", font_config(mono_font(snap), snap.fonts.weight)));
    }
    fields
}

/// Write Dark, Light, then Mode (`auto_switch` then `is_dark` last).
pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let cosmic = roots.config_home.join("cosmic");
    for (id, dark_theme) in [(DARK_ID, true), (LIGHT_ID, false)] {
        let dir = cosmic.join(id).join("v2");
        mkdir_under_home(&roots.config_home, &dir)?;
        for (field, value) in theme_fields(snap, dark_theme) {
            write_under_home(
                &roots.config_home,
                &dir.join(field),
                value.render(0).as_bytes(),
            )?;
        }
    }

    let mode_dir = cosmic.join(MODE_ID).join("v1");
    mkdir_under_home(&roots.config_home, &mode_dir)?;
    let existing_auto_switch = read_under_home(&roots.config_home, &mode_dir.join("auto_switch"))?;
    let auto_switch = match existing_auto_switch.trim() {
        "true" => true,
        "false" => false,
        _ => false,
    };
    let auto_text = if auto_switch { "true" } else { "false" };
    write_under_home(
        &roots.config_home,
        &mode_dir.join("auto_switch"),
        auto_text.as_bytes(),
    )?;
    let dark_text = if snap.dark { "true" } else { "false" };
    write_under_home(
        &roots.config_home,
        &mode_dir.join("is_dark"),
        dark_text.as_bytes(),
    )?;
    Ok(Applied::Wrote(
        "CosmicTheme.Dark + Light + Mode.is_dark".to_string(),
    ))
}
