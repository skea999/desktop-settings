//! Lossless Niri KDL reader.

use kdl::{KdlDocument, KdlEntry, KdlNode, KdlValue};

use super::values::{
    NiriAnimation, NiriBindAction, NiriBindArg, NiriDebug, NiriEdgeGesture, NiriEnvVar,
    NiriFloatingPosition, NiriGestures, NiriGradient, NiriHotCorners, NiriKeybind, NiriLayerRule,
    NiriLayoutBorder, NiriLayoutInsertHint, NiriLayoutPart, NiriLayoutShadow,
    NiriLayoutTabIndicator, NiriOutput, NiriPosition, NiriRecentWindowAction, NiriRecentWindowBind,
    NiriRecentWindowFilter, NiriRecentWindowScope, NiriRuleMatch, NiriRuleShadow,
    NiriRuleShadowOffset, NiriRuleSize, NiriSpawn, NiriSpring, NiriStruts, NiriSwitchEvents,
    NiriTabIndicatorRule, NiriTablet, NiriTouch, NiriTrackpoint, NiriValues, NiriVrr,
    NiriWindowRule, NiriWorkspace, recent_window_key_identity,
};
use crate::error::Error;

/// Parsed Niri document plus the managed values read from it.
#[derive(Debug, Clone)]
pub struct NiriConfig {
    pub(crate) source: String,
    pub(crate) document: KdlDocument,
    pub(crate) values: NiriValues,
}

impl NiriConfig {
    /// Parse a Niri config and read the managed subset.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let document =
            KdlDocument::parse(&source).map_err(|error| Error::Kdl(error.to_string()))?;
        let values = parse_values(&document);
        Ok(Self {
            source,
            document,
            values,
        })
    }

    /// Original source text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Managed values read from the source.
    #[must_use]
    pub fn values(&self) -> &NiriValues {
        &self.values
    }

    /// Consume the document and return the managed values.
    #[must_use]
    pub fn into_values(self) -> NiriValues {
        self.values
    }
}

fn parse_values(doc: &KdlDocument) -> NiriValues {
    let animations_on = child(doc, "animations", "on")
        .map(|node| flag(Some(node)))
        .unwrap_or(None);
    let animations_off = flag(child(doc, "animations", "off"));
    let window_open = animation(doc, "window-open");
    let window_close = animation(doc, "window-close");
    let layout = doc
        .get("layout")
        .map(layout_part_from_node)
        .unwrap_or_default();
    let border = layout.border.as_ref();
    let focus_ring = layout.focus_ring.as_ref();
    let shadow = layout.shadow.as_ref();
    let tab = layout.tab_indicator.as_ref();
    let insert_hint = layout.insert_hint.as_ref();
    NiriValues {
        layout_gaps: layout.gaps,
        layout_border_width: border.and_then(|group| group.width),
        layout_border_off: border.and_then(|group| group.off),
        layout_border_on: border.and_then(|group| group.on),
        layout_border_active_color: border.and_then(|group| group.active_color.clone()),
        layout_border_inactive_color: border.and_then(|group| group.inactive_color.clone()),
        layout_border_urgent_color: border.and_then(|group| group.urgent_color.clone()),
        layout_border_active_gradient: border.and_then(|group| group.active_gradient.clone()),
        layout_border_inactive_gradient: border.and_then(|group| group.inactive_gradient.clone()),
        layout_border_urgent_gradient: border.and_then(|group| group.urgent_gradient.clone()),
        layout_focus_ring_width: focus_ring.and_then(|group| group.width),
        layout_focus_ring_off: focus_ring.and_then(|group| group.off),
        layout_focus_ring_on: focus_ring.and_then(|group| group.on),
        layout_focus_ring_active_color: focus_ring.and_then(|group| group.active_color.clone()),
        layout_focus_ring_inactive_color: focus_ring.and_then(|group| group.inactive_color.clone()),
        layout_focus_ring_urgent_color: focus_ring.and_then(|group| group.urgent_color.clone()),
        layout_focus_ring_active_gradient: focus_ring
            .and_then(|group| group.active_gradient.clone()),
        layout_focus_ring_inactive_gradient: focus_ring
            .and_then(|group| group.inactive_gradient.clone()),
        layout_focus_ring_urgent_gradient: focus_ring
            .and_then(|group| group.urgent_gradient.clone()),
        layout_shadow_off: shadow.and_then(|group| group.off),
        layout_shadow_on: shadow.and_then(|group| group.on),
        layout_shadow_offset_x: shadow
            .and_then(|group| group.offset.as_ref())
            .and_then(|offset| offset.x),
        layout_shadow_offset_y: shadow
            .and_then(|group| group.offset.as_ref())
            .and_then(|offset| offset.y),
        layout_shadow_softness: shadow.and_then(|group| group.softness),
        layout_shadow_spread: shadow.and_then(|group| group.spread),
        layout_shadow_draw_behind_window: shadow.and_then(|group| group.draw_behind_window),
        layout_shadow_color: shadow.and_then(|group| group.color.clone()),
        layout_shadow_inactive_color: shadow.and_then(|group| group.inactive_color.clone()),
        layout_tab_indicator_off: tab.and_then(|group| group.off),
        layout_tab_indicator_on: tab.and_then(|group| group.on),
        layout_tab_indicator_hide_when_single_tab: tab.and_then(|group| group.hide_when_single_tab),
        layout_tab_indicator_place_within_column: tab.and_then(|group| group.place_within_column),
        layout_tab_indicator_gap: tab.and_then(|group| group.gap),
        layout_tab_indicator_width: tab.and_then(|group| group.width),
        layout_tab_indicator_length_total_proportion: tab
            .and_then(|group| group.length_total_proportion),
        layout_tab_indicator_position: tab.and_then(|group| group.position.clone()),
        layout_tab_indicator_gaps_between_tabs: tab.and_then(|group| group.gaps_between_tabs),
        layout_tab_indicator_corner_radius: tab.and_then(|group| group.corner_radius),
        layout_tab_indicator_active_color: tab.and_then(|group| group.active_color.clone()),
        layout_tab_indicator_inactive_color: tab.and_then(|group| group.inactive_color.clone()),
        layout_tab_indicator_urgent_color: tab.and_then(|group| group.urgent_color.clone()),
        layout_tab_indicator_active_gradient: tab.and_then(|group| group.active_gradient.clone()),
        layout_tab_indicator_inactive_gradient: tab
            .and_then(|group| group.inactive_gradient.clone()),
        layout_tab_indicator_urgent_gradient: tab.and_then(|group| group.urgent_gradient.clone()),
        layout_insert_hint_off: insert_hint.and_then(|group| group.off),
        layout_insert_hint_on: insert_hint.and_then(|group| group.on),
        layout_insert_hint_color: insert_hint.and_then(|group| group.color.clone()),
        layout_insert_hint_gradient: insert_hint.and_then(|group| group.gradient.clone()),
        layout_preset_column_widths: layout.preset_column_widths,
        layout_default_column_width: layout.default_column_width,
        layout_preset_window_heights: layout.preset_window_heights,
        layout_center_focused_column: layout.center_focused_column,
        layout_always_center_single_column: layout.always_center_single_column,
        layout_empty_workspace_above_first: layout.empty_workspace_above_first,
        layout_default_column_display: layout.default_column_display,
        layout_background_color: layout.background_color,
        animations_off,
        animations_on,
        animations_slowdown: number(child(doc, "animations", "slowdown")),
        animations_window_open_off: window_open.off,
        animations_window_open_ms: window_open.duration_ms,
        animations_window_open_curve: window_open.curve,
        animations_window_open_spring: window_open.spring,
        animations_window_open_custom_shader: window_open.custom_shader,
        animations_window_close_off: window_close.off,
        animations_window_close_ms: window_close.duration_ms,
        animations_window_close_curve: window_close.curve,
        animations_window_close_spring: window_close.spring,
        animations_window_close_custom_shader: window_close.custom_shader,
        animations_workspace_switch: animation(doc, "workspace-switch"),
        animations_horizontal_view_movement: animation(doc, "horizontal-view-movement"),
        animations_window_movement: animation(doc, "window-movement"),
        animations_window_resize: animation(doc, "window-resize"),
        animations_config_notification_open_close: animation(doc, "config-notification-open-close"),
        animations_exit_confirmation_open_close: animation(doc, "exit-confirmation-open-close"),
        animations_screenshot_ui_open: animation(doc, "screenshot-ui-open"),
        animations_overview_open_close: animation(doc, "overview-open-close"),
        animations_recent_windows_close: animation(doc, "recent-windows-close"),
        touchpad_tap: flag(nested(doc, "input", "touchpad", "tap")),
        touchpad_natural_scroll: flag(nested(doc, "input", "touchpad", "natural-scroll")),
        touchpad_dwt: flag(nested(doc, "input", "touchpad", "dwt")),
        touchpad_off: flag(nested(doc, "input", "touchpad", "off")),
        touchpad_drag: flag(nested(doc, "input", "touchpad", "drag")),
        touchpad_drag_lock: flag(nested(doc, "input", "touchpad", "drag-lock")),
        touchpad_dwtp: flag(nested(doc, "input", "touchpad", "dwtp")),
        touchpad_click_method: string(nested(doc, "input", "touchpad", "click-method")),
        touchpad_scroll_method: string(nested(doc, "input", "touchpad", "scroll-method")),
        touchpad_scroll_button: u32_value(nested(doc, "input", "touchpad", "scroll-button")),
        touchpad_scroll_button_lock: flag(nested(doc, "input", "touchpad", "scroll-button-lock")),
        touchpad_tap_button_map: string(nested(doc, "input", "touchpad", "tap-button-map")),
        touchpad_left_handed: flag(nested(doc, "input", "touchpad", "left-handed")),
        touchpad_disabled_on_external_mouse: flag(nested(
            doc,
            "input",
            "touchpad",
            "disabled-on-external-mouse",
        )),
        touchpad_middle_emulation: flag(nested(doc, "input", "touchpad", "middle-emulation")),
        touchpad_scroll_factor: number(nested(doc, "input", "touchpad", "scroll-factor")),
        touchpad_accel_speed: number(nested(doc, "input", "touchpad", "accel-speed")),
        touchpad_accel_profile: string(nested(doc, "input", "touchpad", "accel-profile")),
        mouse_accel_speed: number(nested(doc, "input", "mouse", "accel-speed")),
        mouse_accel_profile: string(nested(doc, "input", "mouse", "accel-profile")),
        mouse_natural_scroll: flag(nested(doc, "input", "mouse", "natural-scroll")),
        mouse_off: flag(nested(doc, "input", "mouse", "off")),
        mouse_scroll_method: string(nested(doc, "input", "mouse", "scroll-method")),
        mouse_scroll_button: u32_value(nested(doc, "input", "mouse", "scroll-button")),
        mouse_scroll_button_lock: flag(nested(doc, "input", "mouse", "scroll-button-lock")),
        mouse_left_handed: flag(nested(doc, "input", "mouse", "left-handed")),
        mouse_middle_emulation: flag(nested(doc, "input", "mouse", "middle-emulation")),
        mouse_scroll_factor: number(nested(doc, "input", "mouse", "scroll-factor")),
        input_focus_follows_mouse: flag(child(doc, "input", "focus-follows-mouse")),
        input_focus_follows_mouse_max_scroll_amount: property_string(
            child(doc, "input", "focus-follows-mouse"),
            "max-scroll-amount",
        ),
        input_warp_mouse_to_focus: flag(child(doc, "input", "warp-mouse-to-focus")),
        input_warp_mouse_to_focus_mode: property_string(
            child(doc, "input", "warp-mouse-to-focus"),
            "mode",
        ),
        cursor_size: u32_value(child(doc, "cursor", "xcursor-size")),
        cursor_theme: string(child(doc, "cursor", "xcursor-theme")),
        cursor_hide_when_typing: flag(child(doc, "cursor", "hide-when-typing")),
        cursor_hide_after_inactive_ms: u32_value(child(doc, "cursor", "hide-after-inactive-ms")),
        keyboard_layout: string(
            nested(doc, "input", "keyboard", "xkb")
                .and_then(|xkb| xkb.children().and_then(|children| children.get("layout"))),
        ),
        keyboard_xkb_rules: xkb_string(doc, "rules"),
        keyboard_xkb_model: xkb_string(doc, "model"),
        keyboard_xkb_variant: xkb_string(doc, "variant"),
        keyboard_xkb_options: xkb_string(doc, "options"),
        keyboard_xkb_file: xkb_string(doc, "file"),
        keyboard_repeat_delay: u32_value(nested(doc, "input", "keyboard", "repeat-delay")),
        keyboard_repeat_rate: u32_value(nested(doc, "input", "keyboard", "repeat-rate")),
        keyboard_track_layout: string(nested(doc, "input", "keyboard", "track-layout")),
        keyboard_numlock: flag(nested(doc, "input", "keyboard", "numlock")),
        layout_struts: layout.struts.clone().unwrap_or_default(),
        screenshot_path: string(node(doc, "screenshot-path")),
        hotkey_overlay_skip_at_startup: flag(child(doc, "hotkey-overlay", "skip-at-startup")),
        hotkey_overlay_hide_not_bound: flag(child(doc, "hotkey-overlay", "hide-not-bound")),
        outputs: outputs(doc),
        environment: environment(doc),
        spawn_at_startup: spawn_at_startup(doc),
        keybinds: keybinds(doc),
        gestures: gestures(doc),
        clipboard_disable_primary: flag(child(doc, "clipboard", "disable-primary")),
        overview_zoom: number(child(doc, "overview", "zoom")),
        xwayland_satellite_off: flag(child(doc, "xwayland-satellite", "off")),
        xwayland_satellite_on: flag(child(doc, "xwayland-satellite", "on")),
        xwayland_satellite_path: string(child(doc, "xwayland-satellite", "path")),
        switch_events: switch_events(doc),
        recent_windows_off: flag(child(doc, "recent-windows", "off")),
        recent_windows_on: flag(child(doc, "recent-windows", "on")),
        recent_windows_debounce_ms: u32_value(child(doc, "recent-windows", "debounce-ms")),
        recent_windows_open_delay_ms: u32_value(child(doc, "recent-windows", "open-delay-ms")),
        recent_windows_highlight_active_color: string(nested(
            doc,
            "recent-windows",
            "highlight",
            "active-color",
        )),
        recent_windows_highlight_urgent_color: string(nested(
            doc,
            "recent-windows",
            "highlight",
            "urgent-color",
        )),
        recent_windows_highlight_padding: number(nested(
            doc,
            "recent-windows",
            "highlight",
            "padding",
        )),
        recent_windows_highlight_corner_radius: number(nested(
            doc,
            "recent-windows",
            "highlight",
            "corner-radius",
        )),
        recent_windows_previews_max_height: number(nested(
            doc,
            "recent-windows",
            "previews",
            "max-height",
        )),
        recent_windows_previews_max_scale: number(nested(
            doc,
            "recent-windows",
            "previews",
            "max-scale",
        )),
        recent_windows_binds: recent_window_binds(doc),
        input_disable_power_key: flag(child(doc, "input", "disable-power-key-handling")),
        input_workspace_back_and_forth: flag(child(doc, "input", "workspace-auto-back-and-forth")),
        input_mod_key: string(child(doc, "input", "mod-key")),
        input_mod_key_nested: string(child(doc, "input", "mod-key-nested")),
        input_trackpoint: pointer(doc, "trackpoint"),
        input_trackball: pointer(doc, "trackball"),
        input_tablet: tablet(doc),
        input_touch: touch(doc),
        workspaces: workspaces(doc),
        window_rules: window_rules(doc),
        layer_rules: layer_rules(doc),
        overview_backdrop_color: string(child(doc, "overview", "backdrop-color")),
        overview_workspace_shadow: shadow_from_node(child(doc, "overview", "workspace-shadow")),
        debug: debug(doc),
    }
}

fn single_number(node: Option<&KdlNode>) -> Option<f64> {
    number(node)
}

fn property_number(node: Option<&KdlNode>, name: &str) -> Option<f64> {
    let node = node?;
    node.entries().iter().find_map(|entry| {
        (entry.name().is_some_and(|key| key.value() == name))
            .then(|| entry_number(entry))
            .flatten()
    })
}

fn property_string(node: Option<&KdlNode>, name: &str) -> Option<String> {
    let node = node?;
    node.entries().iter().find_map(|entry| {
        (entry.name().is_some_and(|key| key.value() == name))
            .then(|| entry.value().as_string().map(str::to_owned))
            .flatten()
    })
}

fn xkb_string(doc: &KdlDocument, key: &str) -> Option<String> {
    string(
        nested(doc, "input", "keyboard", "xkb")
            .and_then(|xkb| xkb.children().and_then(|children| children.get(key))),
    )
}

fn animation(doc: &KdlDocument, name: &str) -> NiriAnimation {
    NiriAnimation {
        off: flag(
            child(doc, "animations", name)
                .and_then(|node| node.children().and_then(|children| children.get("off"))),
        ),
        duration_ms: u32_value(nested(doc, "animations", name, "duration-ms")),
        curve: curve_node(nested(doc, "animations", name, "curve")),
        spring: spring_node(nested(doc, "animations", name, "spring")),
        custom_shader: string(nested(doc, "animations", name, "custom-shader")),
    }
}

fn curve_node(node: Option<&KdlNode>) -> Option<String> {
    let node = node?;
    let mut tokens = Vec::new();
    for entry in node.entries() {
        if entry.name().is_some() {
            return None;
        }
        let text = match entry.value() {
            KdlValue::String(value) => value.clone(),
            KdlValue::Float(value) => value.to_string(),
            KdlValue::Integer(value) => value.to_string(),
            KdlValue::Bool(_) | KdlValue::Null => return None,
        };
        tokens.push(text);
    }
    super::normalize_curve_tokens(&tokens).ok()
}

fn spring_node(node: Option<&KdlNode>) -> Option<NiriSpring> {
    let node = node?;
    let mut spring = NiriSpring::default();
    for entry in node.entries() {
        let Some(name) = entry.name() else {
            continue;
        };
        match name.value() {
            "damping-ratio" => spring.damping_ratio = entry_number(entry),
            "stiffness" => {
                spring.stiffness = entry
                    .value()
                    .as_integer()
                    .and_then(|value| u32::try_from(value).ok());
            }
            "epsilon" => spring.epsilon = entry_number(entry),
            _ => {}
        }
    }
    Some(spring)
}

fn property_bool(node: Option<&KdlNode>, name: &str) -> Option<bool> {
    let node = node?;
    node.entries().iter().find_map(|entry| {
        (entry.name().is_some_and(|key| key.value() == name))
            .then(|| entry.value().as_bool())
            .flatten()
    })
}

fn gradient(node: Option<&KdlNode>) -> Option<NiriGradient> {
    let node = node?;
    if node
        .children()
        .is_some_and(|children| !children.nodes().is_empty())
    {
        return None;
    }
    let mut gradient = NiriGradient::default();
    for entry in node.entries() {
        let name = entry.name()?;
        match name.value() {
            "from" => gradient.from = Some(entry.value().as_string()?.to_owned()),
            "to" => gradient.to = Some(entry.value().as_string()?.to_owned()),
            "angle" => {
                let value = entry.value().as_integer()?;
                gradient.angle = Some(i16::try_from(value).ok()?);
            }
            "relative-to" => {
                gradient.relative_to = Some(entry.value().as_string()?.to_owned());
            }
            "in" => gradient.in_ = Some(entry.value().as_string()?.to_owned()),
            _ => {}
        }
    }
    super::validate_gradient(&gradient, "gradient").ok()?;
    Some(gradient)
}

fn layout_part_from_node(node: &KdlNode) -> NiriLayoutPart {
    node.children()
        .map(layout_part_from_children)
        .unwrap_or_default()
}

fn layout_part_from_children(children: &KdlDocument) -> NiriLayoutPart {
    NiriLayoutPart {
        gaps: number(children.get("gaps")),
        border: layout_border(children, "border"),
        focus_ring: layout_border(children, "focus-ring"),
        shadow: layout_shadow(children),
        tab_indicator: layout_tab_indicator(children),
        insert_hint: layout_insert_hint(children),
        preset_column_widths: preset_sizes(children, "preset-column-widths"),
        default_column_width: children.get("default-column-width").map(rule_size_node),
        preset_window_heights: preset_sizes(children, "preset-window-heights"),
        center_focused_column: string(children.get("center-focused-column")),
        always_center_single_column: flag(children.get("always-center-single-column")),
        empty_workspace_above_first: flag(children.get("empty-workspace-above-first")),
        default_column_display: string(children.get("default-column-display")),
        struts: layout_struts(children),
        background_color: string(children.get("background-color")),
    }
}

fn layout_border(children: &KdlDocument, name: &str) -> Option<NiriLayoutBorder> {
    let group = children.get(name)?.children()?;
    let group = NiriLayoutBorder {
        off: flag(group.get("off")),
        on: flag(group.get("on")),
        width: number(group.get("width")),
        active_color: string(group.get("active-color")),
        inactive_color: string(group.get("inactive-color")),
        urgent_color: string(group.get("urgent-color")),
        active_gradient: gradient(group.get("active-gradient")),
        inactive_gradient: gradient(group.get("inactive-gradient")),
        urgent_gradient: gradient(group.get("urgent-gradient")),
    };
    (group != Default::default()).then_some(group)
}

fn layout_shadow(children: &KdlDocument) -> Option<NiriLayoutShadow> {
    let group = children.get("shadow")?.children()?;
    let shadow = NiriLayoutShadow {
        off: flag(group.get("off")),
        on: flag(group.get("on")),
        offset: {
            let x = property_number(group.get("offset"), "x");
            let y = property_number(group.get("offset"), "y");
            (x.is_some() || y.is_some()).then_some(NiriRuleShadowOffset { x, y })
        },
        softness: number(group.get("softness")),
        spread: number(group.get("spread")),
        draw_behind_window: flag(group.get("draw-behind-window")),
        color: string(group.get("color")),
        inactive_color: string(group.get("inactive-color")),
    };
    (shadow != Default::default()).then_some(shadow)
}

fn layout_tab_indicator(children: &KdlDocument) -> Option<NiriLayoutTabIndicator> {
    let group = children.get("tab-indicator")?.children()?;
    let tab = NiriLayoutTabIndicator {
        off: flag(group.get("off")),
        on: flag(group.get("on")),
        hide_when_single_tab: flag(group.get("hide-when-single-tab")),
        place_within_column: flag(group.get("place-within-column")),
        gap: number(group.get("gap")),
        width: number(group.get("width")),
        length_total_proportion: property_number(group.get("length"), "total-proportion"),
        position: string(group.get("position")),
        gaps_between_tabs: number(group.get("gaps-between-tabs")),
        corner_radius: number(group.get("corner-radius")),
        active_color: string(group.get("active-color")),
        inactive_color: string(group.get("inactive-color")),
        urgent_color: string(group.get("urgent-color")),
        active_gradient: gradient(group.get("active-gradient")),
        inactive_gradient: gradient(group.get("inactive-gradient")),
        urgent_gradient: gradient(group.get("urgent-gradient")),
    };
    (tab != Default::default()).then_some(tab)
}

fn layout_insert_hint(children: &KdlDocument) -> Option<NiriLayoutInsertHint> {
    let group = children.get("insert-hint")?.children()?;
    let insert_hint = NiriLayoutInsertHint {
        off: flag(group.get("off")),
        on: flag(group.get("on")),
        color: string(group.get("color")),
        gradient: gradient(group.get("gradient")),
    };
    (insert_hint != Default::default()).then_some(insert_hint)
}

fn layout_struts(children: &KdlDocument) -> Option<NiriStruts> {
    let group = children.get("struts")?.children()?;
    let struts = NiriStruts {
        left: number(group.get("left")),
        right: number(group.get("right")),
        top: number(group.get("top")),
        bottom: number(group.get("bottom")),
    };
    (struts
        != NiriStruts {
            left: None,
            right: None,
            top: None,
            bottom: None,
        })
    .then_some(struts)
}

fn preset_sizes(children: &KdlDocument, name: &str) -> Option<Vec<String>> {
    let node = children.get(name)?;
    let mut sizes = Vec::new();
    if let Some(children) = node.children() {
        for child in children.nodes() {
            let Some(value) = value(child) else {
                continue;
            };
            let value = match value {
                KdlValue::Float(value) => value.to_string(),
                KdlValue::Integer(value) => value.to_string(),
                KdlValue::String(value) => value.clone(),
                KdlValue::Bool(value) => value.to_string(),
                KdlValue::Null => "null".to_owned(),
            };
            sizes.push(format!("{} {value}", child.name().value()));
        }
    }
    Some(sizes)
}

fn rule_size_node(node: &KdlNode) -> NiriRuleSize {
    let fixed = node
        .children()
        .and_then(|children| children.get("fixed"))
        .and_then(|child| integer(Some(child)))
        .and_then(|value| u32::try_from(value).ok());
    let proportion = node
        .children()
        .and_then(|children| children.get("proportion"))
        .and_then(|child| number(Some(child)));
    NiriRuleSize { fixed, proportion }
}

fn entry_number(entry: &KdlEntry) -> Option<f64> {
    entry
        .value()
        .as_float()
        .or_else(|| entry.value().as_integer().map(|value| value as f64))
}

fn rule_text(node: &KdlNode, key: &str) -> Option<String> {
    string(node.children().and_then(|children| children.get(key)))
}

fn single_rule_match_node(node: &KdlNode) -> Option<&KdlNode> {
    let mut matches = node
        .children()?
        .nodes()
        .iter()
        .filter(|child| child.name().value() == "match");
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn parse_rule_match(node: &KdlNode, layer: bool) -> Option<NiriRuleMatch> {
    let mut matched = NiriRuleMatch::default();
    for entry in node.entries() {
        let name = entry.name()?.value();
        let bool_value = || entry.value().as_bool();
        let string_value = || entry.value().as_string().map(str::to_owned);
        match name {
            "app-id" if !layer => matched.app_id = Some(string_value()?),
            "title" if !layer => matched.title = Some(string_value()?),
            "namespace" if layer => matched.namespace = Some(string_value()?),
            "is-active" if !layer => matched.is_active = Some(bool_value()?),
            "is-focused" if !layer => matched.is_focused = Some(bool_value()?),
            "is-active-in-column" if !layer => {
                matched.is_active_in_column = Some(bool_value()?);
            }
            "is-floating" if !layer => matched.is_floating = Some(bool_value()?),
            "is-window-cast-target" if !layer => {
                matched.is_window_cast_target = Some(bool_value()?);
            }
            "is-urgent" if !layer => matched.is_urgent = Some(bool_value()?),
            "at-startup" => matched.at_startup = Some(bool_value()?),
            _ => return None,
        }
    }
    Some(matched)
}

fn rule_excludes(node: &KdlNode, layer: bool) -> Option<Vec<NiriRuleMatch>> {
    let Some(children) = node.children() else {
        return Some(Vec::new());
    };
    children
        .nodes()
        .iter()
        .filter(|child| child.name().value() == "exclude")
        .map(|child| parse_rule_match(child, layer))
        .collect()
}

fn floating_position(node: &KdlNode) -> NiriFloatingPosition {
    let mut position = NiriFloatingPosition::default();
    for entry in node.entries() {
        match entry.name().map(|name| name.value()) {
            Some("x") => position.x = entry_number(entry),
            Some("y") => position.y = entry_number(entry),
            Some("relative-to") => {
                position.relative_to = entry.value().as_string().map(str::to_owned);
            }
            _ => {}
        }
    }
    position
}

fn tab_indicator(node: &KdlNode) -> Option<NiriTabIndicatorRule> {
    let group = node.children()?.get("tab-indicator")?;
    let children = group.children();
    Some(NiriTabIndicatorRule {
        active_color: children
            .as_ref()
            .and_then(|group| string(group.get("active-color"))),
        inactive_color: children
            .as_ref()
            .and_then(|group| string(group.get("inactive-color"))),
        urgent_color: children
            .as_ref()
            .and_then(|group| string(group.get("urgent-color"))),
        active_gradient: children
            .as_ref()
            .and_then(|group| gradient(group.get("active-gradient"))),
        inactive_gradient: children
            .as_ref()
            .and_then(|group| gradient(group.get("inactive-gradient"))),
        urgent_gradient: children
            .as_ref()
            .and_then(|group| gradient(group.get("urgent-gradient"))),
    })
}

fn layer_rules(doc: &KdlDocument) -> Vec<NiriLayerRule> {
    doc.nodes()
        .iter()
        .filter(|node| node.name().value() == "layer-rule")
        .filter_map(|node| {
            let matched = parse_rule_match(single_rule_match_node(node)?, true)?;
            let namespace = matched.namespace.clone()?;
            let excludes = rule_excludes(node, true)?;
            let number_value = |key: &str| {
                node.children()
                    .and_then(|children| children.get(key))
                    .and_then(|child| number(Some(child)))
            };
            Some(NiriLayerRule {
                namespace: Some(namespace),
                excludes,
                opacity: number_value("opacity"),
                block_out_from: rule_text(node, "block-out-from"),
                geometry_corner_radius: single_number(
                    node.children()
                        .and_then(|children| children.get("geometry-corner-radius")),
                ),
                place_within_backdrop: rule_flag(node, "place-within-backdrop"),
                baba_is_float: rule_flag(node, "baba-is-float"),
                at_startup: matched.at_startup,
                shadow: rule_shadow(node),
            })
        })
        .collect()
}

fn rule_flag(node: &KdlNode, name: &str) -> Option<bool> {
    flag(node.children().and_then(|children| children.get(name)))
}

fn rule_scroll_factor(node: &KdlNode) -> Option<f64> {
    let child = node.children()?.get("scroll-factor")?;
    if child.entries().iter().any(|entry| entry.name().is_some()) {
        return None;
    }
    number(Some(child))
}

fn window_rules(doc: &KdlDocument) -> Vec<NiriWindowRule> {
    doc.nodes()
        .iter()
        .filter(|node| node.name().value() == "window-rule")
        .filter_map(|node| {
            let matched = parse_rule_match(single_rule_match_node(node)?, false)?;
            if matched.app_id.is_none() && matched.title.is_none() {
                return None;
            }
            let excludes = rule_excludes(node, false)?;
            let flag = |name: &str| rule_flag(node, name);
            let number_value = |name: &str| {
                node.children()
                    .and_then(|children| children.get(name))
                    .and_then(|child| number(Some(child)))
            };
            let text = |name: &str| rule_text(node, name);
            Some(NiriWindowRule {
                app_id: matched.app_id.clone(),
                title: matched.title.clone(),
                excludes,
                open_on_output: text("open-on-output"),
                open_on_workspace: text("open-on-workspace"),
                open_maximized: flag("open-maximized"),
                open_maximized_to_edges: flag("open-maximized-to-edges"),
                open_fullscreen: flag("open-fullscreen"),
                open_floating: flag("open-floating"),
                open_focused: flag("open-focused"),
                min_width: u32_value(
                    node.children()
                        .and_then(|children| children.get("min-width")),
                ),
                min_height: u32_value(
                    node.children()
                        .and_then(|children| children.get("min-height")),
                ),
                max_width: u32_value(
                    node.children()
                        .and_then(|children| children.get("max-width")),
                ),
                max_height: u32_value(
                    node.children()
                        .and_then(|children| children.get("max-height")),
                ),
                border_width: group_number(node, "border", "width"),
                border_active_color: group_string(node, "border", "active-color"),
                border_inactive_color: group_string(node, "border", "inactive-color"),
                border_urgent_color: group_string(node, "border", "urgent-color"),
                border_active_gradient: group_gradient(node, "border", "active-gradient"),
                border_inactive_gradient: group_gradient(node, "border", "inactive-gradient"),
                border_urgent_gradient: group_gradient(node, "border", "urgent-gradient"),
                focus_ring_width: group_number(node, "focus-ring", "width"),
                focus_ring_active_color: group_string(node, "focus-ring", "active-color"),
                focus_ring_inactive_color: group_string(node, "focus-ring", "inactive-color"),
                focus_ring_urgent_color: group_string(node, "focus-ring", "urgent-color"),
                focus_ring_active_gradient: group_gradient(node, "focus-ring", "active-gradient"),
                focus_ring_inactive_gradient: group_gradient(
                    node,
                    "focus-ring",
                    "inactive-gradient",
                ),
                focus_ring_urgent_gradient: group_gradient(node, "focus-ring", "urgent-gradient"),
                tab_indicator: tab_indicator(node),
                draw_border_with_background: flag("draw-border-with-background"),
                default_column_width: rule_size(node, "default-column-width"),
                default_window_height: rule_size(node, "default-window-height"),
                default_column_display: text("default-column-display"),
                default_floating_position: node
                    .children()
                    .and_then(|children| children.get("default-floating-position"))
                    .map(floating_position),
                geometry_corner_radius: single_number(
                    node.children()
                        .and_then(|children| children.get("geometry-corner-radius")),
                ),
                clip_to_geometry: flag("clip-to-geometry"),
                baba_is_float: flag("baba-is-float"),
                block_out_from: text("block-out-from"),
                variable_refresh_rate: flag("variable-refresh-rate"),
                scroll_factor: rule_scroll_factor(node),
                tiled_state: flag("tiled-state"),
                opacity: number_value("opacity"),
                shadow: rule_shadow(node),
                is_active: matched.is_active,
                is_focused: matched.is_focused,
                is_active_in_column: matched.is_active_in_column,
                is_floating: matched.is_floating,
                is_window_cast_target: matched.is_window_cast_target,
                is_urgent: matched.is_urgent,
                at_startup: matched.at_startup,
            })
        })
        .collect()
}

fn debug(doc: &KdlDocument) -> NiriDebug {
    let get = |key: &str| flag(child(doc, "debug", key));
    NiriDebug {
        dbus_interfaces_in_non_session_instances: get("dbus-interfaces-in-non-session-instances"),
        wait_for_frame_completion_before_queueing: get("wait-for-frame-completion-before-queueing"),
        enable_overlay_planes: get("enable-overlay-planes"),
        disable_cursor_plane: get("disable-cursor-plane"),
        disable_direct_scanout: get("disable-direct-scanout"),
        keep_max_bpc_unchanged: get("keep-max-bpc-unchanged"),
        restrict_primary_scanout_to_matching_format: get(
            "restrict-primary-scanout-to-matching-format",
        ),
        force_pipewire_invalid_modifier: get("force-pipewire-invalid-modifier"),
        emulate_zero_presentation_time: get("emulate-zero-presentation-time"),
        disable_resize_throttling: get("disable-resize-throttling"),
        disable_transactions: get("disable-transactions"),
        keep_laptop_panel_on_when_lid_is_closed: get("keep-laptop-panel-on-when-lid-is-closed"),
        disable_monitor_names: get("disable-monitor-names"),
        strict_new_window_focus_policy: get("strict-new-window-focus-policy"),
        honor_xdg_activation_with_invalid_serial: get("honor-xdg-activation-with-invalid-serial"),
        deactivate_unfocused_windows: get("deactivate-unfocused-windows"),
        skip_cursor_only_updates_during_vrr: get("skip-cursor-only-updates-during-vrr"),
        preview_render: string(child(doc, "debug", "preview-render")),
        render_drm_device: string(child(doc, "debug", "render-drm-device")),
        ignored_drm_devices: doc
            .get("debug")
            .and_then(|debug| debug.children())
            .map(|children| {
                children
                    .nodes()
                    .iter()
                    .filter(|node| node.name().value() == "ignore-drm-device")
                    .filter_map(|node| string(Some(node)))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn shadow_offset(node: &KdlNode) -> NiriRuleShadowOffset {
    let mut offset = NiriRuleShadowOffset::default();
    for entry in node.entries() {
        match entry.name().map(|name| name.value()) {
            Some("x") => offset.x = entry_number(entry),
            Some("y") => offset.y = entry_number(entry),
            _ => {}
        }
    }
    offset
}

fn shadow_from_children(shadow: &KdlDocument) -> Option<NiriRuleShadow> {
    let flag_value = |key: &str| flag(shadow.get(key));
    let number_value = |key: &str| number(shadow.get(key));
    Some(NiriRuleShadow {
        off: flag_value("off"),
        on: flag_value("on"),
        offset: shadow.get("offset").map(shadow_offset),
        softness: number_value("softness"),
        spread: number_value("spread"),
        color: string(shadow.get("color")),
    })
}

fn shadow_from_node(node: Option<&KdlNode>) -> Option<NiriRuleShadow> {
    let node = node?;
    Some(
        node.children()
            .and_then(shadow_from_children)
            .unwrap_or_default(),
    )
}

fn rule_shadow(node: &KdlNode) -> Option<NiriRuleShadow> {
    shadow_from_node(node.children().and_then(|children| children.get("shadow")))
}

fn rule_size(node: &KdlNode, group: &str) -> Option<NiriRuleSize> {
    let node = node.children()?.get(group)?;
    Some(rule_size_node(node))
}

fn group_node<'a>(node: &'a KdlNode, group: &str, key: &str) -> Option<&'a KdlNode> {
    node.children()?.get(group)?.children()?.get(key)
}

fn group_number(node: &KdlNode, group: &str, key: &str) -> Option<f64> {
    number(group_node(node, group, key))
}

fn group_string(node: &KdlNode, group: &str, key: &str) -> Option<String> {
    string(group_node(node, group, key))
}

fn group_gradient(node: &KdlNode, group: &str, key: &str) -> Option<NiriGradient> {
    gradient(group_node(node, group, key))
}

fn workspaces(doc: &KdlDocument) -> Vec<NiriWorkspace> {
    doc.nodes()
        .iter()
        .filter(|node| node.name().value() == "workspace")
        .filter_map(|node| {
            let name = value(node)?.as_string()?.to_owned();
            let output = string(
                node.children()
                    .and_then(|children| children.get("open-on-output")),
            );
            let layout = node
                .children()
                .and_then(|children| children.get("layout"))
                .map(layout_part_from_node);
            Some(NiriWorkspace {
                name,
                open_on_output: output,
                layout,
            })
        })
        .collect()
}

fn calibration_matrix(node: Option<&KdlNode>) -> Option<Vec<f64>> {
    let node = node?;
    let values: Vec<f64> = node
        .entries()
        .iter()
        .filter(|entry| entry.name().is_none())
        .filter_map(|entry| {
            entry
                .value()
                .as_float()
                .or_else(|| entry.value().as_integer().map(|value| value as f64))
        })
        .collect();
    (!values.is_empty()).then_some(values)
}

fn tablet(doc: &KdlDocument) -> NiriTablet {
    let get = |key: &str| child(doc, "input", "tablet").and_then(|node| node.children()?.get(key));
    NiriTablet {
        off: flag(get("off")),
        map_to_output: string(get("map-to-output")),
        left_handed: flag(get("left-handed")),
        calibration_matrix: calibration_matrix(get("calibration-matrix")),
    }
}

fn touch(doc: &KdlDocument) -> NiriTouch {
    let get = |key: &str| child(doc, "input", "touch").and_then(|node| node.children()?.get(key));
    NiriTouch {
        off: flag(get("off")),
        calibration_matrix: calibration_matrix(get("calibration-matrix")),
        map_to_output: string(get("map-to-output")),
    }
}

fn pointer(doc: &KdlDocument, device: &str) -> NiriTrackpoint {
    let get = |key: &str| child(doc, "input", device).and_then(|node| node.children()?.get(key));
    NiriTrackpoint {
        off: flag(get("off")),
        natural_scroll: flag(get("natural-scroll")),
        accel_speed: number(get("accel-speed")),
        accel_profile: string(get("accel-profile")),
        scroll_method: string(get("scroll-method")),
        scroll_button: u32_value(get("scroll-button")),
        scroll_button_lock: flag(get("scroll-button-lock")),
        left_handed: flag(get("left-handed")),
        middle_emulation: flag(get("middle-emulation")),
    }
}

fn node<'a>(doc: &'a KdlDocument, name: &str) -> Option<&'a KdlNode> {
    doc.get(name)
}

fn child<'a>(doc: &'a KdlDocument, section: &str, key: &str) -> Option<&'a KdlNode> {
    node(doc, section)?.children()?.get(key)
}

fn nested<'a>(doc: &'a KdlDocument, section: &str, parent: &str, key: &str) -> Option<&'a KdlNode> {
    child(doc, section, parent)?.children()?.get(key)
}

fn value(node: &KdlNode) -> Option<&KdlValue> {
    let mut entries = node.entries().iter().filter(|entry| entry.name().is_none());
    let first = entries.next()?;
    entries.next().is_none().then(|| first.value())
}

fn number(node: Option<&KdlNode>) -> Option<f64> {
    match value(node?)? {
        KdlValue::Float(number) => Some(*number),
        KdlValue::Integer(number) => Some(*number as f64),
        KdlValue::String(_) | KdlValue::Bool(_) | KdlValue::Null => None,
    }
}

fn integer(node: Option<&KdlNode>) -> Option<i128> {
    match value(node?)? {
        KdlValue::Integer(number) => Some(*number),
        KdlValue::Float(number) if number.fract() == 0.0 => Some(*number as i128),
        KdlValue::Float(_) | KdlValue::String(_) | KdlValue::Bool(_) | KdlValue::Null => None,
    }
}

fn u32_value(node: Option<&KdlNode>) -> Option<u32> {
    u32::try_from(integer(node)?).ok()
}

fn string(node: Option<&KdlNode>) -> Option<String> {
    value(node?)?.as_string().map(str::to_owned)
}

fn flag(node: Option<&KdlNode>) -> Option<bool> {
    let node = node?;
    let mut entries = node.entries().iter().filter(|entry| entry.name().is_none());
    match entries.next() {
        None => Some(true),
        Some(entry) => entries
            .next()
            .is_none()
            .then(|| entry.value().as_bool().unwrap_or(true)),
    }
}

fn position(node: &KdlNode) -> NiriPosition {
    let mut position = NiriPosition { x: 0, y: 0 };
    for entry in node.entries() {
        let Some(name) = entry.name() else {
            continue;
        };
        let Some(coordinate) = entry.value().as_integer() else {
            continue;
        };
        let Ok(coordinate) = i32::try_from(coordinate) else {
            continue;
        };
        match name.value() {
            "x" => position.x = coordinate,
            "y" => position.y = coordinate,
            _ => {}
        }
    }
    position
}

fn outputs(doc: &KdlDocument) -> Vec<NiriOutput> {
    doc.nodes()
        .iter()
        .filter(|node| node.name().value() == "output")
        .filter_map(|node| {
            let name = value(node)?.as_string()?.to_owned();
            let children = node.children();
            let position = children
                .and_then(|children| children.get("position"))
                .map(position);
            let hot_corners = children
                .and_then(|children| children.get("hot-corners"))
                .map(|node| {
                    let mut hot = NiriHotCorners::default();
                    if let Some(children) = node.children() {
                        for corner in children.nodes() {
                            if corner.name().value() == "off" {
                                hot.off = true;
                            } else {
                                hot.corners.push(corner.name().value().to_owned());
                            }
                        }
                    }
                    hot
                });
            let modeline = children
                .and_then(|children| children.get("modeline"))
                .map(modeline_tokens);
            let layout = children
                .and_then(|children| children.get("layout"))
                .map(layout_part_from_node);
            let mode_node = children.and_then(|children| children.get("mode"));
            Some(NiriOutput {
                name,
                mode: string(mode_node),
                mode_custom: property_bool(mode_node, "custom"),
                scale: number(children.and_then(|children| children.get("scale"))),
                position,
                transform: string(children.and_then(|children| children.get("transform"))),
                variable_refresh_rate: children
                    .and_then(|children| children.get("variable-refresh-rate"))
                    .map(vrr),
                off: output_flag(children, "off"),
                focus_at_startup: output_flag(children, "focus-at-startup"),
                background_color: string(
                    children.and_then(|children| children.get("background-color")),
                ),
                backdrop_color: string(
                    children.and_then(|children| children.get("backdrop-color")),
                ),
                hot_corners,
                modeline,
                layout,
            })
        })
        .collect()
}

fn output_flag(children: Option<&KdlDocument>, key: &str) -> Option<bool> {
    flag(children.and_then(|children| children.get(key)))
}

fn modeline_tokens(node: &KdlNode) -> Vec<String> {
    node.entries()
        .iter()
        .filter(|entry| entry.name().is_none())
        .map(|entry| match entry.value() {
            KdlValue::Float(value) => value.to_string(),
            KdlValue::Integer(value) => value.to_string(),
            KdlValue::String(value) => value.clone(),
            KdlValue::Bool(value) => value.to_string(),
            KdlValue::Null => "null".to_owned(),
        })
        .collect()
}

fn switch_events(doc: &KdlDocument) -> NiriSwitchEvents {
    let read = |name: &str| -> Option<Vec<String>> {
        let node = child(doc, "switch-events", name)?;
        let spawn = node.children()?.get("spawn")?;
        let command: Vec<String> = spawn
            .entries()
            .iter()
            .filter(|entry| entry.name().is_none())
            .filter_map(|entry| entry.value().as_string().map(str::to_owned))
            .collect();
        (!command.is_empty()).then_some(command)
    };
    NiriSwitchEvents {
        lid_open: read("lid-open"),
        lid_close: read("lid-close"),
        tablet_mode_on: read("tablet-mode-on"),
        tablet_mode_off: read("tablet-mode-off"),
    }
}

fn vrr(node: &KdlNode) -> NiriVrr {
    let on_demand = node.entries().iter().any(|entry| {
        entry.name().is_some_and(|name| name.value() == "on-demand")
            && entry.value().as_bool() == Some(true)
    });
    if on_demand {
        NiriVrr::OnDemand
    } else {
        NiriVrr::Always
    }
}

fn environment(doc: &KdlDocument) -> Vec<NiriEnvVar> {
    doc.get("environment")
        .and_then(|node| node.children())
        .map(|children| {
            children
                .nodes()
                .iter()
                .map(|node| NiriEnvVar {
                    name: node.name().value().to_owned(),
                    value: value(node)
                        .and_then(KdlValue::as_string)
                        .unwrap_or_default()
                        .to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn spawn_at_startup(doc: &KdlDocument) -> Vec<NiriSpawn> {
    doc.nodes()
        .iter()
        .filter(|node| node.name().value() == "spawn-at-startup")
        .map(|node| NiriSpawn {
            command: node
                .entries()
                .iter()
                .filter(|entry| entry.name().is_none())
                .filter_map(|entry| entry.value().as_string().map(str::to_owned))
                .collect(),
        })
        .filter(|spawn| !spawn.command.is_empty())
        .collect()
}

fn keybinds(doc: &KdlDocument) -> Vec<NiriKeybind> {
    doc.get("binds")
        .and_then(|node| node.children())
        .map(|children| {
            children
                .nodes()
                .iter()
                .map(|node| NiriKeybind {
                    key: node.name().value().to_owned(),
                    actions: node
                        .children()
                        .map(|actions| {
                            actions
                                .nodes()
                                .iter()
                                .map(|action| NiriBindAction {
                                    name: action.name().value().to_owned(),
                                    args: action
                                        .entries()
                                        .iter()
                                        .filter(|entry| entry.name().is_none())
                                        .map(|entry| bind_arg_from_kdl(entry.value()))
                                        .collect(),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn bind_arg_from_kdl(value: &KdlValue) -> NiriBindArg {
    match value {
        KdlValue::String(value) => NiriBindArg::String(value.clone()),
        KdlValue::Integer(value) => i64::try_from(*value)
            .map(NiriBindArg::Integer)
            .unwrap_or_else(|_| NiriBindArg::String(value.to_string())),
        KdlValue::Float(value) => NiriBindArg::Float(*value),
        KdlValue::Bool(value) => NiriBindArg::Bool(*value),
        KdlValue::Null => NiriBindArg::Null,
    }
}

fn recent_window_binds(doc: &KdlDocument) -> Option<Vec<NiriRecentWindowBind>> {
    let node = child(doc, "recent-windows", "binds")?;
    if !node.entries().is_empty() {
        return None;
    }
    let children = node.children()?;
    Some(
        children
            .nodes()
            .iter()
            .filter_map(recent_window_bind_from_node)
            .collect(),
    )
}

/// Parse one modeled recent-windows bind node. Non-modeled forms return `None`
/// and stay preserved untouched by the applier.
pub(crate) fn recent_window_bind_from_node(node: &KdlNode) -> Option<NiriRecentWindowBind> {
    if node.entries().iter().any(|entry| entry.name().is_none()) {
        return None;
    }
    let key = node.name().value().to_owned();
    recent_window_key_identity(&key).ok()?;
    let mut allow_inhibiting = true;
    let mut hotkey_overlay_title = None;
    for entry in node.entries() {
        let name = entry.name()?.value();
        match name {
            "allow-inhibiting" => {
                allow_inhibiting = entry.value().as_bool()?;
            }
            "hotkey-overlay-title" => {
                hotkey_overlay_title = Some(match entry.value() {
                    KdlValue::Null => None,
                    KdlValue::String(title) => Some(title.clone()),
                    KdlValue::Bool(_) | KdlValue::Integer(_) | KdlValue::Float(_) => None?,
                });
            }
            _ => return None,
        }
    }
    let children = node.children()?;
    if children.nodes().len() != 1 {
        return None;
    }
    let action_node = &children.nodes()[0];
    if action_node
        .entries()
        .iter()
        .any(|entry| entry.name().is_none())
    {
        return None;
    }
    let action = match action_node.name().value() {
        "next-window" => NiriRecentWindowAction::NextWindow,
        "previous-window" => NiriRecentWindowAction::PreviousWindow,
        _ => return None,
    };
    let mut scope = None;
    let mut filter = NiriRecentWindowFilter::All;
    for entry in action_node.entries() {
        let name = entry.name()?.value();
        match name {
            "scope" => {
                scope = Some(match entry.value().as_string()? {
                    "all" => NiriRecentWindowScope::All,
                    "output" => NiriRecentWindowScope::Output,
                    "workspace" => NiriRecentWindowScope::Workspace,
                    _ => return None,
                });
            }
            "filter" => {
                filter = match entry.value().as_string()? {
                    "app-id" => NiriRecentWindowFilter::AppId,
                    _ => return None,
                };
            }
            _ => return None,
        }
    }
    Some(NiriRecentWindowBind {
        key,
        action,
        scope,
        filter,
        allow_inhibiting,
        hotkey_overlay_title,
    })
}

fn gestures(doc: &KdlDocument) -> NiriGestures {
    let Some(children) = doc.get("gestures").and_then(|node| node.children()) else {
        return NiriGestures::default();
    };
    let hot = children.get("hot-corners").and_then(|node| node.children());
    NiriGestures {
        hot_corners: hot
            .map(|children| {
                children
                    .nodes()
                    .iter()
                    .map(|node| node.name().value().to_owned())
                    .filter(|name| name != "off")
                    .collect()
            })
            .unwrap_or_default(),
        hot_corners_off: hot.is_some_and(|children| children.get("off").is_some()),
        dnd_edge_view_scroll: edge_gesture(children, "dnd-edge-view-scroll"),
        dnd_edge_workspace_switch: edge_gesture(children, "dnd-edge-workspace-switch"),
    }
}

fn edge_gesture(doc: &KdlDocument, name: &str) -> NiriEdgeGesture {
    let Some(children) = doc.get(name).and_then(|node| node.children()) else {
        return NiriEdgeGesture::default();
    };
    NiriEdgeGesture {
        trigger_width: number(children.get("trigger-width")),
        trigger_height: number(children.get("trigger-height")),
        delay_ms: u32_value(children.get("delay-ms")),
        max_speed: number(children.get("max-speed")),
    }
}
