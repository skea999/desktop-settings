//! Typed Niri values for the Ursine-parity managed subset.

use serde::{Deserialize, Serialize};

/// Form values for the managed Niri sections.
///
/// Every scalar is optional: `None` means "leave the file alone", so the model
/// never removes or rewrites a setting the user did not edit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriValues {
    pub layout_gaps: Option<f64>,
    pub animations_off: Option<bool>,
    pub animations_slowdown: Option<f64>,
    pub animations_window_open_ms: Option<u32>,
    pub animations_window_open_curve: Option<String>,
    pub animations_window_close_ms: Option<u32>,
    pub animations_window_close_curve: Option<String>,
    pub touchpad_tap: Option<bool>,
    pub touchpad_natural_scroll: Option<bool>,
    pub touchpad_dwt: Option<bool>,
    pub touchpad_accel_speed: Option<f64>,
    pub touchpad_accel_profile: Option<String>,
    pub mouse_accel_speed: Option<f64>,
    pub mouse_accel_profile: Option<String>,
    pub mouse_natural_scroll: Option<bool>,
    pub cursor_size: Option<u32>,
    pub cursor_theme: Option<String>,
    pub keyboard_layout: Option<String>,
    pub keyboard_repeat_delay: Option<u32>,
    pub keyboard_repeat_rate: Option<u32>,
    pub keyboard_track_layout: Option<String>,
    pub keyboard_numlock: Option<bool>,
    pub layout_border_width: Option<f64>,
    pub layout_focus_ring_width: Option<f64>,
    pub layout_struts: NiriStruts,
    pub screenshot_path: Option<String>,
    pub hotkey_overlay_skip_at_startup: Option<bool>,
    pub outputs: Vec<NiriOutput>,
    pub environment: Vec<NiriEnvVar>,
    pub spawn_at_startup: Vec<NiriSpawn>,
    pub keybinds: Vec<NiriKeybind>,
    pub gestures: NiriGestures,
    pub clipboard_disable_primary: Option<bool>,
    pub overview_zoom: Option<f64>,
    pub xwayland_satellite_off: Option<bool>,
    pub xwayland_satellite_path: Option<String>,
    pub input_disable_power_key: Option<bool>,
    pub input_workspace_back_and_forth: Option<bool>,
    pub input_mod_key: Option<String>,
    pub input_mod_key_nested: Option<String>,
    pub input_trackpoint: NiriTrackpoint,
    pub input_trackball: NiriTrackpoint,
    pub input_tablet: NiriTablet,
    pub input_touch: NiriTouch,
    pub workspaces: Vec<NiriWorkspace>,
    pub window_rules: Vec<NiriWindowRule>,
    pub layer_rules: Vec<NiriLayerRule>,
}

/// One named workspace declaration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriWorkspace {
    pub name: String,
    pub open_on_output: Option<String>,
}

/// Managed window-rule subset: app-id/title matches and open behavior.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriWindowRule {
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub open_on_output: Option<String>,
    pub open_on_workspace: Option<String>,
    pub open_maximized: Option<bool>,
    pub open_maximized_to_edges: Option<bool>,
    pub open_fullscreen: Option<bool>,
    pub open_floating: Option<bool>,
    pub open_focused: Option<bool>,
    pub min_width: Option<u32>,
    pub min_height: Option<u32>,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub border_width: Option<f64>,
    pub border_color: Option<String>,
    pub focus_ring_width: Option<f64>,
    pub focus_ring_color: Option<String>,
    pub default_column_width: Option<NiriRuleSize>,
    pub default_window_height: Option<NiriRuleSize>,
    pub opacity: Option<f64>,
    pub shadow: Option<NiriRuleShadow>,
}

/// Window-rule shadow overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriRuleShadow {
    pub off: Option<bool>,
    pub softness: Option<f64>,
    pub spread: Option<f64>,
    pub color: Option<String>,
}

/// Managed layer-rule subset: namespace match plus visual overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayerRule {
    pub namespace: Option<String>,
    pub opacity: Option<f64>,
    pub block_out_from: Option<String>,
    pub geometry_corner_radius: Option<f64>,
    pub place_within_backdrop: Option<bool>,
    pub baba_is_float: Option<bool>,
    pub shadow: Option<NiriRuleShadow>,
}

/// Fixed pixel or proportional window-rule size.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriRuleSize {
    pub fixed: Option<u32>,
    pub proportion: Option<f64>,
}

/// Tablet settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriTablet {
    pub off: Option<bool>,
    pub map_to_output: Option<String>,
    pub left_handed: Option<bool>,
}

/// Touchscreen settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriTouch {
    pub off: Option<bool>,
    pub tap: Option<bool>,
    pub dwt: Option<bool>,
    pub dwtp: Option<bool>,
    pub drag_lock: Option<bool>,
    pub natural_scroll: Option<bool>,
    pub left_handed: Option<bool>,
    pub disabled_on_external_mouse: Option<bool>,
    pub middle_emulation: Option<bool>,
}

/// Trackpoint settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriTrackpoint {
    pub off: Option<bool>,
    pub natural_scroll: Option<bool>,
    pub accel_speed: Option<f64>,
    pub accel_profile: Option<String>,
    pub scroll_method: Option<String>,
    pub scroll_button: Option<u32>,
    pub scroll_button_lock: Option<bool>,
    pub left_handed: Option<bool>,
    pub middle_emulation: Option<bool>,
}

/// One Niri key binding.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriKeybind {
    pub key: String,
    pub actions: Vec<NiriBindAction>,
}

/// One action inside a key binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NiriBindAction {
    pub name: String,
    pub args: Vec<String>,
}

/// Managed Niri gesture settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriGestures {
    pub hot_corners: Vec<String>,
    pub hot_corners_off: bool,
    pub dnd_edge_view_scroll: NiriEdgeGesture,
    pub dnd_edge_workspace_switch: NiriEdgeGesture,
}

/// Edge-scroll gesture tuning.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriEdgeGesture {
    pub trigger_width: Option<f64>,
    pub trigger_height: Option<f64>,
    pub delay_ms: Option<u32>,
    pub max_speed: Option<f64>,
}

/// One managed `spawn-at-startup` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NiriSpawn {
    pub command: Vec<String>,
}

/// One managed Niri environment variable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NiriEnvVar {
    pub name: String,
    pub value: String,
}

/// One managed Niri output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NiriOutput {
    pub name: String,
    pub mode: Option<String>,
    pub scale: Option<f64>,
    pub position: Option<NiriPosition>,
    pub transform: Option<String>,
    pub variable_refresh_rate: Option<NiriVrr>,
}

/// Physical position of an output in the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NiriPosition {
    pub x: i32,
    pub y: i32,
}

/// Variable-refresh-rate mode for one output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NiriVrr {
    Always,
    OnDemand,
}

/// Logical-pixel struts around the layout.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriStruts {
    pub left: Option<f64>,
    pub right: Option<f64>,
    pub top: Option<f64>,
    pub bottom: Option<f64>,
}
