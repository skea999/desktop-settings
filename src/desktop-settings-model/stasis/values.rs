//! Typed Stasis configuration values.
//!
//! The managed subset reads and writes the scalar knobs directly under the
//! top-level `default:` block. Action blocks, profiles, and unknown
//! declarations stay untouched.

use serde::{Deserialize, Serialize};

/// Typed `stasis.rune` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StasisValues {
    pub default: StasisDefaults,
}

/// Scalar knobs under `default:`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StasisDefaults {
    pub enable_loginctl_integration: Option<bool>,
    pub enable_dbus_inhibit: Option<bool>,
    pub pre_suspend_command: Option<String>,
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
    pub low_power_when_idle: Option<bool>,
    pub low_power_when_idle_timeout: Option<u64>,
}
