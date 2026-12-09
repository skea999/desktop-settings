//! Typed ReGreet configuration values.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Typed `regreet.toml` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegreetValues {
    pub skip_selection: Option<bool>,
    pub background: Option<Background>,
    pub env: Option<BTreeMap<String, String>>,
    pub appearance: Option<Appearance>,
    #[serde(rename = "GTK")]
    pub gtk: Option<Gtk>,
    pub commands: Option<Commands>,
    pub widget: Option<Widget>,
}

/// Background image and fit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub path: Option<String>,
    /// `Fill`, `Contain`, `Cover`, or `ScaleDown`.
    pub fit: Option<String>,
}

/// Greeting text.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub greeting_msg: Option<String>,
}

/// GTK appearance settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gtk {
    pub application_prefer_dark_theme: Option<bool>,
    pub cursor_theme_name: Option<String>,
    pub cursor_blink: Option<bool>,
    pub font_name: Option<String>,
    pub icon_theme_name: Option<String>,
    pub theme_name: Option<String>,
}

/// System commands run by the greeter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Commands {
    pub reboot: Option<Vec<String>>,
    pub poweroff: Option<Vec<String>>,
    pub x11_prefix: Option<Vec<String>>,
}

/// Widget configuration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget {
    pub clock: Option<Clock>,
}

/// Clock widget configuration.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clock {
    /// `strftime` format string.
    pub format: Option<String>,
    /// Update interval, for example `500ms`.
    pub resolution: Option<String>,
    /// IANA timezone name; absent uses the system zone.
    pub timezone: Option<String>,
    pub label_width: Option<i64>,
    /// Locale name, for example `en_US`.
    pub locale: Option<String>,
    /// `left`, `center`, `right`, or `fill`.
    pub justification: Option<String>,
    /// `top`, `bottom`, `start`, `end`, `center`, or `fill`.
    pub valign: Option<String>,
    /// `left`, `right`, `start`, `end`, `center`, or `fill`.
    pub halign: Option<String>,
}
