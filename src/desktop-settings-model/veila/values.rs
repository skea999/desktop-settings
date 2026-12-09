//! Typed Veila configuration values.
//!
//! The managed subset covers the theme plus the lock, idle, battery,
//! fingerprint, and weather groups. Background, visuals, and now-playing
//! declarations stay untouched in the document.

use serde::{Deserialize, Serialize};

/// Typed `veila/config.toml` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VeilaValues {
    pub theme: Option<String>,
    pub lock: Option<Lock>,
    pub idle: Option<Idle>,
    pub battery: Option<Battery>,
    pub fingerprint: Option<Fingerprint>,
    pub weather: Option<Weather>,
}

/// Lock behavior.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lock {
    pub acquire_timeout_seconds: Option<u64>,
    pub auto_reload_config: Option<bool>,
    pub auto_reload_debounce_ms: Option<u64>,
    pub log_to_file: Option<bool>,
    pub log_file_path: Option<String>,
    pub auth_backoff_base_ms: Option<u64>,
    pub auth_backoff_max_seconds: Option<u64>,
    pub hide_cursor: Option<bool>,
    pub allow_empty_password: Option<bool>,
    pub screen_off_seconds: Option<u64>,
    pub power_off_secondary_outputs: Option<bool>,
    pub suspend_seconds: Option<u64>,
    pub suspend_only_on_battery: Option<bool>,
    pub skip_suspend_while_media_playing: Option<bool>,
    pub avatar_path: Option<String>,
}

/// Idle locking.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Idle {
    pub enabled: Option<bool>,
    pub lock_after_seconds: Option<u64>,
    pub lock_before_sleep: Option<bool>,
}

/// Battery widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Battery {
    pub enabled: Option<bool>,
    pub refresh_seconds: Option<u64>,
}

/// Fingerprint authentication.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fingerprint {
    pub enabled: Option<bool>,
    pub max_failed_attempts: Option<u64>,
}

/// Weather widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weather {
    pub enabled: Option<bool>,
    pub location: Option<String>,
    pub latitude: Option<i32>,
    pub longitude: Option<i32>,
    pub refresh_minutes: Option<u64>,
    /// `celsius` or `fahrenheit`.
    pub unit: Option<String>,
}
