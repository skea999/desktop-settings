//! Typed greetd configuration values.

use serde::{Deserialize, Serialize};

/// Typed greetd `config.toml` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GreetdValues {
    pub terminal: Option<Terminal>,
    pub general: Option<General>,
    pub default_session: Option<Session>,
    pub initial_session: Option<Session>,
}

/// Terminal selection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    /// `"next"`, `"current"`, `"none"`, or a VT number.
    pub vt: Option<toml::Value>,
    pub switch: Option<bool>,
}

/// General greetd settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub source_profile: Option<bool>,
    pub runfile: Option<String>,
    pub service: Option<String>,
}

/// One greetd session.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub command: Option<String>,
    pub user: Option<String>,
    pub service: Option<String>,
}
