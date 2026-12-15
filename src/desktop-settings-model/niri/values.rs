//! Typed Niri values for the Ursine-parity managed subset.

use serde::{Deserialize, Serialize};

/// Form values for the managed Niri sections.
///
/// In the partial contract used by [`super::apply::apply`], every scalar is
/// optional and `None` means "leave the file alone". [`super::apply::apply_full`]
/// uses the full-state contract instead: `None` removes a managed scalar from
/// the file, which is what the GUI needs when a field is cleared.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriValues {
    pub layout_gaps: Option<f64>,
    pub layout_border_width: Option<f64>,
    pub layout_border_off: Option<bool>,
    pub layout_border_on: Option<bool>,
    pub layout_border_active_color: Option<String>,
    pub layout_border_inactive_color: Option<String>,
    pub layout_border_urgent_color: Option<String>,
    pub layout_border_active_gradient: Option<NiriGradient>,
    pub layout_border_inactive_gradient: Option<NiriGradient>,
    pub layout_border_urgent_gradient: Option<NiriGradient>,
    pub layout_focus_ring_width: Option<f64>,
    pub layout_focus_ring_off: Option<bool>,
    pub layout_focus_ring_on: Option<bool>,
    pub layout_focus_ring_active_color: Option<String>,
    pub layout_focus_ring_inactive_color: Option<String>,
    pub layout_focus_ring_urgent_color: Option<String>,
    pub layout_focus_ring_active_gradient: Option<NiriGradient>,
    pub layout_focus_ring_inactive_gradient: Option<NiriGradient>,
    pub layout_focus_ring_urgent_gradient: Option<NiriGradient>,
    pub layout_shadow_off: Option<bool>,
    pub layout_shadow_on: Option<bool>,
    pub layout_shadow_offset_x: Option<f64>,
    pub layout_shadow_offset_y: Option<f64>,
    pub layout_shadow_softness: Option<f64>,
    pub layout_shadow_spread: Option<f64>,
    pub layout_shadow_draw_behind_window: Option<bool>,
    pub layout_shadow_color: Option<String>,
    pub layout_shadow_inactive_color: Option<String>,
    pub layout_tab_indicator_off: Option<bool>,
    pub layout_tab_indicator_on: Option<bool>,
    pub layout_tab_indicator_hide_when_single_tab: Option<bool>,
    pub layout_tab_indicator_place_within_column: Option<bool>,
    pub layout_tab_indicator_gap: Option<f64>,
    pub layout_tab_indicator_width: Option<f64>,
    pub layout_tab_indicator_length_total_proportion: Option<f64>,
    pub layout_tab_indicator_position: Option<String>,
    pub layout_tab_indicator_gaps_between_tabs: Option<f64>,
    pub layout_tab_indicator_corner_radius: Option<f64>,
    pub layout_tab_indicator_active_color: Option<String>,
    pub layout_tab_indicator_inactive_color: Option<String>,
    pub layout_tab_indicator_urgent_color: Option<String>,
    pub layout_tab_indicator_active_gradient: Option<NiriGradient>,
    pub layout_tab_indicator_inactive_gradient: Option<NiriGradient>,
    pub layout_tab_indicator_urgent_gradient: Option<NiriGradient>,
    pub layout_insert_hint_off: Option<bool>,
    pub layout_insert_hint_on: Option<bool>,
    pub layout_insert_hint_color: Option<String>,
    pub layout_insert_hint_gradient: Option<NiriGradient>,
    pub layout_preset_column_widths: Option<Vec<String>>,
    pub layout_default_column_width: Option<NiriRuleSize>,
    pub layout_preset_window_heights: Option<Vec<String>>,
    pub layout_center_focused_column: Option<String>,
    pub layout_always_center_single_column: Option<bool>,
    pub layout_empty_workspace_above_first: Option<bool>,
    pub layout_default_column_display: Option<String>,
    pub layout_background_color: Option<String>,
    pub animations_off: Option<bool>,
    pub animations_on: Option<bool>,
    pub animations_slowdown: Option<f64>,
    pub animations_window_open_off: Option<bool>,
    pub animations_window_open_ms: Option<u32>,
    pub animations_window_open_curve: Option<String>,
    pub animations_window_open_spring: Option<NiriSpring>,
    pub animations_window_open_custom_shader: Option<String>,
    pub animations_window_close_off: Option<bool>,
    pub animations_window_close_ms: Option<u32>,
    pub animations_window_close_curve: Option<String>,
    pub animations_window_close_spring: Option<NiriSpring>,
    pub animations_window_close_custom_shader: Option<String>,
    pub animations_workspace_switch: NiriAnimation,
    pub animations_horizontal_view_movement: NiriAnimation,
    pub animations_window_movement: NiriAnimation,
    pub animations_window_resize: NiriAnimation,
    pub animations_config_notification_open_close: NiriAnimation,
    pub animations_exit_confirmation_open_close: NiriAnimation,
    pub animations_screenshot_ui_open: NiriAnimation,
    pub animations_overview_open_close: NiriAnimation,
    pub animations_recent_windows_close: NiriAnimation,
    pub touchpad_tap: Option<bool>,
    pub touchpad_natural_scroll: Option<bool>,
    pub touchpad_dwt: Option<bool>,
    pub touchpad_off: Option<bool>,
    pub touchpad_drag: Option<bool>,
    pub touchpad_drag_lock: Option<bool>,
    pub touchpad_dwtp: Option<bool>,
    pub touchpad_click_method: Option<String>,
    pub touchpad_scroll_method: Option<String>,
    pub touchpad_scroll_button: Option<u32>,
    pub touchpad_scroll_button_lock: Option<bool>,
    pub touchpad_tap_button_map: Option<String>,
    pub touchpad_left_handed: Option<bool>,
    pub touchpad_disabled_on_external_mouse: Option<bool>,
    pub touchpad_middle_emulation: Option<bool>,
    pub touchpad_scroll_factor: Option<f64>,
    pub touchpad_accel_speed: Option<f64>,
    pub touchpad_accel_profile: Option<String>,
    pub mouse_accel_speed: Option<f64>,
    pub mouse_accel_profile: Option<String>,
    pub mouse_natural_scroll: Option<bool>,
    pub mouse_off: Option<bool>,
    pub mouse_scroll_method: Option<String>,
    pub mouse_scroll_button: Option<u32>,
    pub mouse_scroll_button_lock: Option<bool>,
    pub mouse_left_handed: Option<bool>,
    pub mouse_middle_emulation: Option<bool>,
    pub mouse_scroll_factor: Option<f64>,
    pub input_focus_follows_mouse: Option<bool>,
    pub input_focus_follows_mouse_max_scroll_amount: Option<String>,
    pub input_warp_mouse_to_focus: Option<bool>,
    pub input_warp_mouse_to_focus_mode: Option<String>,
    pub cursor_size: Option<u32>,
    pub cursor_theme: Option<String>,
    pub cursor_hide_when_typing: Option<bool>,
    pub cursor_hide_after_inactive_ms: Option<u32>,
    pub keyboard_layout: Option<String>,
    pub keyboard_xkb_rules: Option<String>,
    pub keyboard_xkb_model: Option<String>,
    pub keyboard_xkb_variant: Option<String>,
    pub keyboard_xkb_options: Option<String>,
    pub keyboard_xkb_file: Option<String>,
    pub keyboard_repeat_delay: Option<u32>,
    pub keyboard_repeat_rate: Option<u32>,
    pub keyboard_track_layout: Option<String>,
    pub keyboard_numlock: Option<bool>,
    pub layout_struts: NiriStruts,
    pub screenshot_path: Option<String>,
    pub hotkey_overlay_skip_at_startup: Option<bool>,
    pub hotkey_overlay_hide_not_bound: Option<bool>,
    pub outputs: Vec<NiriOutput>,
    pub environment: Vec<NiriEnvVar>,
    pub spawn_at_startup: Vec<NiriSpawn>,
    pub keybinds: Vec<NiriKeybind>,
    pub gestures: NiriGestures,
    pub clipboard_disable_primary: Option<bool>,
    pub overview_zoom: Option<f64>,
    pub xwayland_satellite_off: Option<bool>,
    pub xwayland_satellite_on: Option<bool>,
    pub xwayland_satellite_path: Option<String>,
    pub switch_events: NiriSwitchEvents,
    pub recent_windows_off: Option<bool>,
    pub recent_windows_on: Option<bool>,
    pub recent_windows_debounce_ms: Option<u32>,
    pub recent_windows_open_delay_ms: Option<u32>,
    pub recent_windows_highlight_active_color: Option<String>,
    pub recent_windows_highlight_urgent_color: Option<String>,
    pub recent_windows_highlight_padding: Option<f64>,
    pub recent_windows_highlight_corner_radius: Option<f64>,
    pub recent_windows_previews_max_height: Option<f64>,
    pub recent_windows_previews_max_scale: Option<f64>,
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
    pub overview_backdrop_color: Option<String>,
    pub overview_workspace_shadow: Option<NiriRuleShadow>,
    pub debug: NiriDebug,
}

/// One named workspace declaration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriWorkspace {
    pub name: String,
    pub open_on_output: Option<String>,
}

/// One match or exclude block on a window or layer rule.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriRuleMatch {
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub namespace: Option<String>,
    pub is_active: Option<bool>,
    pub is_urgent: Option<bool>,
    pub is_focused: Option<bool>,
    pub is_active_in_column: Option<bool>,
    pub is_window_cast_target: Option<bool>,
    pub is_floating: Option<bool>,
    pub at_startup: Option<bool>,
}

/// Managed window-rule subset: app-id/title matches and open behavior.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriWindowRule {
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub excludes: Vec<NiriRuleMatch>,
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
    pub border_active_color: Option<String>,
    pub border_inactive_color: Option<String>,
    pub border_urgent_color: Option<String>,
    pub border_active_gradient: Option<NiriGradient>,
    pub border_inactive_gradient: Option<NiriGradient>,
    pub border_urgent_gradient: Option<NiriGradient>,
    pub focus_ring_width: Option<f64>,
    pub focus_ring_active_color: Option<String>,
    pub focus_ring_inactive_color: Option<String>,
    pub focus_ring_urgent_color: Option<String>,
    pub focus_ring_active_gradient: Option<NiriGradient>,
    pub focus_ring_inactive_gradient: Option<NiriGradient>,
    pub focus_ring_urgent_gradient: Option<NiriGradient>,
    pub tab_indicator: Option<NiriTabIndicatorRule>,
    pub draw_border_with_background: Option<bool>,
    pub default_column_width: Option<NiriRuleSize>,
    pub default_window_height: Option<NiriRuleSize>,
    pub default_column_display: Option<String>,
    pub default_floating_position: Option<NiriFloatingPosition>,
    pub geometry_corner_radius: Option<f64>,
    pub clip_to_geometry: Option<bool>,
    pub baba_is_float: Option<bool>,
    pub block_out_from: Option<String>,
    pub variable_refresh_rate: Option<bool>,
    pub scroll_factor: Option<f64>,
    pub tiled_state: Option<bool>,
    pub opacity: Option<f64>,
    pub shadow: Option<NiriRuleShadow>,
    pub is_active: Option<bool>,
    pub is_focused: Option<bool>,
    pub is_active_in_column: Option<bool>,
    pub is_floating: Option<bool>,
    pub is_window_cast_target: Option<bool>,
    pub is_urgent: Option<bool>,
    pub at_startup: Option<bool>,
}

/// Window-rule tab-indicator colour overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriTabIndicatorRule {
    pub active_color: Option<String>,
    pub inactive_color: Option<String>,
    pub urgent_color: Option<String>,
    pub active_gradient: Option<NiriGradient>,
    pub inactive_gradient: Option<NiriGradient>,
    pub urgent_gradient: Option<NiriGradient>,
}

/// Window-rule floating position.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriFloatingPosition {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub relative_to: Option<String>,
}

/// Window-rule shadow overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriRuleShadow {
    pub off: Option<bool>,
    pub on: Option<bool>,
    pub offset: Option<NiriRuleShadowOffset>,
    pub softness: Option<f64>,
    pub spread: Option<f64>,
    pub color: Option<String>,
}

/// One named animation group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriAnimation {
    pub off: Option<bool>,
    pub duration_ms: Option<u32>,
    pub curve: Option<String>,
    pub spring: Option<NiriSpring>,
    pub custom_shader: Option<String>,
}

/// Spring timing parameters for one animation group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriSpring {
    pub damping_ratio: Option<f64>,
    pub stiffness: Option<u32>,
    pub epsilon: Option<f64>,
}

/// Inline gradient node properties shared by layout and window-rule slots.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriGradient {
    pub from: Option<String>,
    pub to: Option<String>,
    pub angle: Option<i16>,
    pub relative_to: Option<String>,
    #[serde(rename = "in")]
    pub in_: Option<String>,
}

/// Switch-event spawn bindings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriSwitchEvents {
    pub lid_open: Option<Vec<String>>,
    pub lid_close: Option<Vec<String>>,
    pub tablet_mode_on: Option<Vec<String>>,
    pub tablet_mode_off: Option<Vec<String>>,
}

/// Per-output hot-corner overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriHotCorners {
    pub off: bool,
    pub corners: Vec<String>,
}

/// Shadow offset in logical pixels.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriRuleShadowOffset {
    pub x: Option<f64>,
    pub y: Option<f64>,
}

/// Managed debug flags.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriDebug {
    pub dbus_interfaces_in_non_session_instances: Option<bool>,
    pub wait_for_frame_completion_before_queueing: Option<bool>,
    pub enable_overlay_planes: Option<bool>,
    pub disable_cursor_plane: Option<bool>,
    pub disable_direct_scanout: Option<bool>,
    pub keep_max_bpc_unchanged: Option<bool>,
    pub restrict_primary_scanout_to_matching_format: Option<bool>,
    pub force_pipewire_invalid_modifier: Option<bool>,
    pub emulate_zero_presentation_time: Option<bool>,
    pub disable_resize_throttling: Option<bool>,
    pub disable_transactions: Option<bool>,
    pub keep_laptop_panel_on_when_lid_is_closed: Option<bool>,
    pub disable_monitor_names: Option<bool>,
    pub strict_new_window_focus_policy: Option<bool>,
    pub honor_xdg_activation_with_invalid_serial: Option<bool>,
    pub deactivate_unfocused_windows: Option<bool>,
    pub skip_cursor_only_updates_during_vrr: Option<bool>,
    pub preview_render: Option<String>,
    pub render_drm_device: Option<String>,
    pub ignored_drm_devices: Vec<String>,
}

impl NiriDebug {
    /// Set one flag by its KDL name.
    pub fn set(&mut self, key: &str, value: bool) -> bool {
        let slot = match key {
            "dbus-interfaces-in-non-session-instances" => {
                &mut self.dbus_interfaces_in_non_session_instances
            }
            "wait-for-frame-completion-before-queueing" => {
                &mut self.wait_for_frame_completion_before_queueing
            }
            "enable-overlay-planes" => &mut self.enable_overlay_planes,
            "disable-cursor-plane" => &mut self.disable_cursor_plane,
            "disable-direct-scanout" => &mut self.disable_direct_scanout,
            "keep-max-bpc-unchanged" => &mut self.keep_max_bpc_unchanged,
            "restrict-primary-scanout-to-matching-format" => {
                &mut self.restrict_primary_scanout_to_matching_format
            }
            "force-pipewire-invalid-modifier" => &mut self.force_pipewire_invalid_modifier,
            "emulate-zero-presentation-time" => &mut self.emulate_zero_presentation_time,
            "disable-resize-throttling" => &mut self.disable_resize_throttling,
            "disable-transactions" => &mut self.disable_transactions,
            "keep-laptop-panel-on-when-lid-is-closed" => {
                &mut self.keep_laptop_panel_on_when_lid_is_closed
            }
            "disable-monitor-names" => &mut self.disable_monitor_names,
            "strict-new-window-focus-policy" => &mut self.strict_new_window_focus_policy,
            "honor-xdg-activation-with-invalid-serial" => {
                &mut self.honor_xdg_activation_with_invalid_serial
            }
            "deactivate-unfocused-windows" => &mut self.deactivate_unfocused_windows,
            "skip-cursor-only-updates-during-vrr" => &mut self.skip_cursor_only_updates_during_vrr,
            _ => return false,
        };
        *slot = Some(value);
        true
    }

    /// Read one flag by its KDL name.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<bool> {
        match key {
            "dbus-interfaces-in-non-session-instances" => {
                self.dbus_interfaces_in_non_session_instances
            }
            "wait-for-frame-completion-before-queueing" => {
                self.wait_for_frame_completion_before_queueing
            }
            "enable-overlay-planes" => self.enable_overlay_planes,
            "disable-cursor-plane" => self.disable_cursor_plane,
            "disable-direct-scanout" => self.disable_direct_scanout,
            "keep-max-bpc-unchanged" => self.keep_max_bpc_unchanged,
            "restrict-primary-scanout-to-matching-format" => {
                self.restrict_primary_scanout_to_matching_format
            }
            "force-pipewire-invalid-modifier" => self.force_pipewire_invalid_modifier,
            "emulate-zero-presentation-time" => self.emulate_zero_presentation_time,
            "disable-resize-throttling" => self.disable_resize_throttling,
            "disable-transactions" => self.disable_transactions,
            "keep-laptop-panel-on-when-lid-is-closed" => {
                self.keep_laptop_panel_on_when_lid_is_closed
            }
            "disable-monitor-names" => self.disable_monitor_names,
            "strict-new-window-focus-policy" => self.strict_new_window_focus_policy,
            "honor-xdg-activation-with-invalid-serial" => {
                self.honor_xdg_activation_with_invalid_serial
            }
            "deactivate-unfocused-windows" => self.deactivate_unfocused_windows,
            "skip-cursor-only-updates-during-vrr" => self.skip_cursor_only_updates_during_vrr,
            _ => None,
        }
    }
}

/// Managed layer-rule subset: namespace match plus visual overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayerRule {
    pub namespace: Option<String>,
    pub excludes: Vec<NiriRuleMatch>,
    pub opacity: Option<f64>,
    pub block_out_from: Option<String>,
    pub geometry_corner_radius: Option<f64>,
    pub place_within_backdrop: Option<bool>,
    pub baba_is_float: Option<bool>,
    pub at_startup: Option<bool>,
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
    pub calibration_matrix: Option<Vec<f64>>,
}

/// Touchscreen settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriTouch {
    pub off: Option<bool>,
    pub calibration_matrix: Option<Vec<f64>>,
    pub map_to_output: Option<String>,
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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriKeybind {
    pub key: String,
    pub actions: Vec<NiriBindAction>,
}

/// One action inside a key binding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NiriBindAction {
    pub name: String,
    pub args: Vec<NiriBindArg>,
}

/// One typed positional action argument.
///
/// Niri accepts strings, integers, floats and booleans in action calls; keep
/// the KDL type so matching and rewriting never turn `focus-workspace 2` into
/// `focus-workspace "2"`. JSON uses the matching scalar types.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NiriBindArg {
    Bool(bool),
    Integer(i64),
    Float(f64),
    Null,
    String(String),
}

impl From<&str> for NiriBindArg {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for NiriBindArg {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl NiriBindArg {
    /// Parse one shell-style token list into typed action arguments.
    #[must_use]
    pub fn parse_tokens(input: &str) -> Vec<Self> {
        tokenize_bind_text(input)
            .into_iter()
            .map(|(token, quoted)| {
                if quoted {
                    Self::String(token)
                } else {
                    Self::from_unquoted_token(token)
                }
            })
            .collect()
    }

    /// Parse a complete action line such as `focus-workspace 2` or
    /// `spawn "foot"`.
    #[must_use]
    pub fn parse_action_line(input: &str) -> Option<NiriBindAction> {
        let mut tokens = tokenize_bind_text(input).into_iter();
        let (name, _) = tokens.next()?;
        let args = tokens
            .map(|(token, quoted)| {
                if quoted {
                    Self::String(token)
                } else {
                    Self::from_unquoted_token(token)
                }
            })
            .collect();
        Some(NiriBindAction { name, args })
    }

    /// Render the argument for the GUI text field so parsing it back keeps the
    /// same type.
    #[must_use]
    pub fn render(&self) -> String {
        match self {
            Self::Bool(value) => value.to_string(),
            Self::Integer(value) => value.to_string(),
            Self::Float(value) => format!("{value:?}"),
            Self::Null => "null".to_owned(),
            Self::String(value) => {
                if string_needs_quotes(value) {
                    super::quote_spec(value)
                } else {
                    value.clone()
                }
            }
        }
    }

    fn from_unquoted_token(token: String) -> Self {
        if token == "true" {
            return Self::Bool(true);
        }
        if token == "false" {
            return Self::Bool(false);
        }
        if token == "null" {
            return Self::Null;
        }
        if let Ok(value) = token.parse::<i64>() {
            return Self::Integer(value);
        }
        if let Ok(value) = token.parse::<f64>()
            && value.is_finite()
        {
            return Self::Float(value);
        }
        Self::String(token)
    }
}

fn tokenize_bind_text(input: &str) -> Vec<(String, bool)> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut started = false;
    let mut quoted = false;
    for character in input.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            started = true;
            continue;
        }
        if character == '\\' && quote != Some('\'') {
            escaped = true;
            started = true;
            continue;
        }
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            } else {
                current.push(character);
            }
            started = true;
            continue;
        }
        match character {
            '"' | '\'' => {
                quote = Some(character);
                started = true;
                quoted = true;
            }
            c if c.is_whitespace() => {
                if started {
                    tokens.push((std::mem::take(&mut current), quoted));
                    started = false;
                    quoted = false;
                }
            }
            _ => {
                current.push(character);
                started = true;
            }
        }
    }
    if started {
        tokens.push((current, quoted));
    }
    tokens
}

fn string_needs_quotes(value: &str) -> bool {
    value.is_empty()
        || value.chars().any(|character| {
            character.is_whitespace()
                || matches!(
                    character,
                    '"' | '\'' | '\\' | ';' | '{' | '}' | '=' | '(' | ')'
                )
                || character.is_control()
        })
        || matches!(value, "true" | "false" | "null")
        || value.parse::<i64>().is_ok()
        || value.parse::<f64>().is_ok_and(|number| number.is_finite())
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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriOutput {
    pub name: String,
    pub mode: Option<String>,
    pub mode_custom: Option<bool>,
    pub scale: Option<f64>,
    pub position: Option<NiriPosition>,
    pub transform: Option<String>,
    pub variable_refresh_rate: Option<NiriVrr>,
    pub off: Option<bool>,
    pub focus_at_startup: Option<bool>,
    pub background_color: Option<String>,
    pub backdrop_color: Option<String>,
    pub hot_corners: Option<NiriHotCorners>,
    pub modeline: Option<Vec<String>>,
}

impl NiriOutput {
    /// True when the output requests custom mode.
    #[must_use]
    pub fn mode_is_custom(&self) -> bool {
        self.mode_custom == Some(true)
    }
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
