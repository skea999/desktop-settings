//! Typed Veila `[visuals]` configuration values.

use serde::{Deserialize, Serialize};

use super::color::Color;
use super::validation::{
    deserialize_backdrop_mode, deserialize_backdrop_show_when, deserialize_clock_format,
    deserialize_clock_style, deserialize_date_format, deserialize_font_style, deserialize_halign,
    deserialize_input_reveal_mode, deserialize_layer_kind, deserialize_outputs_ui_mode,
    deserialize_reveal_mode, deserialize_status_mode, deserialize_valign,
};

/// Shared widget position fields flattened into visual widget tables.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetPosition {
    #[serde(default, deserialize_with = "deserialize_halign")]
    pub halign: Option<String>,
    #[serde(default, deserialize_with = "deserialize_valign")]
    pub valign: Option<String>,
    pub x: Option<i16>,
    pub y: Option<i16>,
    pub relative_to: Option<String>,
}

/// Typed `[visuals]` table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Visuals {
    pub input: Option<InputVisual>,
    pub avatar: Option<AvatarVisual>,
    pub username: Option<UsernameVisual>,
    pub clock: Option<ClockVisual>,
    pub date: Option<DateVisual>,
    pub placeholder: Option<PlaceholderVisual>,
    pub reveal: Option<RevealVisual>,
    pub status: Option<StatusVisual>,
    pub eye: Option<EyeVisual>,
    pub caps_lock: Option<CapsLockVisual>,
    pub keyboard: Option<KeyboardVisual>,
    pub battery: Option<BatteryVisual>,
    pub power_status: Option<PowerStatusVisual>,
    pub power: Option<PowerVisual>,
    pub grid: Option<GridVisual>,
    pub weather: Option<WeatherVisual>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backdrop: Vec<BackdropVisual>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer: Vec<LayerVisual>,
    pub now_playing: Option<NowPlayingVisual>,
    pub outputs: Option<OutputsVisual>,
    pub palette: Option<PaletteVisual>,
}

/// Input field widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputVisual {
    pub placeholder: Option<String>,
    pub reveal_on_interaction: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_input_reveal_mode")]
    pub reveal_mode: Option<String>,
    pub reveal_hint: Option<String>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub font_size: Option<u16>,
    pub background_color: Option<Color>,
    pub border_color: Option<Color>,
    pub width: Option<u16>,
    pub height: Option<u16>,
    pub radius: Option<u16>,
    pub border_width: Option<u16>,
    pub mask_color: Option<Color>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Avatar widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvatarVisual {
    pub enabled: Option<bool>,
    pub image_path: Option<String>,
    pub size: Option<u16>,
    pub radius: Option<u16>,
    pub background_color: Option<Color>,
    pub placeholder_padding: Option<u16>,
    pub ring_color: Option<Color>,
    pub ring_width: Option<u16>,
    pub icon_color: Option<Color>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Username widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsernameVisual {
    pub enabled: Option<bool>,
    pub text: Option<String>,
    pub color: Option<Color>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub font_size: Option<u16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Clock widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockVisual {
    pub enabled: Option<bool>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    #[serde(default, deserialize_with = "deserialize_clock_style")]
    pub style: Option<String>,
    #[serde(default, deserialize_with = "deserialize_clock_format")]
    pub format: Option<String>,
    pub meridiem_font_size: Option<u16>,
    pub meridiem_x: Option<i16>,
    pub meridiem_y: Option<i16>,
    pub color: Option<Color>,
    pub font_size: Option<u16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Date widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DateVisual {
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_date_format")]
    pub format: Option<String>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub color: Option<Color>,
    pub font_size: Option<u16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Placeholder indicator widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaceholderVisual {
    pub enabled: Option<bool>,
    pub color: Option<Color>,
}

/// Reveal indicator widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RevealVisual {
    #[serde(default, deserialize_with = "deserialize_reveal_mode")]
    pub mode: Option<String>,
    pub color: Option<Color>,
    pub text: Option<String>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub font_size: Option<u16>,
}

/// Status indicator widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusVisual {
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_status_mode")]
    pub mode: Option<String>,
    pub color: Option<Color>,
    pub pending_color: Option<Color>,
    pub rejected_color: Option<Color>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Password visibility indicator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EyeVisual {
    pub enabled: Option<bool>,
    pub color: Option<Color>,
}

/// Caps-lock indicator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CapsLockVisual {
    pub enabled: Option<bool>,
    pub color: Option<Color>,
}

/// Keyboard indicator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardVisual {
    pub enabled: Option<bool>,
    pub background_color: Option<Color>,
    pub background_size: Option<u16>,
    pub radius: Option<u16>,
    pub color: Option<Color>,
    pub size: Option<u16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Battery indicator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BatteryVisual {
    pub enabled: Option<bool>,
    pub background_color: Option<Color>,
    pub radius: Option<u16>,
    pub background_size: Option<u16>,
    pub color: Option<Color>,
    pub size: Option<u16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Power status indicator.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerStatusVisual {
    pub enabled: Option<bool>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Power action buttons.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerVisual {
    pub suspend: Option<PowerButtonVisual>,
    pub reboot: Option<PowerButtonVisual>,
    pub poweroff: Option<PowerButtonVisual>,
}

/// One power action button.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerButtonVisual {
    pub enabled: Option<bool>,
    pub background_color: Option<Color>,
    pub background_size: Option<u16>,
    pub radius: Option<u16>,
    pub color: Option<Color>,
    pub size: Option<u16>,
    pub confirm: Option<bool>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Background grid.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridVisual {
    pub enabled: Option<bool>,
    pub cell_size: Option<u16>,
    pub color: Option<Color>,
    pub major_every: Option<u8>,
    pub major_color: Option<Color>,
}

/// Weather widget parts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherVisual {
    pub icon: Option<WeatherIconVisual>,
    pub temperature: Option<WeatherTemperatureVisual>,
    pub location: Option<WeatherLocationVisual>,
}

/// Weather icon.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherIconVisual {
    pub enabled: Option<bool>,
    pub size: Option<u16>,
    pub opacity: Option<u8>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Weather temperature label.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherTemperatureVisual {
    pub enabled: Option<bool>,
    pub font_size: Option<u16>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub letter_spacing: Option<u16>,
    pub color: Option<Color>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Weather location label.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherLocationVisual {
    pub enabled: Option<bool>,
    pub font_size: Option<u16>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub color: Option<Color>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Decorative backdrop card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackdropVisual {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_backdrop_show_when")]
    pub show_when: Option<String>,
    #[serde(default, deserialize_with = "deserialize_backdrop_mode")]
    pub mode: Option<String>,
    pub color: Option<Color>,
    pub blur_strength: Option<u8>,
    pub radius: Option<u16>,
    pub border_color: Option<Color>,
    pub border_width: Option<u16>,
    pub full_width: Option<bool>,
    pub full_height: Option<bool>,
    pub inset_top: Option<u16>,
    pub inset_bottom: Option<u16>,
    pub inset_left: Option<u16>,
    pub inset_right: Option<u16>,
    pub width: Option<u16>,
    pub height: Option<u16>,
    pub rotate: Option<i16>,
    pub z: Option<i16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Free-form visual layer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerVisual {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_layer_kind")]
    pub kind: Option<String>,
    pub text: Option<String>,
    pub font_family: Option<String>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    pub font_size: Option<u16>,
    pub color: Option<Color>,
    pub background_color: Option<Color>,
    pub width: Option<u16>,
    pub height: Option<u16>,
    pub padding: Option<u16>,
    pub radius: Option<u16>,
    pub z: Option<i16>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Now-playing visual widget.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NowPlayingVisual {
    pub enabled: Option<bool>,
    pub fade_duration_ms: Option<u16>,
    pub artwork: Option<NowPlayingArtworkVisual>,
    pub artist: Option<NowPlayingTextVisual>,
    pub title: Option<NowPlayingTextVisual>,
}

/// Now-playing artwork.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NowPlayingArtworkVisual {
    pub enabled: Option<bool>,
    pub size: Option<u16>,
    pub radius: Option<u16>,
    pub opacity: Option<u8>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Now-playing artist or title text.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NowPlayingTextVisual {
    pub enabled: Option<bool>,
    pub width: Option<u16>,
    pub color: Option<Color>,
    pub font_family: Option<String>,
    pub font_size: Option<u16>,
    pub font_weight: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_font_style")]
    pub font_style: Option<String>,
    #[serde(flatten)]
    pub position: WidgetPosition,
}

/// Output selection for the visuals.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputsVisual {
    #[serde(default, deserialize_with = "deserialize_outputs_ui_mode")]
    pub ui_mode: Option<String>,
    pub ui_output: Option<String>,
}

/// Palette colors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaletteVisual {
    pub foreground: Option<Color>,
    pub muted: Option<Color>,
    pub pending: Option<Color>,
    pub rejected: Option<Color>,
}
