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
    pub recent_windows_binds: Option<Vec<NiriRecentWindowBind>>,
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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriWorkspace {
    pub name: String,
    pub open_on_output: Option<String>,
    pub layout: Option<NiriLayoutPart>,
}

/// A `layout {}` override block on an output or named workspace.
///
/// All fields are optional so an untouched override stays untouched during
/// lossless edits. Named workspaces reject `insert-hint` and
/// `empty-workspace-above-first`, matching upstream Niri 25.11.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayoutPart {
    pub gaps: Option<f64>,
    pub border: Option<NiriLayoutBorder>,
    pub focus_ring: Option<NiriLayoutBorder>,
    pub shadow: Option<NiriLayoutShadow>,
    pub tab_indicator: Option<NiriLayoutTabIndicator>,
    pub insert_hint: Option<NiriLayoutInsertHint>,
    pub preset_column_widths: Option<Vec<String>>,
    pub default_column_width: Option<NiriRuleSize>,
    pub preset_window_heights: Option<Vec<String>>,
    pub center_focused_column: Option<String>,
    pub always_center_single_column: Option<bool>,
    pub empty_workspace_above_first: Option<bool>,
    pub default_column_display: Option<String>,
    pub struts: Option<NiriStruts>,
    pub background_color: Option<String>,
}

/// Border or focus-ring override fields.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayoutBorder {
    pub off: Option<bool>,
    pub on: Option<bool>,
    pub width: Option<f64>,
    pub active_color: Option<String>,
    pub inactive_color: Option<String>,
    pub urgent_color: Option<String>,
    pub active_gradient: Option<NiriGradient>,
    pub inactive_gradient: Option<NiriGradient>,
    pub urgent_gradient: Option<NiriGradient>,
}

/// Shadow override fields.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayoutShadow {
    pub off: Option<bool>,
    pub on: Option<bool>,
    pub offset: Option<NiriRuleShadowOffset>,
    pub softness: Option<f64>,
    pub spread: Option<f64>,
    pub draw_behind_window: Option<bool>,
    pub color: Option<String>,
    pub inactive_color: Option<String>,
}

/// Tab-indicator override fields.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayoutTabIndicator {
    pub off: Option<bool>,
    pub on: Option<bool>,
    pub hide_when_single_tab: Option<bool>,
    pub place_within_column: Option<bool>,
    pub gap: Option<f64>,
    pub width: Option<f64>,
    pub length_total_proportion: Option<f64>,
    pub position: Option<String>,
    pub gaps_between_tabs: Option<f64>,
    pub corner_radius: Option<f64>,
    pub active_color: Option<String>,
    pub inactive_color: Option<String>,
    pub urgent_color: Option<String>,
    pub active_gradient: Option<NiriGradient>,
    pub inactive_gradient: Option<NiriGradient>,
    pub urgent_gradient: Option<NiriGradient>,
}

/// Insert-hint override fields (rejected inside workspace layouts).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NiriLayoutInsertHint {
    pub off: Option<bool>,
    pub on: Option<bool>,
    pub color: Option<String>,
    pub gradient: Option<NiriGradient>,
}

const LAYOUT_GRADIENT_SLOTS: &[&str] = &[
    "border.active-gradient",
    "border.inactive-gradient",
    "border.urgent-gradient",
    "focus-ring.active-gradient",
    "focus-ring.inactive-gradient",
    "focus-ring.urgent-gradient",
    "tab-indicator.active-gradient",
    "tab-indicator.inactive-gradient",
    "tab-indicator.urgent-gradient",
    "insert-hint.gradient",
];

impl NiriLayoutPart {
    /// True when the path targets a field forbidden in workspace overrides.
    #[must_use]
    pub fn is_workspace_forbidden_path(path: &str) -> bool {
        path == "empty-workspace-above-first"
            || path == "insert-hint"
            || path.starts_with("insert-hint.")
    }

    /// Return the forbidden field present on this part, if any.
    #[must_use]
    pub fn workspace_forbidden_field(&self) -> Option<&'static str> {
        if self.empty_workspace_above_first.is_some() {
            return Some("empty-workspace-above-first");
        }
        if self.insert_hint.is_some() {
            return Some("insert-hint");
        }
        None
    }

    /// Set one layout override field from a CLI-style value.
    pub fn set_path(&mut self, path: &str, value: &str) -> Result<(), String> {
        let string = || value.trim_matches('"').to_owned();
        let number = || {
            value
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| "needs a finite number".to_owned())
        };
        let boolean = || {
            value
                .trim()
                .parse::<bool>()
                .map_err(|_| "needs true or false".to_owned())
        };
        let list = || {
            value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        if let Some((slot, field)) = split_layout_gradient_field(path)
            && let Some(target) = layout_gradient_mut(self, slot)
        {
            target
                .get_or_insert_with(NiriGradient::template)
                .set_field(field, value)?;
            return Ok(());
        }
        if LAYOUT_GRADIENT_SLOTS.contains(&path)
            && let Some(target) = layout_gradient_mut(self, path)
        {
            if value.trim().is_empty() {
                *target = None;
            } else {
                *target = Some(NiriGradient::parse_spec(value)?);
            }
            cleanup_layout_groups(self);
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("border.") {
            let group = self.border.get_or_insert_with(Default::default);
            set_layout_border_field(group, rest, &string, &number, &boolean)?;
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("focus-ring.") {
            let group = self.focus_ring.get_or_insert_with(Default::default);
            set_layout_border_field(group, rest, &string, &number, &boolean)?;
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("shadow.") {
            let group = self.shadow.get_or_insert_with(Default::default);
            set_layout_shadow_field(group, rest, &string, &number, &boolean)?;
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("tab-indicator.") {
            let group = self.tab_indicator.get_or_insert_with(Default::default);
            set_layout_tab_field(group, rest, &string, &number, &boolean)?;
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("insert-hint.") {
            let group = self.insert_hint.get_or_insert_with(Default::default);
            match rest {
                "off" => group.off = Some(boolean()?),
                "on" => group.on = Some(boolean()?),
                "color" => group.color = Some(string()),
                _ => return Err(format!("unknown niri layout path: {path}")),
            }
            return Ok(());
        }
        if let Some(rest) = path.strip_prefix("struts.") {
            let struts = self.struts.get_or_insert_with(Default::default);
            match rest {
                "left" => struts.left = Some(number()?),
                "right" => struts.right = Some(number()?),
                "top" => struts.top = Some(number()?),
                "bottom" => struts.bottom = Some(number()?),
                _ => return Err(format!("unknown niri layout path: {path}")),
            }
            return Ok(());
        }
        match path {
            "gaps" => self.gaps = Some(number()?),
            "preset-column-widths" => self.preset_column_widths = Some(list()),
            "default-column-width" => {
                self.default_column_width = parse_layout_rule_size(value)?;
            }
            "preset-window-heights" => self.preset_window_heights = Some(list()),
            "center-focused-column" => self.center_focused_column = Some(string()),
            "always-center-single-column" => self.always_center_single_column = Some(boolean()?),
            "empty-workspace-above-first" => {
                self.empty_workspace_above_first = Some(boolean()?);
            }
            "default-column-display" => self.default_column_display = Some(string()),
            "background-color" => self.background_color = Some(string()),
            _ => return Err(format!("unknown niri layout path: {path}")),
        }
        Ok(())
    }

    /// Set one GUI text field; an empty value clears the field.
    pub fn set_gui_path(&mut self, path: &str, value: &str) -> Result<(), String> {
        if value.trim().is_empty() {
            self.clear_path(path);
            Ok(())
        } else {
            self.set_path(path, value)
        }
    }

    /// Clear one managed field.
    pub fn clear_path(&mut self, path: &str) {
        if path == "border.active-gradient"
            || path == "border.inactive-gradient"
            || path == "border.urgent-gradient"
        {
            if let Some(group) = &mut self.border {
                match path {
                    "border.active-gradient" => group.active_gradient = None,
                    "border.inactive-gradient" => group.inactive_gradient = None,
                    _ => group.urgent_gradient = None,
                }
            }
        } else if let Some(rest) = path.strip_prefix("focus-ring.") {
            if let Some(group) = &mut self.focus_ring {
                clear_layout_border_field(group, rest);
            }
        } else if let Some(rest) = path.strip_prefix("border.") {
            if let Some(group) = &mut self.border {
                clear_layout_border_field(group, rest);
            }
        } else if let Some(rest) = path.strip_prefix("shadow.") {
            if let Some(group) = &mut self.shadow {
                clear_layout_shadow_field(group, rest);
            }
        } else if let Some(rest) = path.strip_prefix("tab-indicator.") {
            if let Some(group) = &mut self.tab_indicator {
                clear_layout_tab_field(group, rest);
            }
        } else if let Some(rest) = path.strip_prefix("insert-hint.") {
            if let Some(group) = &mut self.insert_hint {
                match rest {
                    "off" => group.off = None,
                    "on" => group.on = None,
                    "color" => group.color = None,
                    "gradient" => group.gradient = None,
                    _ => {}
                }
            }
        } else if let Some(rest) = path.strip_prefix("struts.") {
            if let Some(struts) = &mut self.struts {
                match rest {
                    "left" => struts.left = None,
                    "right" => struts.right = None,
                    "top" => struts.top = None,
                    "bottom" => struts.bottom = None,
                    _ => {}
                }
            }
        } else {
            match path {
                "gaps" => self.gaps = None,
                "preset-column-widths" => self.preset_column_widths = None,
                "default-column-width" => self.default_column_width = None,
                "preset-window-heights" => self.preset_window_heights = None,
                "center-focused-column" => self.center_focused_column = None,
                "always-center-single-column" => self.always_center_single_column = None,
                "empty-workspace-above-first" => self.empty_workspace_above_first = None,
                "default-column-display" => self.default_column_display = None,
                "background-color" => self.background_color = None,
                _ => {}
            }
        }
        cleanup_layout_groups(self);
    }

    /// Render one managed field for GUI text inputs.
    #[must_use]
    pub fn display_path(&self, path: &str) -> String {
        let number = |value: Option<f64>| value.map(|value| value.to_string()).unwrap_or_default();
        if LAYOUT_GRADIENT_SLOTS.contains(&path) {
            return layout_gradient(self, path)
                .map(NiriGradient::spec)
                .unwrap_or_default();
        }
        if let Some(rest) = path.strip_prefix("border.") {
            return display_layout_border(self.border.as_ref(), rest);
        }
        if let Some(rest) = path.strip_prefix("focus-ring.") {
            return display_layout_border(self.focus_ring.as_ref(), rest);
        }
        if let Some(rest) = path.strip_prefix("shadow.") {
            let group = self.shadow.as_ref();
            return match rest {
                "offset.x" => number(group.and_then(|g| g.offset.as_ref()).and_then(|o| o.x)),
                "offset.y" => number(group.and_then(|g| g.offset.as_ref()).and_then(|o| o.y)),
                "softness" => number(group.and_then(|g| g.softness)),
                "spread" => number(group.and_then(|g| g.spread)),
                "color" => group.and_then(|g| g.color.clone()).unwrap_or_default(),
                "inactive-color" => group
                    .and_then(|g| g.inactive_color.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            };
        }
        if let Some(rest) = path.strip_prefix("tab-indicator.") {
            let group = self.tab_indicator.as_ref();
            return match rest {
                "gap" => number(group.and_then(|g| g.gap)),
                "width" => number(group.and_then(|g| g.width)),
                "length.total-proportion" => number(group.and_then(|g| g.length_total_proportion)),
                "position" => group.and_then(|g| g.position.clone()).unwrap_or_default(),
                "gaps-between-tabs" => number(group.and_then(|g| g.gaps_between_tabs)),
                "corner-radius" => number(group.and_then(|g| g.corner_radius)),
                "active-color" => group
                    .and_then(|g| g.active_color.clone())
                    .unwrap_or_default(),
                "inactive-color" => group
                    .and_then(|g| g.inactive_color.clone())
                    .unwrap_or_default(),
                "urgent-color" => group
                    .and_then(|g| g.urgent_color.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            };
        }
        if let Some(rest) = path.strip_prefix("insert-hint.") {
            return match rest {
                "color" => self
                    .insert_hint
                    .as_ref()
                    .and_then(|g| g.color.clone())
                    .unwrap_or_default(),
                _ => String::new(),
            };
        }
        if let Some(rest) = path.strip_prefix("struts.") {
            let struts = self.struts.as_ref();
            return match rest {
                "left" => number(struts.and_then(|s| s.left)),
                "right" => number(struts.and_then(|s| s.right)),
                "top" => number(struts.and_then(|s| s.top)),
                "bottom" => number(struts.and_then(|s| s.bottom)),
                _ => String::new(),
            };
        }
        match path {
            "gaps" => number(self.gaps),
            "preset-column-widths" => self
                .preset_column_widths
                .as_ref()
                .map(|items| items.join(", "))
                .unwrap_or_default(),
            "default-column-width" => self
                .default_column_width
                .as_ref()
                .map(rule_size_spec)
                .unwrap_or_default(),
            "preset-window-heights" => self
                .preset_window_heights
                .as_ref()
                .map(|items| items.join(", "))
                .unwrap_or_default(),
            "center-focused-column" => self.center_focused_column.clone().unwrap_or_default(),
            "default-column-display" => self.default_column_display.clone().unwrap_or_default(),
            "background-color" => self.background_color.clone().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Read one boolean GUI field.
    #[must_use]
    pub fn bool_path(&self, path: &str) -> bool {
        let border = |group: Option<&NiriLayoutBorder>, field: &str| match field {
            "off" => group.and_then(|g| g.off).unwrap_or(false),
            "on" => group.and_then(|g| g.on).unwrap_or(false),
            _ => false,
        };
        if let Some(rest) = path.strip_prefix("border.") {
            return border(self.border.as_ref(), rest);
        }
        if let Some(rest) = path.strip_prefix("focus-ring.") {
            return border(self.focus_ring.as_ref(), rest);
        }
        if let Some(rest) = path.strip_prefix("shadow.") {
            return match rest {
                "off" => self.shadow.as_ref().and_then(|g| g.off).unwrap_or(false),
                "on" => self.shadow.as_ref().and_then(|g| g.on).unwrap_or(false),
                "draw-behind-window" => self
                    .shadow
                    .as_ref()
                    .and_then(|g| g.draw_behind_window)
                    .unwrap_or(false),
                _ => false,
            };
        }
        if let Some(rest) = path.strip_prefix("tab-indicator.") {
            let group = self.tab_indicator.as_ref();
            return match rest {
                "off" => group.and_then(|g| g.off).unwrap_or(false),
                "on" => group.and_then(|g| g.on).unwrap_or(false),
                "hide-when-single-tab" => {
                    group.and_then(|g| g.hide_when_single_tab).unwrap_or(false)
                }
                "place-within-column" => group.and_then(|g| g.place_within_column).unwrap_or(false),
                _ => false,
            };
        }
        if let Some(rest) = path.strip_prefix("insert-hint.") {
            return match rest {
                "off" => self
                    .insert_hint
                    .as_ref()
                    .and_then(|g| g.off)
                    .unwrap_or(false),
                "on" => self
                    .insert_hint
                    .as_ref()
                    .and_then(|g| g.on)
                    .unwrap_or(false),
                _ => false,
            };
        }
        match path {
            "always-center-single-column" => self.always_center_single_column.unwrap_or(false),
            "empty-workspace-above-first" => self.empty_workspace_above_first.unwrap_or(false),
            _ => false,
        }
    }
}

fn split_layout_gradient_field(path: &str) -> Option<(&str, &str)> {
    let (slot, field) = path.rsplit_once('.')?;
    if !matches!(field, "from" | "to" | "angle" | "relative-to" | "in") {
        return None;
    }
    LAYOUT_GRADIENT_SLOTS
        .contains(&slot)
        .then_some((slot, field))
}

fn layout_gradient_mut<'a>(
    part: &'a mut NiriLayoutPart,
    slot: &str,
) -> Option<&'a mut Option<NiriGradient>> {
    match slot {
        "border.active-gradient" => Some(&mut part.border.get_or_insert_default().active_gradient),
        "border.inactive-gradient" => {
            Some(&mut part.border.get_or_insert_default().inactive_gradient)
        }
        "border.urgent-gradient" => Some(&mut part.border.get_or_insert_default().urgent_gradient),
        "focus-ring.active-gradient" => {
            Some(&mut part.focus_ring.get_or_insert_default().active_gradient)
        }
        "focus-ring.inactive-gradient" => {
            Some(&mut part.focus_ring.get_or_insert_default().inactive_gradient)
        }
        "focus-ring.urgent-gradient" => {
            Some(&mut part.focus_ring.get_or_insert_default().urgent_gradient)
        }
        "tab-indicator.active-gradient" => {
            Some(&mut part.tab_indicator.get_or_insert_default().active_gradient)
        }
        "tab-indicator.inactive-gradient" => {
            Some(&mut part.tab_indicator.get_or_insert_default().inactive_gradient)
        }
        "tab-indicator.urgent-gradient" => {
            Some(&mut part.tab_indicator.get_or_insert_default().urgent_gradient)
        }
        "insert-hint.gradient" => Some(&mut part.insert_hint.get_or_insert_default().gradient),
        _ => None,
    }
}

fn layout_gradient<'a>(part: &'a NiriLayoutPart, slot: &str) -> Option<&'a NiriGradient> {
    match slot {
        "border.active-gradient" => part.border.as_ref()?.active_gradient.as_ref(),
        "border.inactive-gradient" => part.border.as_ref()?.inactive_gradient.as_ref(),
        "border.urgent-gradient" => part.border.as_ref()?.urgent_gradient.as_ref(),
        "focus-ring.active-gradient" => part.focus_ring.as_ref()?.active_gradient.as_ref(),
        "focus-ring.inactive-gradient" => part.focus_ring.as_ref()?.inactive_gradient.as_ref(),
        "focus-ring.urgent-gradient" => part.focus_ring.as_ref()?.urgent_gradient.as_ref(),
        "tab-indicator.active-gradient" => part.tab_indicator.as_ref()?.active_gradient.as_ref(),
        "tab-indicator.inactive-gradient" => {
            part.tab_indicator.as_ref()?.inactive_gradient.as_ref()
        }
        "tab-indicator.urgent-gradient" => part.tab_indicator.as_ref()?.urgent_gradient.as_ref(),
        "insert-hint.gradient" => part.insert_hint.as_ref()?.gradient.as_ref(),
        _ => None,
    }
}

fn set_layout_border_field(
    group: &mut NiriLayoutBorder,
    field: &str,
    string: &impl Fn() -> String,
    number: &impl Fn() -> Result<f64, String>,
    boolean: &impl Fn() -> Result<bool, String>,
) -> Result<(), String> {
    match field {
        "off" => group.off = Some(boolean()?),
        "on" => group.on = Some(boolean()?),
        "width" => group.width = Some(number()?),
        "active-color" => group.active_color = Some(string()),
        "inactive-color" => group.inactive_color = Some(string()),
        "urgent-color" => group.urgent_color = Some(string()),
        _ => return Err(format!("unknown niri layout path: border.{field}")),
    }
    Ok(())
}

fn set_layout_shadow_field(
    group: &mut NiriLayoutShadow,
    field: &str,
    string: &impl Fn() -> String,
    number: &impl Fn() -> Result<f64, String>,
    boolean: &impl Fn() -> Result<bool, String>,
) -> Result<(), String> {
    match field {
        "off" => group.off = Some(boolean()?),
        "on" => group.on = Some(boolean()?),
        "offset.x" => group.offset.get_or_insert_default().x = Some(number()?),
        "offset.y" => group.offset.get_or_insert_default().y = Some(number()?),
        "softness" => group.softness = Some(number()?),
        "spread" => group.spread = Some(number()?),
        "draw-behind-window" => group.draw_behind_window = Some(boolean()?),
        "color" => group.color = Some(string()),
        "inactive-color" => group.inactive_color = Some(string()),
        _ => return Err(format!("unknown niri layout path: shadow.{field}")),
    }
    Ok(())
}

fn set_layout_tab_field(
    group: &mut NiriLayoutTabIndicator,
    field: &str,
    string: &impl Fn() -> String,
    number: &impl Fn() -> Result<f64, String>,
    boolean: &impl Fn() -> Result<bool, String>,
) -> Result<(), String> {
    match field {
        "off" => group.off = Some(boolean()?),
        "on" => group.on = Some(boolean()?),
        "hide-when-single-tab" => group.hide_when_single_tab = Some(boolean()?),
        "place-within-column" => group.place_within_column = Some(boolean()?),
        "gap" => group.gap = Some(number()?),
        "width" => group.width = Some(number()?),
        "length.total-proportion" => group.length_total_proportion = Some(number()?),
        "position" => group.position = Some(string()),
        "gaps-between-tabs" => group.gaps_between_tabs = Some(number()?),
        "corner-radius" => group.corner_radius = Some(number()?),
        "active-color" => group.active_color = Some(string()),
        "inactive-color" => group.inactive_color = Some(string()),
        "urgent-color" => group.urgent_color = Some(string()),
        _ => return Err(format!("unknown niri layout path: tab-indicator.{field}")),
    }
    Ok(())
}

fn clear_layout_border_field(group: &mut NiriLayoutBorder, field: &str) {
    match field {
        "off" => group.off = None,
        "on" => group.on = None,
        "width" => group.width = None,
        "active-color" => group.active_color = None,
        "inactive-color" => group.inactive_color = None,
        "urgent-color" => group.urgent_color = None,
        "active-gradient" => group.active_gradient = None,
        "inactive-gradient" => group.inactive_gradient = None,
        "urgent-gradient" => group.urgent_gradient = None,
        _ => {}
    }
}

fn clear_layout_shadow_field(group: &mut NiriLayoutShadow, field: &str) {
    match field {
        "off" => group.off = None,
        "on" => group.on = None,
        "offset.x" => {
            if let Some(offset) = &mut group.offset {
                offset.x = None;
            }
        }
        "offset.y" => {
            if let Some(offset) = &mut group.offset {
                offset.y = None;
            }
        }
        "softness" => group.softness = None,
        "spread" => group.spread = None,
        "draw-behind-window" => group.draw_behind_window = None,
        "color" => group.color = None,
        "inactive-color" => group.inactive_color = None,
        _ => {}
    }
}

fn clear_layout_tab_field(group: &mut NiriLayoutTabIndicator, field: &str) {
    match field {
        "off" => group.off = None,
        "on" => group.on = None,
        "hide-when-single-tab" => group.hide_when_single_tab = None,
        "place-within-column" => group.place_within_column = None,
        "gap" => group.gap = None,
        "width" => group.width = None,
        "length.total-proportion" => group.length_total_proportion = None,
        "position" => group.position = None,
        "gaps-between-tabs" => group.gaps_between_tabs = None,
        "corner-radius" => group.corner_radius = None,
        "active-color" => group.active_color = None,
        "inactive-color" => group.inactive_color = None,
        "urgent-color" => group.urgent_color = None,
        "active-gradient" => group.active_gradient = None,
        "inactive-gradient" => group.inactive_gradient = None,
        "urgent-gradient" => group.urgent_gradient = None,
        _ => {}
    }
}

fn cleanup_layout_groups(part: &mut NiriLayoutPart) {
    if part
        .border
        .as_ref()
        .is_some_and(|group| *group == Default::default())
    {
        part.border = None;
    }
    if part
        .focus_ring
        .as_ref()
        .is_some_and(|group| *group == Default::default())
    {
        part.focus_ring = None;
    }
    if part
        .shadow
        .as_ref()
        .is_some_and(|group| *group == Default::default())
    {
        part.shadow = None;
    }
    if part
        .tab_indicator
        .as_ref()
        .is_some_and(|group| *group == Default::default())
    {
        part.tab_indicator = None;
    }
    if part
        .insert_hint
        .as_ref()
        .is_some_and(|group| *group == Default::default())
    {
        part.insert_hint = None;
    }
    if part.struts.as_ref().is_some_and(|struts| {
        struts.left.is_none()
            && struts.right.is_none()
            && struts.top.is_none()
            && struts.bottom.is_none()
    }) {
        part.struts = None;
    }
}

fn display_layout_border(group: Option<&NiriLayoutBorder>, field: &str) -> String {
    let Some(group) = group else {
        return String::new();
    };
    match field {
        "width" => group
            .width
            .map(|value| value.to_string())
            .unwrap_or_default(),
        "active-color" => group.active_color.clone().unwrap_or_default(),
        "inactive-color" => group.inactive_color.clone().unwrap_or_default(),
        "urgent-color" => group.urgent_color.clone().unwrap_or_default(),
        _ => String::new(),
    }
}

fn parse_layout_rule_size(value: &str) -> Result<Option<NiriRuleSize>, String> {
    let value = value.trim_matches('"').trim();
    if value.is_empty() {
        return Ok(None);
    }
    if let Some(fixed) = value.strip_prefix("fixed:") {
        return Ok(Some(NiriRuleSize {
            fixed: Some(
                fixed
                    .trim()
                    .parse()
                    .map_err(|_| "needs a positive integer".to_owned())?,
            ),
            proportion: None,
        }));
    }
    if let Some(proportion) = value.strip_prefix("proportion:") {
        let parsed = proportion
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(|| "needs a finite number".to_owned())?;
        return Ok(Some(NiriRuleSize {
            fixed: None,
            proportion: Some(parsed),
        }));
    }
    Err("needs fixed:N or proportion:N".to_owned())
}

fn rule_size_spec(size: &NiriRuleSize) -> String {
    if let Some(fixed) = size.fixed {
        format!("fixed:{fixed}")
    } else if let Some(proportion) = size.proportion {
        format!("proportion:{proportion}")
    } else {
        String::new()
    }
}

impl NiriValues {
    /// Collect the global layout block into the shared layout-part model.
    #[must_use]
    pub fn layout_part(&self) -> NiriLayoutPart {
        let border = NiriLayoutBorder {
            off: self.layout_border_off,
            on: self.layout_border_on,
            width: self.layout_border_width,
            active_color: self.layout_border_active_color.clone(),
            inactive_color: self.layout_border_inactive_color.clone(),
            urgent_color: self.layout_border_urgent_color.clone(),
            active_gradient: self.layout_border_active_gradient.clone(),
            inactive_gradient: self.layout_border_inactive_gradient.clone(),
            urgent_gradient: self.layout_border_urgent_gradient.clone(),
        };
        let focus_ring = NiriLayoutBorder {
            off: self.layout_focus_ring_off,
            on: self.layout_focus_ring_on,
            width: self.layout_focus_ring_width,
            active_color: self.layout_focus_ring_active_color.clone(),
            inactive_color: self.layout_focus_ring_inactive_color.clone(),
            urgent_color: self.layout_focus_ring_urgent_color.clone(),
            active_gradient: self.layout_focus_ring_active_gradient.clone(),
            inactive_gradient: self.layout_focus_ring_inactive_gradient.clone(),
            urgent_gradient: self.layout_focus_ring_urgent_gradient.clone(),
        };
        let shadow = NiriLayoutShadow {
            off: self.layout_shadow_off,
            on: self.layout_shadow_on,
            offset: (self.layout_shadow_offset_x.is_some()
                || self.layout_shadow_offset_y.is_some())
            .then_some(NiriRuleShadowOffset {
                x: self.layout_shadow_offset_x,
                y: self.layout_shadow_offset_y,
            }),
            softness: self.layout_shadow_softness,
            spread: self.layout_shadow_spread,
            draw_behind_window: self.layout_shadow_draw_behind_window,
            color: self.layout_shadow_color.clone(),
            inactive_color: self.layout_shadow_inactive_color.clone(),
        };
        let tab_indicator = NiriLayoutTabIndicator {
            off: self.layout_tab_indicator_off,
            on: self.layout_tab_indicator_on,
            hide_when_single_tab: self.layout_tab_indicator_hide_when_single_tab,
            place_within_column: self.layout_tab_indicator_place_within_column,
            gap: self.layout_tab_indicator_gap,
            width: self.layout_tab_indicator_width,
            length_total_proportion: self.layout_tab_indicator_length_total_proportion,
            position: self.layout_tab_indicator_position.clone(),
            gaps_between_tabs: self.layout_tab_indicator_gaps_between_tabs,
            corner_radius: self.layout_tab_indicator_corner_radius,
            active_color: self.layout_tab_indicator_active_color.clone(),
            inactive_color: self.layout_tab_indicator_inactive_color.clone(),
            urgent_color: self.layout_tab_indicator_urgent_color.clone(),
            active_gradient: self.layout_tab_indicator_active_gradient.clone(),
            inactive_gradient: self.layout_tab_indicator_inactive_gradient.clone(),
            urgent_gradient: self.layout_tab_indicator_urgent_gradient.clone(),
        };
        let insert_hint = NiriLayoutInsertHint {
            off: self.layout_insert_hint_off,
            on: self.layout_insert_hint_on,
            color: self.layout_insert_hint_color.clone(),
            gradient: self.layout_insert_hint_gradient.clone(),
        };
        NiriLayoutPart {
            gaps: self.layout_gaps,
            border: (border != Default::default()).then_some(border),
            focus_ring: (focus_ring != Default::default()).then_some(focus_ring),
            shadow: (shadow != Default::default()).then_some(shadow),
            tab_indicator: (tab_indicator != Default::default()).then_some(tab_indicator),
            insert_hint: (insert_hint != Default::default()).then_some(insert_hint),
            preset_column_widths: self.layout_preset_column_widths.clone(),
            default_column_width: self.layout_default_column_width.clone(),
            preset_window_heights: self.layout_preset_window_heights.clone(),
            center_focused_column: self.layout_center_focused_column.clone(),
            always_center_single_column: self.layout_always_center_single_column,
            empty_workspace_above_first: self.layout_empty_workspace_above_first,
            default_column_display: self.layout_default_column_display.clone(),
            struts: (self.layout_struts
                != NiriStruts {
                    left: None,
                    right: None,
                    top: None,
                    bottom: None,
                })
            .then(|| self.layout_struts.clone()),
            background_color: self.layout_background_color.clone(),
        }
    }

    /// Write a shared layout-part model back into the flat global fields.
    pub fn set_layout_part(&mut self, part: NiriLayoutPart) {
        let border = part.border.unwrap_or_default();
        self.layout_border_off = border.off;
        self.layout_border_on = border.on;
        self.layout_border_width = border.width;
        self.layout_border_active_color = border.active_color;
        self.layout_border_inactive_color = border.inactive_color;
        self.layout_border_urgent_color = border.urgent_color;
        self.layout_border_active_gradient = border.active_gradient;
        self.layout_border_inactive_gradient = border.inactive_gradient;
        self.layout_border_urgent_gradient = border.urgent_gradient;
        let focus_ring = part.focus_ring.unwrap_or_default();
        self.layout_focus_ring_off = focus_ring.off;
        self.layout_focus_ring_on = focus_ring.on;
        self.layout_focus_ring_width = focus_ring.width;
        self.layout_focus_ring_active_color = focus_ring.active_color;
        self.layout_focus_ring_inactive_color = focus_ring.inactive_color;
        self.layout_focus_ring_urgent_color = focus_ring.urgent_color;
        self.layout_focus_ring_active_gradient = focus_ring.active_gradient;
        self.layout_focus_ring_inactive_gradient = focus_ring.inactive_gradient;
        self.layout_focus_ring_urgent_gradient = focus_ring.urgent_gradient;
        let shadow = part.shadow.unwrap_or_default();
        self.layout_shadow_off = shadow.off;
        self.layout_shadow_on = shadow.on;
        self.layout_shadow_offset_x = shadow.offset.as_ref().and_then(|offset| offset.x);
        self.layout_shadow_offset_y = shadow.offset.and_then(|offset| offset.y);
        self.layout_shadow_softness = shadow.softness;
        self.layout_shadow_spread = shadow.spread;
        self.layout_shadow_draw_behind_window = shadow.draw_behind_window;
        self.layout_shadow_color = shadow.color;
        self.layout_shadow_inactive_color = shadow.inactive_color;
        let tab = part.tab_indicator.unwrap_or_default();
        self.layout_tab_indicator_off = tab.off;
        self.layout_tab_indicator_on = tab.on;
        self.layout_tab_indicator_hide_when_single_tab = tab.hide_when_single_tab;
        self.layout_tab_indicator_place_within_column = tab.place_within_column;
        self.layout_tab_indicator_gap = tab.gap;
        self.layout_tab_indicator_width = tab.width;
        self.layout_tab_indicator_length_total_proportion = tab.length_total_proportion;
        self.layout_tab_indicator_position = tab.position;
        self.layout_tab_indicator_gaps_between_tabs = tab.gaps_between_tabs;
        self.layout_tab_indicator_corner_radius = tab.corner_radius;
        self.layout_tab_indicator_active_color = tab.active_color;
        self.layout_tab_indicator_inactive_color = tab.inactive_color;
        self.layout_tab_indicator_urgent_color = tab.urgent_color;
        self.layout_tab_indicator_active_gradient = tab.active_gradient;
        self.layout_tab_indicator_inactive_gradient = tab.inactive_gradient;
        self.layout_tab_indicator_urgent_gradient = tab.urgent_gradient;
        let insert = part.insert_hint.unwrap_or_default();
        self.layout_insert_hint_off = insert.off;
        self.layout_insert_hint_on = insert.on;
        self.layout_insert_hint_color = insert.color;
        self.layout_insert_hint_gradient = insert.gradient;
        self.layout_gaps = part.gaps;
        self.layout_preset_column_widths = part.preset_column_widths;
        self.layout_default_column_width = part.default_column_width;
        self.layout_preset_window_heights = part.preset_window_heights;
        self.layout_center_focused_column = part.center_focused_column;
        self.layout_always_center_single_column = part.always_center_single_column;
        self.layout_empty_workspace_above_first = part.empty_workspace_above_first;
        self.layout_default_column_display = part.default_column_display;
        self.layout_struts = part.struts.unwrap_or_default();
        self.layout_background_color = part.background_color;
    }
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

/// One recent-windows switcher key binding.
///
/// The outer `Option` of `hotkey_overlay_title` distinguishes an absent
/// property (`None`) from an explicit `hotkey-overlay-title=null`
/// (`Some(None)`), matching upstream `MruBind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NiriRecentWindowBind {
    pub key: String,
    pub action: NiriRecentWindowAction,
    #[serde(default)]
    pub scope: Option<NiriRecentWindowScope>,
    #[serde(default)]
    pub filter: NiriRecentWindowFilter,
    #[serde(default = "default_true")]
    pub allow_inhibiting: bool,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_double_option"
    )]
    pub hotkey_overlay_title: Option<Option<String>>,
}

impl Default for NiriRecentWindowBind {
    fn default() -> Self {
        Self {
            key: String::new(),
            action: NiriRecentWindowAction::NextWindow,
            scope: None,
            filter: NiriRecentWindowFilter::All,
            allow_inhibiting: true,
            hotkey_overlay_title: None,
        }
    }
}

fn default_true() -> bool {
    true
}

fn deserialize_double_option<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

impl Default for NiriRecentWindowAction {
    fn default() -> Self {
        Self::NextWindow
    }
}

/// Recent-windows switcher action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NiriRecentWindowAction {
    NextWindow,
    PreviousWindow,
}

impl NiriRecentWindowAction {
    /// KDL action name.
    #[must_use]
    pub const fn kdl_name(self) -> &'static str {
        match self {
            Self::NextWindow => "next-window",
            Self::PreviousWindow => "previous-window",
        }
    }
}

/// Preselected recent-windows switcher scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NiriRecentWindowScope {
    All,
    Output,
    Workspace,
}

impl NiriRecentWindowScope {
    /// KDL scope value.
    #[must_use]
    pub const fn kdl_name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Output => "output",
            Self::Workspace => "workspace",
        }
    }
}

/// Recent-windows switcher application filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NiriRecentWindowFilter {
    #[default]
    All,
    AppId,
}

impl NiriRecentWindowBind {
    /// Normalized key identity used for duplicate detection.
    pub fn key_identity(&self) -> Result<String, String> {
        recent_window_key_identity(&self.key)
    }

    /// Validate this binding.
    pub fn validate(&self) -> Result<(), String> {
        self.key_identity()?;
        if let Some(Some(title)) = &self.hotkey_overlay_title
            && (title.len() > 1024 || title.chars().any(char::is_control))
        {
            return Err("invalid recent-windows hotkey-overlay-title".to_owned());
        }
        Ok(())
    }
}

/// Validate an upstream-style recent-windows bind key and normalize it for
/// duplicate comparison.
///
/// Recent-windows binds must contain at least one modifier and must use a
/// keyboard keysym, not a mouse, wheel, or touchpad trigger.
pub fn recent_window_key_identity(key: &str) -> Result<String, String> {
    if key.is_empty() || key.len() > 128 {
        return Err("invalid recent-windows bind key".to_owned());
    }
    let parts: Vec<&str> = key.split('+').collect();
    if parts.len() < 2 {
        return Err("recent-windows bind key must have a modifier key".to_owned());
    }
    let Some((trigger, modifiers)) = parts.split_last() else {
        return Err("invalid recent-windows bind key".to_owned());
    };
    let trigger = trigger.trim();
    if trigger.is_empty()
        || !trigger
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return Err("invalid recent-windows bind key".to_owned());
    }
    let trigger_lower = trigger.to_ascii_lowercase();
    if matches!(
        trigger_lower.as_str(),
        "mouseleft"
            | "mouseright"
            | "mousemiddle"
            | "mouseback"
            | "mouseforward"
            | "wheelscrollup"
            | "wheelscrolldown"
            | "wheelscrollleft"
            | "wheelscrollright"
            | "touchpadscrollup"
            | "touchpadscrolldown"
            | "touchpadscrollleft"
            | "touchpadscrollright"
    ) {
        return Err(
            "recent-windows bind key must be a keyboard key (mouse, wheel, and touchpad triggers are unsupported)"
                .to_owned(),
        );
    }
    let mut canonical = std::collections::BTreeSet::new();
    for part in modifiers {
        let part = part.trim();
        let canonical_modifier = match part.to_ascii_lowercase().as_str() {
            "mod" => "mod",
            "ctrl" | "control" => "ctrl",
            "shift" => "shift",
            "alt" => "alt",
            "super" | "win" => "super",
            "iso_level3_shift" | "mod5" => "iso_level3_shift",
            "iso_level5_shift" | "mod3" => "iso_level5_shift",
            _ => return Err(format!("invalid recent-windows bind modifier `{part}`")),
        };
        canonical.insert(canonical_modifier);
    }
    if canonical.is_empty() {
        return Err("recent-windows bind key must have a modifier key".to_owned());
    }
    let modifiers = canonical.into_iter().collect::<Vec<_>>().join("+");
    Ok(format!("{modifiers}+{trigger_lower}"))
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
    pub layout: Option<NiriLayoutPart>,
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
