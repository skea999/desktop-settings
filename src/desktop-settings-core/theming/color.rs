//! Small color math shared by the theme parsers and writers.

use super::ThemingError;

/// Normalize `#RGB` / `#RRGGBB` / `#RRGGBBAA` to lowercase `#rrggbb[aa]`.
pub(super) fn normalize_hex(input: &str) -> Result<String, ThemingError> {
    let raw = input.trim().trim_start_matches('#');
    let valid = !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_hexdigit());
    let len_ok = matches!(raw.len(), 3 | 6 | 8);
    if !valid || !len_ok {
        return Err(ThemingError::Invalid(format!("invalid hex color: {input}")));
    }
    let expanded = if raw.len() == 3 {
        raw.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        raw.to_string()
    };
    Ok(format!("#{}", expanded.to_ascii_lowercase()))
}

/// Byte pair `start..start+2` of a normalized hex body, as a 0..1 value.
fn byte_pair(hex_body: &str, start: usize) -> f64 {
    hex_body
        .as_bytes()
        .get(start..start + 2)
        .and_then(|pair| std::str::from_utf8(pair).ok())
        .and_then(|s| u8::from_str_radix(s, 16).ok())
        .map_or(0.0, |v| f64::from(v) / 255.0)
}

/// Perceptual luminance in 0..1 (sRGB coefficients).
pub(super) fn luminance(hex: &str) -> f64 {
    let Ok(raw) = normalize_hex(hex) else {
        return 0.0;
    };
    let body = raw.trim_start_matches('#');
    let r = byte_pair(body, 0);
    let g = byte_pair(body, 2);
    let b = byte_pair(body, 4);
    0.0722_f64.mul_add(b, 0.7152_f64.mul_add(g, 0.2126 * r))
}

/// Linear mix of two hex colors (`t` = weight of `b`).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped 0..=255
pub(super) fn mix(a: &str, b: &str, t: f64) -> String {
    let body = |hex: &str| -> String {
        normalize_hex(hex)
            .map(|norm| norm.trim_start_matches('#').to_string())
            .unwrap_or_default()
    };
    let (ab, bb) = (body(a), body(b));
    let t = t.clamp(0.0, 1.0);
    let channel = |ai: usize, bi: usize| -> u8 {
        // byte_pair is normalized (0..1); mix runs in 0..255 space.
        let pa = byte_pair(&ab, ai) * 255.0;
        let pb = byte_pair(&bb, bi) * 255.0;
        let value = pa.mul_add(1.0 - t, pb * t);
        value.round().clamp(0.0, 255.0) as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(0, 0),
        channel(2, 2),
        channel(4, 4)
    )
}

/// Readable text color for a given background.
pub(super) fn contrast_on(background: &str) -> String {
    if luminance(background) > 0.5 {
        "#10140f".to_string()
    } else {
        "#ffffff".to_string()
    }
}

/// Strip an optional alpha suffix, keeping `#rrggbb`.
pub(super) fn without_alpha(hex: &str) -> String {
    let Ok(norm) = normalize_hex(hex) else {
        return hex.to_string();
    };
    let body = norm.trim_start_matches('#');
    format!("#{}", body.get(..6).unwrap_or(body))
}

/// A label propagated into INI/env files (font family, icon/cursor theme):
/// no ASCII control bytes (newlines!), no `=`, no quote characters, no
/// surrounding whitespace, bounded length. Blocks config-line injection from
/// shell values.
pub(super) fn sane_label(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed == value
        && !value
            .bytes()
            .any(|b| b.is_ascii_control() || matches!(b, b'=' | b'\'' | b'"'))
}

/// An INI or environment value written after `key=`: no line breaks, no extra
/// `=` and no control bytes.
pub(super) fn sane_ini_value(value: &str) -> bool {
    !value.contains(['\r', '\n', '=']) && !value.bytes().any(|b| b.is_ascii_control())
}

/// `#rrggbb` → KDE `r,g,b` decimal triplet (alpha ignored).
pub(super) fn rgb_decimal(hex: &str) -> String {
    let normalized = normalize_hex(hex).unwrap_or_else(|_| "#000000".to_string());
    let body = normalized.trim_start_matches('#');
    let channel = |start: usize| -> u8 {
        body.get(start..start + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .unwrap_or(0)
    };
    format!("{},{},{}", channel(0), channel(2), channel(4))
}
