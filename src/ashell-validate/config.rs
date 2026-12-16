// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Simone Camito (Zibo) and contributors
// Copyright (C) 2026 skea999
//
// Derived from ashell `src/config.rs` at pinned post-tag snapshot
// `0.12.1-171-g650887e` (171 commits after base tag `0.12.1`; upstream
// manifest version `0.12.1`), commit
// 650887e71225320d6602e089dc1d228602e1aee9.
// Modifications: removed iced, watcher, theme, and font coupling; added
// standalone validation shims and warning collection.
//
//! Pinned Ashell configuration schema and validation
//! (`0.12.1-171-g650887e`).
//!
//! Derived from ashell `src/config.rs` at the pinned commit. Iced, watcher,
//! theme, and font coupling are removed; the type layout stays close to
//! upstream so the future upstream PR is a minimal diff.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::PathBuf;

use crate::shim::{PeripheralDeviceKind, TemperatureUnit, UnitSystem, unit_system};
use hex_color::HexColor;
use regex::Regex;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};

thread_local! {
    static VALIDATION_WARNINGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

macro_rules! warn {
    ($($arg:tt)*) => {{
        VALIDATION_WARNINGS.with(|warnings| warnings.borrow_mut().push(format!($($arg)*)));
    }};
}

pub const DEFAULT_CONFIG_FILE_PATH: &str = "~/.config/ashell/config.toml";

/// Built-in power commands. The launcher only applies its `loginctl` fallback
/// when a configured command still matches one of these defaults exactly.
pub const DEFAULT_SHUTDOWN_CMD: &str = "shutdown now";
pub const DEFAULT_SUSPEND_CMD: &str = "systemctl suspend";
pub const DEFAULT_REBOOT_CMD: &str = "systemctl reboot";

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogTarget {
    #[default]
    File,
    Stdout,
    Stderr,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct LoggingConfig {
    pub level: String,
    pub target: LogTarget,
    pub directory: Option<PathBuf>,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "warn".to_owned(),
            target: LogTarget::default(),
            directory: None,
        }
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Config {
    pub logging: LoggingConfig,
    pub language: Option<String>,
    pub region: Option<String>,
    pub position: Position,
    pub layer: Layer,
    pub outputs: Outputs,
    pub modules: Modules,
    #[serde(rename = "CustomModule")]
    pub custom_modules: Vec<CustomModuleDef>,
    pub updates: Option<UpdatesModuleConfig>,
    pub workspaces: WorkspacesModuleConfig,
    pub window_title: WindowTitleConfig,
    pub system_info: SystemInfoModuleConfig,
    pub notifications: NotificationsModuleConfig,
    pub tray: TrayModuleConfig,
    pub tempo: TempoModuleConfig,
    pub settings: SettingsModuleConfig,
    pub appearance: Appearance,
    pub media_player: MediaPlayerModuleConfig,
    pub keyboard_layout: KeyboardLayoutModuleConfig,
    pub keyboard_locks: KeyboardLocksModuleConfig,
    pub animations: AnimationsConfig,
    pub enable_esc_key: bool,
    pub osd: OsdConfig,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AnimationsConfig {
    pub enabled: bool,
}

impl Config {
    pub(crate) fn validate(&mut self) {
        if let Some(ref mut updates) = self.updates {
            updates.validate();
        }
        self.appearance.bar.margin.validate("appearance.bar.margin");
        self.appearance
            .bar
            .padding
            .validate("appearance.bar.padding");
        self.appearance.bar.border.validate("appearance.bar.border");
        self.appearance.modules.validate(&self.custom_modules);
        self.system_info.validate();
        self.tempo.validate();
        self.settings.validate();
        self.media_player.validate();
        self.notifications.validate();
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct UpdatesModuleConfig {
    pub check_cmd: String,
    pub update_cmd: String,
    #[serde(default = "UpdatesModuleConfig::default_interval")]
    pub interval: u64,
}

impl UpdatesModuleConfig {
    const fn default_interval() -> u64 {
        3600
    }

    fn validate(&mut self) {
        if self.interval == 0 {
            warn!("UpdatesModuleConfig.interval is 0, setting to 1");
            self.interval = 1;
        }
    }
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum WorkspaceVisibilityMode {
    #[default]
    All,
    MonitorSpecific,
    MonitorSpecificExclusive,
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum WorkspaceIndicatorFormat {
    #[default]
    Name,
    NameAndIcons,
}

#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct WorkspacesModuleConfig {
    pub visibility_mode: WorkspaceVisibilityMode,
    pub indicator_format: WorkspaceIndicatorFormat,
    pub group_by_monitor: bool,
    pub enable_workspace_filling: bool,
    pub disable_special_workspaces: bool,
    pub max_workspaces: Option<u32>,
    pub workspace_names: Vec<String>,
    pub enable_virtual_desktops: bool,
    pub invert_scroll_direction: Option<InvertScrollDirection>,
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum InvertScrollDirection {
    #[default]
    All,
    Mouse,
    Trackpad,
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum WindowTitleMode {
    #[default]
    Title,
    Class,
    InitialTitle,
    InitialClass,
}

#[derive(Deserialize, Copy, Clone, Debug)]
#[serde(default)]
pub struct WindowTitleConfig {
    pub mode: WindowTitleMode,
    pub truncate_title_after_length: u32,
}

impl Default for WindowTitleConfig {
    fn default() -> Self {
        Self {
            mode: Default::default(),
            truncate_title_after_length: 150,
        }
    }
}

#[derive(Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct KeyboardLayoutModuleConfig {
    pub labels: HashMap<String, String>,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LockVisibility {
    Hidden,
    #[default]
    ActiveOnly,
    AlwaysVisible,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct KeyboardLocksModuleConfig {
    pub caps_lock: LockVisibility,
    pub num_lock: LockVisibility,
    pub scroll_lock: LockVisibility,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SystemInfoCpu {
    pub warn_threshold: u32,
    pub alert_threshold: u32,

    pub format: CpuFormat,
}

fn validate_thresholds<T: PartialOrd + Copy + std::fmt::Display>(
    warn: &mut T,
    alert: &mut T,
    name: &str,
) {
    if *warn >= *alert {
        warn!(
            "{name} warn_threshold ({warn}) >= alert_threshold ({alert}), setting both to {alert}"
        );
        *warn = *alert;
    }
}

impl SystemInfoCpu {
    fn validate(&mut self) {
        validate_thresholds(&mut self.warn_threshold, &mut self.alert_threshold, "CPU");
    }
}

impl Default for SystemInfoCpu {
    fn default() -> Self {
        Self {
            warn_threshold: 60,
            alert_threshold: 80,
            format: CpuFormat::Percentage,
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SystemInfoMemory {
    pub warn_threshold: u32,
    pub alert_threshold: u32,
    pub format: MemoryFormat,
}

impl SystemInfoMemory {
    fn validate(&mut self) {
        validate_thresholds(
            &mut self.warn_threshold,
            &mut self.alert_threshold,
            "Memory",
        );
    }
}

impl Default for SystemInfoMemory {
    fn default() -> Self {
        Self {
            warn_threshold: 70,
            alert_threshold: 85,
            format: MemoryFormat::Percentage,
        }
    }
}

const DEFAULT_TEMP_WARN_CELSIUS: i32 = 60;
const DEFAULT_TEMP_ALERT_CELSIUS: i32 = 80;

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum TemperatureSensorType {
    #[default]
    Cpu,
    Gpu,
    Acpi,
    Nvme,
}

/// A type keyword (auto-detected) or an exact sensor label.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(untagged)]
pub enum TemperatureSensor {
    Type(TemperatureSensorType),
    Label(String),
}

impl Default for TemperatureSensor {
    fn default() -> Self {
        Self::Type(TemperatureSensorType::default())
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SystemInfoTemperature {
    warn_threshold: Option<i32>,
    alert_threshold: Option<i32>,
    pub sensor: TemperatureSensor,
    units: Option<TemperatureUnit>,
}

impl SystemInfoTemperature {
    pub fn resolved_units(&self) -> TemperatureUnit {
        self.units
            .unwrap_or_else(|| unit_system().temperature_unit())
    }

    pub fn warn_threshold(&self) -> i32 {
        self.warn_threshold.unwrap_or_else(|| {
            self.resolved_units()
                .convert_celsius(DEFAULT_TEMP_WARN_CELSIUS)
        })
    }

    pub fn alert_threshold(&self) -> i32 {
        self.alert_threshold.unwrap_or_else(|| {
            self.resolved_units()
                .convert_celsius(DEFAULT_TEMP_ALERT_CELSIUS)
        })
    }

    fn validate(&mut self) {
        if let (Some(warn), Some(alert)) = (&mut self.warn_threshold, &mut self.alert_threshold) {
            validate_thresholds(warn, alert, "Temperature");
        }
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
pub enum DiskFormat {
    #[default]
    Percentage,
    Fraction,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub enum MemoryFormat {
    #[default]
    Percentage,
    Amount,
    Fraction,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub enum CpuFormat {
    #[default]
    Percentage,
    Frequency,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SystemInfoDisk {
    pub warn_threshold: u32,
    pub alert_threshold: u32,
    pub format: DiskFormat,
    pub mounts: Option<Vec<String>>,
}

impl SystemInfoDisk {
    fn validate(&mut self) {
        validate_thresholds(&mut self.warn_threshold, &mut self.alert_threshold, "Disk");
    }
}

impl Default for SystemInfoDisk {
    fn default() -> Self {
        Self {
            warn_threshold: 80,
            alert_threshold: 90,
            format: DiskFormat::Percentage,
            mounts: None,
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SystemInfoDiskIndicatorConfig {
    #[serde(rename = "Disk")]
    pub path: String,
    #[serde(rename = "Name")]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub enum SystemInfoIndicator {
    Cpu,
    Memory,
    MemorySwap,
    Temperature,
    IpAddress,
    DownloadSpeed,
    UploadSpeed,
    #[serde(untagged)]
    Disk(SystemInfoDiskIndicatorConfig),
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SystemInfoModuleConfig {
    pub indicators: Vec<SystemInfoIndicator>,
    #[serde(default = "SystemInfoModuleConfig::default_interval")]
    pub interval: u64,
    pub cpu: SystemInfoCpu,
    pub memory: SystemInfoMemory,
    pub temperature: SystemInfoTemperature,
    pub disk: SystemInfoDisk,
}

impl SystemInfoModuleConfig {
    const fn default_interval() -> u64 {
        5
    }

    fn validate(&mut self) {
        if self.interval == 0 {
            warn!("SystemInfoModuleConfig.interval is 0, setting to 1");
            self.interval = 1;
        }
        self.cpu.validate();
        self.memory.validate();
        self.temperature.validate();
        self.disk.validate();
    }
}

impl Default for SystemInfoModuleConfig {
    fn default() -> Self {
        Self {
            indicators: vec![
                SystemInfoIndicator::Cpu,
                SystemInfoIndicator::Memory,
                SystemInfoIndicator::Temperature,
            ],
            interval: Self::default_interval(),
            cpu: SystemInfoCpu::default(),
            memory: SystemInfoMemory::default(),
            temperature: SystemInfoTemperature::default(),
            disk: SystemInfoDisk::default(),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastPosition {
    TopLeft,
    #[default]
    TopRight,
    TopCenter,
    BottomLeft,
    BottomRight,
    BottomCenter,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct NotificationsModuleConfig {
    pub format: String,
    pub show_timestamps: bool,
    pub show_bodies: bool,
    pub grouped: bool,
    pub toast: bool,
    pub toast_position: ToastPosition,
    pub toast_timeout: u64,
    pub toast_limit: usize,
    pub toast_max_height: u32,
    pub history_limit: usize,
    pub toast_timeout_bar: bool,
    pub blocklist: Vec<RegexCfg>,
}
impl Default for NotificationsModuleConfig {
    fn default() -> Self {
        Self {
            format: "%H:%M".to_string(),
            show_timestamps: true,
            show_bodies: true,
            grouped: false,
            toast: true,
            toast_position: ToastPosition::default(),
            toast_timeout: 5000,
            toast_limit: 5,
            toast_max_height: 150,
            history_limit: 200,
            toast_timeout_bar: false,
            blocklist: vec![],
        }
    }
}

impl NotificationsModuleConfig {
    fn validate(&mut self) {
        let clamped = self.history_limit.clamp(1, 1000);
        if self.history_limit != clamped {
            warn!(
                "notifications.history_limit ({}) out of range 1..=1000, clamping to {clamped}",
                self.history_limit
            );
            self.history_limit = clamped;
        }

        // A toast leaves with its notification, so the history keeps at least
        // what the toasts show.
        if self.history_limit < self.toast_limit {
            let raised = self.toast_limit.min(1000);
            warn!(
                "notifications.history_limit ({}) below toast_limit ({}), raising it to {raised}",
                self.history_limit, self.toast_limit
            );
            self.history_limit = raised;
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum TrayClickAction {
    Open,
    Menu,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct TrayModuleConfig {
    pub blocklist: Vec<RegexCfg>,
    pub right_click: Option<TrayClickAction>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct TempoModuleConfig {
    pub clock_format: String,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub timezones: Vec<String>,
    #[serde(default)]
    pub weather_location: Option<WeatherLocation>,
    pub weather_indicator: WeatherIndicator,
    #[serde(default)]
    pub wind_speed_unit: Option<WindSpeedUnit>,
}

impl TempoModuleConfig {
    pub fn resolved_wind_speed_unit(&self) -> WindSpeedUnit {
        match self.wind_speed_unit {
            Some(unit) => unit,
            None => match unit_system() {
                UnitSystem::Imperial => WindSpeedUnit::Mph,
                UnitSystem::Metric => WindSpeedUnit::Kmh,
            },
        }
    }

    fn validate(&mut self) {
        if let Some(WeatherLocation::Coordinates(lat, lon)) = &mut self.weather_location {
            let clamped_lat = lat.clamp(-90.0, 90.0);
            let clamped_lon = lon.clamp(-180.0, 180.0);
            if *lat != clamped_lat || *lon != clamped_lon {
                warn!(
                    "tempo.weather_location latitude ({lat}) must be in -90..=90 and longitude ({lon}) in -180..=180, setting to ({clamped_lat}, {clamped_lon})"
                );
                *lat = clamped_lat;
                *lon = clamped_lon;
            }
        }
    }
}

#[derive(Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindSpeedUnit {
    #[default]
    Kmh,
    Mph,
    Ms,
}

impl WindSpeedUnit {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Kmh => "km/h",
            Self::Mph => "mph",
            Self::Ms => "m/s",
        }
    }
}

#[derive(Deserialize, Default, Clone, Debug, PartialEq, Eq)]
pub enum WeatherIndicator {
    #[default]
    IconAndTemperature,
    Icon,
    None,
}

#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
pub enum WeatherLocation {
    #[default]
    Current,
    City(String),
    Coordinates(f32, f32),
}

impl Default for TempoModuleConfig {
    fn default() -> Self {
        Self {
            clock_format: "%a %d %b %R".to_string(),
            formats: vec![],
            timezones: vec![],
            weather_location: None,
            weather_indicator: WeatherIndicator::IconAndTemperature,
            wind_speed_unit: None,
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum SettingsIndicator {
    IdleInhibitor,
    PowerProfile,
    Audio,
    Microphone,
    Network,
    Vpn,
    Bluetooth,
    Battery,
    PeripheralBattery,
    Brightness,
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum SettingsFormat {
    Icon,
    #[serde(alias = "Value")]
    Percentage,
    #[default]
    #[serde(alias = "IconAndValue")]
    IconAndPercentage,
    Time,
    IconAndTime,
    Name,
    IconAndName,
    PercentageAndTime,
    IconAndPercentageAndTime,
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum NetworkBackend {
    #[default]
    Auto,
    Disabled,
}

#[derive(Deserialize, Clone, Default, PartialEq, Eq, Debug)]
pub enum PeripheralIndicators {
    #[default]
    All,
    Specific(Vec<PeripheralDeviceKind>),
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SettingsModuleConfig {
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub lock_cmd: Option<String>,
    pub shutdown_cmd: String,
    pub suspend_cmd: String,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub hibernate_cmd: Option<String>,
    pub reboot_cmd: String,
    pub logout_cmd: String,
    pub battery_format: SettingsFormat,
    pub battery_hide_when_full: bool,
    pub peripheral_indicators: PeripheralIndicators,
    pub peripheral_battery_format: SettingsFormat,
    pub peripheral_expanded_by_default: bool,
    pub battery_health: bool,
    pub volume_step: u8,
    pub max_volume: u8,
    pub audio_indicator_format: SettingsFormat,
    pub microphone_indicator_format: SettingsFormat,
    pub network_indicator_format: SettingsFormat,
    pub network_backend: NetworkBackend,
    pub wifi_password_agent: bool,
    pub bluetooth_indicator_format: SettingsFormat,
    pub brightness_indicator_format: SettingsFormat,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub audio_sinks_more_cmd: Option<String>,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub audio_sources_more_cmd: Option<String>,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub audio_sink_post_switch_cmd: Option<String>,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub audio_source_post_switch_cmd: Option<String>,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub wifi_more_cmd: Option<String>,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub vpn_more_cmd: Option<String>,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub bluetooth_more_cmd: Option<String>,
    pub remove_airplane_btn: bool,
    pub remove_idle_btn: bool,
    pub remove_dnd_btn: bool,
    pub enable_tooltips: bool,
    pub indicators: Vec<SettingsIndicator>,
    #[serde(rename = "CustomButton")]
    pub custom_buttons: Vec<SettingsCustomButton>,
    pub keyboard_backlight_slider: bool,
}

impl Default for SettingsModuleConfig {
    fn default() -> Self {
        Self {
            lock_cmd: Default::default(),
            shutdown_cmd: DEFAULT_SHUTDOWN_CMD.to_string(),
            suspend_cmd: DEFAULT_SUSPEND_CMD.to_string(),
            hibernate_cmd: Default::default(),
            reboot_cmd: DEFAULT_REBOOT_CMD.to_string(),
            logout_cmd: "loginctl kill-user $(whoami)".to_string(),
            battery_format: SettingsFormat::IconAndPercentage,
            battery_hide_when_full: false,
            peripheral_indicators: Default::default(),
            peripheral_battery_format: SettingsFormat::Icon,
            peripheral_expanded_by_default: false,
            battery_health: true,
            volume_step: 5,
            max_volume: 100,
            audio_indicator_format: SettingsFormat::Icon,
            microphone_indicator_format: SettingsFormat::Icon,
            network_indicator_format: SettingsFormat::Icon,
            network_backend: NetworkBackend::Auto,
            wifi_password_agent: true,
            bluetooth_indicator_format: SettingsFormat::Icon,
            brightness_indicator_format: SettingsFormat::Icon,
            audio_sinks_more_cmd: Default::default(),
            audio_sources_more_cmd: Default::default(),
            audio_sink_post_switch_cmd: Default::default(),
            audio_source_post_switch_cmd: Default::default(),
            wifi_more_cmd: Default::default(),
            vpn_more_cmd: Default::default(),
            bluetooth_more_cmd: Default::default(),
            remove_airplane_btn: Default::default(),
            remove_idle_btn: Default::default(),
            remove_dnd_btn: Default::default(),
            enable_tooltips: true,
            indicators: vec![
                SettingsIndicator::IdleInhibitor,
                SettingsIndicator::PowerProfile,
                SettingsIndicator::Audio,
                SettingsIndicator::Microphone,
                SettingsIndicator::Bluetooth,
                SettingsIndicator::Network,
                SettingsIndicator::Vpn,
                SettingsIndicator::Battery,
            ],
            custom_buttons: Default::default(),
            keyboard_backlight_slider: Default::default(),
        }
    }
}

impl SettingsModuleConfig {
    fn validate(&mut self) {
        if self.max_volume == 0 || self.max_volume > 200 {
            warn!(
                "settings.max_volume ({}) out of range 1..=200, clamping to 100",
                self.max_volume
            );
            self.max_volume = 100;
        }
        if self.volume_step == 0 || self.volume_step > 50 {
            warn!(
                "settings.volume_step ({}) out of range 1..=50, clamping to 5",
                self.volume_step
            );
            self.volume_step = 5;
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct SettingsCustomButton {
    pub name: String,
    pub icon: String,
    pub command: String,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub status_command: Option<String>,
    pub tooltip: Option<String>,
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum MediaPlayerFormat {
    Icon,
    #[serde(alias = "Title")]
    Text,
    #[serde(alias = "IconAndTitle")]
    #[default]
    IconAndText,
    Cover,
    CoverAndText,
}

#[derive(Deserialize, Copy, Clone, PartialEq, Eq, Debug)]
pub enum MediaPlayerTextField {
    Artist,
    Title,
    Album,
}

#[derive(Deserialize, Copy, Clone, PartialEq, Eq, Debug)]
pub enum MediaPlayerVisualizer {
    Background,
    Before,
    After,
}

/// What a mouse button on the media player indicator does.
#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum MediaPlayerButtonAction {
    /// Open the media player menu.
    Menu,
    Prev,
    PlayPause,
    Next,
    #[default]
    None,
}

/// What the scroll wheel on the media player indicator does. Separate from
/// [`MediaPlayerButtonAction`] because the click actions make no sense on a
/// wheel, and a wrong value should be rejected at parse time.
#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum MediaPlayerScrollAction {
    /// Change the volume of the active player, in 5% steps.
    Volume,
    #[default]
    None,
}

#[derive(Deserialize, Copy, Clone, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct MediaPlayerIndicatorControls {
    pub left: MediaPlayerButtonAction,
    pub middle: MediaPlayerButtonAction,
    pub right: MediaPlayerButtonAction,
    pub scroll: MediaPlayerScrollAction,
}

impl Default for MediaPlayerIndicatorControls {
    fn default() -> Self {
        Self {
            left: MediaPlayerButtonAction::Menu,
            middle: MediaPlayerButtonAction::None,
            right: MediaPlayerButtonAction::None,
            scroll: MediaPlayerScrollAction::None,
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct MediaPlayerModuleConfig {
    pub indicator_format: MediaPlayerFormat,
    pub indicator_fields: Vec<MediaPlayerTextField>,
    pub max_text_length: u32,
    pub indicator_visualizer: Option<MediaPlayerVisualizer>,
    pub menu_visualizer: bool,
    pub visualizer_framerate: u32,
    pub indicator_controls: MediaPlayerIndicatorControls,
}

impl Default for MediaPlayerModuleConfig {
    fn default() -> Self {
        MediaPlayerModuleConfig {
            indicator_format: MediaPlayerFormat::default(),
            indicator_fields: vec![MediaPlayerTextField::Artist, MediaPlayerTextField::Title],
            max_text_length: 100,
            indicator_visualizer: None,
            menu_visualizer: false,
            visualizer_framerate: Self::DEFAULT_VISUALIZER_FRAMERATE,
            indicator_controls: MediaPlayerIndicatorControls::default(),
        }
    }
}

impl MediaPlayerModuleConfig {
    const DEFAULT_VISUALIZER_FRAMERATE: u32 = 30;
    const MAX_VISUALIZER_FRAMERATE: u32 = 144;

    fn validate(&mut self) {
        let clamped = self
            .visualizer_framerate
            .clamp(1, Self::MAX_VISUALIZER_FRAMERATE);
        if clamped != self.visualizer_framerate {
            warn!(
                "MediaPlayerModuleConfig.visualizer_framerate is {}, setting to {clamped}",
                self.visualizer_framerate
            );
            self.visualizer_framerate = clamped;
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(untagged)]
pub enum AppearanceColor {
    Simple(HexColor),
    Complete {
        base: HexColor,
        strong: Option<HexColor>,
        weak: Option<HexColor>,
        text: Option<HexColor>,
    },
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(untagged)]
pub enum BackgroundAppearanceColor {
    Simple(HexColor),
    Complete {
        base: HexColor,
        weakest: Option<HexColor>,
        weaker: Option<HexColor>,
        weak: Option<HexColor>,
        neutral: Option<HexColor>,
        strong: Option<HexColor>,
        stronger: Option<HexColor>,
        strongest: Option<HexColor>,
        text: Option<HexColor>,
    },
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundLevel {
    Weakest,
    Weaker,
    Weak,
    Neutral,
    Strong,
    Stronger,
    Strongest,
}

#[derive(Deserialize, Default, Copy, Clone, Eq, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum BarSurface {
    #[default]
    Transparent,
    Solid,
}

#[derive(Deserialize, Default, Copy, Clone, Eq, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum RadiusSize {
    #[default]
    None,
    Sm,
    Md,
    Lg,
    Xl,
}

#[derive(Deserialize, Default, Copy, Clone, Eq, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum SpaceSize {
    #[default]
    None,
    Xxs,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
}

#[derive(Deserialize, Copy, Clone, PartialEq, Debug)]
#[serde(untagged)]
pub enum MarginSize {
    SpaceSize(SpaceSize),
    Pixels(f32),
}

impl Default for MarginSize {
    fn default() -> Self {
        Self::SpaceSize(SpaceSize::default())
    }
}

/// Layer-shell accepts negative margins, which silently push the bar off
/// screen; a negative or non-finite length here is always a mistake.
fn is_valid_length(length: f32) -> bool {
    length.is_finite() && length >= 0.0
}

impl MarginSize {
    fn validate(&mut self, field: &str, edge: &str) {
        if let MarginSize::Pixels(pixels) = *self
            && !is_valid_length(pixels)
        {
            warn!("{field} {edge} ({pixels}) is not a valid length, using 0");
            *self = MarginSize::Pixels(0.0);
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CssShorthand<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: Copy> CssShorthand<T> {
    fn expand<E: serde::de::Error>(self) -> Result<[T; 4], E> {
        let values = match self {
            CssShorthand::One(v) => return Ok([v, v, v, v]),
            CssShorthand::Many(v) => v,
        };
        match values.as_slice() {
            [a] => Ok([*a, *a, *a, *a]),
            [a, b] => Ok([*a, *b, *a, *b]),
            [a, b, c, d] => Ok([*a, *b, *c, *d]),
            _ => Err(E::custom("expected 1, 2 or 4 values (CSS shorthand)")),
        }
    }
}

/// Per-corner radius selection, deserialized with CSS `border-radius` shorthand:
/// 1 value = all corners, 2 = `[top-left+bottom-right, top-right+bottom-left]`,
/// 4 = `[top-left, top-right, bottom-right, bottom-left]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BarRadius {
    pub top_left: RadiusSize,
    pub top_right: RadiusSize,
    pub bottom_right: RadiusSize,
    pub bottom_left: RadiusSize,
}

impl<'de> Deserialize<'de> for BarRadius {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [top_left, top_right, bottom_right, bottom_left] =
            CssShorthand::<RadiusSize>::deserialize(deserializer)?.expand()?;
        Ok(Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        })
    }
}

/// Per-edge margin selection, deserialized with CSS `margin` shorthand:
/// 1 value = all edges, 2 = `[vertical, horizontal]`, 4 = `[top, right, bottom, left]`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BarMargin {
    pub top: MarginSize,
    pub right: MarginSize,
    pub bottom: MarginSize,
    pub left: MarginSize,
}

impl<'de> Deserialize<'de> for BarMargin {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [top, right, bottom, left] =
            CssShorthand::<MarginSize>::deserialize(deserializer)?.expand()?;
        Ok(Self {
            top,
            right,
            bottom,
            left,
        })
    }
}

impl BarMargin {
    fn validate(&mut self, field: &str) {
        self.top.validate(field, "top");
        self.right.validate(field, "right");
        self.bottom.validate(field, "bottom");
        self.left.validate(field, "left");
    }
}

/// Per-edge inner spacing, deserialized with the CSS `padding` shorthand:
/// 1 value = all edges, 2 = `[vertical, horizontal]`, 4 = `[top, right, bottom, left]`.
///
/// Unlike `margin` this stays inside the layer surface, so a solid bar keeps its
/// full-width background and the bar still receives input at the screen edge.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BarPadding {
    pub top: MarginSize,
    pub right: MarginSize,
    pub bottom: MarginSize,
    pub left: MarginSize,
}

impl<'de> Deserialize<'de> for BarPadding {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [top, right, bottom, left] =
            CssShorthand::<MarginSize>::deserialize(deserializer)?.expand()?;
        Ok(Self {
            top,
            right,
            bottom,
            left,
        })
    }
}

impl BarPadding {
    fn validate(&mut self, field: &str) {
        self.top.validate(field, "top");
        self.right.validate(field, "right");
        self.bottom.validate(field, "bottom");
        self.left.validate(field, "left");
    }
}

/// A palette entry, resolved from the surface's theme when drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteColor {
    Background(Option<BackgroundLevel>),
    Primary(Shade),
    Success(Shade),
    Warning(Shade),
    Danger(Shade),
    Text,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Shade {
    #[serde(skip)]
    Base,
    Weak,
    Strong,
}

impl PaletteColor {
    fn parse<E: de::Error>(value: &str) -> Result<Self, E> {
        fn variant<'de, T: Deserialize<'de>, E: de::Error>(value: &'de str) -> Result<T, E> {
            T::deserialize(de::value::StrDeserializer::new(value))
        }
        let shade = |shade: Option<&str>| shade.map_or(Ok(Shade::Base), variant);

        let (name, variant_name) = match value.split_once('.') {
            Some((name, variant_name)) => (name, Some(variant_name)),
            None => (value, None),
        };
        Ok(match (name, variant_name) {
            ("background", level) => PaletteColor::Background(level.map(variant).transpose()?),
            ("primary", v) => PaletteColor::Primary(shade(v)?),
            ("success", v) => PaletteColor::Success(shade(v)?),
            ("warning", v) => PaletteColor::Warning(shade(v)?),
            ("danger", v) => PaletteColor::Danger(shade(v)?),
            ("text", None) => PaletteColor::Text,
            _ => return Err(E::custom(format!("unknown palette color `{value}`"))),
        })
    }
}

/// A hex color (`#RRGGBB`) or a reference to the palette (`primary`, `background.strong`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorRef {
    Hex(HexColor),
    Palette(PaletteColor),
}

impl<'de> Deserialize<'de> for ColorRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        if value.starts_with('#') {
            HexColor::parse(&value)
                .map(ColorRef::Hex)
                .map_err(de::Error::custom)
        } else {
            PaletteColor::parse(&value).map(ColorRef::Palette)
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Border {
    pub width: f32,
    pub color: ColorRef,
}

impl Default for Border {
    fn default() -> Self {
        Self {
            width: 0.0,
            color: ColorRef::Palette(PaletteColor::Background(Some(BackgroundLevel::Strong))),
        }
    }
}

impl Border {
    fn validate(&mut self, field: &str) {
        if !is_valid_length(self.width) {
            warn!(
                "{field}.width ({}) is not a valid length, using 0",
                self.width
            );
            self.width = 0.0;
        }
    }
}

#[derive(Deserialize, Copy, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum FontSizeScale {
    Xxs,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
}

/// `appearance.modules.default`: the style of every module island.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct ModuleDefaultStyle {
    pub radius: Option<BarRadius>,
    pub padding: Option<BarPadding>,
    pub border: Option<Border>,
    pub background: Option<ColorRef>,
}

/// `appearance.modules.group`: the style of the islands of module groups.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupStyle {
    pub radius: Option<BarRadius>,
    pub padding: Option<BarPadding>,
    pub border: Option<Border>,
    pub background: Option<ColorRef>,
    pub spacing: Option<MarginSize>,
}

/// `appearance.modules.<module>`: per-module overrides.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct ModuleStyle {
    pub radius: Option<BarRadius>,
    pub padding: Option<BarPadding>,
    pub border: Option<Border>,
    pub background: Option<ColorRef>,
    pub spacing: Option<MarginSize>,
    pub text_color: Option<ColorRef>,
    pub font_size: Option<FontSizeScale>,
}

/// The `[appearance.modules]` table: the reserved `default` and `group` keys,
/// builtin modules by their section name (`system_info`), and custom modules
/// under `custom` by their `name`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModulesAppearance {
    pub default: ModuleDefaultStyle,
    pub group: GroupStyle,
    pub overrides: HashMap<ModuleName, ModuleStyle>,
}

impl<'de> Deserialize<'de> for ModulesAppearance {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ModulesAppearanceVisitor;

        impl<'de> Visitor<'de> for ModulesAppearanceVisitor {
            type Value = ModulesAppearance;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a table of module styles")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut modules = ModulesAppearance::default();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "default" => modules.default = map.next_value()?,
                        "group" => modules.group = map.next_value()?,
                        "custom" => {
                            let custom: HashMap<String, ModuleStyle> = map.next_value()?;
                            modules.overrides.extend(
                                custom
                                    .into_iter()
                                    .map(|(name, style)| (ModuleName::Custom(name), style)),
                            );
                        }
                        key => {
                            let name = ModuleName::from_section(key)
                                .ok_or_else(|| de::Error::custom(unknown_module(key)))?;
                            modules.overrides.insert(name, map.next_value()?);
                        }
                    }
                }
                Ok(modules)
            }
        }

        deserializer.deserialize_map(ModulesAppearanceVisitor)
    }
}

impl ModulesAppearance {
    fn validate(&mut self, custom_modules: &[CustomModuleDef]) {
        let default = &mut self.default;
        validate_style(
            "appearance.modules.default",
            &mut default.border,
            &mut default.padding,
            None,
        );
        let group = &mut self.group;
        validate_style(
            "appearance.modules.group",
            &mut group.border,
            &mut group.padding,
            group.spacing.as_mut(),
        );
        for (name, style) in &mut self.overrides {
            validate_style(
                &format!("appearance.modules.{}", name.style_key()),
                &mut style.border,
                &mut style.padding,
                style.spacing.as_mut(),
            );
        }

        for name in self.overrides.keys() {
            if let ModuleName::Custom(name) = name
                && !custom_modules.iter().any(|module| module.name == *name)
            {
                warn!(
                    "[appearance.modules.custom.{name}] doesn't match any [[CustomModule]], its style is unused"
                );
            }
        }
    }
}

fn unknown_module(key: &str) -> String {
    match BUILTIN_MODULES.iter().find(|(layout, _, _)| *layout == key) {
        Some((_, section, _)) => {
            format!("unknown module `{key}` in [appearance.modules], use `{section}`")
        }
        None => format!(
            "unknown module `{key}` in [appearance.modules], expected a builtin module like `system_info`, or `custom.{key}` for a custom module"
        ),
    }
}

fn validate_style(
    field: &str,
    border: &mut Option<Border>,
    padding: &mut Option<BarPadding>,
    spacing: Option<&mut MarginSize>,
) {
    if let Some(border) = border {
        border.validate(&format!("{field}.border"));
    }
    if let Some(padding) = padding {
        padding.validate(&format!("{field}.padding"));
    }
    if let Some(spacing) = spacing {
        spacing.validate(field, "spacing");
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct BarAppearance {
    pub surface: BarSurface,
    pub radius: BarRadius,
    pub margin: BarMargin,
    pub padding: BarPadding,
    pub border: Border,
}

impl Default for BarAppearance {
    fn default() -> Self {
        let xxs = MarginSize::SpaceSize(SpaceSize::Xxs);
        Self {
            surface: BarSurface::default(),
            radius: BarRadius::default(),
            margin: BarMargin::default(),
            padding: BarPadding {
                top: xxs,
                right: xxs,
                bottom: xxs,
                left: xxs,
            },
            border: Border::default(),
        }
    }
}

#[derive(Deserialize, Default, Clone, Copy, Debug)]
#[serde(default)]
pub struct MenuAppearance {
    pub backdrop: f32,
}

/// A layer-shell surface. Each one is drawn with its own theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Bar,
    Menu,
    Osd,
    Notifications,
}

impl Surface {
    pub const ALL: [Surface; 4] = [
        Surface::Bar,
        Surface::Menu,
        Surface::Osd,
        Surface::Notifications,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opacity {
    default: f32,
    bar: Option<f32>,
    menu: Option<f32>,
    osd: Option<f32>,
    notifications: Option<f32>,
}

impl Opacity {
    pub fn get(&self, surface: Surface) -> f32 {
        match surface {
            Surface::Bar => self.bar,
            Surface::Menu => self.menu,
            Surface::Osd => self.osd,
            Surface::Notifications => self.notifications,
        }
        .unwrap_or(self.default)
    }
}

impl Default for Opacity {
    fn default() -> Self {
        Self {
            default: 1.0,
            bar: None,
            menu: None,
            osd: None,
            notifications: None,
        }
    }
}

impl<'de> Deserialize<'de> for Opacity {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OpacityVisitor;

        impl<'de> Visitor<'de> for OpacityVisitor {
            type Value = Opacity;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str(
                    "a number between 0.0 and 1.0, or a table with `default` and per-surface overrides",
                )
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Opacity, E> {
                Ok(Opacity {
                    default: check_opacity(v).map_err(E::custom)?,
                    ..Opacity::default()
                })
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Opacity, E> {
                self.visit_f64(v as f64)
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Opacity, E> {
                self.visit_f64(v as f64)
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Opacity, M::Error> {
                #[derive(Deserialize)]
                struct Table {
                    default: Option<f64>,
                    bar: Option<f64>,
                    menu: Option<f64>,
                    osd: Option<f64>,
                    notifications: Option<f64>,
                }

                let table = Table::deserialize(de::value::MapAccessDeserializer::new(map))?;
                let check =
                    |v: Option<f64>| v.map(check_opacity).transpose().map_err(de::Error::custom);

                Ok(Opacity {
                    default: check(table.default)?.unwrap_or(1.0),
                    bar: check(table.bar)?,
                    menu: check(table.menu)?,
                    osd: check(table.osd)?,
                    notifications: check(table.notifications)?,
                })
            }
        }

        deserializer.deserialize_any(OpacityVisitor)
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Appearance {
    pub font_name: Option<String>,
    pub font_weight: FontWeight,
    #[serde(deserialize_with = "scale_factor_deserializer")]
    pub scale_factor: f64,
    pub opacity: Opacity,
    pub bar: BarAppearance,
    pub menu: MenuAppearance,
    pub modules: ModulesAppearance,
    pub background_color: BackgroundAppearanceColor,
    pub primary_color: AppearanceColor,
    pub success_color: AppearanceColor,
    pub warning_color: AppearanceColor,
    pub danger_color: AppearanceColor,
    pub text_color: AppearanceColor,
    pub workspace_colors: Vec<AppearanceColor>,
    pub special_workspace_colors: Option<Vec<AppearanceColor>>,
    /// Blur the wallpaper behind ashell's translucent surfaces via
    /// `ext-background-effect-v1`. No-op where the protocol is unsupported.
    pub blur: BlurMode,
}

/// Weight of the face picked from `font_name`.
#[derive(Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FontWeight {
    Thin,
    ExtraLight,
    Light,
    #[default]
    Normal,
    Medium,
    SemiBold,
    Bold,
    ExtraBold,
    Black,
}

impl FontWeight {
    /// The CSS / OpenType numeric weight.
    pub fn value(self) -> u16 {
        match self {
            Self::Thin => 100,
            Self::ExtraLight => 200,
            Self::Light => 300,
            Self::Normal => 400,
            Self::Medium => 500,
            Self::SemiBold => 600,
            Self::Bold => 700,
            Self::ExtraBold => 800,
            Self::Black => 900,
        }
    }
}

/// When to ask the compositor for background blur.
#[derive(Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BlurMode {
    /// Blur when `opacity < 1`; blurring an opaque surface would not show.
    #[default]
    Auto,
    /// Always ask, even at full opacity.
    Always,
    /// Never ask.
    Never,
}

impl BlurMode {
    pub fn enabled(self, opacity: f32) -> bool {
        match self {
            Self::Auto => opacity < 1.0,
            Self::Always => true,
            Self::Never => false,
        }
    }
}

static PRIMARY: HexColor = HexColor::rgb(122, 162, 247);

fn scale_factor_deserializer<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = f64::deserialize(deserializer)?;

    if v <= 0.0 {
        return Err(serde::de::Error::custom(
            "Scale factor must be greater than 0.0",
        ));
    }

    if v > 2.0 {
        return Err(serde::de::Error::custom(
            "Scale factor cannot be greater than 2.0",
        ));
    }

    Ok(v)
}

fn check_opacity(v: f64) -> Result<f32, &'static str> {
    if v < 0.0 {
        return Err("Opacity cannot be negative");
    }

    if v > 1.0 {
        return Err("Opacity cannot be greater than 1.0");
    }

    Ok(v as f32)
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font_name: None,
            font_weight: FontWeight::default(),
            scale_factor: 1.0,
            opacity: Opacity::default(),
            bar: BarAppearance::default(),
            menu: MenuAppearance::default(),
            modules: ModulesAppearance::default(),
            background_color: BackgroundAppearanceColor::Complete {
                base: HexColor::rgb(26, 27, 38),
                weakest: None,
                weaker: None,
                weak: Some(HexColor::rgb(36, 39, 58)),
                neutral: None,
                strong: Some(HexColor::rgb(65, 72, 104)),
                stronger: None,
                strongest: None,
                text: None,
            },
            primary_color: AppearanceColor::Simple(PRIMARY),
            success_color: AppearanceColor::Simple(HexColor::rgb(158, 206, 106)),
            warning_color: AppearanceColor::Simple(HexColor::rgb(224, 175, 104)),
            danger_color: AppearanceColor::Simple(HexColor::rgb(247, 118, 142)),
            text_color: AppearanceColor::Simple(HexColor::rgb(169, 177, 214)),
            workspace_colors: vec![
                AppearanceColor::Simple(PRIMARY),
                AppearanceColor::Simple(HexColor::rgb(158, 206, 106)),
            ],
            special_workspace_colors: None,
            blur: BlurMode::default(),
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Top,
    Bottom,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    #[default]
    Bottom,
    Top,
    Overlay,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ModuleName {
    Updates,
    Workspaces,
    WindowTitle,
    Minimap,
    SystemInfo,
    KeyboardLayout,
    KeyboardSubmap,
    KeyboardLocks,
    Tray,
    Tempo,
    Privacy,
    Settings,
    MediaPlayer,
    Custom(String),
    Notifications,
}

/// Each builtin module's layout name and its snake_case name, used for its
/// settings section and its `[appearance.modules]` key.
const BUILTIN_MODULES: [(&str, &str, ModuleName); 14] = [
    ("Updates", "updates", ModuleName::Updates),
    ("Workspaces", "workspaces", ModuleName::Workspaces),
    ("WindowTitle", "window_title", ModuleName::WindowTitle),
    ("Minimap", "minimap", ModuleName::Minimap),
    ("SystemInfo", "system_info", ModuleName::SystemInfo),
    (
        "KeyboardLayout",
        "keyboard_layout",
        ModuleName::KeyboardLayout,
    ),
    (
        "KeyboardSubmap",
        "keyboard_submap",
        ModuleName::KeyboardSubmap,
    ),
    ("KeyboardLocks", "keyboard_locks", ModuleName::KeyboardLocks),
    ("Tray", "tray", ModuleName::Tray),
    ("Notifications", "notifications", ModuleName::Notifications),
    ("Tempo", "tempo", ModuleName::Tempo),
    ("Privacy", "privacy", ModuleName::Privacy),
    ("Settings", "settings", ModuleName::Settings),
    ("MediaPlayer", "media_player", ModuleName::MediaPlayer),
];

impl ModuleName {
    fn builtin(&self) -> Option<&'static (&'static str, &'static str, ModuleName)> {
        BUILTIN_MODULES.iter().find(|(_, _, module)| module == self)
    }

    fn from_section(section: &str) -> Option<Self> {
        BUILTIN_MODULES
            .iter()
            .find(|(_, name, _)| *name == section)
            .map(|(_, _, module)| module.clone())
    }

    /// The key of the module's table in `[appearance.modules]`.
    fn style_key(&self) -> String {
        match self {
            ModuleName::Custom(name) => format!("custom.{name}"),
            builtin => builtin
                .builtin()
                .expect("every builtin module has a name")
                .1
                .to_owned(),
        }
    }
}

impl std::fmt::Display for ModuleName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let name = match self {
            ModuleName::Custom(name) => name,
            builtin => {
                builtin
                    .builtin()
                    .expect("every builtin module has a name")
                    .0
            }
        };
        f.write_str(name)
    }
}

impl<'de> Deserialize<'de> for ModuleName {
    fn deserialize<D>(deserializer: D) -> Result<ModuleName, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ModuleNameVisitor;
        impl Visitor<'_> for ModuleNameVisitor {
            type Value = ModuleName;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a string representing a ModuleName")
            }
            fn visit_str<E>(self, value: &str) -> Result<ModuleName, E>
            where
                E: serde::de::Error,
            {
                Ok(BUILTIN_MODULES
                    .iter()
                    .find(|(name, _, _)| *name == value)
                    .map_or_else(
                        || ModuleName::Custom(value.to_string()),
                        |(_, _, module)| module.clone(),
                    ))
            }
        }
        deserializer.deserialize_str(ModuleNameVisitor)
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum ModuleDef {
    Single(ModuleName),
    Group(Vec<ModuleName>),
}

#[derive(Deserialize, Clone, Debug)]
pub struct Modules {
    #[serde(default)]
    pub left: Vec<ModuleDef>,
    #[serde(default)]
    pub center: Vec<ModuleDef>,
    #[serde(default)]
    pub right: Vec<ModuleDef>,
}

impl ModuleDef {
    pub fn contains(&self, target: &ModuleName) -> bool {
        match self {
            ModuleDef::Single(m) => m == target,
            ModuleDef::Group(ms) => ms.contains(target),
        }
    }
}

impl Modules {
    pub fn contains(&self, target: &ModuleName) -> bool {
        self.left
            .iter()
            .chain(&self.center)
            .chain(&self.right)
            .any(|def| def.contains(target))
    }
}

impl Default for Modules {
    fn default() -> Self {
        Self {
            left: vec![ModuleDef::Single(ModuleName::Workspaces)],
            center: vec![ModuleDef::Single(ModuleName::WindowTitle)],
            right: vec![ModuleDef::Group(vec![
                ModuleName::Tempo,
                ModuleName::Privacy,
                ModuleName::Settings,
            ])],
        }
    }
}

#[derive(Deserialize, Clone, Default, Debug, PartialEq, Eq)]
pub enum Outputs {
    #[default]
    All,
    Active,
    #[serde(deserialize_with = "non_empty")]
    Targets(Vec<String>),
}

fn non_empty<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let vec = <Vec<T>>::deserialize(d)?;
    if vec.is_empty() {
        use serde::de::Error;

        Err(D::Error::custom("need non-empty"))
    } else {
        Ok(vec)
    }
}

fn empty_string_as_none<'de, D>(d: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(d)?
        .and_then(|value| (!value.trim().is_empty()).then_some(value)))
}

/// Newtype wrapper around `Regex` to be deserializable and usable as a hashmap key.
#[derive(Debug, Clone)]
pub struct RegexCfg(pub Regex);

impl<'de> Deserialize<'de> for RegexCfg {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let pattern = String::deserialize(deserializer)?;
        Regex::new(&pattern)
            .map(RegexCfg)
            .map_err(de::Error::custom)
    }
}

impl PartialEq for RegexCfg {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_str() == other.0.as_str()
    }
}
impl Eq for RegexCfg {}

impl std::hash::Hash for RegexCfg {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // hash the raw pattern string
        self.0.as_str().hash(state);
    }
}

impl Deref for RegexCfg {
    type Target = Regex;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Deserialize, Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum CustomModuleType {
    #[default]
    Button,
    Text,
}

#[derive(Deserialize, Clone, Debug)]
pub struct CustomModuleDef {
    pub name: String,
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub command: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,

    /// yields json lines containing text, alt, (optionally tooltip)
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub listen_cmd: Option<String>,
    /// map of regex -> icon
    pub icons: Option<HashMap<RegexCfg, String>>,
    /// regex to show alert
    pub alert: Option<RegexCfg>,
    /// Display type: Button (clickable) or Text (display only)
    #[serde(default)]
    pub r#type: CustomModuleType,
    /// command to run on right-click
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub on_right_click: Option<String>,
    /// command to run on middle-click
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub on_middle_click: Option<String>,
    /// command to run on scroll up
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub on_scroll_up: Option<String>,
    /// command to run on scroll down
    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub on_scroll_down: Option<String>,
    // .. appearance etc
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct OsdConfig {
    pub enabled: bool,
    pub timeout: u64,
    pub show_volume_percentage: bool,
    pub show_brightness_percentage: bool,
}

impl Default for OsdConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            timeout: 1500,
            show_volume_percentage: false,
            show_brightness_percentage: false,
        }
    }
}

/// Parse and validate a config string.
///
/// Returns the typed config, unknown-field paths, and normalization warnings.
pub fn parse(content: &str) -> Result<(Config, Vec<String>, Vec<String>), toml::de::Error> {
    let de = toml::Deserializer::parse(content)?;
    let mut unknown = Vec::new();
    let mut config: Config = serde_ignored::deserialize(de, |path| {
        unknown.push(path.to_string());
    })?;

    VALIDATION_WARNINGS.with(|warnings| warnings.borrow_mut().clear());
    config.validate();
    let warnings = VALIDATION_WARNINGS.with(|warnings| warnings.borrow().clone());

    Ok((config, unknown, warnings))
}
