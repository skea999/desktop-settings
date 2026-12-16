//! Closed enum validation shared by Veila readers, appliers, CLI, and GUI.

use serde::{Deserialize, Deserializer, de};

pub const BACKGROUND_MODES: &[&str] =
    &["bundled", "file", "gradient", "layered", "radial", "solid"];
pub const BACKGROUND_SCALINGS: &[&str] = &["fill", "fit", "center", "tile", "stretch"];
pub const SLIDESHOW_ORDERS: &[&str] = &["sequence", "random"];
pub const SLIDESHOW_MODES: &[&str] = &["timed", "lock_only"];
pub const LAYERED_BASE_MODES: &[&str] = &["gradient", "radial", "solid"];
pub const WEATHER_UNITS: &[&str] = &["celsius", "fahrenheit"];
pub const FONT_STYLES: &[&str] = &["normal", "italic"];
pub const INPUT_REVEAL_MODES: &[&str] = &["input", "full"];
pub const CLOCK_STYLES: &[&str] = &["standard", "stacked"];
pub const CLOCK_FORMATS: &[&str] = &["24h", "12h"];
pub const DATE_FORMATS: &[&str] = &[
    "long",
    "iso",
    "dmy-dots",
    "ymd-dots",
    "mdy-slash",
    "dmy-slash",
    "short",
];
pub const STATUS_MODES: &[&str] = &["inline", "external", "hidden"];
pub const REVEAL_MODES: &[&str] = &["shown", "hidden"];
pub const LAYER_KINDS: &[&str] = &["text", "icon"];
pub const BACKDROP_MODES: &[&str] = &["solid", "blur"];
pub const BACKDROP_SHOW_WHEN: &[&str] = &["always", "battery", "now_playing", "weather"];
pub const OUTPUT_UI_MODES: &[&str] = &["all", "single"];
pub const HORIZONTAL_ALIGN: &[&str] = &["center", "left", "right"];
pub const VERTICAL_ALIGN: &[&str] = &["top", "center", "bottom"];

pub(crate) fn validate_choice(field: &str, value: &str, allowed: &[&str]) -> Result<(), String> {
    if value.chars().any(char::is_control) {
        return Err(format!(
            "invalid Veila {field} value: control characters are not allowed"
        ));
    }
    if allowed.contains(&value) {
        return Ok(());
    }
    Err(format!(
        "invalid Veila {field} value `{value}`; expected one of: {}",
        allowed.join(", ")
    ))
}

fn deserialize_choice<'de, D>(
    deserializer: D,
    field: &str,
    allowed: &[&str],
) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    if let Some(text) = value.as_deref() {
        validate_choice(field, text, allowed).map_err(de::Error::custom)?;
    }
    Ok(value)
}

macro_rules! choice_deserializer {
    ($name:ident, $field:literal, $allowed:ident) => {
        pub(crate) fn $name<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserialize_choice(deserializer, $field, $allowed)
        }
    };
}

choice_deserializer!(
    deserialize_background_mode,
    "background.mode",
    BACKGROUND_MODES
);
choice_deserializer!(
    deserialize_background_scaling,
    "background.scaling",
    BACKGROUND_SCALINGS
);
choice_deserializer!(
    deserialize_slideshow_order,
    "background.slideshow.order",
    SLIDESHOW_ORDERS
);
choice_deserializer!(
    deserialize_slideshow_mode,
    "background.slideshow.mode",
    SLIDESHOW_MODES
);
choice_deserializer!(
    deserialize_layered_base_mode,
    "background.layered.base.mode",
    LAYERED_BASE_MODES
);
choice_deserializer!(deserialize_weather_unit, "weather.unit", WEATHER_UNITS);
choice_deserializer!(deserialize_font_style, "font_style", FONT_STYLES);
choice_deserializer!(
    deserialize_input_reveal_mode,
    "visuals.input.reveal_mode",
    INPUT_REVEAL_MODES
);
choice_deserializer!(deserialize_clock_style, "visuals.clock.style", CLOCK_STYLES);
choice_deserializer!(
    deserialize_clock_format,
    "visuals.clock.format",
    CLOCK_FORMATS
);
choice_deserializer!(deserialize_date_format, "visuals.date.format", DATE_FORMATS);
choice_deserializer!(deserialize_status_mode, "visuals.status.mode", STATUS_MODES);
choice_deserializer!(deserialize_reveal_mode, "visuals.reveal.mode", REVEAL_MODES);
choice_deserializer!(deserialize_layer_kind, "visuals.layer.kind", LAYER_KINDS);
choice_deserializer!(
    deserialize_backdrop_mode,
    "visuals.backdrop.mode",
    BACKDROP_MODES
);
choice_deserializer!(
    deserialize_backdrop_show_when,
    "visuals.backdrop.show_when",
    BACKDROP_SHOW_WHEN
);
choice_deserializer!(
    deserialize_outputs_ui_mode,
    "visuals.outputs.ui_mode",
    OUTPUT_UI_MODES
);
choice_deserializer!(deserialize_halign, "halign", HORIZONTAL_ALIGN);
choice_deserializer!(deserialize_valign, "valign", VERTICAL_ALIGN);
