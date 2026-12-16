//! Lossless Veila color value preserving string and RGB-array syntax.

use std::fmt;

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{self, SeqAccess, Visitor},
};

/// Veila color represented as a string or an RGB/RGBA array.
///
/// The original representation is kept so reads and applies never convert
/// between quoted colors and integer arrays unless the user edits the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Color {
    /// Original color string such as `#RRGGBB`, `#RRGGBBAA`, `rgb()`, or `rgba()`.
    String(String),
    /// Original integer array with three RGB or four RGBA components.
    Array(Vec<u8>),
}

impl Color {
    /// Validate and wrap a color string.
    pub fn parse_string(value: &str) -> Result<Self, String> {
        validate_color_string(value)?;
        Ok(Self::String(value.to_owned()))
    }

    /// Validate and wrap RGB/RGBA array components.
    pub fn parse_array(values: Vec<u8>) -> Result<Self, String> {
        validate_array_len(values.len())?;
        Ok(Self::Array(values))
    }

    /// Parse a GUI text input as either a color string or a TOML RGB array.
    pub fn parse_text(input: &str) -> Result<Self, String> {
        if input.chars().any(char::is_control) {
            return Err("color contains control characters".to_owned());
        }
        let trimmed = input.trim();
        if trimmed.starts_with('[') {
            return parse_array_text(trimmed);
        }
        Self::parse_string(input)
    }

    /// Validate this color, including manually constructed values.
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::String(value) => validate_color_string(value),
            Self::Array(values) => validate_array_len(values.len()),
        }
    }

    /// Return the string form when this color was stored as a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            Self::Array(_) => None,
        }
    }

    /// Return the array form when this color was stored as an integer array.
    #[must_use]
    pub fn as_array(&self) -> Option<&[u8]> {
        match self {
            Self::String(_) => None,
            Self::Array(values) => Some(values),
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(value) => formatter.write_str(value),
            Self::Array(values) => {
                formatter.write_str("[")?;
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str(", ")?;
                    }
                    write!(formatter, "{value}")?;
                }
                formatter.write_str("]")
            }
        }
    }
}

impl Serialize for Color {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::String(value) => serializer.serialize_str(value),
            Self::Array(values) => values.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(ColorVisitor)
    }
}

struct ColorVisitor;

impl<'de> Visitor<'de> for ColorVisitor {
    type Value = Color;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "an RGB/RGBA integer array, #RRGGBB or #RRGGBBAA hex string, or rgb()/rgba() string",
        )
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Color::parse_string(value).map_err(E::custom)
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Color::parse_string(&value).map_err(E::custom)
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut components = Vec::new();
        while let Some(component) = sequence.next_element::<ColorComponent>()? {
            components.push(component.0);
            if components.len() > 4 {
                return Err(de::Error::invalid_length(components.len(), &self));
            }
        }
        Color::parse_array(components).map_err(de::Error::custom)
    }
}

struct ColorComponent(u8);

impl<'de> Deserialize<'de> for ColorComponent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ComponentVisitor;

        impl<'a> Visitor<'a> for ComponentVisitor {
            type Value = ColorComponent;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an integer color component between 0 and 255")
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                let value = u64::try_from(value).map_err(|_| {
                    E::custom(format!("color component {value} is outside 0..=255"))
                })?;
                self.visit_u64(value)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u8::try_from(value)
                    .map(ColorComponent)
                    .map_err(|_| E::custom(format!("color component {value} is outside 0..=255")))
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if value.is_finite() {
                    Err(E::custom(format!(
                        "color component {value} must be an integer between 0 and 255"
                    )))
                } else {
                    Err(E::custom("color component must be finite"))
                }
            }
        }

        deserializer.deserialize_any(ComponentVisitor)
    }
}

fn parse_array_text(trimmed: &str) -> Result<Color, String> {
    let table: toml::Table = toml::from_str(&format!("value = {trimmed}"))
        .map_err(|error| format!("invalid RGB array color: {error}"))?;
    let Some(toml::Value::Array(items)) = table.get("value") else {
        return Err("expected an RGB/RGBA array".to_owned());
    };
    let mut values = Vec::with_capacity(items.len());
    for item in items {
        let toml::Value::Integer(component) = item else {
            return Err("RGB array color components must be integers between 0 and 255".to_owned());
        };
        let component = u8::try_from(*component)
            .map_err(|_| format!("color component {component} is outside 0..=255"))?;
        values.push(component);
    }
    Color::parse_array(values)
}

fn validate_array_len(len: usize) -> Result<(), String> {
    if matches!(len, 3 | 4) {
        Ok(())
    } else {
        Err(format!(
            "RGB array color must have 3 or 4 components, got {len}"
        ))
    }
}

fn validate_color_string(input: &str) -> Result<(), String> {
    if input.chars().any(char::is_control) {
        return Err("color contains control characters".to_owned());
    }
    let value = input.trim();
    if let Some(hex) = value.strip_prefix('#') {
        if hex.len() != 6 && hex.len() != 8 {
            return Err(format!(
                "hex colors must be #RRGGBB or #RRGGBBAA, got #{hex}"
            ));
        }
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!("invalid hex color: #{hex}"));
        }
        return Ok(());
    }
    if let Some(body) = value
        .strip_prefix("rgb(")
        .and_then(|body| body.strip_suffix(')'))
    {
        return validate_function_color(body, false);
    }
    if let Some(body) = value
        .strip_prefix("rgba(")
        .and_then(|body| body.strip_suffix(')'))
    {
        return validate_function_color(body, true);
    }
    Err(format!("unsupported color format: {value}"))
}

fn validate_function_color(body: &str, has_alpha: bool) -> Result<(), String> {
    let parts = body.split(',').map(str::trim).collect::<Vec<_>>();
    let expected = if has_alpha { 4 } else { 3 };
    if parts.len() != expected {
        return Err(format!(
            "expected {expected} components in {}({body})",
            if has_alpha { "rgba" } else { "rgb" }
        ));
    }
    for component in &parts[..3] {
        validate_channel(component)?;
    }
    if has_alpha {
        validate_alpha(parts[3])?;
    }
    Ok(())
}

fn validate_channel(component: &str) -> Result<(), String> {
    component
        .parse::<u8>()
        .map(|_| ())
        .map_err(|_| format!("invalid color channel: {component}"))
}

fn validate_alpha(component: &str) -> Result<(), String> {
    if let Some(percent) = component.strip_suffix('%') {
        let percent = percent
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("invalid alpha percentage: {component}"))?;
        let alpha = percent / 100.0;
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(format!("alpha must be between 0.0 and 1.0: {component}"));
        }
        return Ok(());
    }
    if component.contains('.') {
        let alpha = component
            .parse::<f32>()
            .map_err(|_| format!("invalid alpha value: {component}"))?;
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(format!("alpha must be between 0.0 and 1.0: {component}"));
        }
        return Ok(());
    }
    component
        .parse::<u8>()
        .map(|_| ())
        .map_err(|_| format!("invalid alpha channel: {component}"))
}
