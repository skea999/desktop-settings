//! Typed Ashell values covering the pinned `0.12.1-171-g650887e`
//! `config.toml` surface.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Typed view of one ashell configuration.
///
/// Polymorphic values (layout entries, colors, module styles) stay as
/// `toml::Value`; everything with a stable shape is typed. `None` means the
/// key is absent from the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AshellValues {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outputs: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_esc_key: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<Logging>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modules: Option<Modules>,
    #[serde(
        rename = "CustomModule",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub custom_modules: Option<Vec<CustomModule>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates: Option<Updates>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspaces: Option<Workspaces>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_title: Option<WindowTitle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_layout: Option<KeyboardLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_locks: Option<KeyboardLocks>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_info: Option<SystemInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notifications: Option<Notifications>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tray: Option<Tray>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tempo: Option<Tempo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Appearance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_player: Option<MediaPlayer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animations: Option<Animations>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osd: Option<Osd>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Logging {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Modules {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<toml::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomModule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listen_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icons: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_right_click: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_middle_click: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_scroll_up: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_scroll_down: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspaces {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by_monitor: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_workspace_filling: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disable_special_workspaces: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_workspaces: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_names: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_virtual_desktops: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invert_scroll_direction: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowTitle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncate_title_after_length: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardLayout {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardLocks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caps_lock: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_lock: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_lock: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicators: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu: Option<SystemInfoCpu>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<SystemInfoMemory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<SystemInfoTemperature>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk: Option<SystemInfoDisk>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemInfoCpu {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_threshold: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_threshold: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemInfoMemory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_threshold: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_threshold: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemInfoTemperature {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_threshold: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_threshold: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemInfoDisk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn_threshold: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_threshold: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounts: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_timestamps: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_bodies: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grouped: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast_timeout: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast_limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast_max_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_limit: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toast_timeout_bar: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocklist: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tray {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocklist: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_click: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tempo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formats: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezones: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_location: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weather_indicator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_speed_unit: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shutdown_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspend_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hibernate_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reboot_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logout_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_hide_when_full: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peripheral_indicators: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peripheral_battery_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peripheral_expanded_by_default: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_health: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_step: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_volume: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub microphone_indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network_backend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi_password_agent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bluetooth_indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brightness_indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_sinks_more_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_sources_more_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_sink_post_switch_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_source_post_switch_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi_more_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vpn_more_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bluetooth_more_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_airplane_btn: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_idle_btn: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_dnd_btn: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_tooltips: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicators: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_backlight_slider: Option<bool>,
    #[serde(
        rename = "CustomButton",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub custom_buttons: Option<Vec<CustomButton>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomButton {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_factor: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success_color: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning_color: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub danger_color: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_colors: Option<Vec<toml::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special_workspace_colors: Option<Vec<toml::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modules: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<Bar>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu: Option<Menu>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Border {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Menu {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaPlayer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_fields: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_text_length: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_visualizer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_visualizer: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visualizer_framerate: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_controls: Option<IndicatorControls>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IndicatorControls {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animations {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Osd {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_volume_percentage: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_brightness_percentage: Option<bool>,
}
