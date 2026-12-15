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
