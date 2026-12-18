// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Veila 0.6.0 config validation schema
// (crates/common/src/config/validation/schema.rs and schema/visuals.rs,
// upstream commit bce390b5073dd5891b884ae4b7d69cc48523af71).

use toml::Value;

use crate::report::{ValidationIssue, push_capped};

#[derive(Clone, Copy)]
pub(crate) enum Type {
    Any,
    Bool,
    U8,
    NonZeroU8,
    U16,
    I16,
    U64,
    Str,
    Color,
    Coordinate,
    StrList,
    Enum(&'static [&'static str]),
    Table {
        keys: &'static [Key],
        position: bool,
    },
    ArrayTable {
        keys: &'static [Key],
        position: bool,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct Key {
    pub(crate) name: &'static str,
    pub(crate) ty: Type,
    pub(crate) required: bool,
}

const fn key(name: &'static str, ty: Type) -> Key {
    Key {
        name,
        ty,
        required: false,
    }
}

const fn required(name: &'static str, ty: Type) -> Key {
    Key {
        name,
        ty,
        required: true,
    }
}

const fn table(keys: &'static [Key]) -> Type {
    Type::Table {
        keys,
        position: false,
    }
}

const fn positioned_table(keys: &'static [Key]) -> Type {
    Type::Table {
        keys,
        position: true,
    }
}

const fn array_table(keys: &'static [Key]) -> Type {
    Type::ArrayTable {
        keys,
        position: false,
    }
}

const fn positioned_array_table(keys: &'static [Key]) -> Type {
    Type::ArrayTable {
        keys,
        position: true,
    }
}

const FONT_STYLES: &[&str] = &["normal", "italic"];
const H_ALIGN: &[&str] = &["center", "left", "right"];
const V_ALIGN: &[&str] = &["top", "center", "bottom"];

const POSITION: &[Key] = &[
    key("halign", Type::Enum(H_ALIGN)),
    key("valign", Type::Enum(V_ALIGN)),
    key("x", Type::I16),
    key("y", Type::I16),
    key("relative_to", Type::Str),
];

const BACKGROUND_MODES: &[&str] = &["bundled", "file", "gradient", "layered", "radial", "solid"];
const BACKGROUND_SCALINGS: &[&str] = &["fill", "fit", "center", "tile", "stretch"];
const SLIDESHOW_ORDERS: &[&str] = &["sequence", "random"];
const SLIDESHOW_MODES: &[&str] = &["timed", "lock_only"];
const LAYERED_MODES: &[&str] = &["gradient", "radial", "solid"];
const WEATHER_UNITS: &[&str] = &["celsius", "fahrenheit"];
const INPUT_REVEAL_MODES: &[&str] = &["input", "full"];
const CLOCK_STYLES: &[&str] = &["standard", "stacked"];
const CLOCK_FORMATS: &[&str] = &["24h", "12h"];
const DATE_FORMATS: &[&str] = &[
    "long",
    "iso",
    "dmy-dots",
    "ymd-dots",
    "mdy-slash",
    "dmy-slash",
    "short",
];
const STATUS_MODES: &[&str] = &["inline", "external", "hidden"];
const REVEAL_MODES: &[&str] = &["shown", "hidden"];
const LAYER_KINDS: &[&str] = &["text", "icon"];
const BACKDROP_MODES: &[&str] = &["solid", "blur"];
const BACKDROP_SHOW_WHEN: &[&str] = &["always", "battery", "now_playing", "weather"];
const OUTPUT_UI_MODES: &[&str] = &["all", "single"];
const TOP_LEVEL: &[Key] = &[
    key("theme", Type::Any),
    key("include", Type::Any),
    key("background", table(BACKGROUND)),
    key("lock", table(LOCK)),
    key("fingerprint", table(FINGERPRINT)),
    key("idle", table(IDLE)),
    key("battery", table(BATTERY)),
    key("now_playing", table(NOW_PLAYING)),
    key("weather", table(WEATHER)),
    key("visuals", table(VISUALS)),
];

const BACKGROUND: &[Key] = &[
    key("mode", Type::Enum(BACKGROUND_MODES)),
    key("path", Type::Str),
    key("video_path", Type::Str),
    key("outputs", array_table(BACKGROUND_OUTPUT)),
    key("slideshow", table(BACKGROUND_SLIDESHOW)),
    key("color", Type::Color),
    key("scaling", Type::Enum(BACKGROUND_SCALINGS)),
    key("gradient", table(BACKGROUND_GRADIENT)),
    key("layered", table(BACKGROUND_LAYERED)),
    key("radial", table(BACKGROUND_RADIAL)),
    key("blur_strength", Type::U8),
    key("dim_strength", Type::U8),
    key("tint", Type::Color),
];

const BACKGROUND_OUTPUT: &[Key] = &[required("name", Type::Str), required("path", Type::Str)];

const BACKGROUND_SLIDESHOW: &[Key] = &[
    key("enabled", Type::Bool),
    key("directory", Type::Str),
    key("files", Type::StrList),
    key("order", Type::Enum(SLIDESHOW_ORDERS)),
    key("mode", Type::Enum(SLIDESHOW_MODES)),
    key("change_every_seconds", Type::U64),
];

const BACKGROUND_GRADIENT: &[Key] = &[
    key("top_left", Type::Color),
    key("top_right", Type::Color),
    key("bottom_left", Type::Color),
    key("bottom_right", Type::Color),
];

const BACKGROUND_RADIAL: &[Key] = &[
    key("center", Type::Color),
    key("edge", Type::Color),
    key("center_x", Type::U8),
    key("center_y", Type::U8),
    key("radius", Type::U8),
];

const BACKGROUND_LAYERED: &[Key] = &[
    key("base", table(BACKGROUND_LAYERED_BASE)),
    key("blobs", array_table(BACKGROUND_LAYERED_BLOB)),
];

const BACKGROUND_LAYERED_BASE: &[Key] = &[
    key("mode", Type::Enum(LAYERED_MODES)),
    key("color", Type::Color),
    key("gradient", table(BACKGROUND_GRADIENT)),
    key("radial", table(BACKGROUND_RADIAL)),
];

const BACKGROUND_LAYERED_BLOB: &[Key] = &[
    key("color", Type::Color),
    key("opacity", Type::U8),
    key("x", Type::U8),
    key("y", Type::U8),
    key("size", Type::U8),
];

const LOCK: &[Key] = &[
    key("acquire_timeout_seconds", Type::U64),
    key("auto_reload_config", Type::Bool),
    key("auto_reload_debounce_ms", Type::U64),
    key("log_to_file", Type::Bool),
    key("log_file_path", Type::Str),
    key("auth_backoff_base_ms", Type::U64),
    key("auth_backoff_max_seconds", Type::U64),
    key("hide_cursor", Type::Bool),
    key("allow_empty_password", Type::Bool),
    key("screen_off_seconds", Type::U64),
    key("power_off_secondary_outputs", Type::Bool),
    key("suspend_seconds", Type::U64),
    key("suspend_only_on_battery", Type::Bool),
    key("skip_suspend_while_media_playing", Type::Bool),
    key("avatar_path", Type::Str),
];

const BATTERY: &[Key] = &[
    key("enabled", Type::Bool),
    key("refresh_seconds", Type::U16),
    key("mock_percent", Type::U8),
    key("mock_charging", Type::Bool),
];

const FINGERPRINT: &[Key] = &[
    key("enabled", Type::Bool),
    key("max_failed_attempts", Type::NonZeroU8),
];

const IDLE: &[Key] = &[
    key("enabled", Type::Bool),
    key("lock_after_seconds", Type::U64),
    key("lock_before_sleep", Type::Bool),
];

const NOW_PLAYING: &[Key] = &[
    key("include_players", Type::StrList),
    key("exclude_players", Type::StrList),
];

const WEATHER: &[Key] = &[
    key("enabled", Type::Bool),
    key("location", Type::Str),
    key("latitude", Type::Coordinate),
    key("longitude", Type::Coordinate),
    key("refresh_minutes", Type::U16),
    key("unit", Type::Enum(WEATHER_UNITS)),
];

const VISUALS: &[Key] = &[
    key("input", positioned_table(INPUT)),
    key("avatar", positioned_table(AVATAR)),
    key("username", positioned_table(USERNAME)),
    key("clock", positioned_table(CLOCK)),
    key("date", positioned_table(DATE)),
    key("placeholder", table(COLOR_TOGGLE)),
    key("reveal", table(REVEAL)),
    key("status", positioned_table(STATUS)),
    key("eye", table(COLOR_TOGGLE)),
    key("caps_lock", table(COLOR_TOGGLE)),
    key("keyboard", positioned_table(ICON_CHIP)),
    key("battery", positioned_table(ICON_CHIP)),
    key("power_status", positioned_table(POWER_STATUS)),
    key("power", table(POWER)),
    key("grid", table(GRID)),
    key("weather", table(WEATHER_VISUAL)),
    key("backdrop", positioned_array_table(BACKDROP)),
    key("layer", positioned_array_table(LAYER)),
    key("now_playing", table(NOW_PLAYING_VISUAL)),
    key("outputs", table(OUTPUTS)),
    key("palette", table(PALETTE)),
];

const INPUT: &[Key] = &[
    key("placeholder", Type::Str),
    key("reveal_on_interaction", Type::Bool),
    key("reveal_mode", Type::Enum(INPUT_REVEAL_MODES)),
    key("reveal_hint", Type::Str),
    key("mask_color", Type::Color),
    key("background_color", Type::Color),
    key("border_color", Type::Color),
    key("width", Type::U16),
    key("height", Type::U16),
    key("radius", Type::U16),
    key("border_width", Type::U16),
    key("font_family", Type::Str),
    key("font_size", Type::U16),
    key("font_weight", Type::U16),
    key("font_style", Type::Enum(FONT_STYLES)),
];

const AVATAR: &[Key] = &[
    key("enabled", Type::Bool),
    key("image_path", Type::Str),
    key("size", Type::U16),
    key("radius", Type::U16),
    key("background_color", Type::Color),
    key("placeholder_padding", Type::U16),
    key("ring_color", Type::Color),
    key("ring_width", Type::U16),
    key("icon_color", Type::Color),
];

const USERNAME: &[Key] = &[
    key("enabled", Type::Bool),
    key("text", Type::Str),
    key("font_family", Type::Str),
    key("font_size", Type::U16),
    key("font_style", Type::Enum(FONT_STYLES)),
    key("font_weight", Type::U16),
    key("color", Type::Color),
];

const CLOCK: &[Key] = &[
    key("enabled", Type::Bool),
    key("style", Type::Enum(CLOCK_STYLES)),
    key("format", Type::Enum(CLOCK_FORMATS)),
    key("meridiem_font_size", Type::U16),
    key("meridiem_x", Type::I16),
    key("meridiem_y", Type::I16),
    key("font_family", Type::Str),
    key("font_weight", Type::U16),
    key("font_size", Type::U16),
    key("color", Type::Color),
    key("font_style", Type::Enum(FONT_STYLES)),
];

const DATE: &[Key] = &[
    key("enabled", Type::Bool),
    key("format", Type::Enum(DATE_FORMATS)),
    key("color", Type::Color),
    key("font_size", Type::U16),
    key("font_family", Type::Str),
    key("font_style", Type::Enum(FONT_STYLES)),
    key("font_weight", Type::U16),
];

const COLOR_TOGGLE: &[Key] = &[key("enabled", Type::Bool), key("color", Type::Color)];

const REVEAL: &[Key] = &[
    key("mode", Type::Enum(REVEAL_MODES)),
    key("text", Type::Str),
    key("font_weight", Type::U16),
    key("color", Type::Color),
    key("font_size", Type::U16),
    key("font_style", Type::Enum(FONT_STYLES)),
    key("font_family", Type::Str),
];

const STATUS: &[Key] = &[
    key("enabled", Type::Bool),
    key("mode", Type::Enum(STATUS_MODES)),
    key("color", Type::Color),
    key("pending_color", Type::Color),
    key("rejected_color", Type::Color),
];

const ICON_CHIP: &[Key] = &[
    key("enabled", Type::Bool),
    key("background_color", Type::Color),
    key("background_size", Type::U16),
    key("radius", Type::U16),
    key("color", Type::Color),
    key("size", Type::U16),
];

const POWER_STATUS: &[Key] = &[key("enabled", Type::Bool)];

const POWER: &[Key] = &[
    key("suspend", positioned_table(POWER_BUTTON)),
    key("reboot", positioned_table(POWER_BUTTON)),
    key("poweroff", positioned_table(POWER_BUTTON)),
];

const POWER_BUTTON: &[Key] = &[
    key("enabled", Type::Bool),
    key("confirm", Type::Bool),
    key("background_size", Type::U16),
    key("background_color", Type::Color),
    key("size", Type::U16),
    key("color", Type::Color),
    key("radius", Type::U16),
];

const GRID: &[Key] = &[
    key("enabled", Type::Bool),
    key("cell_size", Type::U16),
    key("color", Type::Color),
    key("major_every", Type::U8),
    key("major_color", Type::Color),
];

const WEATHER_VISUAL: &[Key] = &[
    key("icon", positioned_table(WEATHER_ICON)),
    key("temperature", positioned_table(WEATHER_TEXT)),
    key("location", positioned_table(WEATHER_TEXT)),
];

const WEATHER_ICON: &[Key] = &[
    key("enabled", Type::Bool),
    key("size", Type::U16),
    key("opacity", Type::U8),
];

const WEATHER_TEXT: &[Key] = &[
    key("enabled", Type::Bool),
    key("font_size", Type::U16),
    key("font_family", Type::Str),
    key("letter_spacing", Type::U16),
    key("font_weight", Type::U16),
    key("color", Type::Color),
    key("font_style", Type::Enum(FONT_STYLES)),
];

const BACKDROP: &[Key] = &[
    key("name", Type::Str),
    key("enabled", Type::Bool),
    key("show_when", Type::Enum(BACKDROP_SHOW_WHEN)),
    key("mode", Type::Enum(BACKDROP_MODES)),
    key("color", Type::Color),
    key("blur_strength", Type::U8),
    key("radius", Type::U16),
    key("border_color", Type::Color),
    key("border_width", Type::U16),
    key("full_width", Type::Bool),
    key("full_height", Type::Bool),
    key("inset_top", Type::U16),
    key("inset_bottom", Type::U16),
    key("inset_left", Type::U16),
    key("inset_right", Type::U16),
    key("width", Type::U16),
    key("height", Type::U16),
    key("rotate", Type::I16),
    key("z", Type::I16),
];

const LAYER: &[Key] = &[
    key("name", Type::Str),
    key("enabled", Type::Bool),
    key("kind", Type::Enum(LAYER_KINDS)),
    key("text", Type::Str),
    key("background_color", Type::Color),
    key("color", Type::Color),
    key("width", Type::U16),
    key("height", Type::U16),
    key("padding", Type::U16),
    key("radius", Type::U16),
    key("z", Type::I16),
    key("font_weight", Type::U16),
    key("font_family", Type::Str),
    key("font_style", Type::Enum(FONT_STYLES)),
    key("font_size", Type::U16),
];

const NOW_PLAYING_VISUAL: &[Key] = &[
    key("enabled", Type::Bool),
    key("fade_duration_ms", Type::U16),
    key("artwork", positioned_table(NOW_PLAYING_ARTWORK)),
    key("artist", positioned_table(NOW_PLAYING_TEXT)),
    key("title", positioned_table(NOW_PLAYING_TEXT)),
];

const NOW_PLAYING_ARTWORK: &[Key] = &[
    key("enabled", Type::Bool),
    key("opacity", Type::U8),
    key("radius", Type::U16),
    key("size", Type::U16),
];

const NOW_PLAYING_TEXT: &[Key] = &[
    key("enabled", Type::Bool),
    key("width", Type::U16),
    key("color", Type::Color),
    key("font_size", Type::U16),
    key("font_family", Type::Str),
    key("font_weight", Type::U16),
    key("font_style", Type::Enum(FONT_STYLES)),
];

const OUTPUTS: &[Key] = &[
    key("ui_mode", Type::Enum(OUTPUT_UI_MODES)),
    key("ui_output", Type::Str),
];

const PALETTE: &[Key] = &[
    key("foreground", Type::Color),
    key("muted", Type::Color),
    key("pending", Type::Color),
    key("rejected", Type::Color),
];

pub(crate) fn check_unknown_keys(
    source_label: &Option<String>,
    value: &Value,
    warnings: &mut Vec<ValidationIssue>,
) {
    check_unknown_table(source_label, value, TOP_LEVEL, "", false, warnings);
}

fn check_unknown_table(
    source_label: &Option<String>,
    value: &Value,
    keys: &'static [Key],
    prefix: &str,
    allow_position: bool,
    warnings: &mut Vec<ValidationIssue>,
) {
    let Some(table) = value.as_table() else {
        return;
    };
    for (key, value) in table {
        let path = child_path(prefix, key);
        let Some(rule) = find_key(keys, key)
            .or_else(|| allow_position.then(|| find_key(POSITION, key)).flatten())
        else {
            let message = match source_label {
                Some(source) => format!("{source}: {path}: unknown configuration key `{key}`"),
                None => format!("{path}: unknown configuration key `{key}`"),
            };
            push_capped(warnings, ValidationIssue::new(message));
            continue;
        };
        check_unknown_nested(source_label, value, rule.ty, &path, warnings);
    }
}

fn check_unknown_nested(
    source_label: &Option<String>,
    value: &Value,
    ty: Type,
    path: &str,
    warnings: &mut Vec<ValidationIssue>,
) {
    match ty {
        Type::Table { keys, position } => {
            check_unknown_table(source_label, value, keys, path, position, warnings);
        }
        Type::ArrayTable { keys, position } => {
            let Some(items) = value.as_array() else {
                return;
            };
            for (index, item) in items.iter().enumerate() {
                let item_path = format!("{path}[{index}]");
                check_unknown_table(source_label, item, keys, &item_path, position, warnings);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_lines)]
pub(crate) fn validate_typed(value: &Value, errors: &mut Vec<ValidationIssue>) {
    validate_table_typed(value, TOP_LEVEL, "", false, errors);
}

fn validate_table_typed(
    value: &Value,
    keys: &'static [Key],
    prefix: &str,
    allow_position: bool,
    errors: &mut Vec<ValidationIssue>,
) {
    let Some(table) = value.as_table() else {
        return;
    };
    for rule in keys {
        if rule.required && !table.contains_key(rule.name) {
            push_capped(
                errors,
                ValidationIssue::at(
                    child_path(prefix, rule.name),
                    format!("missing required key `{}`", rule.name),
                ),
            );
        }
    }
    let position_keys = if allow_position { POSITION } else { &[] };
    for (key, item) in table {
        let path = child_path(prefix, key);
        let Some(rule) = find_key(keys, key).or_else(|| find_key(position_keys, key)) else {
            continue;
        };
        validate_value_typed(item, rule.ty, &path, errors);
    }
}

fn validate_value_typed(value: &Value, ty: Type, path: &str, errors: &mut Vec<ValidationIssue>) {
    match ty {
        Type::Any => {}
        Type::Bool => {
            if value.as_bool().is_none() {
                push_capped(errors, type_error(path, "boolean", value));
            }
        }
        Type::U8 => check_integer(value, path, 0, 255, errors),
        Type::NonZeroU8 => check_integer(value, path, 1, 255, errors),
        Type::U16 => check_integer(value, path, 0, 65_535, errors),
        Type::I16 => check_integer(value, path, -32_768, 32_767, errors),
        Type::U64 => check_integer(value, path, 0, i64::MAX, errors),
        Type::Str => {
            if value.as_str().is_none() {
                push_capped(errors, type_error(path, "string", value));
            }
        }
        Type::Color => {
            if let Err(message) = crate::color::validate_toml_color(value) {
                push_capped(errors, ValidationIssue::at(path, message));
            }
        }
        Type::Coordinate => {
            if let Err(message) = validate_coordinate(value) {
                push_capped(errors, ValidationIssue::at(path, message));
            }
        }
        Type::StrList => match value.as_array() {
            Some(items) => {
                for (index, item) in items.iter().enumerate() {
                    if item.as_str().is_none() {
                        push_capped(
                            errors,
                            type_error(&format!("{path}[{index}]"), "string", item),
                        );
                    }
                }
            }
            None => push_capped(errors, type_error(path, "array of strings", value)),
        },
        Type::Enum(allowed) => match value.as_str() {
            Some(text) if allowed.contains(&text) => {}
            Some(_) => push_capped(
                errors,
                ValidationIssue::at(
                    path,
                    format!("invalid value; expected one of: {}", allowed.join(", ")),
                ),
            ),
            None => push_capped(errors, type_error(path, "string", value)),
        },
        Type::Table { keys, position } => match value.as_table() {
            Some(_) => validate_table_typed(value, keys, path, position, errors),
            None => push_capped(errors, type_error(path, "table", value)),
        },
        Type::ArrayTable { keys, position } => match value.as_array() {
            Some(items) => {
                for (index, item) in items.iter().enumerate() {
                    let item_path = format!("{path}[{index}]");
                    if item.as_table().is_some() {
                        validate_table_typed(item, keys, &item_path, position, errors);
                    } else {
                        push_capped(errors, type_error(&item_path, "table", item));
                    }
                }
            }
            None => push_capped(errors, type_error(path, "array of tables", value)),
        },
    }
}

fn validate_coordinate(value: &Value) -> Result<(), String> {
    let number = match value {
        Value::Float(number) => *number,
        Value::Integer(number) => *number as f64,
        _ => return Err("expected a number coordinate".to_owned()),
    };
    if !number.is_finite() {
        return Err("coordinate must be finite".to_owned());
    }
    let scaled = (number * 1_000_000.0).round();
    if scaled < f64::from(i32::MIN) || scaled > f64::from(i32::MAX) {
        return Err("coordinate is out of range".to_owned());
    }
    Ok(())
}

fn type_error(path: &str, expected: &str, value: &Value) -> ValidationIssue {
    let found = crate::color::toml_kind(value);
    ValidationIssue::at(path, format!("expected {expected}, got {found}"))
}

fn check_integer(value: &Value, path: &str, min: i64, max: i64, errors: &mut Vec<ValidationIssue>) {
    match value.as_integer() {
        Some(number) if (min..=max).contains(&number) => {}
        Some(_) => push_capped(
            errors,
            ValidationIssue::at(path, format!("integer is outside {min}..={max}")),
        ),
        None => push_capped(errors, type_error(path, "integer", value)),
    }
}

fn find_key(keys: &'static [Key], name: &str) -> Option<Key> {
    keys.iter().find(|rule| rule.name == name).copied()
}

fn child_path(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_owned()
    } else {
        format!("{prefix}.{key}")
    }
}
