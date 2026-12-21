//! Typed Stasis configuration values.
//!
//! The managed subset covers the scalar and list knobs, action blocks, chassis
//! plan containers, and profiles. Unknown declarations stay untouched in the
//! source and are preserved by the line-based applier.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::Error;

/// Whether a RUNE block name is a valid identifier.
fn valid_block_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

/// Whether an action block name is valid.
#[must_use]
pub fn valid_action_name(name: &str) -> bool {
    valid_block_name(name) && !matches!(name, "ac" | "battery" | "end" | "default")
}

/// Whether a top-level profile name is valid.
#[must_use]
pub fn valid_profile_name(name: &str) -> bool {
    valid_action_name(name)
}

/// Typed `stasis.rune` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StasisValues {
    pub default: StasisDefaults,
    pub profiles: BTreeMap<String, StasisProfile>,
}

/// Scalar, list, and action-block knobs in one base or profile section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StasisDefaults {
    pub enable_loginctl_integration: Option<bool>,
    pub enable_dbus_inhibit: Option<bool>,
    pub pre_suspend_command: Option<String>,
    pub prepare_sleep_command: Option<String>,
    pub monitor_gamepad: Option<bool>,
    pub monitor_games: Option<bool>,
    pub pause_on_lid_close: Option<bool>,
    pub monitor_media: Option<bool>,
    pub ignore_remote_media: Option<bool>,
    pub debounce_seconds: Option<u64>,
    pub lid_close_action: Option<String>,
    pub lid_open_action: Option<String>,
    pub notify_on_unpause: Option<bool>,
    pub notify_before_action: Option<bool>,
    pub notification_icon: Option<String>,
    pub low_power_when_idle: Option<bool>,
    pub low_power_when_idle_timeout: Option<u64>,
    pub game_blacklist: Option<Vec<StasisPattern>>,
    pub extra_games: Option<Vec<StasisPattern>>,
    pub media_blacklist: Option<Vec<StasisPattern>>,
    pub inhibit_apps: Option<Vec<StasisPattern>>,
    pub suspend_inhibit_apps: Option<Vec<StasisPattern>>,
    pub suspend_inhibit_media: Option<Vec<StasisPattern>>,
    /// Action blocks directly under the section header (desktop plan).
    pub actions: Vec<StasisAction>,
    /// `ac:` chassis container blocks, when present.
    pub ac: Option<Vec<StasisAction>>,
    /// `battery:` chassis container blocks, when present.
    pub battery: Option<Vec<StasisAction>>,
}

/// One action or custom step block.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StasisAction {
    pub name: String,
    pub timeout: Option<u64>,
    pub command: Option<String>,
    pub resume_command: Option<String>,
    pub notification: Option<String>,
    pub notification_icon: Option<String>,
    pub notify_seconds_before: Option<u64>,
}

/// One named top-level profile block.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StasisProfile {
    pub mode: Option<String>,
    #[serde(flatten)]
    pub values: StasisDefaults,
}

/// Inhibit/list pattern: literal substring or regex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StasisPattern {
    Literal(String),
    Regex(String),
}

impl StasisPattern {
    /// Parse the JSON transport form: plain literals and `r"..."` regexes.
    #[must_use]
    pub fn parse_text(text: &str) -> Self {
        let trimmed = text.trim();
        if trimmed.len() >= 3 && trimmed.starts_with("r\"") && trimmed.ends_with('"') {
            return Self::Regex(trimmed[2..trimmed.len() - 1].to_owned());
        }
        if trimmed.len() >= 2 && trimmed.starts_with('/') && trimmed.ends_with('/') {
            return Self::Regex(trimmed[1..trimmed.len() - 1].to_owned());
        }
        Self::Literal(text.to_owned())
    }

    /// Render the JSON transport and human-readable form.
    #[must_use]
    pub fn render_text(&self) -> String {
        match self {
            Self::Literal(value) => value.clone(),
            Self::Regex(value) => format!("r\"{value}\""),
        }
    }

    /// Render the RUNE source token.
    pub fn render_rune(&self) -> Result<String, Error> {
        match self {
            Self::Literal(value) => render_quoted(value),
            Self::Regex(value) => {
                validate_regex(value)?;
                Ok(format!("r\"{value}\""))
            }
        }
    }
}

/// Always-quoted Stasis RUNE rendering.
pub(crate) fn render_quoted(value: &str) -> Result<String, Error> {
    crate::lines::render_stasis_quoted(value, "string value")
}

/// Reject regexes the raw RUNE token cannot round-trip safely.
pub(crate) fn validate_regex(value: &str) -> Result<(), Error> {
    crate::lines::validate_raw_text(value, "Stasis regex")?;
    if value.contains('"') {
        return Err(Error::Invalid(
            "Stasis regex cannot contain a double quote".to_owned(),
        ));
    }
    if value.ends_with('\\') {
        return Err(Error::Invalid(
            "Stasis regex cannot end with a backslash".to_owned(),
        ));
    }
    regex::Regex::new(value)
        .map_err(|error| Error::Invalid(format!("invalid regex `{value}`: {error}")))?;
    Ok(())
}

impl fmt::Display for StasisPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render_text())
    }
}

impl FromStr for StasisPattern {
    type Err = std::convert::Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self::parse_text(text))
    }
}

impl Serialize for StasisPattern {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.render_text())
    }
}

impl<'de> Deserialize<'de> for StasisPattern {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        Ok(Self::parse_text(&text))
    }
}
