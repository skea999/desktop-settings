//! Niri typed values and lossless KDL reader/applier.

pub mod apply;
pub mod read;
pub mod values;
pub mod wallpaper;

pub use read::NiriConfig;
pub use values::{
    NiriAnimation, NiriBindAction, NiriDebug, NiriEdgeGesture, NiriEnvVar, NiriFloatingPosition,
    NiriGestures, NiriHotCorners, NiriKeybind, NiriLayerRule, NiriOutput, NiriPosition,
    NiriRuleMatch, NiriRuleShadow, NiriRuleShadowOffset, NiriRuleSize, NiriSpawn, NiriStruts,
    NiriSwitchEvents, NiriTabIndicatorRule, NiriTablet, NiriTouch, NiriTrackpoint, NiriValues,
    NiriVrr, NiriWindowRule, NiriWorkspace,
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
