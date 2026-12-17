//! Niri typed values and lossless KDL reader/applier.

use std::ops::Range;
use std::path::Path;

use kdl::{KdlDocument, KdlEntry, KdlValue};

pub mod apply;
pub mod read;
pub mod values;
pub mod wallpaper;

pub use read::NiriConfig;
pub use values::{
    NiriAnimation, NiriBindAction, NiriBindArg, NiriDebug, NiriEdgeGesture, NiriEnvVar,
    NiriFloatingPosition, NiriGestures, NiriGradient, NiriHotCorners, NiriKeybind, NiriLayerRule,
    NiriLayoutBorder, NiriLayoutInsertHint, NiriLayoutPart, NiriLayoutShadow,
    NiriLayoutTabIndicator, NiriOutput, NiriPosition, NiriRecentWindowAction, NiriRecentWindowBind,
    NiriRecentWindowFilter, NiriRecentWindowScope, NiriRuleMatch, NiriRuleShadow,
    NiriRuleShadowOffset, NiriRuleSize, NiriSpawn, NiriSpring, NiriStruts, NiriSwitchEvents,
    NiriTabIndicatorRule, NiriTablet, NiriTouch, NiriTrackpoint, NiriValues, NiriVrr,
    NiriWindowRule, NiriWorkspace,
};

/// Number of entries required in an input calibration matrix.
pub const CALIBRATION_MATRIX_LEN: usize = 6;

/// Parse a comma-separated calibration matrix with exactly six finite values.
pub fn parse_calibration_matrix(text: &str) -> Result<Vec<f64>, String> {
    let matrix = text
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| {
            item.parse::<f64>()
                .map_err(|_| "calibration-matrix needs six numbers".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    validate_calibration_matrix(&matrix)?;
    Ok(matrix)
}

/// Validate an input calibration matrix: exactly six finite values.
pub fn validate_calibration_matrix(matrix: &[f64]) -> Result<(), String> {
    if matrix.len() != CALIBRATION_MATRIX_LEN {
        return Err(format!(
            "calibration-matrix needs exactly {CALIBRATION_MATRIX_LEN} numbers"
        ));
    }
    if matrix.iter().any(|value| !value.is_finite()) {
        return Err("calibration-matrix numbers must be finite".to_owned());
    }
    Ok(())
}

/// Split a command line into argv tokens using shell-style quoting.
#[must_use]
pub fn split_argv(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    for character in value.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        if character == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            } else {
                current.push(character);
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            c if c.is_whitespace() => {
                if !current.is_empty() {
                    parts.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(character),
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

/// Normalize one animation curve argument expression into canonical text.
///
/// Named curves stay as-is; cubic Bézier curves become `cubic-bezier x1 y1 x2 y2`.
pub fn normalize_curve(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("animation curve cannot be empty".to_owned());
    }
    let compact = if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].trim()
    } else {
        trimmed
    };
    let tokens = if let Some(inner) = compact
        .strip_prefix("cubic-bezier(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let mut tokens = vec!["cubic-bezier".to_owned()];
        for part in inner.split(',') {
            let part = part.trim();
            if part.is_empty() {
                return Err("cubic-bezier needs four coordinates".to_owned());
            }
            tokens.push(part.to_owned());
        }
        tokens
    } else {
        let mut tokens = split_argv(trimmed);
        if tokens.len() == 1 && tokens[0].split_whitespace().count() > 1 {
            tokens = tokens[0].split_whitespace().map(str::to_owned).collect();
        }
        tokens
    };
    normalize_curve_tokens(&tokens)
}

/// Normalize curve tokens read from KDL or split from CLI text.
pub fn normalize_curve_tokens(tokens: &[String]) -> Result<String, String> {
    let Some(name) = tokens.first().map(String::as_str) else {
        return Err("animation curve cannot be empty".to_owned());
    };
    match name {
        "linear" | "ease-out-quad" | "ease-out-cubic" | "ease-out-expo" => {
            if tokens.len() != 1 {
                return Err(format!("animation curve {name} takes no arguments"));
            }
            Ok(name.to_owned())
        }
        "cubic-bezier" => {
            if tokens.len() != 5 {
                return Err("cubic-bezier needs four coordinates: x1 y1 x2 y2".to_owned());
            }
            let mut values = [0.0; 4];
            for (index, token) in tokens[1..].iter().enumerate() {
                let value = token
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| "cubic-bezier coordinates must be finite numbers".to_owned())?;
                values[index] = value;
            }
            let [x1, y1, x2, y2] = values;
            if !(0.0..=1.0).contains(&x1) || !(0.0..=1.0).contains(&x2) {
                return Err("cubic-bezier x1 and x2 must be between 0 and 1".to_owned());
            }
            let y_min = f64::from(i32::MIN);
            let y_max = f64::from(i32::MAX);
            if !(y_min..=y_max).contains(&y1) || !(y_min..=y_max).contains(&y2) {
                return Err(format!(
                    "cubic-bezier y1 and y2 must be between {} and {}",
                    i32::MIN,
                    i32::MAX
                ));
            }
            Ok(format!(
                "cubic-bezier {} {} {} {}",
                curve_number(x1),
                curve_number(y1),
                curve_number(x2),
                curve_number(y2)
            ))
        }
        other => Err(format!(
            "unexpected animation curve `{other}`: use linear, ease-out-quad, ease-out-cubic, ease-out-expo or cubic-bezier"
        )),
    }
}

fn curve_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
}

/// Return the KDL arguments for a canonical curve: name plus optional numbers.
pub fn curve_arguments(curve: &str) -> Result<(String, Vec<f64>), String> {
    let normalized = normalize_curve(curve)?;
    let parts: Vec<&str> = normalized.split_whitespace().collect();
    let name = parts
        .first()
        .map(|name| (*name).to_owned())
        .ok_or_else(|| "animation curve cannot be empty".to_owned())?;
    let mut numbers = Vec::new();
    for token in parts.iter().skip(1) {
        let value = token
            .parse::<f64>()
            .map_err(|_| format!("invalid cubic-bezier coordinate `{token}`"))?;
        numbers.push(value);
    }
    Ok((name, numbers))
}

/// Validate one animation curve string.
pub fn validate_curve(curve: &str, name: &str) -> Result<(), String> {
    normalize_curve(curve)
        .map(|_| ())
        .map_err(|message| format!("{name}.curve: {message}"))
}

impl NiriGradient {
    /// Minimal complete gradient used when creating one from a scalar path.
    #[must_use]
    pub fn template() -> Self {
        Self {
            from: Some("#000000".to_owned()),
            to: Some("#000000".to_owned()),
            ..Self::default()
        }
    }

    /// Parse an inline property list such as `from="#000" to="#fff" angle=90`.
    pub fn parse_spec(text: &str) -> Result<Self, String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("gradient properties cannot be empty".to_owned());
        }
        let mut gradient = Self::default();
        for token in split_argv(trimmed) {
            let Some((key, value)) = token.split_once('=') else {
                return Err("gradient properties must use key=value syntax".to_owned());
            };
            if value.is_empty() {
                return Err(format!("gradient property {key} cannot be empty"));
            }
            match key {
                "from" => gradient.from = Some(value.to_owned()),
                "to" => gradient.to = Some(value.to_owned()),
                "angle" => {
                    gradient.angle = Some(
                        value
                            .parse::<i16>()
                            .map_err(|_| "gradient angle must be an i16".to_owned())?,
                    );
                }
                "relative-to" => gradient.relative_to = Some(value.to_owned()),
                "in" => gradient.in_ = Some(value.to_owned()),
                other => return Err(format!("unknown gradient property `{other}`")),
            }
        }
        Ok(gradient)
    }

    /// Render the inline property list used by GUI text fields.
    #[must_use]
    pub fn spec(&self) -> String {
        let mut parts = Vec::new();
        if let Some(value) = &self.from {
            parts.push(format!("from={}", quote_spec(value)));
        }
        if let Some(value) = &self.to {
            parts.push(format!("to={}", quote_spec(value)));
        }
        if let Some(value) = self.angle {
            parts.push(format!("angle={value}"));
        }
        if let Some(value) = &self.relative_to {
            parts.push(format!("relative-to={}", quote_spec(value)));
        }
        if let Some(value) = &self.in_ {
            parts.push(format!("in={}", quote_spec(value)));
        }
        parts.join(" ")
    }

    /// Set one scalar property from CLI or GUI input.
    pub fn set_field(&mut self, field: &str, value: &str) -> Result<(), String> {
        let text = value.trim().trim_matches('"').to_owned();
        match field {
            "from" => self.from = Some(text),
            "to" => self.to = Some(text),
            "angle" => {
                self.angle = Some(
                    value
                        .trim()
                        .parse::<i16>()
                        .map_err(|_| "gradient angle must be an i16".to_owned())?,
                );
            }
            "relative-to" => self.relative_to = Some(text),
            "in" => self.in_ = Some(text),
            _ => return Err(format!("unknown gradient property `{field}`")),
        }
        Ok(())
    }
}

fn quote_spec(value: &str) -> String {
    format!("\"{}\"", escape_kdl(value))
}

/// Escape a KDL string value, including line and format separators that the
/// KDL grammar forbids raw or treats as line breaks.
pub(crate) fn escape_kdl(value: &str) -> String {
    let mut escaped = String::new();
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control()
                || matches!(c, '\u{2028}' | '\u{2029}')
                || crate::lines::is_format_control(c) =>
            {
                escaped.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
            c => escaped.push(c),
        }
    }
    escaped
}

/// Rewrite top-level relative `include` string arguments in a Niri draft to
/// absolute paths under `base_dir`, leaving every other byte untouched.
///
/// Validation writes drafts to a private temporary directory outside the real
/// config directory. Niri resolves relative includes from the including file's
/// directory, so top-level relative includes must be made absolute in the
/// temporary copy only. Nested includes resolve from each included file's
/// original directory. Absolute includes are preserved unchanged. Invalid KDL
/// is returned unchanged so the external validator reports the syntax error.
#[must_use]
pub fn rewrite_validation_includes(source: &str, base_dir: &Path) -> String {
    let Ok(document) = KdlDocument::parse(source) else {
        return source.to_owned();
    };
    let mut patches: Vec<(Range<usize>, String)> = Vec::new();
    for node in document.nodes() {
        if node.name().value() != "include" {
            continue;
        }
        let Some(entry) = node.entries().iter().find(|entry| entry.name().is_none()) else {
            continue;
        };
        let KdlValue::String(include) = entry.value() else {
            continue;
        };
        if include.is_empty() || Path::new(include).is_absolute() {
            continue;
        }
        let resolved = base_dir.join(include);
        let Some(resolved) = resolved.to_str() else {
            continue;
        };
        let Some(range) = entry_value_range(source, entry) else {
            continue;
        };
        patches.push((range, format!("\"{}\"", escape_kdl(resolved))));
    }
    if patches.is_empty() {
        return source.to_owned();
    }
    patches.sort_by_key(|(range, _)| range.start);
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    for (range, replacement) in patches {
        if range.start < cursor || range.end > source.len() {
            return source.to_owned();
        }
        output.push_str(&source[cursor..range.start]);
        output.push_str(&replacement);
        cursor = range.end;
    }
    output.push_str(&source[cursor..]);
    output
}

fn entry_value_range(source: &str, entry: &KdlEntry) -> Option<Range<usize>> {
    let format = entry.format()?;
    let repr = format.value_repr.as_str();
    if repr.is_empty() {
        return None;
    }
    let span = entry.span();
    let start = span.offset();
    let end = start.checked_add(span.len())?;
    if source.get(start..end)? == repr {
        return Some(start..end);
    }
    // The KDL v2 parser pads entry spans with leading/trailing whitespace;
    // format.leading holds the prefix before the value token.
    let token_start = start.checked_add(format.leading.len())?;
    let token_end = token_start.checked_add(repr.len())?;
    (source.get(token_start..token_end)? == repr).then_some(token_start..token_end)
}

impl NiriSpring {
    /// Complete default spring used when creating or editing spring fields.
    #[must_use]
    pub fn template() -> Self {
        Self {
            damping_ratio: Some(1.0),
            stiffness: Some(1000),
            epsilon: Some(0.0001),
        }
    }
}

/// Validate gradient property values and required fields.
pub fn validate_gradient(gradient: &NiriGradient, name: &str) -> Result<(), String> {
    for (field, value) in [("from", &gradient.from), ("to", &gradient.to)] {
        let Some(value) = value else {
            return Err(format!("{name}.{field} is required"));
        };
        if value.trim().is_empty() {
            return Err(format!("{name}.{field} cannot be empty"));
        }
        if value.chars().count() > 128 {
            return Err(format!("{name}.{field} is too long"));
        }
        if value.chars().any(char::is_control) {
            return Err(format!("{name}.{field} cannot contain control characters"));
        }
    }
    if let Some(relative_to) = &gradient.relative_to
        && !matches!(relative_to.as_str(), "window" | "workspace-view")
    {
        return Err(format!(
            "{name}.relative-to must be window or workspace-view"
        ));
    }
    if let Some(interpolation) = &gradient.in_
        && !valid_gradient_interpolation(interpolation)
    {
        return Err(format!(
            "{name}.in must be srgb, srgb-linear, oklab, oklch or oklch <hue> hue"
        ));
    }
    Ok(())
}

/// Validate the upstream gradient interpolation grammar.
pub fn valid_gradient_interpolation(value: &str) -> bool {
    let mut parts = value.split_whitespace();
    let Some(space) = parts.next() else {
        return false;
    };
    match space {
        "srgb" | "srgb-linear" | "oklab" => parts.next().is_none(),
        "oklch" => match (parts.next(), parts.next(), parts.next()) {
            (None, None, None) => true,
            (Some(hue), Some("hue"), None) => {
                matches!(hue, "shorter" | "longer" | "increasing" | "decreasing")
            }
            _ => false,
        },
        _ => false,
    }
}
