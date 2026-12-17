//! Ashell palette source: read `[appearance]` from the lossless Ashell config
//! into the shared normalized snapshot. The Ashell file is read-only here:
//! every writer targets other applications' files under the user home.

use desktop_settings_model::ashell::AshellConfig;

use super::color::{luminance, mix, normalize_hex, sane_label};
use super::{ThemeColors, ThemeFonts, ThemeSnapshot, ThemeSource, ThemingError};

const DEFAULT_BACKGROUND: &str = "#1a1b26";
const DEFAULT_BACKGROUND_WEAK: &str = "#24273a";
const DEFAULT_BACKGROUND_STRONG: &str = "#414868";
const DEFAULT_PRIMARY: &str = "#7aa2f7";
const DEFAULT_SUCCESS: &str = "#9ece6a";
const DEFAULT_WARNING: &str = "#e0af68";
const DEFAULT_DANGER: &str = "#f7768e";
const DEFAULT_TEXT: &str = "#a9b1d6";

/// Parse an Ashell TOML config into a normalized snapshot.
pub(super) fn snapshot(source: &str) -> Result<ThemeSnapshot, ThemingError> {
    let config = AshellConfig::parse(source)
        .map_err(|error| ThemingError::Invalid(format!("parse ashell config: {error}")))?;
    let values = config.values();
    let appearance = values.appearance.as_ref();

    let background = match appearance.and_then(|a| a.background_color.as_ref()) {
        Some(value) => parse_color(Some(value), None, "appearance.background_color")?,
        None => ParsedColor {
            base: Some(normalize_hex(DEFAULT_BACKGROUND)?),
            weak: Some(normalize_hex(DEFAULT_BACKGROUND_WEAK)?),
            strong: Some(normalize_hex(DEFAULT_BACKGROUND_STRONG)?),
            neutral: None,
        },
    };
    let primary = parse_color(
        appearance.and_then(|a| a.primary_color.as_ref()),
        Some(DEFAULT_PRIMARY),
        "appearance.primary_color",
    )?;
    let success = parse_color(
        appearance.and_then(|a| a.success_color.as_ref()),
        Some(DEFAULT_SUCCESS),
        "appearance.success_color",
    )?;
    let warning = parse_color(
        appearance.and_then(|a| a.warning_color.as_ref()),
        Some(DEFAULT_WARNING),
        "appearance.warning_color",
    )?;
    let danger = parse_color(
        appearance.and_then(|a| a.danger_color.as_ref()),
        Some(DEFAULT_DANGER),
        "appearance.danger_color",
    )?;
    let text = parse_color(
        appearance.and_then(|a| a.text_color.as_ref()),
        Some(DEFAULT_TEXT),
        "appearance.text_color",
    )?;

    let bg = background
        .base
        .ok_or_else(|| ThemingError::Invalid("missing background color".to_string()))?;
    let primary = primary
        .base
        .ok_or_else(|| ThemingError::Invalid("missing primary color".to_string()))?;
    let success = success
        .base
        .ok_or_else(|| ThemingError::Invalid("missing success color".to_string()))?;
    let warning = warning
        .base
        .ok_or_else(|| ThemingError::Invalid("missing warning color".to_string()))?;
    let error = danger
        .base
        .ok_or_else(|| ThemingError::Invalid("missing danger color".to_string()))?;
    let foreground = text
        .base
        .ok_or_else(|| ThemingError::Invalid("missing text color".to_string()))?;

    let surface = background
        .weak
        .or_else(|| background.neutral.clone())
        .unwrap_or_else(|| mix(&bg, &foreground, 0.06));
    let outline = background
        .strong
        .or(background.neutral)
        .unwrap_or_else(|| mix(&bg, &foreground, 0.3));
    let secondary = mix(&primary, &bg, 0.65);
    let muted = mix(&bg, &foreground, 0.55);

    let workspace_colors = parse_color_list(
        appearance.and_then(|a| a.workspace_colors.as_deref()),
        &[DEFAULT_PRIMARY, DEFAULT_SUCCESS],
        "appearance.workspace_colors",
    )?;
    let special_workspace_colors = parse_color_list(
        appearance.and_then(|a| a.special_workspace_colors.as_deref()),
        &[],
        "appearance.special_workspace_colors",
    )?;

    let font_name = appearance.and_then(|a| a.font_name.as_deref());
    let ui = match font_name {
        Some(name) => {
            if !sane_label(name) {
                return Err(ThemingError::Invalid(format!(
                    "invalid appearance.font_name label: {name}"
                )));
            }
            name.to_string()
        }
        None => String::new(),
    };
    let weight = match appearance.and_then(|a| a.font_weight.as_deref()) {
        Some(name) => font_weight_value(name).ok_or_else(|| {
            ThemingError::Invalid(format!("invalid appearance.font_weight: {name}"))
        })?,
        None => 400,
    };
    let scale = appearance.and_then(|a| a.scale_factor).unwrap_or(1.0);
    if !scale.is_finite() || scale <= 0.0 || scale > 2.0 {
        return Err(ThemingError::Invalid(format!(
            "invalid appearance.scale_factor: {scale}"
        )));
    }

    let corner_radius = corner_radius(appearance)?;

    Ok(ThemeSnapshot {
        source: ThemeSource::Ashell,
        name: ThemeSource::Ashell.as_str().to_string(),
        dark: luminance(&bg) < 0.5,
        colors: ThemeColors {
            background: bg,
            foreground,
            primary,
            secondary,
            surface,
            error,
            success,
            warning,
            outline,
            muted,
        },
        fonts: ThemeFonts {
            ui,
            mono: "Monospace".to_string(),
            weight,
            scale,
        },
        corner_radius,
        icon_theme: None,
        cursor: None,
        workspace_colors,
        special_workspace_colors,
    })
}

/// Raw parsed color fields: base plus optional background/appearance tokens.
#[derive(Default)]
struct ParsedColor {
    base: Option<String>,
    weak: Option<String>,
    neutral: Option<String>,
    strong: Option<String>,
}

fn parse_color(
    value: Option<&toml::Value>,
    default: Option<&str>,
    label: &str,
) -> Result<ParsedColor, ThemingError> {
    let Some(value) = value else {
        return Ok(ParsedColor {
            base: default.map(normalize_hex).transpose()?,
            ..ParsedColor::default()
        });
    };
    let mut parsed = ParsedColor::default();
    match value {
        toml::Value::String(text) => {
            parsed.base = Some(normalize_hex(text)?);
            Ok(parsed)
        }
        toml::Value::Table(table) => {
            for (key, slot) in [
                ("base", &mut parsed.base),
                ("weak", &mut parsed.weak),
                ("neutral", &mut parsed.neutral),
                ("strong", &mut parsed.strong),
            ] {
                if let Some(field) = table.get(key) {
                    let text = field.as_str().ok_or_else(|| {
                        ThemingError::Invalid(format!("{label}.{key} must be a hex string"))
                    })?;
                    *slot = Some(normalize_hex(text)?);
                }
            }
            // Complete background/appearance tables may carry extra color
            // tokens; validate their hex values even when unused downstream.
            for extra in ["weakest", "weaker", "stronger", "strongest", "text"] {
                if let Some(field) = table.get(extra) {
                    let text = field.as_str().ok_or_else(|| {
                        ThemingError::Invalid(format!("{label}.{extra} must be a hex string"))
                    })?;
                    normalize_hex(text)?;
                }
            }
            if parsed.base.is_none() {
                return Err(ThemingError::Invalid(format!(
                    "{label} table must define base"
                )));
            }
            Ok(parsed)
        }
        _ => Err(ThemingError::Invalid(format!(
            "{label} must be a hex string or a table with base"
        ))),
    }
}

fn parse_color_list(
    values: Option<&[toml::Value]>,
    default: &[&str],
    label: &str,
) -> Result<Vec<String>, ThemingError> {
    let Some(values) = values else {
        return default
            .iter()
            .map(|value| normalize_hex(value))
            .collect::<Result<Vec<_>, _>>();
    };
    let mut colors = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        let item_label = format!("{label}[{index}]");
        let parsed = parse_color(Some(value), None, &item_label)?;
        let base = parsed
            .base
            .ok_or_else(|| ThemingError::Invalid(format!("{item_label} missing color")))?;
        colors.push(base);
    }
    Ok(colors)
}

fn font_weight_value(name: &str) -> Option<u16> {
    match name {
        "thin" => Some(100),
        "extralight" => Some(200),
        "light" => Some(300),
        "normal" => Some(400),
        "medium" => Some(500),
        "semibold" => Some(600),
        "bold" => Some(700),
        "extrabold" => Some(800),
        "black" => Some(900),
        _ => None,
    }
}

fn corner_radius(
    appearance: Option<&desktop_settings_model::ashell::Appearance>,
) -> Result<Option<u32>, ThemingError> {
    let Some(appearance) = appearance else {
        return Ok(None);
    };
    if let Some(bar) = appearance.bar.as_ref()
        && let Some(radius) = bar.radius.as_ref()
    {
        let value = radius_value(radius, "appearance.bar.radius")?;
        if value > 0 {
            return Ok(Some(value));
        }
    }
    if let Some(modules) = appearance.modules.as_ref()
        && let Some(value) = module_radius(modules, "appearance.modules")?
    {
        return Ok(Some(value));
    }
    Ok(None)
}

/// Ashell `RadiusSize` token to pixels (`theme.rs` default Radius scale).
fn radius_token(token: &str, label: &str) -> Result<u32, ThemingError> {
    match token {
        "none" => Ok(0),
        "sm" => Ok(4),
        "md" => Ok(8),
        "lg" => Ok(16),
        "xl" => Ok(32),
        _ => Err(ThemingError::Invalid(format!(
            "invalid radius token in {label}: {token}"
        ))),
    }
}

fn radius_value(value: &toml::Value, label: &str) -> Result<u32, ThemingError> {
    match value {
        toml::Value::String(token) => radius_token(token, label),
        toml::Value::Array(items) => {
            if !matches!(items.len(), 1 | 2 | 4) {
                return Err(ThemingError::Invalid(format!(
                    "{label} expects 1, 2, or 4 radius values"
                )));
            }
            let mut max = 0;
            for item in items {
                let token = item.as_str().ok_or_else(|| {
                    ThemingError::Invalid(format!("{label} radius values must be strings"))
                })?;
                max = max.max(radius_token(token, label)?);
            }
            Ok(max)
        }
        _ => Err(ThemingError::Invalid(format!(
            "{label} must be a radius token or array of tokens"
        ))),
    }
}

fn module_radius(value: &toml::Value, label: &str) -> Result<Option<u32>, ThemingError> {
    let Some(table) = value.as_table() else {
        return Err(ThemingError::Invalid(format!("{label} must be a table")));
    };
    if let Some(radius) = table.get("radius") {
        let resolved = radius_value(radius, label)?;
        return Ok((resolved > 0).then_some(resolved));
    }
    let mut keys: Vec<&String> = table.keys().collect();
    keys.sort();
    for key in keys {
        if let Some(child) = table.get(key)
            && child.is_table()
            && let Some(found) = module_radius(child, &format!("{label}.{key}"))?
        {
            return Ok(Some(found));
        }
    }
    Ok(None)
}
