//! Typed Veila configuration values.
//!
//! The managed model covers the theme plus the lock, idle, battery,
//! fingerprint, weather, background, layered background, now-playing, and
//! visuals declarations.

use serde::{Deserialize, Serialize};

use super::color::Color;
use super::validation::{
    deserialize_background_mode, deserialize_background_scaling, deserialize_layered_base_mode,
    deserialize_slideshow_mode, deserialize_slideshow_order, deserialize_weather_unit,
};
use super::visuals::Visuals;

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
    pub background: Option<Background>,
    pub now_playing: Option<NowPlaying>,
    pub visuals: Option<Visuals>,
}

/// Screen background.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    /// `bundled`, `file`, `gradient`, `layered`, `radial`, or `solid`.
    #[serde(default, deserialize_with = "deserialize_background_mode")]
    pub mode: Option<String>,
    pub path: Option<String>,
    pub video_path: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<BackgroundOutput>,
    pub slideshow: Option<Slideshow>,
    pub color: Option<Color>,
    /// `fill`, `fit`, `center`, `tile`, or `stretch`.
    #[serde(default, deserialize_with = "deserialize_background_scaling")]
    pub scaling: Option<String>,
    pub gradient: Option<Gradient>,
    pub layered: Option<Layered>,
    pub radial: Option<Radial>,
    pub blur_strength: Option<u64>,
    pub dim_strength: Option<u64>,
    pub tint: Option<Color>,
}

/// Per-output background override.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundOutput {
    pub name: String,
    pub path: String,
}

/// Slideshow settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slideshow {
    pub enabled: Option<bool>,
    pub directory: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_slideshow_order")]
    pub order: Option<String>,
    #[serde(default, deserialize_with = "deserialize_slideshow_mode")]
    pub mode: Option<String>,
    pub change_every_seconds: Option<u64>,
}

/// Four-corner gradient.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gradient {
    pub top_left: Option<Color>,
    pub top_right: Option<Color>,
    pub bottom_left: Option<Color>,
    pub bottom_right: Option<Color>,
}

/// Radial background.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Radial {
    pub center: Option<Color>,
    pub edge: Option<Color>,
    pub center_x: Option<u64>,
    pub center_y: Option<u64>,
    pub radius: Option<u64>,
}

/// Layered background composed of a base and blobs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layered {
    pub base: Option<LayeredBase>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blobs: Vec<LayeredBlob>,
}

/// Base layer of a layered background.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayeredBase {
    /// `gradient`, `radial`, or `solid`.
    #[serde(default, deserialize_with = "deserialize_layered_base_mode")]
    pub mode: Option<String>,
    pub color: Option<Color>,
    pub gradient: Option<Gradient>,
    pub radial: Option<Radial>,
}

/// One blob of a layered background.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayeredBlob {
    pub color: Option<Color>,
    pub opacity: Option<u8>,
    pub x: Option<u8>,
    pub y: Option<u8>,
    pub size: Option<u8>,
}

/// Now-playing player filters.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NowPlaying {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include_players: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_players: Vec<String>,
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
    #[serde(default, deserialize_with = "deserialize_weather_unit")]
    pub unit: Option<String>,
}
