// SPDX-License-Identifier: GPL-3.0-or-later
// Color syntax matches Veila 0.6.0 `config/color.rs`
// (commit bce390b5073dd5891b884ae4b7d69cc48523af71): RGB/RGBA arrays,
// `#RRGGBB`/`#RRGGBBAA`, `rgb(r, g, b)`, `rgba(r, g, b, alpha)`.

use toml::Value;

pub(crate) fn validate_toml_color(value: &Value) -> Result<(), String> {
    match value {
        Value::String(text) => validate_color_text(text),
        Value::Array(items) => validate_color_array(items),
        other => Err(format!(
            "expected a color string or RGB/RGBA array, got {}",
            toml_kind(other)
        )),
    }
}

pub(crate) fn toml_kind(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "string",
        Value::Integer(_) => "integer",
        Value::Float(_) => "float",
        Value::Boolean(_) => "boolean",
        Value::Datetime(_) => "datetime",
        Value::Array(_) => "array",
        Value::Table(_) => "table",
    }
}

fn validate_color_array(items: &[Value]) -> Result<(), String> {
    if items.len() != 3 && items.len() != 4 {
        return Err(format!(
            "color arrays must have 3 or 4 components, got {}",
            items.len()
        ));
    }
    for (index, item) in items.iter().enumerate() {
        let Some(component) = item.as_integer() else {
            return Err(format!(
                "color component {index} must be an integer 0..=255, got {}",
                toml_kind(item)
            ));
        };
        if !(0..=255).contains(&component) {
            return Err(format!("color component {index} is outside 0..=255"));
        }
    }
    Ok(())
}

fn validate_color_text(input: &str) -> Result<(), String> {
    let text = input.trim();
    if let Some(hex) = text.strip_prefix('#') {
        return validate_hex(hex);
    }
    if let Some(body) = text
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return validate_function(body, 3, false);
    }
    if let Some(body) = text
        .strip_prefix("rgba(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return validate_function(body, 4, true);
    }
    Err("unsupported color format".to_owned())
}

fn validate_hex(hex: &str) -> Result<(), String> {
    if hex.len() != 6 && hex.len() != 8 {
        return Err("hex colors must be #RRGGBB or #RRGGBBAA".to_owned());
    }
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("invalid hex component".to_owned());
    }
    Ok(())
}

fn validate_function(body: &str, expected: usize, alpha: bool) -> Result<(), String> {
    let parts: Vec<&str> = body.split(',').map(str::trim).collect();
    if parts.len() != expected {
        return Err(format!(
            "expected {expected} components in {}",
            if alpha { "rgba" } else { "rgb" }
        ));
    }
    for part in &parts[..3] {
        parse_u8_digits(part, "invalid color channel")?;
    }
    if alpha {
        validate_alpha(parts[3])?;
    }
    Ok(())
}

fn parse_u8_digits(part: &str, message: &str) -> Result<u8, String> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(message.to_owned());
    }
    part.parse::<u8>().map_err(|_| message.to_owned())
}

fn validate_alpha(part: &str) -> Result<(), String> {
    if let Some(raw_percent) = part.strip_suffix('%') {
        let percent = raw_percent.trim();
        if percent.is_empty() || percent.starts_with('+') || percent.starts_with('-') {
            return Err("invalid alpha percentage".to_owned());
        }
        let number = percent
            .parse::<f32>()
            .map_err(|_| "invalid alpha percentage".to_owned())?;
        return check_unit_alpha(number / 100.0);
    }
    if part.contains('.') {
        if part.starts_with('+') || part.starts_with('-') {
            return Err("invalid alpha value".to_owned());
        }
        let number = part
            .parse::<f32>()
            .map_err(|_| "invalid alpha value".to_owned())?;
        return check_unit_alpha(number);
    }
    parse_u8_digits(part, "invalid alpha channel").map(|_| ())
}

fn check_unit_alpha(value: f32) -> Result<(), String> {
    if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err("alpha must be between 0.0 and 1.0".to_owned())
    }
}
