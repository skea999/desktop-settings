//! Lossless Niri KDL applier.

use kdl::{
    KdlDocument, KdlDocumentFormat, KdlEntry, KdlEntryFormat, KdlNode, KdlNodeFormat, KdlValue,
};

use super::escape_kdl;
use super::read::{NiriConfig, recent_window_bind_from_node};
use std::collections::{HashMap, HashSet, VecDeque};

use super::values::{
    NiriAnimation, NiriBindAction, NiriBindArg, NiriDebug, NiriEdgeGesture, NiriEnvVar,
    NiriFloatingPosition, NiriGestures, NiriGradient, NiriHotCorners, NiriKeybind, NiriLayerRule,
    NiriLayoutBorder, NiriLayoutInsertHint, NiriLayoutPart, NiriLayoutShadow,
    NiriLayoutTabIndicator, NiriOutput, NiriPosition, NiriRecentWindowBind, NiriRecentWindowFilter,
    NiriRuleMatch, NiriRuleShadow, NiriRuleShadowOffset, NiriRuleSize, NiriSpawn, NiriSpring,
    NiriSwitchEvents, NiriTabIndicatorRule, NiriTablet, NiriTouch, NiriTrackpoint, NiriValues,
    NiriVrr, NiriWindowRule, NiriWorkspace, recent_window_key_identity,
};
use crate::error::Error;

/// Render `values` into the document with partial semantics, changing only
/// fields whose desired value is set.
///
/// A `None` scalar leaves the existing file value alone. Use [`apply_full`]
/// for full-state desired values where `None` removes the managed key.
pub fn apply(config: &NiriConfig, values: &NiriValues) -> Result<String, Error> {
    apply_inner(config, values, false)
}

/// Render full-state `values` into the document.
///
/// A `None` scalar removes the managed key when the file currently sets it.
/// Lists are already full-state: absent entries are removed. This is the
/// contract the GUI form uses when a field is cleared.
pub fn apply_full(config: &NiriConfig, values: &NiriValues) -> Result<String, Error> {
    apply_inner(config, values, true)
}

fn apply_inner(
    config: &NiriConfig,
    values: &NiriValues,
    full_state: bool,
) -> Result<String, Error> {
    if &config.values == values {
        return Ok(config.source.clone());
    }
    validate(&config.document, values, &config.values, full_state)?;

    let mut document = config.document.clone();
    apply_scalars(&mut document, &config.values, values, full_state);
    if values.workspaces != config.values.workspaces {
        apply_workspaces(&mut document, &config.values.workspaces, &values.workspaces);
    }
    apply_string_scalar(
        &mut document,
        &["overview", "backdrop-color"],
        values.overview_backdrop_color.as_deref(),
        config.values.overview_backdrop_color.as_deref(),
        full_state,
    );
    if values.overview_workspace_shadow != config.values.overview_workspace_shadow {
        let overview = ensure_path(&mut document, &["overview"]);
        let children = overview.ensure_children();
        apply_rule_shadow_named(
            children,
            "workspace-shadow",
            config.values.overview_workspace_shadow.as_ref(),
            values.overview_workspace_shadow.as_ref(),
        );
    }
    if values.layer_rules != config.values.layer_rules {
        apply_layer_rules(
            &mut document,
            &config.values.layer_rules,
            &values.layer_rules,
        );
    }
    if values.debug != config.values.debug {
        apply_debug(
            &mut document,
            &config.values.debug,
            &values.debug,
            full_state,
        );
    }
    if values.window_rules != config.values.window_rules {
        apply_window_rules(
            &mut document,
            &config.values.window_rules,
            &values.window_rules,
        );
    }
    if values.outputs != config.values.outputs {
        apply_outputs(&mut document, &config.values.outputs, &values.outputs);
    }
    if values.switch_events != config.values.switch_events {
        apply_switch_events(&mut document, &values.switch_events);
    }
    if values.environment != config.values.environment {
        apply_environment(&mut document, &values.environment);
    }
    if values.spawn_at_startup != config.values.spawn_at_startup {
        apply_spawn(&mut document, &values.spawn_at_startup);
    }
    if values.keybinds != config.values.keybinds {
        apply_keybinds(&mut document, &config.values.keybinds, &values.keybinds);
    }
    apply_gestures(
        &mut document,
        &config.values.gestures,
        &values.gestures,
        full_state,
    );
    if values.recent_windows_binds != config.values.recent_windows_binds {
        apply_recent_window_binds(
            &mut document,
            &config.values.recent_windows_binds,
            &values.recent_windows_binds,
            full_state,
        );
    }

    let rendered = render_document(&document);
    if rendered != config.source {
        NiriConfig::parse(&rendered).map_err(|error| {
            Error::Invalid(format!("rendered Niri configuration is invalid: {error}"))
        })?;
    }
    Ok(rendered)
}

fn render_document(document: &KdlDocument) -> String {
    let mut document = document.clone();
    normalize_node_formats(&mut document);
    escape_unsafe_string_entries(&mut document);
    document.to_string()
}

fn unsafe_line_or_format(character: char) -> bool {
    matches!(character, '\u{2028}' | '\u{2029}') || crate::lines::is_format_control(character)
}

fn escape_unsafe_string_entries(document: &mut KdlDocument) {
    for node in document.nodes_mut() {
        for entry in node.entries_mut() {
            let replacement = match entry.value() {
                KdlValue::String(value) => {
                    let raw_unsafe = entry.format().map_or_else(
                        || value.chars().any(unsafe_line_or_format),
                        |format| format.value_repr.chars().any(unsafe_line_or_format),
                    );
                    raw_unsafe.then(|| format!("\"{}\"", escape_kdl(value)))
                }
                _ => None,
            };
            if let Some(repr) = replacement {
                if let Some(format) = entry.format_mut() {
                    format.value_repr = repr;
                } else {
                    entry.set_format(KdlEntryFormat {
                        value_repr: repr,
                        leading: " ".to_owned(),
                        ..KdlEntryFormat::default()
                    });
                }
            }
        }
        if let Some(children) = node.children_mut() {
            escape_unsafe_string_entries(children);
        }
    }
}

fn normalize_node_formats(document: &mut KdlDocument) {
    for node in document.nodes_mut() {
        if let Some(format) = node.format_mut()
            && !format.trailing.is_empty()
            && !format.trailing.contains('\n')
            && format.terminator.ends_with('\n')
        {
            let trailing = std::mem::take(&mut format.trailing);
            format.terminator = format!("{trailing}{}", std::mem::take(&mut format.terminator));
        }
        if let Some(children) = node.children_mut() {
            normalize_node_formats(children);
        }
    }
}

fn apply_scalars(
    document: &mut KdlDocument,
    current: &NiriValues,
    desired: &NiriValues,
    full_state: bool,
) {
    let animations_on = desired.animations_on == Some(true);
    if scalar_changed(desired.animations_on, current.animations_on, full_state) {
        match desired.animations_on {
            Some(value) => set_flag(document, &["animations", "on"], value),
            None => remove_path(document, &["animations", "on"]),
        }
    }
    if animations_on {
        remove_path(document, &["animations", "off"]);
    } else if scalar_changed(desired.animations_off, current.animations_off, full_state) {
        match desired.animations_off {
            Some(value) => {
                set_flag(document, &["animations", "off"], value);
                if value {
                    remove_path(document, &["animations", "on"]);
                }
            }
            None => remove_path(document, &["animations", "off"]),
        }
    }
    apply_number_scalar(
        document,
        &["animations", "slowdown"],
        desired.animations_slowdown,
        current.animations_slowdown,
        full_state,
    );
    apply_flag_scalar(
        document,
        &["clipboard", "disable-primary"],
        desired.clipboard_disable_primary,
        current.clipboard_disable_primary,
        full_state,
    );
    apply_flag_scalar(
        document,
        &["input", "disable-power-key-handling"],
        desired.input_disable_power_key,
        current.input_disable_power_key,
        full_state,
    );
    apply_flag_scalar(
        document,
        &["input", "workspace-auto-back-and-forth"],
        desired.input_workspace_back_and_forth,
        current.input_workspace_back_and_forth,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "mod-key"],
        desired.input_mod_key.as_deref(),
        current.input_mod_key.as_deref(),
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "mod-key-nested"],
        desired.input_mod_key_nested.as_deref(),
        current.input_mod_key_nested.as_deref(),
        full_state,
    );
    if desired.input_trackpoint != current.input_trackpoint {
        apply_pointer(
            document,
            "trackpoint",
            &current.input_trackpoint,
            &desired.input_trackpoint,
            full_state,
        );
    }
    if desired.input_trackball != current.input_trackball {
        apply_pointer(
            document,
            "trackball",
            &current.input_trackball,
            &desired.input_trackball,
            full_state,
        );
    }
    if desired.input_tablet != current.input_tablet {
        apply_tablet(
            document,
            &current.input_tablet,
            &desired.input_tablet,
            full_state,
        );
    }
    if desired.input_touch != current.input_touch {
        apply_touch(
            document,
            &current.input_touch,
            &desired.input_touch,
            full_state,
        );
    }
    apply_number_scalar(
        document,
        &["overview", "zoom"],
        desired.overview_zoom,
        current.overview_zoom,
        full_state,
    );
    apply_flag_scalar(
        document,
        &["xwayland-satellite", "off"],
        desired.xwayland_satellite_off,
        current.xwayland_satellite_off,
        full_state,
    );
    apply_flag_scalar(
        document,
        &["xwayland-satellite", "on"],
        desired.xwayland_satellite_on,
        current.xwayland_satellite_on,
        full_state,
    );
    apply_string_scalar(
        document,
        &["xwayland-satellite", "path"],
        desired.xwayland_satellite_path.as_deref(),
        current.xwayland_satellite_path.as_deref(),
        full_state,
    );
    for (desired_value, current_value, path) in [
        (
            desired.touchpad_tap,
            current.touchpad_tap,
            &["input", "touchpad", "tap"][..],
        ),
        (
            desired.touchpad_natural_scroll,
            current.touchpad_natural_scroll,
            &["input", "touchpad", "natural-scroll"][..],
        ),
        (
            desired.touchpad_dwt,
            current.touchpad_dwt,
            &["input", "touchpad", "dwt"][..],
        ),
        (
            desired.mouse_natural_scroll,
            current.mouse_natural_scroll,
            &["input", "mouse", "natural-scroll"][..],
        ),
        (
            desired.keyboard_numlock,
            current.keyboard_numlock,
            &["input", "keyboard", "numlock"][..],
        ),
        (
            desired.hotkey_overlay_skip_at_startup,
            current.hotkey_overlay_skip_at_startup,
            &["hotkey-overlay", "skip-at-startup"][..],
        ),
        (
            desired.hotkey_overlay_hide_not_bound,
            current.hotkey_overlay_hide_not_bound,
            &["hotkey-overlay", "hide-not-bound"][..],
        ),
    ] {
        apply_flag_scalar(document, path, desired_value, current_value, full_state);
    }
    apply_number_scalar(
        document,
        &["input", "touchpad", "accel-speed"],
        desired.touchpad_accel_speed,
        current.touchpad_accel_speed,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "touchpad", "accel-profile"],
        desired.touchpad_accel_profile.as_deref(),
        current.touchpad_accel_profile.as_deref(),
        full_state,
    );
    apply_number_scalar(
        document,
        &["input", "mouse", "accel-speed"],
        desired.mouse_accel_speed,
        current.mouse_accel_speed,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "mouse", "accel-profile"],
        desired.mouse_accel_profile.as_deref(),
        current.mouse_accel_profile.as_deref(),
        full_state,
    );
    apply_integer_scalar(
        document,
        &["cursor", "xcursor-size"],
        desired.cursor_size,
        current.cursor_size,
        full_state,
    );
    apply_string_scalar(
        document,
        &["cursor", "xcursor-theme"],
        desired.cursor_theme.as_deref(),
        current.cursor_theme.as_deref(),
        full_state,
    );
    if scalar_changed_ref(
        desired.keyboard_layout.as_deref(),
        current.keyboard_layout.as_deref(),
        full_state,
    ) {
        let path = ["input", "keyboard", "xkb", "layout"];
        match desired.keyboard_layout.as_deref() {
            Some(layout) if !layout.is_empty() => set_string(document, &path, layout),
            _ => remove_path(document, &path),
        }
    }
    apply_integer_scalar(
        document,
        &["input", "keyboard", "repeat-delay"],
        desired.keyboard_repeat_delay,
        current.keyboard_repeat_delay,
        full_state,
    );
    apply_integer_scalar(
        document,
        &["input", "keyboard", "repeat-rate"],
        desired.keyboard_repeat_rate,
        current.keyboard_repeat_rate,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "keyboard", "track-layout"],
        desired.keyboard_track_layout.as_deref(),
        current.keyboard_track_layout.as_deref(),
        full_state,
    );
    apply_string_scalar(
        document,
        &["screenshot-path"],
        desired.screenshot_path.as_deref(),
        current.screenshot_path.as_deref(),
        full_state,
    );
    apply_root_layout(document, current, desired, full_state);
    apply_animation_extras(document, current, desired, full_state);
    apply_input_extras(document, current, desired, full_state);
    apply_cursor_keyboard_extras(document, current, desired, full_state);
    apply_recent_extras(document, current, desired, full_state);
}

fn apply_root_layout(
    document: &mut KdlDocument,
    current: &NiriValues,
    desired: &NiriValues,
    full_state: bool,
) {
    let current = current.layout_part();
    let desired = desired.layout_part();
    if current == desired {
        return;
    }
    let layout = ensure_node(document, "layout");
    let children = layout.ensure_children();
    apply_layout_part_children(children, &current, &desired, full_state, false);
}

fn apply_layout_override_node(
    parent: &mut KdlNode,
    current: Option<&NiriLayoutPart>,
    desired: Option<&NiriLayoutPart>,
) {
    if current == desired {
        return;
    }
    match desired {
        None => {
            if let Some(children) = parent.children_mut() {
                remove_child_preserving_comments(children, "layout");
            }
        }
        Some(desired) => {
            let current = current.cloned().unwrap_or_default();
            let children = parent.ensure_children();
            let layout = ensure_child(children, "layout");
            let inner = layout.ensure_children();
            apply_layout_part_children(inner, &current, desired, true, true);
        }
    }
}

fn apply_layout_part_children(
    children: &mut KdlDocument,
    current: &NiriLayoutPart,
    desired: &NiriLayoutPart,
    full_state: bool,
    explicit_flags: bool,
) {
    apply_number_scalar(children, &["gaps"], desired.gaps, current.gaps, full_state);
    apply_layout_border(
        children,
        "border",
        current.border.as_ref(),
        desired.border.as_ref(),
        full_state,
    );
    apply_layout_border(
        children,
        "focus-ring",
        current.focus_ring.as_ref(),
        desired.focus_ring.as_ref(),
        full_state,
    );
    apply_layout_shadow(
        children,
        current.shadow.as_ref(),
        desired.shadow.as_ref(),
        full_state,
    );
    apply_layout_tab_indicator(
        children,
        current.tab_indicator.as_ref(),
        desired.tab_indicator.as_ref(),
        full_state,
        explicit_flags,
    );
    apply_layout_insert_hint(
        children,
        current.insert_hint.as_ref(),
        desired.insert_hint.as_ref(),
        full_state,
    );
    if desired.preset_column_widths != current.preset_column_widths {
        apply_preset_sizes(
            children,
            "preset-column-widths",
            desired.preset_column_widths.as_deref(),
            full_state,
        );
    }
    if desired.default_column_width != current.default_column_width {
        apply_rule_size_child(
            children,
            "default-column-width",
            current.default_column_width.as_ref(),
            desired.default_column_width.as_ref(),
            full_state,
        );
    }
    if desired.preset_window_heights != current.preset_window_heights {
        apply_preset_sizes(
            children,
            "preset-window-heights",
            desired.preset_window_heights.as_deref(),
            full_state,
        );
    }
    apply_string_scalar(
        children,
        &["center-focused-column"],
        desired.center_focused_column.as_deref(),
        current.center_focused_column.as_deref(),
        full_state,
    );
    if explicit_flags {
        apply_bool_arg_scalar(
            children,
            &["always-center-single-column"],
            desired.always_center_single_column,
            current.always_center_single_column,
            full_state,
        );
        apply_bool_arg_scalar(
            children,
            &["empty-workspace-above-first"],
            desired.empty_workspace_above_first,
            current.empty_workspace_above_first,
            full_state,
        );
    } else {
        apply_flag_scalar(
            children,
            &["always-center-single-column"],
            desired.always_center_single_column,
            current.always_center_single_column,
            full_state,
        );
        apply_flag_scalar(
            children,
            &["empty-workspace-above-first"],
            desired.empty_workspace_above_first,
            current.empty_workspace_above_first,
            full_state,
        );
    }
    apply_string_scalar(
        children,
        &["default-column-display"],
        desired.default_column_display.as_deref(),
        current.default_column_display.as_deref(),
        full_state,
    );
    apply_string_scalar(
        children,
        &["background-color"],
        desired.background_color.as_deref(),
        current.background_color.as_deref(),
        full_state,
    );
    let current_struts = current.struts.clone().unwrap_or_default();
    let desired_struts = desired.struts.clone().unwrap_or_default();
    for (desired_value, current_value, name) in [
        (desired_struts.left, current_struts.left, "left"),
        (desired_struts.right, current_struts.right, "right"),
        (desired_struts.top, current_struts.top, "top"),
        (desired_struts.bottom, current_struts.bottom, "bottom"),
    ] {
        apply_number_scalar(
            children,
            &["struts", name],
            desired_value,
            current_value,
            full_state,
        );
    }
}

fn apply_layout_border(
    children: &mut KdlDocument,
    group: &str,
    current: Option<&NiriLayoutBorder>,
    desired: Option<&NiriLayoutBorder>,
    full_state: bool,
) {
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    for (path, desired_value, current_value) in [
        ("off", desired.off, current.off),
        ("on", desired.on, current.on),
    ] {
        apply_flag_scalar(
            children,
            &[group, path],
            desired_value,
            current_value,
            full_state,
        );
    }
    apply_number_scalar(
        children,
        &[group, "width"],
        desired.width,
        current.width,
        full_state,
    );
    for (path, desired_value, current_value) in [
        (
            "active-color",
            desired.active_color.as_deref(),
            current.active_color.as_deref(),
        ),
        (
            "inactive-color",
            desired.inactive_color.as_deref(),
            current.inactive_color.as_deref(),
        ),
        (
            "urgent-color",
            desired.urgent_color.as_deref(),
            current.urgent_color.as_deref(),
        ),
    ] {
        apply_string_scalar(
            children,
            &[group, path],
            desired_value,
            current_value,
            full_state,
        );
    }
    for (path, current_gradient, desired_gradient) in [
        (
            "active-gradient",
            current.active_gradient.as_ref(),
            desired.active_gradient.as_ref(),
        ),
        (
            "inactive-gradient",
            current.inactive_gradient.as_ref(),
            desired.inactive_gradient.as_ref(),
        ),
        (
            "urgent-gradient",
            current.urgent_gradient.as_ref(),
            desired.urgent_gradient.as_ref(),
        ),
    ] {
        apply_gradient_at(
            children,
            &[group, path],
            current_gradient,
            desired_gradient,
            full_state,
        );
    }
}

fn apply_layout_shadow(
    children: &mut KdlDocument,
    current: Option<&NiriLayoutShadow>,
    desired: Option<&NiriLayoutShadow>,
    full_state: bool,
) {
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    for (path, desired_value, current_value) in [
        ("off", desired.off, current.off),
        ("on", desired.on, current.on),
    ] {
        apply_flag_scalar(
            children,
            &["shadow", path],
            desired_value,
            current_value,
            full_state,
        );
    }
    let current_offset = current.offset.clone().unwrap_or_default();
    let desired_offset = desired.offset.clone().unwrap_or_default();
    for (property, desired_value, current_value) in [
        ("x", desired_offset.x, current_offset.x),
        ("y", desired_offset.y, current_offset.y),
    ] {
        apply_property_number_scalar(
            children,
            &["shadow", "offset"],
            property,
            desired_value,
            current_value,
            full_state,
        );
    }
    for (path, desired_value, current_value) in [
        ("softness", desired.softness, current.softness),
        ("spread", desired.spread, current.spread),
    ] {
        apply_number_scalar(
            children,
            &["shadow", path],
            desired_value,
            current_value,
            full_state,
        );
    }
    apply_bool_arg_scalar(
        children,
        &["shadow", "draw-behind-window"],
        desired.draw_behind_window,
        current.draw_behind_window,
        full_state,
    );
    for (path, desired_value, current_value) in [
        ("color", desired.color.as_deref(), current.color.as_deref()),
        (
            "inactive-color",
            desired.inactive_color.as_deref(),
            current.inactive_color.as_deref(),
        ),
    ] {
        apply_string_scalar(
            children,
            &["shadow", path],
            desired_value,
            current_value,
            full_state,
        );
    }
}

fn apply_layout_tab_indicator(
    children: &mut KdlDocument,
    current: Option<&NiriLayoutTabIndicator>,
    desired: Option<&NiriLayoutTabIndicator>,
    full_state: bool,
    explicit_flags: bool,
) {
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    for (path, desired_value, current_value) in [
        ("off", desired.off, current.off),
        ("on", desired.on, current.on),
    ] {
        apply_flag_scalar(
            children,
            &["tab-indicator", path],
            desired_value,
            current_value,
            full_state,
        );
    }
    for (path, desired_value, current_value) in [
        (
            "hide-when-single-tab",
            desired.hide_when_single_tab,
            current.hide_when_single_tab,
        ),
        (
            "place-within-column",
            desired.place_within_column,
            current.place_within_column,
        ),
    ] {
        if explicit_flags {
            apply_bool_arg_scalar(
                children,
                &["tab-indicator", path],
                desired_value,
                current_value,
                full_state,
            );
        } else {
            apply_flag_scalar(
                children,
                &["tab-indicator", path],
                desired_value,
                current_value,
                full_state,
            );
        }
    }
    for (path, desired_value, current_value) in [
        ("gap", desired.gap, current.gap),
        ("width", desired.width, current.width),
        (
            "gaps-between-tabs",
            desired.gaps_between_tabs,
            current.gaps_between_tabs,
        ),
        (
            "corner-radius",
            desired.corner_radius,
            current.corner_radius,
        ),
    ] {
        apply_number_scalar(
            children,
            &["tab-indicator", path],
            desired_value,
            current_value,
            full_state,
        );
    }
    apply_property_number_scalar(
        children,
        &["tab-indicator", "length"],
        "total-proportion",
        desired.length_total_proportion,
        current.length_total_proportion,
        full_state,
    );
    apply_string_scalar(
        children,
        &["tab-indicator", "position"],
        desired.position.as_deref(),
        current.position.as_deref(),
        full_state,
    );
    for (path, desired_value, current_value) in [
        (
            "active-color",
            desired.active_color.as_deref(),
            current.active_color.as_deref(),
        ),
        (
            "inactive-color",
            desired.inactive_color.as_deref(),
            current.inactive_color.as_deref(),
        ),
        (
            "urgent-color",
            desired.urgent_color.as_deref(),
            current.urgent_color.as_deref(),
        ),
    ] {
        apply_string_scalar(
            children,
            &["tab-indicator", path],
            desired_value,
            current_value,
            full_state,
        );
    }
    for (path, current_gradient, desired_gradient) in [
        (
            "active-gradient",
            current.active_gradient.as_ref(),
            desired.active_gradient.as_ref(),
        ),
        (
            "inactive-gradient",
            current.inactive_gradient.as_ref(),
            desired.inactive_gradient.as_ref(),
        ),
        (
            "urgent-gradient",
            current.urgent_gradient.as_ref(),
            desired.urgent_gradient.as_ref(),
        ),
    ] {
        apply_gradient_at(
            children,
            &["tab-indicator", path],
            current_gradient,
            desired_gradient,
            full_state,
        );
    }
}

fn apply_layout_insert_hint(
    children: &mut KdlDocument,
    current: Option<&NiriLayoutInsertHint>,
    desired: Option<&NiriLayoutInsertHint>,
    full_state: bool,
) {
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    for (path, desired_value, current_value) in [
        ("off", desired.off, current.off),
        ("on", desired.on, current.on),
    ] {
        apply_flag_scalar(
            children,
            &["insert-hint", path],
            desired_value,
            current_value,
            full_state,
        );
    }
    apply_string_scalar(
        children,
        &["insert-hint", "color"],
        desired.color.as_deref(),
        current.color.as_deref(),
        full_state,
    );
    apply_gradient_at(
        children,
        &["insert-hint", "gradient"],
        current.gradient.as_ref(),
        desired.gradient.as_ref(),
        full_state,
    );
}

fn apply_preset_sizes(
    children: &mut KdlDocument,
    name: &str,
    sizes: Option<&[String]>,
    full_state: bool,
) {
    match sizes {
        Some(sizes) => {
            let group = ensure_child(children, name);
            let inner = group.ensure_children();
            let desired = sizes
                .iter()
                .filter_map(|size| preset_size_node(size))
                .collect();
            reconcile_managed_nodes(
                inner,
                |_| true,
                desired,
                preset_size_key,
                |node| Some(node.name().value().to_owned()),
                |node, prototype| {
                    set_positional_values(node, &node_positional_values(prototype));
                },
            );
        }
        None if full_state => remove_child_preserving_comments(children, name),
        None => {}
    }
}

fn preset_size_node(size: &str) -> Option<KdlNode> {
    let mut parts = size.split_whitespace();
    let kind = parts.next()?;
    let value = parts.next()?;
    let mut node = new_node(kind);
    if let Ok(number) = value.parse::<f64>() {
        if kind == "fixed" {
            push_arg(&mut node, KdlValue::Integer(number as i128));
        } else {
            push_arg(&mut node, KdlValue::Float(number));
        }
    } else {
        push_arg(&mut node, KdlValue::String(value.to_owned()));
    }
    Some(node)
}

fn preset_size_key(node: &KdlNode) -> Option<String> {
    let values = node_positional_values(node);
    if values.len() != 1 {
        return None;
    }
    let value = match &values[0] {
        KdlValue::Float(value) => value.to_string(),
        KdlValue::Integer(value) => value.to_string(),
        KdlValue::String(value) => value.clone(),
        KdlValue::Bool(value) => value.to_string(),
        KdlValue::Null => "null".to_owned(),
    };
    Some(format!("{} {value}", node.name().value()))
}

fn apply_animation_extras(
    document: &mut KdlDocument,
    current: &NiriValues,
    desired: &NiriValues,
    full_state: bool,
) {
    for (group, current_value, desired_value) in [
        (
            "workspace-switch",
            &current.animations_workspace_switch,
            &desired.animations_workspace_switch,
        ),
        (
            "horizontal-view-movement",
            &current.animations_horizontal_view_movement,
            &desired.animations_horizontal_view_movement,
        ),
        (
            "window-movement",
            &current.animations_window_movement,
            &desired.animations_window_movement,
        ),
        (
            "window-resize",
            &current.animations_window_resize,
            &desired.animations_window_resize,
        ),
        (
            "config-notification-open-close",
            &current.animations_config_notification_open_close,
            &desired.animations_config_notification_open_close,
        ),
        (
            "exit-confirmation-open-close",
            &current.animations_exit_confirmation_open_close,
            &desired.animations_exit_confirmation_open_close,
        ),
        (
            "screenshot-ui-open",
            &current.animations_screenshot_ui_open,
            &desired.animations_screenshot_ui_open,
        ),
        (
            "overview-open-close",
            &current.animations_overview_open_close,
            &desired.animations_overview_open_close,
        ),
        (
            "recent-windows-close",
            &current.animations_recent_windows_close,
            &desired.animations_recent_windows_close,
        ),
    ] {
        if current_value != desired_value {
            apply_animation(document, group, current_value, desired_value, full_state);
        }
    }
    let current_open = NiriAnimation {
        off: current.animations_window_open_off,
        duration_ms: current.animations_window_open_ms,
        curve: current.animations_window_open_curve.clone(),
        spring: current.animations_window_open_spring.clone(),
        custom_shader: current.animations_window_open_custom_shader.clone(),
    };
    let desired_open = NiriAnimation {
        off: desired.animations_window_open_off,
        duration_ms: desired.animations_window_open_ms,
        curve: desired.animations_window_open_curve.clone(),
        spring: desired.animations_window_open_spring.clone(),
        custom_shader: desired.animations_window_open_custom_shader.clone(),
    };
    if current_open != desired_open {
        apply_animation(
            document,
            "window-open",
            &current_open,
            &desired_open,
            full_state,
        );
    }
    let current_close = NiriAnimation {
        off: current.animations_window_close_off,
        duration_ms: current.animations_window_close_ms,
        curve: current.animations_window_close_curve.clone(),
        spring: current.animations_window_close_spring.clone(),
        custom_shader: current.animations_window_close_custom_shader.clone(),
    };
    let desired_close = NiriAnimation {
        off: desired.animations_window_close_off,
        duration_ms: desired.animations_window_close_ms,
        curve: desired.animations_window_close_curve.clone(),
        spring: desired.animations_window_close_spring.clone(),
        custom_shader: desired.animations_window_close_custom_shader.clone(),
    };
    if current_close != desired_close {
        apply_animation(
            document,
            "window-close",
            &current_close,
            &desired_close,
            full_state,
        );
    }
}

fn apply_gradient_at(
    document: &mut KdlDocument,
    path: &[&str],
    current: Option<&NiriGradient>,
    desired: Option<&NiriGradient>,
    full_state: bool,
) {
    if desired.is_none() && !full_state {
        return;
    }
    if current == desired {
        return;
    }
    match desired {
        None => remove_path(document, path),
        Some(desired) => {
            let node = ensure_path(document, path);
            let node_existed = current.is_some();
            if !node_existed {
                node.entries_mut().clear();
                if let Some(children) = node.children_mut() {
                    children.nodes_mut().clear();
                }
            }
            update_gradient_node(node, current, desired, full_state);
        }
    }
}

fn update_gradient_node(
    node: &mut KdlNode,
    current: Option<&NiriGradient>,
    desired: &NiriGradient,
    full_state: bool,
) {
    let current = current.cloned().unwrap_or_default();
    for (key, old, new) in [
        ("from", current.from.as_deref(), desired.from.as_deref()),
        ("to", current.to.as_deref(), desired.to.as_deref()),
    ] {
        if scalar_changed_ref(new, old, full_state) {
            match new {
                Some(value) => set_property(node, key, KdlValue::String(value.to_owned())),
                None => remove_property(node, key),
            }
        }
    }
    if scalar_changed(desired.angle, current.angle, full_state) {
        match desired.angle {
            Some(angle) => set_property(node, "angle", KdlValue::Integer(i128::from(angle))),
            None => remove_property(node, "angle"),
        }
    }
    for (key, old, new) in [
        (
            "relative-to",
            current.relative_to.as_deref(),
            desired.relative_to.as_deref(),
        ),
        ("in", current.in_.as_deref(), desired.in_.as_deref()),
    ] {
        if scalar_changed_ref(new, old, full_state) {
            match new {
                Some(value) => set_property(node, key, KdlValue::String(value.to_owned())),
                None => remove_property(node, key),
            }
        }
    }
}

fn apply_animation(
    document: &mut KdlDocument,
    group: &str,
    current: &NiriAnimation,
    desired: &NiriAnimation,
    full_state: bool,
) {
    apply_flag_scalar(
        document,
        &["animations", group, "off"],
        desired.off,
        current.off,
        full_state,
    );
    let easing_explicit = desired.duration_ms.is_some() || desired.curve.is_some();
    if current.spring != desired.spring {
        match &desired.spring {
            Some(spring) => {
                remove_path(document, &["animations", group, "duration-ms"]);
                remove_path(document, &["animations", group, "curve"]);
                let node = ensure_path(document, &["animations", group, "spring"]);
                let old = current.spring.clone().unwrap_or_default();
                update_spring_node(node, &old, spring);
            }
            None if full_state || easing_explicit => {
                remove_path(document, &["animations", group, "spring"]);
            }
            None => {}
        }
    }
    if desired.spring.is_none() {
        apply_integer_scalar(
            document,
            &["animations", group, "duration-ms"],
            desired.duration_ms,
            current.duration_ms,
            full_state,
        );
        if scalar_changed_ref(
            desired.curve.as_deref(),
            current.curve.as_deref(),
            full_state,
        ) {
            match desired.curve.as_deref() {
                Some(curve) => set_curve_at(document, &["animations", group, "curve"], curve),
                None => remove_path(document, &["animations", group, "curve"]),
            }
        }
    }
    if scalar_changed_ref(
        desired.custom_shader.as_deref(),
        current.custom_shader.as_deref(),
        full_state,
    ) {
        match desired.custom_shader.as_deref() {
            Some(value) => set_string(document, &["animations", group, "custom-shader"], value),
            None => remove_path(document, &["animations", group, "custom-shader"]),
        }
    }
}

fn update_spring_node(node: &mut KdlNode, current: &NiriSpring, desired: &NiriSpring) {
    if current.damping_ratio != desired.damping_ratio {
        match desired.damping_ratio {
            Some(value) => set_property(node, "damping-ratio", KdlValue::Float(value)),
            None => remove_property(node, "damping-ratio"),
        }
    }
    if current.stiffness != desired.stiffness {
        match desired.stiffness {
            Some(value) => set_property(node, "stiffness", KdlValue::Integer(i128::from(value))),
            None => remove_property(node, "stiffness"),
        }
    }
    if current.epsilon != desired.epsilon {
        match desired.epsilon {
            Some(value) => set_property(node, "epsilon", KdlValue::Float(value)),
            None => remove_property(node, "epsilon"),
        }
    }
}

fn set_curve_at(document: &mut KdlDocument, path: &[&str], curve: &str) {
    let node = ensure_path(document, path);
    let (name, numbers) = super::curve_arguments(curve).expect("validated curve");
    node.entries_mut().clear();
    let name_value = KdlValue::String(name);
    node.push(name_value.clone());
    if let Some(entry) = node.entries_mut().last_mut() {
        update_entry(entry, name_value);
    }
    for number in numbers {
        let value = KdlValue::Float(number);
        node.push(value.clone());
        if let Some(entry) = node.entries_mut().last_mut() {
            update_entry(entry, value);
        }
    }
}

fn apply_input_extras(
    document: &mut KdlDocument,
    current: &NiriValues,
    desired: &NiriValues,
    full_state: bool,
) {
    for (path, desired_value, current_value) in [
        (
            &["input", "touchpad", "off"][..],
            desired.touchpad_off,
            current.touchpad_off,
        ),
        (
            &["input", "touchpad", "drag-lock"][..],
            desired.touchpad_drag_lock,
            current.touchpad_drag_lock,
        ),
        (
            &["input", "touchpad", "dwtp"][..],
            desired.touchpad_dwtp,
            current.touchpad_dwtp,
        ),
        (
            &["input", "touchpad", "scroll-button-lock"][..],
            desired.touchpad_scroll_button_lock,
            current.touchpad_scroll_button_lock,
        ),
        (
            &["input", "touchpad", "left-handed"][..],
            desired.touchpad_left_handed,
            current.touchpad_left_handed,
        ),
        (
            &["input", "touchpad", "disabled-on-external-mouse"][..],
            desired.touchpad_disabled_on_external_mouse,
            current.touchpad_disabled_on_external_mouse,
        ),
        (
            &["input", "touchpad", "middle-emulation"][..],
            desired.touchpad_middle_emulation,
            current.touchpad_middle_emulation,
        ),
        (
            &["input", "mouse", "off"][..],
            desired.mouse_off,
            current.mouse_off,
        ),
        (
            &["input", "mouse", "scroll-button-lock"][..],
            desired.mouse_scroll_button_lock,
            current.mouse_scroll_button_lock,
        ),
        (
            &["input", "mouse", "left-handed"][..],
            desired.mouse_left_handed,
            current.mouse_left_handed,
        ),
        (
            &["input", "mouse", "middle-emulation"][..],
            desired.mouse_middle_emulation,
            current.mouse_middle_emulation,
        ),
        (
            &["input", "focus-follows-mouse"][..],
            desired.input_focus_follows_mouse,
            current.input_focus_follows_mouse,
        ),
        (
            &["input", "warp-mouse-to-focus"][..],
            desired.input_warp_mouse_to_focus,
            current.input_warp_mouse_to_focus,
        ),
    ] {
        apply_flag_scalar(document, path, desired_value, current_value, full_state);
    }
    apply_bool_arg_scalar(
        document,
        &["input", "touchpad", "drag"],
        desired.touchpad_drag,
        current.touchpad_drag,
        full_state,
    );
    for (path, desired_value, current_value) in [
        (
            &["input", "touchpad", "click-method"][..],
            desired.touchpad_click_method.as_deref(),
            current.touchpad_click_method.as_deref(),
        ),
        (
            &["input", "touchpad", "scroll-method"][..],
            desired.touchpad_scroll_method.as_deref(),
            current.touchpad_scroll_method.as_deref(),
        ),
        (
            &["input", "touchpad", "tap-button-map"][..],
            desired.touchpad_tap_button_map.as_deref(),
            current.touchpad_tap_button_map.as_deref(),
        ),
        (
            &["input", "mouse", "scroll-method"][..],
            desired.mouse_scroll_method.as_deref(),
            current.mouse_scroll_method.as_deref(),
        ),
    ] {
        apply_string_scalar(document, path, desired_value, current_value, full_state);
    }
    apply_property_string_scalar(
        document,
        &["input", "focus-follows-mouse"],
        "max-scroll-amount",
        desired
            .input_focus_follows_mouse_max_scroll_amount
            .as_deref(),
        current
            .input_focus_follows_mouse_max_scroll_amount
            .as_deref(),
        full_state,
    );
    apply_property_string_scalar(
        document,
        &["input", "warp-mouse-to-focus"],
        "mode",
        desired.input_warp_mouse_to_focus_mode.as_deref(),
        current.input_warp_mouse_to_focus_mode.as_deref(),
        full_state,
    );
    for (path, desired_value, current_value) in [
        (
            &["input", "touchpad", "scroll-button"][..],
            desired.touchpad_scroll_button,
            current.touchpad_scroll_button,
        ),
        (
            &["input", "mouse", "scroll-button"][..],
            desired.mouse_scroll_button,
            current.mouse_scroll_button,
        ),
    ] {
        apply_integer_scalar(document, path, desired_value, current_value, full_state);
    }
    for (path, desired_value, current_value) in [
        (
            &["input", "touchpad", "scroll-factor"][..],
            desired.touchpad_scroll_factor,
            current.touchpad_scroll_factor,
        ),
        (
            &["input", "mouse", "scroll-factor"][..],
            desired.mouse_scroll_factor,
            current.mouse_scroll_factor,
        ),
    ] {
        apply_number_scalar(document, path, desired_value, current_value, full_state);
    }
}

fn apply_cursor_keyboard_extras(
    document: &mut KdlDocument,
    current: &NiriValues,
    desired: &NiriValues,
    full_state: bool,
) {
    apply_flag_scalar(
        document,
        &["cursor", "hide-when-typing"],
        desired.cursor_hide_when_typing,
        current.cursor_hide_when_typing,
        full_state,
    );
    apply_integer_scalar(
        document,
        &["cursor", "hide-after-inactive-ms"],
        desired.cursor_hide_after_inactive_ms,
        current.cursor_hide_after_inactive_ms,
        full_state,
    );
    for (key, desired_value, current_value) in [
        (
            "rules",
            desired.keyboard_xkb_rules.as_deref(),
            current.keyboard_xkb_rules.as_deref(),
        ),
        (
            "model",
            desired.keyboard_xkb_model.as_deref(),
            current.keyboard_xkb_model.as_deref(),
        ),
        (
            "variant",
            desired.keyboard_xkb_variant.as_deref(),
            current.keyboard_xkb_variant.as_deref(),
        ),
        (
            "options",
            desired.keyboard_xkb_options.as_deref(),
            current.keyboard_xkb_options.as_deref(),
        ),
        (
            "file",
            desired.keyboard_xkb_file.as_deref(),
            current.keyboard_xkb_file.as_deref(),
        ),
    ] {
        apply_string_scalar(
            document,
            &["input", "keyboard", "xkb", key],
            desired_value,
            current_value,
            full_state,
        );
    }
}

fn apply_recent_extras(
    document: &mut KdlDocument,
    current: &NiriValues,
    desired: &NiriValues,
    full_state: bool,
) {
    if scalar_changed(
        desired.recent_windows_off,
        current.recent_windows_off,
        full_state,
    ) {
        match desired.recent_windows_off {
            Some(value) => {
                set_flag(document, &["recent-windows", "off"], value);
                if value {
                    remove_path(document, &["recent-windows", "on"]);
                }
            }
            None => remove_path(document, &["recent-windows", "off"]),
        }
    }
    if scalar_changed(
        desired.recent_windows_on,
        current.recent_windows_on,
        full_state,
    ) {
        match desired.recent_windows_on {
            Some(value) => {
                set_flag(document, &["recent-windows", "on"], value);
                if value {
                    remove_path(document, &["recent-windows", "off"]);
                }
            }
            None => remove_path(document, &["recent-windows", "on"]),
        }
    }
    for (path, desired_value, current_value) in [
        (
            &["recent-windows", "debounce-ms"][..],
            desired.recent_windows_debounce_ms,
            current.recent_windows_debounce_ms,
        ),
        (
            &["recent-windows", "open-delay-ms"][..],
            desired.recent_windows_open_delay_ms,
            current.recent_windows_open_delay_ms,
        ),
    ] {
        apply_integer_scalar(document, path, desired_value, current_value, full_state);
    }
    for (path, desired_value, current_value) in [
        (
            &["recent-windows", "highlight", "active-color"][..],
            desired.recent_windows_highlight_active_color.as_deref(),
            current.recent_windows_highlight_active_color.as_deref(),
        ),
        (
            &["recent-windows", "highlight", "urgent-color"][..],
            desired.recent_windows_highlight_urgent_color.as_deref(),
            current.recent_windows_highlight_urgent_color.as_deref(),
        ),
    ] {
        apply_string_scalar(document, path, desired_value, current_value, full_state);
    }
    for (path, desired_value, current_value) in [
        (
            &["recent-windows", "highlight", "padding"][..],
            desired.recent_windows_highlight_padding,
            current.recent_windows_highlight_padding,
        ),
        (
            &["recent-windows", "highlight", "corner-radius"][..],
            desired.recent_windows_highlight_corner_radius,
            current.recent_windows_highlight_corner_radius,
        ),
        (
            &["recent-windows", "previews", "max-height"][..],
            desired.recent_windows_previews_max_height,
            current.recent_windows_previews_max_height,
        ),
        (
            &["recent-windows", "previews", "max-scale"][..],
            desired.recent_windows_previews_max_scale,
            current.recent_windows_previews_max_scale,
        ),
    ] {
        apply_number_scalar(document, path, desired_value, current_value, full_state);
    }
}

fn apply_recent_window_binds(
    document: &mut KdlDocument,
    current: &Option<Vec<NiriRecentWindowBind>>,
    desired: &Option<Vec<NiriRecentWindowBind>>,
    full_state: bool,
) {
    let Some(desired_binds) = desired else {
        if full_state && current.is_some() {
            remove_path(document, &["recent-windows", "binds"]);
            let remove_recent = document.get("recent-windows").is_some_and(|node| {
                node.entries().is_empty()
                    && node
                        .children()
                        .is_none_or(|children| children.nodes().is_empty())
            });
            if remove_recent {
                document
                    .nodes_mut()
                    .retain(|node| node.name().value() != "recent-windows");
            }
        }
        return;
    };
    let root = ensure_node(document, "recent-windows");
    let root_children = root.ensure_children();
    let binds = ensure_child(root_children, "binds");
    let binds_children = binds.ensure_children();
    let all = std::mem::take(binds_children.nodes_mut());
    let mut flags = Vec::with_capacity(all.len());
    let mut managed = Vec::new();
    let mut unmanaged = Vec::new();
    for node in all {
        if recent_window_bind_from_node(&node).is_some() {
            flags.push(true);
            managed.push(Some(node));
        } else {
            flags.push(false);
            unmanaged.push(node);
        }
    }
    let mut used = vec![false; managed.len()];
    let mut managed_by_identity: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (index, node) in managed.iter().enumerate() {
        if let Some(node) = node {
            let identity = recent_window_key_identity(node.name().value())
                .unwrap_or_else(|_| node.name().value().to_owned());
            managed_by_identity
                .entry(identity)
                .or_default()
                .push_back(index);
        }
    }
    let mut remaining: VecDeque<usize> = (0..managed.len()).collect();
    let mut output = Vec::with_capacity(desired_binds.len());
    for bind in desired_binds {
        let identity = recent_window_key_identity(&bind.key).unwrap_or_else(|_| bind.key.clone());
        let exact = pop_unused_index(&mut managed_by_identity, identity.as_str(), &used);
        let selected = exact.or_else(|| {
            while remaining.front().is_some_and(|index| used[*index]) {
                remaining.pop_front();
            }
            remaining.pop_front()
        });
        let node = if let Some(index) = selected {
            used[index] = true;
            let mut node = managed[index].take().expect("unused bind node");
            if let Some(current_bind) = recent_window_bind_from_node(&node) {
                update_recent_window_bind_node(&mut node, &current_bind, bind);
            }
            node
        } else {
            new_recent_window_bind_node(bind)
        };
        output.push(node);
    }
    let mut output_iter = output.into_iter();
    let mut unmanaged_iter = unmanaged.into_iter();
    let mut rebuilt = Vec::with_capacity(flags.len().max(desired_binds.len()));
    for is_managed in flags {
        if is_managed {
            if let Some(node) = output_iter.next() {
                rebuilt.push(node);
            }
        } else if let Some(node) = unmanaged_iter.next() {
            rebuilt.push(node);
        }
    }
    rebuilt.extend(output_iter);
    *binds_children.nodes_mut() = rebuilt;
}

fn new_recent_window_bind_node(bind: &NiriRecentWindowBind) -> KdlNode {
    let mut node = new_node(bind.key.as_str());
    if !bind.allow_inhibiting {
        set_property(&mut node, "allow-inhibiting", KdlValue::Bool(false));
    }
    match &bind.hotkey_overlay_title {
        None => {}
        Some(None) => set_property(&mut node, "hotkey-overlay-title", KdlValue::Null),
        Some(Some(title)) => set_property(
            &mut node,
            "hotkey-overlay-title",
            KdlValue::String(title.clone()),
        ),
    }
    let mut action = new_node(bind.action.kdl_name());
    if let Some(scope) = bind.scope {
        set_property(
            &mut action,
            "scope",
            KdlValue::String(scope.kdl_name().to_owned()),
        );
    }
    if bind.filter == NiriRecentWindowFilter::AppId {
        set_property(&mut action, "filter", KdlValue::String("app-id".to_owned()));
    }
    let mut children = KdlDocument::new();
    children.nodes_mut().push(action);
    node.set_children(children);
    node
}

fn update_recent_window_bind_node(
    node: &mut KdlNode,
    current: &NiriRecentWindowBind,
    desired: &NiriRecentWindowBind,
) {
    if current == desired && node.name().value() == desired.key {
        return;
    }
    if node.name().value() != desired.key {
        node.set_name(desired.key.as_str());
    }
    if current.allow_inhibiting != desired.allow_inhibiting {
        if desired.allow_inhibiting {
            remove_property(node, "allow-inhibiting");
        } else {
            set_property(node, "allow-inhibiting", KdlValue::Bool(false));
        }
    }
    if current.hotkey_overlay_title != desired.hotkey_overlay_title {
        match &desired.hotkey_overlay_title {
            None => remove_property(node, "hotkey-overlay-title"),
            Some(None) => set_property(node, "hotkey-overlay-title", KdlValue::Null),
            Some(Some(title)) => set_property(
                node,
                "hotkey-overlay-title",
                KdlValue::String(title.clone()),
            ),
        }
    }
    let children = node.ensure_children();
    let action_index = children
        .nodes()
        .iter()
        .position(|child| matches!(child.name().value(), "next-window" | "previous-window"))
        .or_else(|| (!children.nodes().is_empty()).then_some(0));
    let action = match action_index {
        Some(index) => &mut children.nodes_mut()[index],
        None => {
            children
                .nodes_mut()
                .push(new_node(desired.action.kdl_name()));
            children.nodes_mut().last_mut().expect("inserted action")
        }
    };
    if current.action != desired.action {
        action.set_name(desired.action.kdl_name());
    }
    if current.scope != desired.scope {
        match desired.scope {
            Some(scope) => set_property(
                action,
                "scope",
                KdlValue::String(scope.kdl_name().to_owned()),
            ),
            None => remove_property(action, "scope"),
        }
    }
    if current.filter != desired.filter {
        match desired.filter {
            NiriRecentWindowFilter::All => remove_property(action, "filter"),
            NiriRecentWindowFilter::AppId => {
                set_property(action, "filter", KdlValue::String("app-id".to_owned()))
            }
        }
    }
}

fn apply_switch_events(document: &mut KdlDocument, desired: &NiriSwitchEvents) {
    let root = ensure_node(document, "switch-events");
    let children = root.ensure_children();
    let event_names = ["lid-open", "lid-close", "tablet-mode-on", "tablet-mode-off"];
    let event_name_set: HashSet<&str> = event_names.iter().copied().collect();
    let commands: [(&str, &Option<Vec<String>>); 4] = [
        ("lid-open", &desired.lid_open),
        ("lid-close", &desired.lid_close),
        ("tablet-mode-on", &desired.tablet_mode_on),
        ("tablet-mode-off", &desired.tablet_mode_off),
    ];
    let mut order: Vec<&str> = Vec::new();
    let mut seen_names: HashSet<&str> = HashSet::new();
    for node in children.nodes() {
        let name = node.name().value();
        if event_name_set.contains(name) && seen_names.insert(name) {
            order.push(name);
        }
    }
    for (name, _) in commands {
        if seen_names.insert(name) {
            order.push(name);
        }
    }
    let mut desired_nodes = Vec::new();
    for name in order {
        let Some((_, Some(command))) = commands.iter().find(|(event_name, _)| *event_name == name)
        else {
            continue;
        };
        let mut event = new_node(name);
        let inner = event.ensure_children();
        let mut spawn = new_node("spawn");
        for argument in command {
            push_arg(&mut spawn, KdlValue::String(argument.clone()));
        }
        inner.nodes_mut().push(spawn);
        desired_nodes.push(event);
    }
    reconcile_managed_nodes(
        children,
        |node| event_name_set.contains(node.name().value()),
        desired_nodes,
        switch_event_key,
        |node| Some(node.name().value().to_owned()),
        update_switch_event_node,
    );
}

fn switch_event_key(node: &KdlNode) -> Option<String> {
    let name = node.name().value();
    let spawn = node.children()?.get("spawn")?;
    let command: Vec<String> = spawn
        .entries()
        .iter()
        .filter(|entry| entry.name().is_none())
        .filter_map(|entry| entry.value().as_string().map(str::to_owned))
        .collect();
    Some(format!("{name}\0{}", string_list_key(&command)))
}

fn string_list_key(items: &[String]) -> String {
    let mut key = String::new();
    for item in items {
        key.push_str(&item.len().to_string());
        key.push(':');
        key.push_str(item);
        key.push('|');
    }
    key
}

fn update_switch_event_node(node: &mut KdlNode, prototype: &KdlNode) {
    let Some(prototype_spawn) = prototype
        .children()
        .and_then(|children| children.get("spawn"))
    else {
        return;
    };
    let values = node_positional_values(prototype_spawn);
    let children = node.ensure_children();
    if let Some(spawn) = children
        .nodes_mut()
        .iter_mut()
        .find(|child| child.name().value() == "spawn")
    {
        set_positional_values(spawn, &values);
    } else {
        let mut spawn = new_node("spawn");
        set_positional_values(&mut spawn, &values);
        children.nodes_mut().push(spawn);
    }
}

fn apply_outputs(document: &mut KdlDocument, current: &[NiriOutput], desired: &[NiriOutput]) {
    let names: HashSet<&str> = desired.iter().map(|output| output.name.as_str()).collect();
    document.nodes_mut().retain(|node| {
        if node.name().value() != "output" {
            return true;
        }
        positional_string(node).is_none_or(|name| names.contains(name.as_str()))
    });
    let mut current_by_name: HashMap<&str, &NiriOutput> = HashMap::new();
    for item in current {
        current_by_name.entry(item.name.as_str()).or_insert(item);
    }

    for output in desired {
        let previous = current_by_name.get(output.name.as_str()).copied();
        let node = ensure_output(document, &output.name);
        if previous.map_or(
            output.mode.is_some() || output.mode_custom.is_some(),
            |item| item.mode != output.mode || item.mode_is_custom() != output.mode_is_custom(),
        ) {
            match &output.mode {
                Some(mode) => {
                    let children = node.ensure_children();
                    let mode_node = ensure_child(children, "mode");
                    let other_props: Vec<KdlEntry> = mode_node
                        .entries()
                        .iter()
                        .filter(|entry| entry.name().is_some_and(|name| name.value() != "custom"))
                        .cloned()
                        .collect();
                    mode_node.entries_mut().clear();
                    if output.mode_is_custom() {
                        let mut entry = KdlEntry::new_prop("custom", KdlValue::Bool(true));
                        update_entry(&mut entry, KdlValue::Bool(true));
                        mode_node.push(entry);
                    }
                    let value = KdlValue::String(mode.clone());
                    mode_node.push(value.clone());
                    if let Some(entry) = mode_node.entries_mut().last_mut() {
                        update_entry(entry, value);
                    }
                    for entry in other_props {
                        mode_node.push(entry);
                    }
                }
                None => remove_child(node, "mode"),
            }
        }
        if previous.map_or(output.scale.is_some(), |item| item.scale != output.scale) {
            match output.scale {
                Some(scale) => set_child_number(node, "scale", scale),
                None => remove_child(node, "scale"),
            }
        }
        if previous.map_or(output.transform.is_some(), |item| {
            item.transform != output.transform
        }) {
            match &output.transform {
                Some(transform) => set_child_string(node, "transform", transform),
                None => remove_child(node, "transform"),
            }
        }
        if previous.map_or(output.position.is_some(), |item| {
            item.position != output.position
        }) {
            match output.position {
                Some(position) => set_position(node, position),
                None => remove_child(node, "position"),
            }
        }
        if previous.map_or(output.variable_refresh_rate.is_some(), |item| {
            item.variable_refresh_rate != output.variable_refresh_rate
        }) {
            match output.variable_refresh_rate {
                Some(vrr) => set_vrr(node, vrr),
                None => remove_child(node, "variable-refresh-rate"),
            }
        }
        if previous.map_or(output.off.is_some(), |item| item.off != output.off) {
            set_child_flag(node, "off", output.off == Some(true));
        }
        if previous.map_or(output.focus_at_startup.is_some(), |item| {
            item.focus_at_startup != output.focus_at_startup
        }) {
            set_child_flag(
                node,
                "focus-at-startup",
                output.focus_at_startup == Some(true),
            );
        }
        if previous.map_or(output.background_color.is_some(), |item| {
            item.background_color != output.background_color
        }) {
            set_optional_child_string(node, "background-color", output.background_color.as_deref());
        }
        if previous.map_or(output.backdrop_color.is_some(), |item| {
            item.backdrop_color != output.backdrop_color
        }) {
            set_optional_child_string(node, "backdrop-color", output.backdrop_color.as_deref());
        }
        if previous.map_or(output.hot_corners.is_some(), |item| {
            item.hot_corners != output.hot_corners
        }) {
            match &output.hot_corners {
                Some(hot) => apply_output_hot_corners(node, hot),
                None => remove_child(node, "hot-corners"),
            }
        }
        if previous.map_or(output.modeline.is_some(), |item| {
            item.modeline != output.modeline
        }) {
            match &output.modeline {
                Some(tokens) => set_output_modeline(node, tokens),
                None => remove_child(node, "modeline"),
            }
        }
        if previous.map_or(output.layout.is_some(), |item| item.layout != output.layout) {
            apply_layout_override_node(
                node,
                previous.and_then(|item| item.layout.as_ref()),
                output.layout.as_ref(),
            );
        }
    }
    let desired_names: Vec<String> = desired.iter().map(|output| output.name.clone()).collect();
    reorder_nodes_by_keys(
        document,
        |node| {
            (node.name().value() == "output")
                .then(|| positional_string(node))
                .flatten()
        },
        &desired_names,
    );
}

fn set_child_flag(node: &mut KdlNode, name: &str, on: bool) {
    if on {
        let children = node.ensure_children();
        let child = ensure_child(children, name);
        child.entries_mut().clear();
    } else {
        remove_child(node, name);
    }
}

fn set_optional_child_string(node: &mut KdlNode, name: &str, value: Option<&str>) {
    match value {
        Some(value) => set_child_string(node, name, value),
        None => remove_child(node, name),
    }
}

fn apply_output_hot_corners(node: &mut KdlNode, hot: &NiriHotCorners) {
    let children = node.ensure_children();
    let group = ensure_child(children, "hot-corners");
    let inner = group.ensure_children();
    inner.nodes_mut().clear();
    if hot.off {
        inner.nodes_mut().push(new_node("off"));
    } else {
        for corner in &hot.corners {
            inner.nodes_mut().push(new_node(corner));
        }
    }
}

fn set_output_modeline(node: &mut KdlNode, tokens: &[String]) {
    let children = node.ensure_children();
    let entry = ensure_child(children, "modeline");
    entry.entries_mut().clear();
    for (index, token) in tokens.iter().enumerate() {
        let value = match index {
            0 => token
                .parse::<f64>()
                .map(KdlValue::Float)
                .unwrap_or_else(|_| KdlValue::String(token.clone())),
            1..=9 => token
                .parse::<i128>()
                .map(KdlValue::Integer)
                .unwrap_or_else(|_| KdlValue::String(token.clone())),
            _ => KdlValue::String(token.clone()),
        };
        push_arg(entry, value);
    }
}

fn positional_string(node: &KdlNode) -> Option<String> {
    let mut entries = node.entries().iter().filter(|entry| entry.name().is_none());
    let first = entries.next()?;
    entries
        .next()
        .is_none()
        .then(|| first.value().as_string().map(str::to_owned))
        .flatten()
}

fn ensure_output<'a>(document: &'a mut KdlDocument, name: &str) -> &'a mut KdlNode {
    let existing = document.nodes().iter().position(|node| {
        node.name().value() == "output" && positional_string(node).as_deref() == Some(name)
    });
    let index = match existing {
        Some(index) => index,
        None => {
            let mut node = new_node("output");
            set_arg(&mut node, KdlValue::String(name.to_owned()));
            document.nodes_mut().push(node);
            document.nodes().len() - 1
        }
    };
    &mut document.nodes_mut()[index]
}

fn remove_child(node: &mut KdlNode, name: &str) {
    if let Some(children) = node.children_mut() {
        children
            .nodes_mut()
            .retain(|child| child.name().value() != name);
    }
}

fn set_position(node: &mut KdlNode, position: NiriPosition) {
    let children = node.ensure_children();
    let node = ensure_child(children, "position");
    set_property(node, "x", KdlValue::Integer(i128::from(position.x)));
    set_property(node, "y", KdlValue::Integer(i128::from(position.y)));
}

fn set_vrr(node: &mut KdlNode, vrr: NiriVrr) {
    let children = node.ensure_children();
    let node = ensure_child(children, "variable-refresh-rate");
    match vrr {
        NiriVrr::Always => {
            node.entries_mut()
                .retain(|entry| entry.name().is_none_or(|name| name.value() != "on-demand"));
        }
        NiriVrr::OnDemand => set_property(node, "on-demand", KdlValue::Bool(true)),
    }
}

fn apply_environment(document: &mut KdlDocument, desired: &[NiriEnvVar]) {
    let root = ensure_node(document, "environment");
    let children = root.ensure_children();
    let desired_nodes: Vec<KdlNode> = desired
        .iter()
        .map(|variable| {
            let mut node = new_node(&variable.name);
            set_arg(&mut node, KdlValue::String(variable.value.clone()));
            node
        })
        .collect();
    reconcile_managed_nodes(
        children,
        |_| true,
        desired_nodes,
        |node| {
            Some(format!(
                "{}\0{}",
                node.name().value(),
                environment_node_value(node)
            ))
        },
        |node| Some(node.name().value().to_owned()),
        |node, prototype| {
            set_arg(node, KdlValue::String(environment_node_value(prototype)));
        },
    );
}

fn environment_node_value(node: &KdlNode) -> String {
    let mut entries = node.entries().iter().filter(|entry| entry.name().is_none());
    let first = entries.next();
    if entries.next().is_some() {
        return String::new();
    }
    first
        .and_then(|entry| entry.value().as_string())
        .unwrap_or_default()
        .to_owned()
}

fn apply_spawn(document: &mut KdlDocument, desired: &[NiriSpawn]) {
    let prototypes: Vec<KdlNode> = desired
        .iter()
        .map(|spawn| {
            let mut node = new_node("spawn-at-startup");
            for argument in &spawn.command {
                push_arg(&mut node, KdlValue::String(argument.clone()));
            }
            node
        })
        .collect();
    reconcile_managed_nodes(
        document,
        |node| node.name().value() == "spawn-at-startup",
        prototypes,
        spawn_node_key,
        |_| Some("spawn-at-startup".to_owned()),
        |node, prototype| {
            set_positional_values(node, &node_positional_values(prototype));
        },
    );
}

fn spawn_node_key(node: &KdlNode) -> Option<String> {
    let command: Vec<String> = node
        .entries()
        .iter()
        .filter(|entry| entry.name().is_none())
        .filter_map(|entry| entry.value().as_string().map(str::to_owned))
        .collect();
    Some(string_list_key(&command))
}

fn apply_keybinds(document: &mut KdlDocument, current: &[NiriKeybind], desired: &[NiriKeybind]) {
    let root = ensure_node(document, "binds");
    let children = root.ensure_children();
    let desired_keys: HashSet<&str> = desired.iter().map(|bind| bind.key.as_str()).collect();
    let current_keys: HashSet<&str> = current.iter().map(|bind| bind.key.as_str()).collect();
    let mut current_by_key: HashMap<&str, &NiriKeybind> = HashMap::new();
    for bind in current {
        current_by_key.entry(bind.key.as_str()).or_insert(bind);
    }
    let mut existing: HashMap<String, VecDeque<KdlNode>> = HashMap::new();
    let mut other = Vec::new();
    for node in std::mem::take(children.nodes_mut()) {
        if desired_keys.contains(node.name().value()) {
            let name = node.name().value().to_owned();
            existing.entry(name).or_default().push_back(node);
        } else if current_keys.contains(node.name().value()) {
            continue;
        } else {
            other.push(node);
        }
    }
    let mut rebuilt = other;
    for bind in desired {
        let current_bind = current_by_key.get(bind.key.as_str()).copied();
        let mut node = match existing
            .get_mut(bind.key.as_str())
            .and_then(VecDeque::pop_front)
        {
            Some(node) => node,
            None => new_node(bind.key.as_str()),
        };
        match current_bind {
            Some(current_bind) if current_bind == bind && node.children().is_some() => {}
            Some(current_bind) if current_bind != bind => {
                update_bind_actions(&mut node, current_bind, bind);
            }
            _ => set_bind_actions(&mut node, bind),
        }
        rebuilt.push(node);
    }
    children.nodes_mut().extend(rebuilt);
}

fn set_bind_actions(node: &mut KdlNode, bind: &NiriKeybind) {
    let mut actions = KdlDocument::new();
    for action in &bind.actions {
        actions.nodes_mut().push(new_action_node(action));
    }
    node.set_children(actions);
}

fn new_action_node(action: &NiriBindAction) -> KdlNode {
    let mut node = new_node(action.name.as_str());
    for argument in &action.args {
        push_arg(&mut node, bind_arg_to_kdl(argument));
    }
    node
}

fn bind_arg_to_kdl(argument: &NiriBindArg) -> KdlValue {
    match argument {
        NiriBindArg::Bool(value) => KdlValue::Bool(*value),
        NiriBindArg::Integer(value) => KdlValue::Integer(i128::from(*value)),
        NiriBindArg::Float(value) => KdlValue::Float(*value),
        NiriBindArg::Null => KdlValue::Null,
        NiriBindArg::String(value) => KdlValue::String(value.clone()),
    }
}

fn bind_arg_from_kdl(value: &KdlValue) -> NiriBindArg {
    match value {
        KdlValue::Bool(value) => NiriBindArg::Bool(*value),
        KdlValue::Integer(value) => i64::try_from(*value)
            .map(NiriBindArg::Integer)
            .unwrap_or_else(|_| NiriBindArg::String(value.to_string())),
        KdlValue::Float(value) => NiriBindArg::Float(*value),
        KdlValue::Null => NiriBindArg::Null,
        KdlValue::String(value) => NiriBindArg::String(value.clone()),
    }
}

fn update_bind_actions(node: &mut KdlNode, current: &NiriKeybind, desired: &NiriKeybind) {
    let mut existing: Vec<Option<KdlNode>> = node
        .children_mut()
        .take()
        .map(|mut children| children.nodes_mut().drain(..).map(Some).collect())
        .unwrap_or_default();
    let mut used = vec![false; existing.len()];
    let mut selected: Vec<Option<KdlNode>> = vec![None; desired.actions.len()];
    for (desired_index, action) in desired.actions.iter().enumerate() {
        let exact = existing.iter().enumerate().find_map(|(index, node)| {
            (!used[index]
                && node
                    .as_ref()
                    .is_some_and(|node| action_matches_node(node, action)))
            .then_some(index)
        });
        let selected_index = exact.or_else(|| {
            existing.iter().enumerate().find_map(|(index, node)| {
                (!used[index]
                    && node
                        .as_ref()
                        .is_some_and(|node| node.name().value() == action.name))
                .then_some(index)
            })
        });
        if let Some(index) = selected_index {
            used[index] = true;
            let mut node = existing[index].take().expect("selected action node");
            if !action_matches_node(&node, action) {
                update_action_arguments(&mut node, action);
            }
            selected[desired_index] = Some(node);
        }
    }
    let mut actions: Vec<KdlNode> = Vec::with_capacity(desired.actions.len());
    for (desired_index, action) in desired.actions.iter().enumerate() {
        actions.push(
            selected[desired_index]
                .take()
                .unwrap_or_else(|| new_action_node(action)),
        );
    }
    let mut document = KdlDocument::new();
    *document.nodes_mut() = actions;
    node.set_children(document);
    let _ = current;
}

fn action_matches_node(node: &KdlNode, action: &NiriBindAction) -> bool {
    if node.name().value() != action.name {
        return false;
    }
    let arguments: Vec<NiriBindArg> = node
        .entries()
        .iter()
        .filter(|entry| entry.name().is_none())
        .map(|entry| bind_arg_from_kdl(entry.value()))
        .collect();
    arguments == action.args
        && node
            .entries()
            .iter()
            .filter(|entry| entry.name().is_none())
            .count()
            == action.args.len()
}

fn update_action_arguments(node: &mut KdlNode, action: &NiriBindAction) {
    let positions: Vec<usize> = node
        .entries()
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.name().is_none())
        .map(|(index, _)| index)
        .collect();
    for (position, argument) in action.args.iter().enumerate() {
        let value = bind_arg_to_kdl(argument);
        if let Some(&index) = positions.get(position) {
            update_entry(&mut node.entries_mut()[index], value);
        } else {
            push_arg(node, value);
        }
    }
    let mut seen = 0;
    node.entries_mut().retain(|entry| {
        if entry.name().is_some() {
            return true;
        }
        let keep = seen < action.args.len();
        seen += 1;
        keep
    });
}

fn apply_gestures(
    document: &mut KdlDocument,
    current: &NiriGestures,
    desired: &NiriGestures,
    full_state: bool,
) {
    if current.hot_corners != desired.hot_corners
        || current.hot_corners_off != desired.hot_corners_off
    {
        let root = ensure_node(document, "gestures");
        let children = root.ensure_children();
        let hot = ensure_child(children, "hot-corners");
        let hot_children = hot.ensure_children();
        hot_children.nodes_mut().clear();
        if desired.hot_corners_off {
            hot_children.nodes_mut().push(new_node("off"));
        } else {
            for corner in &desired.hot_corners {
                hot_children.nodes_mut().push(new_node(corner.as_str()));
            }
        }
    }
    apply_edge_gesture(
        document,
        "dnd-edge-view-scroll",
        &current.dnd_edge_view_scroll,
        &desired.dnd_edge_view_scroll,
        full_state,
    );
    apply_edge_gesture(
        document,
        "dnd-edge-workspace-switch",
        &current.dnd_edge_workspace_switch,
        &desired.dnd_edge_workspace_switch,
        full_state,
    );
}

fn apply_edge_gesture(
    document: &mut KdlDocument,
    name: &str,
    current: &NiriEdgeGesture,
    desired: &NiriEdgeGesture,
    full_state: bool,
) {
    apply_number_scalar(
        document,
        &["gestures", name, "trigger-width"],
        desired.trigger_width,
        current.trigger_width,
        full_state,
    );
    apply_number_scalar(
        document,
        &["gestures", name, "trigger-height"],
        desired.trigger_height,
        current.trigger_height,
        full_state,
    );
    apply_integer_scalar(
        document,
        &["gestures", name, "delay-ms"],
        desired.delay_ms,
        current.delay_ms,
        full_state,
    );
    apply_number_scalar(
        document,
        &["gestures", name, "max-speed"],
        desired.max_speed,
        current.max_speed,
        full_state,
    );
}

fn set_child_string(node: &mut KdlNode, name: &str, value: &str) {
    let children = node.ensure_children();
    let child = ensure_child(children, name);
    set_arg(child, KdlValue::String(value.to_owned()));
}

fn set_child_number(node: &mut KdlNode, name: &str, value: f64) {
    let children = node.ensure_children();
    let child = ensure_child(children, name);
    set_arg(child, number_value(value));
}

fn new_node(name: &str) -> KdlNode {
    let mut node = KdlNode::new(name);
    node.set_format(KdlNodeFormat {
        leading: "\n    ".to_owned(),
        before_children: " ".to_owned(),
        trailing: "\n".to_owned(),
        ..KdlNodeFormat::default()
    });
    node
}

fn node_positional_values(node: &KdlNode) -> Vec<KdlValue> {
    node.entries()
        .iter()
        .filter(|entry| entry.name().is_none())
        .map(|entry| entry.value().clone())
        .collect()
}

fn set_positional_values(node: &mut KdlNode, values: &[KdlValue]) {
    let positions: Vec<usize> = node
        .entries()
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.name().is_none())
        .map(|(index, _)| index)
        .collect();
    for (position, value) in values.iter().enumerate() {
        if let Some(&index) = positions.get(position) {
            update_entry(&mut node.entries_mut()[index], value.clone());
        } else {
            push_arg(node, value.clone());
        }
    }
    let mut seen = 0;
    node.entries_mut().retain(|entry| {
        if entry.name().is_some() {
            return true;
        }
        let keep = seen < values.len();
        seen += 1;
        keep
    });
}

fn reconcile_managed_nodes(
    document: &mut KdlDocument,
    is_managed: impl Fn(&KdlNode) -> bool,
    desired: Vec<KdlNode>,
    exact_key: impl Fn(&KdlNode) -> Option<String>,
    fallback_key: impl Fn(&KdlNode) -> Option<String>,
    mut update: impl FnMut(&mut KdlNode, &KdlNode),
) {
    let all = std::mem::take(document.nodes_mut());
    let mut flags = Vec::with_capacity(all.len());
    let mut existing = Vec::new();
    let mut unmanaged = Vec::new();
    for node in all {
        let managed = is_managed(&node);
        flags.push(managed);
        if managed {
            existing.push(Some(node));
        } else {
            unmanaged.push(node);
        }
    }
    let mut exact_queues: HashMap<String, VecDeque<usize>> = HashMap::new();
    let mut fallback_queues: HashMap<String, VecDeque<usize>> = HashMap::new();
    for (index, node) in existing.iter().enumerate() {
        if let Some(node) = node {
            if let Some(key) = exact_key(node) {
                exact_queues.entry(key).or_default().push_back(index);
            }
            if let Some(key) = fallback_key(node) {
                fallback_queues.entry(key).or_default().push_back(index);
            }
        }
    }
    let mut used = vec![false; existing.len()];
    let mut pairs = vec![None; desired.len()];
    let mut needs_update = vec![false; desired.len()];
    for (desired_index, prototype) in desired.iter().enumerate() {
        if let Some(index) =
            exact_key(prototype).and_then(|key| pop_unused_index(&mut exact_queues, &key, &used))
        {
            used[index] = true;
            pairs[desired_index] = Some(index);
        }
    }
    for (desired_index, prototype) in desired.iter().enumerate() {
        if pairs[desired_index].is_some() {
            continue;
        }
        if let Some(index) = fallback_key(prototype)
            .and_then(|key| pop_unused_index(&mut fallback_queues, &key, &used))
        {
            used[index] = true;
            pairs[desired_index] = Some(index);
            needs_update[desired_index] = true;
        }
    }
    let mut output = Vec::with_capacity(desired.len());
    for (desired_index, prototype) in desired.into_iter().enumerate() {
        let node = if let Some(index) = pairs[desired_index] {
            let mut node = existing[index].take().expect("unused candidate");
            if needs_update[desired_index] {
                update(&mut node, &prototype);
            }
            node
        } else {
            prototype
        };
        output.push(node);
    }
    let output_len = output.len();
    let mut output_iter = output.into_iter();
    let mut unmanaged_iter = unmanaged.into_iter();
    let mut result = Vec::with_capacity(flags.len().max(output_len));
    for managed in flags {
        if managed {
            if let Some(node) = output_iter.next() {
                result.push(node);
            }
        } else if let Some(node) = unmanaged_iter.next() {
            result.push(node);
        }
    }
    result.extend(output_iter);
    *document.nodes_mut() = result;
}

fn pop_unused_index<K>(
    queues: &mut HashMap<K, VecDeque<usize>>,
    key: &str,
    used: &[bool],
) -> Option<usize>
where
    K: std::borrow::Borrow<str> + Eq + std::hash::Hash,
{
    let queue = queues.get_mut(key)?;
    while queue.front().is_some_and(|index| used[*index]) {
        queue.pop_front();
    }
    queue.pop_front()
}

fn ensure_node<'a>(document: &'a mut KdlDocument, name: &str) -> &'a mut KdlNode {
    if document.get(name).is_none() {
        document.nodes_mut().push(new_node(name));
    }
    document.get_mut(name).expect("node was just inserted")
}

fn ensure_child<'a>(document: &'a mut KdlDocument, name: &str) -> &'a mut KdlNode {
    if document.get(name).is_none() {
        document.nodes_mut().push(new_node(name));
    }
    document.get_mut(name).expect("child was just inserted")
}

fn ensure_path<'a>(document: &'a mut KdlDocument, path: &[&str]) -> &'a mut KdlNode {
    let (first, rest) = path.split_first().expect("path is not empty");
    let node = ensure_child(document, first);
    if rest.is_empty() {
        node
    } else {
        ensure_path(node.ensure_children(), rest)
    }
}

fn document_node_mut<'a>(document: &'a mut KdlDocument, path: &[&str]) -> Option<&'a mut KdlNode> {
    let (first, rest) = path.split_first()?;
    let node = document.get_mut(first)?;
    if rest.is_empty() {
        Some(node)
    } else {
        document_node_mut(node.children_mut().as_mut()?, rest)
    }
}

fn remove_path(document: &mut KdlDocument, path: &[&str]) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        document
            .nodes_mut()
            .retain(|node| node.name().value() != *first);
    } else if let Some(children) = document
        .get_mut(first)
        .and_then(|node| node.children_mut().as_mut())
    {
        remove_path(children, rest);
    }
}

fn set_flag(document: &mut KdlDocument, path: &[&str], on: bool) {
    if on {
        let node = ensure_path(document, path);
        node.entries_mut().clear();
    } else {
        remove_path(document, path);
    }
}

fn set_bool_arg(document: &mut KdlDocument, path: &[&str], value: bool) {
    let node = ensure_path(document, path);
    set_arg(node, KdlValue::Bool(value));
}

fn set_string(document: &mut KdlDocument, path: &[&str], value: &str) {
    let node = ensure_path(document, path);
    set_arg(node, KdlValue::String(value.to_owned()));
}

fn set_integer(document: &mut KdlDocument, path: &[&str], value: u32) {
    let node = ensure_path(document, path);
    set_arg(node, KdlValue::Integer(i128::from(value)));
}

fn set_number(document: &mut KdlDocument, path: &[&str], value: f64) {
    let node = ensure_path(document, path);
    set_arg(node, number_value(value));
}

fn push_arg(node: &mut KdlNode, value: KdlValue) {
    node.push(value.clone());
    if let Some(entry) = node.entries_mut().last_mut() {
        update_entry(entry, value);
    }
}

fn set_arg(node: &mut KdlNode, value: KdlValue) {
    if let Some(position) = node
        .entries()
        .iter()
        .position(|entry| entry.name().is_none())
    {
        update_entry(&mut node.entries_mut()[position], value);
        let mut seen = false;
        node.entries_mut().retain(|entry| {
            if entry.name().is_some() {
                return true;
            }
            if seen {
                return false;
            }
            seen = true;
            true
        });
    } else {
        node.push(value.clone());
        if let Some(entry) = node.entries_mut().last_mut() {
            update_entry(entry, value);
        }
    }
}

fn remove_property(node: &mut KdlNode, name: &str) {
    node.entries_mut().retain(|entry| {
        entry
            .name()
            .is_none_or(|entry_name| entry_name.value() != name)
    });
}

fn set_property(node: &mut KdlNode, name: &str, value: KdlValue) {
    if let Some(entry) = node.entries_mut().iter_mut().find(|entry| {
        entry
            .name()
            .is_some_and(|entry_name| entry_name.value() == name)
    }) {
        update_entry(entry, value);
    } else {
        let mut entry = KdlEntry::new_prop(name, value.clone());
        update_entry(&mut entry, value);
        node.push(entry);
    }
}

fn update_entry(entry: &mut KdlEntry, value: KdlValue) {
    let repr = value_repr(&value);
    *entry.value_mut() = value;
    if let Some(format) = entry.format_mut() {
        format.value_repr = repr;
    } else {
        entry.set_format(KdlEntryFormat {
            value_repr: repr,
            leading: " ".to_owned(),
            ..KdlEntryFormat::default()
        });
    }
}

fn value_repr(value: &KdlValue) -> String {
    match value {
        KdlValue::String(value) => format!("\"{}\"", escape_kdl(value)),
        KdlValue::Integer(_) => value.to_string(),
        KdlValue::Null => "null".to_owned(),
        KdlValue::Float(value) => {
            if value.is_finite() {
                format!("{value:?}")
            } else {
                value.to_string()
            }
        }
        KdlValue::Bool(value) => {
            if *value {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
    }
}

fn number_value(value: f64) -> KdlValue {
    if value.fract() == 0.0 && value.abs() < 1.0e15 {
        KdlValue::Integer(value as i128)
    } else {
        KdlValue::Float(value)
    }
}

fn scalar_changed<T: PartialEq>(desired: Option<T>, current: Option<T>, full_state: bool) -> bool {
    match desired {
        Some(value) => current.as_ref() != Some(&value),
        None => full_state && current.is_some(),
    }
}

fn scalar_changed_ref<T: PartialEq + ?Sized>(
    desired: Option<&T>,
    current: Option<&T>,
    full_state: bool,
) -> bool {
    match desired {
        Some(value) => current != Some(value),
        None => full_state && current.is_some(),
    }
}

fn apply_flag_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    desired: Option<bool>,
    current: Option<bool>,
    full_state: bool,
) {
    if !scalar_changed(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => set_flag(document, path, value),
        None => remove_path(document, path),
    }
}

fn apply_bool_arg_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    desired: Option<bool>,
    current: Option<bool>,
    full_state: bool,
) {
    if !scalar_changed(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => set_bool_arg(document, path, value),
        None => remove_path(document, path),
    }
}

fn apply_number_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    desired: Option<f64>,
    current: Option<f64>,
    full_state: bool,
) {
    if !scalar_changed(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => set_number(document, path, value),
        None => remove_path(document, path),
    }
}

fn apply_integer_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    desired: Option<u32>,
    current: Option<u32>,
    full_state: bool,
) {
    if !scalar_changed(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => set_integer(document, path, value),
        None => remove_path(document, path),
    }
}

fn apply_string_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    desired: Option<&str>,
    current: Option<&str>,
    full_state: bool,
) {
    if !scalar_changed_ref(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => set_string(document, path, value),
        None => remove_path(document, path),
    }
}

fn apply_property_number_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    property: &str,
    desired: Option<f64>,
    current: Option<f64>,
    full_state: bool,
) {
    if !scalar_changed(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => {
            let node = ensure_path(document, path);
            set_property(node, property, number_value(value));
        }
        None => {
            if let Some(node) = document_node_mut(document, path) {
                remove_property(node, property);
            }
        }
    }
}

fn apply_property_string_scalar(
    document: &mut KdlDocument,
    path: &[&str],
    property: &str,
    desired: Option<&str>,
    current: Option<&str>,
    full_state: bool,
) {
    if !scalar_changed_ref(desired, current, full_state) {
        return;
    }
    match desired {
        Some(value) => {
            let node = ensure_path(document, path);
            set_property(node, property, KdlValue::String(value.to_owned()));
        }
        None => {
            if let Some(node) = document_node_mut(document, path) {
                remove_property(node, property);
            }
        }
    }
}

fn layout_child_exists(layout_node: Option<&KdlNode>, path: &[&str]) -> bool {
    let mut children = layout_node.and_then(|node| node.children());
    for (index, segment) in path.iter().enumerate() {
        let Some(document) = children else {
            return false;
        };
        let Some(node) = document.get(segment) else {
            return false;
        };
        if index + 1 == path.len() {
            return true;
        }
        children = node.children();
    }
    false
}

fn validate_layout_gradient(
    layout_node: Option<&KdlNode>,
    name: &str,
    path: &[&str],
    current: Option<&NiriGradient>,
    desired: Option<&NiriGradient>,
    full_state: bool,
) -> Result<(), Error> {
    if let Some(gradient) = desired {
        let effective = if full_state {
            gradient.clone()
        } else if let Some(current) = current {
            let mut effective = current.clone();
            effective.from = gradient.from.clone().or(effective.from);
            effective.to = gradient.to.clone().or(effective.to);
            effective.angle = gradient.angle.or(effective.angle);
            effective.relative_to = gradient.relative_to.clone().or(effective.relative_to);
            effective.in_ = gradient.in_.clone().or(effective.in_);
            effective
        } else {
            gradient.clone()
        };
        super::validate_gradient(&effective, name).map_err(Error::Invalid)?;
        check_unmodeled_gradient(name, current, layout_child_exists(layout_node, path))?;
    }
    Ok(())
}

fn validate_layout_border_group(
    layout_node: Option<&KdlNode>,
    prefix: &str,
    group: &str,
    desired: Option<&NiriLayoutBorder>,
    current: Option<&NiriLayoutBorder>,
    full_state: bool,
) -> Result<(), Error> {
    let desired = desired.cloned().unwrap_or_default();
    let current = current.cloned().unwrap_or_default();
    check_exclusive(desired.off, desired.on, prefix)?;
    check_number(desired.width, 0.0, 65535.0, &format!("{prefix}.width"))?;
    for (value, max, name) in [
        (
            desired.active_color.as_deref(),
            128,
            format!("{prefix}.active-color"),
        ),
        (
            desired.inactive_color.as_deref(),
            128,
            format!("{prefix}.inactive-color"),
        ),
        (
            desired.urgent_color.as_deref(),
            128,
            format!("{prefix}.urgent-color"),
        ),
    ] {
        check_optional_string(value, max, &name)?;
    }
    for (suffix, current_gradient, desired_gradient) in [
        (
            "active-gradient",
            current.active_gradient.as_ref(),
            desired.active_gradient.as_ref(),
        ),
        (
            "inactive-gradient",
            current.inactive_gradient.as_ref(),
            desired.inactive_gradient.as_ref(),
        ),
        (
            "urgent-gradient",
            current.urgent_gradient.as_ref(),
            desired.urgent_gradient.as_ref(),
        ),
    ] {
        validate_layout_gradient(
            layout_node,
            &format!("{prefix}.{suffix}"),
            &[group, suffix],
            current_gradient,
            desired_gradient,
            full_state,
        )?;
    }
    Ok(())
}

fn validate_layout_part(
    layout_node: Option<&KdlNode>,
    desired: &NiriLayoutPart,
    current: &NiriLayoutPart,
    name: &str,
    workspace: bool,
    full_state: bool,
) -> Result<(), Error> {
    if workspace && let Some(field) = desired.workspace_forbidden_field() {
        return Err(Error::Invalid(format!("{name} does not allow {field}")));
    }
    check_number(desired.gaps, 0.0, 65535.0, &format!("{name}.gaps"))?;
    validate_layout_border_group(
        layout_node,
        &format!("{name}.border"),
        "border",
        desired.border.as_ref(),
        current.border.as_ref(),
        full_state,
    )?;
    validate_layout_border_group(
        layout_node,
        &format!("{name}.focus-ring"),
        "focus-ring",
        desired.focus_ring.as_ref(),
        current.focus_ring.as_ref(),
        full_state,
    )?;
    let shadow = desired.shadow.clone().unwrap_or_default();
    check_exclusive(shadow.off, shadow.on, &format!("{name}.shadow"))?;
    check_number(
        shadow.offset.as_ref().and_then(|offset| offset.x),
        -65535.0,
        65535.0,
        &format!("{name}.shadow.offset.x"),
    )?;
    check_number(
        shadow.offset.as_ref().and_then(|offset| offset.y),
        -65535.0,
        65535.0,
        &format!("{name}.shadow.offset.y"),
    )?;
    check_number(
        shadow.softness,
        0.0,
        1024.0,
        &format!("{name}.shadow.softness"),
    )?;
    check_number(
        shadow.spread,
        -1024.0,
        1024.0,
        &format!("{name}.shadow.spread"),
    )?;
    check_optional_string(
        shadow.color.as_deref(),
        128,
        &format!("{name}.shadow.color"),
    )?;
    check_optional_string(
        shadow.inactive_color.as_deref(),
        128,
        &format!("{name}.shadow.inactive-color"),
    )?;
    let tab = desired.tab_indicator.clone().unwrap_or_default();
    check_exclusive(tab.off, tab.on, &format!("{name}.tab-indicator"))?;
    check_number(
        tab.gap,
        -65535.0,
        65535.0,
        &format!("{name}.tab-indicator.gap"),
    )?;
    check_number(
        tab.width,
        0.0,
        65535.0,
        &format!("{name}.tab-indicator.width"),
    )?;
    check_number(
        tab.length_total_proportion,
        0.0,
        1.0,
        &format!("{name}.tab-indicator.length.total-proportion"),
    )?;
    check_number(
        tab.gaps_between_tabs,
        0.0,
        65535.0,
        &format!("{name}.tab-indicator.gaps-between-tabs"),
    )?;
    check_number(
        tab.corner_radius,
        0.0,
        65535.0,
        &format!("{name}.tab-indicator.corner-radius"),
    )?;
    check_optional_string(
        tab.position.as_deref(),
        32,
        &format!("{name}.tab-indicator.position"),
    )?;
    for (value, name_suffix) in [
        (&tab.active_color, "active-color"),
        (&tab.inactive_color, "inactive-color"),
        (&tab.urgent_color, "urgent-color"),
    ] {
        check_optional_string(
            value.as_deref(),
            128,
            &format!("{name}.tab-indicator.{name_suffix}"),
        )?;
    }
    for (suffix, current_gradient, desired_gradient) in [
        (
            "active-gradient",
            current
                .tab_indicator
                .as_ref()
                .and_then(|group| group.active_gradient.as_ref()),
            tab.active_gradient.as_ref(),
        ),
        (
            "inactive-gradient",
            current
                .tab_indicator
                .as_ref()
                .and_then(|group| group.inactive_gradient.as_ref()),
            tab.inactive_gradient.as_ref(),
        ),
        (
            "urgent-gradient",
            current
                .tab_indicator
                .as_ref()
                .and_then(|group| group.urgent_gradient.as_ref()),
            tab.urgent_gradient.as_ref(),
        ),
    ] {
        validate_layout_gradient(
            layout_node,
            &format!("{name}.tab-indicator.{suffix}"),
            &["tab-indicator", suffix],
            current_gradient,
            desired_gradient,
            full_state,
        )?;
    }
    let insert = desired.insert_hint.clone().unwrap_or_default();
    check_exclusive(insert.off, insert.on, &format!("{name}.insert-hint"))?;
    check_optional_string(
        insert.color.as_deref(),
        128,
        &format!("{name}.insert-hint.color"),
    )?;
    validate_layout_gradient(
        layout_node,
        &format!("{name}.insert-hint.gradient"),
        &["insert-hint", "gradient"],
        current
            .insert_hint
            .as_ref()
            .and_then(|group| group.gradient.as_ref()),
        insert.gradient.as_ref(),
        full_state,
    )?;
    validate_preset_sizes(
        desired.preset_column_widths.as_deref(),
        &format!("{name}.preset-column-widths"),
    )?;
    validate_rule_size(
        desired.default_column_width.as_ref(),
        &format!("{name}.default-column-width"),
    )?;
    validate_preset_sizes(
        desired.preset_window_heights.as_deref(),
        &format!("{name}.preset-window-heights"),
    )?;
    check_optional_string(
        desired.center_focused_column.as_deref(),
        32,
        &format!("{name}.center-focused-column"),
    )?;
    check_optional_string(
        desired.default_column_display.as_deref(),
        32,
        &format!("{name}.default-column-display"),
    )?;
    check_optional_string(
        desired.background_color.as_deref(),
        128,
        &format!("{name}.background-color"),
    )?;
    let struts = desired.struts.clone().unwrap_or_default();
    for (value, suffix) in [
        (struts.left, "left"),
        (struts.right, "right"),
        (struts.top, "top"),
        (struts.bottom, "bottom"),
    ] {
        check_number(value, -65535.0, 65535.0, &format!("{name}.struts.{suffix}"))?;
    }
    Ok(())
}

fn validate_layout_overrides(
    document: &KdlDocument,
    values: &NiriValues,
    current: &NiriValues,
    full_state: bool,
) -> Result<(), Error> {
    validate_layout_part(
        document.get("layout"),
        &values.layout_part(),
        &current.layout_part(),
        "layout",
        false,
        full_state,
    )?;
    for output in &values.outputs {
        let Some(desired) = output.layout.as_ref() else {
            continue;
        };
        let current_layout = current
            .outputs
            .iter()
            .find(|item| item.name == output.name)
            .and_then(|item| item.layout.as_ref())
            .cloned()
            .unwrap_or_default();
        let node = document.nodes().iter().find(|node| {
            node.name().value() == "output"
                && positional_string(node).as_deref() == Some(output.name.as_str())
        });
        let layout_node = node
            .and_then(|node| node.children())
            .and_then(|children| children.get("layout"));
        validate_layout_part(
            layout_node,
            desired,
            &current_layout,
            &format!("output({}).layout", output.name),
            false,
            full_state,
        )?;
    }
    for workspace in &values.workspaces {
        let Some(desired) = workspace.layout.as_ref() else {
            continue;
        };
        let current_layout = current
            .workspaces
            .iter()
            .find(|item| item.name == workspace.name)
            .and_then(|item| item.layout.as_ref())
            .cloned()
            .unwrap_or_default();
        let node = document.nodes().iter().find(|node| {
            node.name().value() == "workspace"
                && positional_string(node).as_deref() == Some(workspace.name.as_str())
        });
        let layout_node = node
            .and_then(|node| node.children())
            .and_then(|children| children.get("layout"));
        validate_layout_part(
            layout_node,
            desired,
            &current_layout,
            &format!("workspace({}).layout", workspace.name),
            true,
            full_state,
        )?;
    }
    Ok(())
}

fn validate(
    document: &KdlDocument,
    values: &NiriValues,
    current: &NiriValues,
    full_state: bool,
) -> Result<(), Error> {
    validate_rules(values, current)?;
    validate_layout_overrides(document, values, current, full_state)?;
    validate_strings(values)?;
    validate_gradients(document, values, current)?;
    validate_exclusivity(values)?;
    check_number(
        values.animations_slowdown,
        0.0,
        f64::from(i32::MAX),
        "animations.slowdown",
    )?;
    check_number(values.overview_zoom, 0.0, 1.0, "overview.zoom")?;
    check_number(
        values.touchpad_accel_speed,
        -1.0,
        1.0,
        "input.touchpad.accel-speed",
    )?;
    check_number(
        values.mouse_accel_speed,
        -1.0,
        1.0,
        "input.mouse.accel-speed",
    )?;
    check_u32(values.cursor_size, u32::from(u8::MAX), "cursor.size")?;
    check_u32(
        values.keyboard_repeat_delay,
        u32::from(u16::MAX),
        "keyboard.repeat-delay",
    )?;
    check_u32(
        values.keyboard_repeat_rate,
        u32::from(u8::MAX),
        "keyboard.repeat-rate",
    )?;
    check_optional_string(
        values.touchpad_accel_profile.as_deref(),
        32,
        "touchpad.accel-profile",
    )?;
    check_optional_string(
        values.mouse_accel_profile.as_deref(),
        32,
        "mouse.accel-profile",
    )?;
    check_optional_string(values.cursor_theme.as_deref(), 256, "cursor.theme")?;
    check_optional_string(values.keyboard_layout.as_deref(), 256, "keyboard.layout")?;
    check_optional_string(
        values.keyboard_track_layout.as_deref(),
        16,
        "keyboard.track-layout",
    )?;
    check_optional_string(values.screenshot_path.as_deref(), 4096, "screenshot-path")?;

    for output in &values.outputs {
        check_name(&output.name, 128, "output name")?;
        check_optional_string(output.mode.as_deref(), 128, "output.mode")?;
        validate_output_mode(output)?;
        check_optional_string(output.transform.as_deref(), 32, "output.transform")?;
        check_number(output.scale, 0.0, 10.0, "output.scale")?;
    }
    let current_environment: HashSet<(&str, &str)> = current
        .environment
        .iter()
        .map(|variable| (variable.name.as_str(), variable.value.as_str()))
        .collect();
    let mut current_environment_counts: HashMap<&str, usize> = HashMap::new();
    for variable in &current.environment {
        *current_environment_counts
            .entry(variable.name.as_str())
            .or_default() += 1;
    }
    let mut desired_environment_counts: HashMap<&str, usize> = HashMap::new();
    for variable in &values.environment {
        let count = desired_environment_counts
            .entry(variable.name.as_str())
            .or_default();
        *count += 1;
        let allowed = current_environment_counts
            .get(variable.name.as_str())
            .copied()
            .unwrap_or(0)
            .max(1);
        if *count > allowed {
            return Err(Error::Invalid(format!(
                "duplicate environment name `{}`",
                variable.name
            )));
        }
        if !current_environment.contains(&(variable.name.as_str(), variable.value.as_str())) {
            check_safe_identifier(&variable.name, 128, "environment name")?;
        }
        check_string(&variable.value, 4096, "environment value")?;
    }
    for spawn in &values.spawn_at_startup {
        if spawn.command.is_empty() || spawn.command.len() > 64 {
            return Err(Error::Invalid(
                "spawn-at-startup needs 1..=64 arguments".into(),
            ));
        }
        for argument in &spawn.command {
            check_string(argument, 4096, "spawn-at-startup argument")?;
        }
    }
    let mut current_keybinds: HashMap<&str, Vec<&NiriKeybind>> = HashMap::new();
    for bind in &current.keybinds {
        current_keybinds
            .entry(bind.key.as_str())
            .or_default()
            .push(bind);
    }
    let mut current_keybind_counts: HashMap<&str, usize> = HashMap::new();
    for bind in &current.keybinds {
        *current_keybind_counts.entry(bind.key.as_str()).or_default() += 1;
    }
    let mut desired_keybind_counts: HashMap<&str, usize> = HashMap::new();
    for bind in &values.keybinds {
        let count = desired_keybind_counts.entry(bind.key.as_str()).or_default();
        *count += 1;
        let allowed = current_keybind_counts
            .get(bind.key.as_str())
            .copied()
            .unwrap_or(0)
            .max(1);
        if *count > allowed {
            return Err(Error::Invalid(format!(
                "duplicate keybind key `{}`",
                bind.key
            )));
        }
        let unchanged = current_keybinds
            .get(bind.key.as_str())
            .is_some_and(|binds| binds.contains(&bind));
        if !unchanged {
            check_keybind(bind)?;
        }
    }
    validate_recent_window_binds(document, values, current)?;
    check_edge_gesture(
        &values.gestures.dnd_edge_view_scroll,
        "dnd-edge-view-scroll",
    )?;
    check_edge_gesture(
        &values.gestures.dnd_edge_workspace_switch,
        "dnd-edge-workspace-switch",
    )?;
    check_number(
        values.touchpad_scroll_factor,
        0.0,
        100.0,
        "input.touchpad.scroll-factor",
    )?;
    check_number(
        values.mouse_scroll_factor,
        0.0,
        100.0,
        "input.mouse.scroll-factor",
    )?;
    check_u32(
        values.recent_windows_debounce_ms,
        65_535,
        "recent-windows.debounce-ms",
    )?;
    check_u32(
        values.recent_windows_open_delay_ms,
        65_535,
        "recent-windows.open-delay-ms",
    )?;
    check_number(
        values.recent_windows_highlight_padding,
        0.0,
        65535.0,
        "recent-windows.highlight.padding",
    )?;
    check_number(
        values.recent_windows_highlight_corner_radius,
        0.0,
        65535.0,
        "recent-windows.highlight.corner-radius",
    )?;
    check_number(
        values.recent_windows_previews_max_height,
        1.0,
        65535.0,
        "recent-windows.previews.max-height",
    )?;
    check_number(
        values.recent_windows_previews_max_scale,
        0.0,
        1.0,
        "recent-windows.previews.max-scale",
    )?;
    validate_hot_corners(&values.gestures.hot_corners, "gestures.hot-corners")?;
    if values.gestures.hot_corners_off && !values.gestures.hot_corners.is_empty() {
        return Err(Error::Invalid(
            "gestures.hot-corners cannot be both off and enabled".into(),
        ));
    }
    validate_outputs(values)?;
    validate_workspaces(values)?;
    validate_tablet(&values.input_tablet, &current.input_tablet)?;
    validate_touch(&values.input_touch, &current.input_touch)?;
    validate_animations(values)?;
    for command in [
        &values.switch_events.lid_open,
        &values.switch_events.lid_close,
        &values.switch_events.tablet_mode_on,
        &values.switch_events.tablet_mode_off,
    ]
    .into_iter()
    .flatten()
    {
        if command.is_empty() || command.len() > 64 {
            return Err(Error::Invalid("switch event needs 1..=64 arguments".into()));
        }
        for argument in command {
            check_string(argument, 4096, "switch event argument")?;
        }
    }
    Ok(())
}

fn validate_preset_sizes(sizes: Option<&[String]>, name: &str) -> Result<(), Error> {
    let Some(sizes) = sizes else {
        return Ok(());
    };
    for size in sizes {
        check_string(size, 256, name)?;
        let mut parts = size.split_whitespace();
        let kind = parts.next().unwrap_or_default();
        let value = parts.next().unwrap_or_default();
        if parts.next().is_some() {
            return Err(Error::Invalid(format!(
                "{name} entries need fixed or proportion"
            )));
        }
        match kind {
            "fixed" => {
                let value = value
                    .parse::<i32>()
                    .map_err(|_| Error::Invalid(format!("{name} fixed size must be an integer")))?;
                if value < 0 {
                    return Err(Error::Invalid(format!(
                        "{name} fixed size cannot be negative"
                    )));
                }
            }
            "proportion" => {
                let value = value
                    .parse::<f64>()
                    .map_err(|_| Error::Invalid(format!("{name} proportion needs a number")))?;
                if !value.is_finite() || value < 0.0 {
                    return Err(Error::Invalid(format!(
                        "{name} proportion must be finite and non-negative"
                    )));
                }
            }
            _ => {
                return Err(Error::Invalid(format!(
                    "{name} entries need fixed or proportion"
                )));
            }
        }
    }
    Ok(())
}

fn validate_rule_size(size: Option<&NiriRuleSize>, name: &str) -> Result<(), Error> {
    let Some(size) = size else {
        return Ok(());
    };
    if size.fixed.is_some() && size.proportion.is_some() {
        return Err(Error::Invalid(format!(
            "{name} cannot set both fixed and proportion"
        )));
    }
    if let Some(proportion) = size.proportion
        && (!proportion.is_finite() || proportion < 0.0)
    {
        return Err(Error::Invalid(format!(
            "{name} proportion must be finite and non-negative"
        )));
    }
    Ok(())
}

fn validate_hot_corners(corners: &[String], name: &str) -> Result<(), Error> {
    let mut seen = HashSet::new();
    for corner in corners {
        check_string(corner, 32, name)?;
        if !matches!(
            corner.as_str(),
            "top-left" | "top-right" | "bottom-left" | "bottom-right"
        ) {
            return Err(Error::Invalid(format!(
                "{name} contains unknown corner {corner}"
            )));
        }
        if !seen.insert(corner.as_str()) {
            return Err(Error::Invalid(format!(
                "{name} contains duplicate corner {corner}"
            )));
        }
    }
    Ok(())
}

fn validate_outputs(values: &NiriValues) -> Result<(), Error> {
    let mut names = HashSet::new();
    for output in &values.outputs {
        check_name(&output.name, 128, "output name")?;
        if !names.insert(output.name.as_str()) {
            return Err(Error::Invalid(format!(
                "duplicate output name {}",
                output.name
            )));
        }
        check_optional_string(output.mode.as_deref(), 128, "output.mode")?;
        check_optional_string(output.transform.as_deref(), 32, "output.transform")?;
        check_number(output.scale, 0.0, 10.0, "output.scale")?;
        check_optional_string(
            output.background_color.as_deref(),
            128,
            "output.background-color",
        )?;
        check_optional_string(
            output.backdrop_color.as_deref(),
            128,
            "output.backdrop-color",
        )?;
        if let Some(hot) = &output.hot_corners {
            validate_hot_corners(&hot.corners, "output.hot-corners")?;
            if hot.off && !hot.corners.is_empty() {
                return Err(Error::Invalid(
                    "output.hot-corners cannot be both off and enabled".into(),
                ));
            }
        }
        if let Some(tokens) = &output.modeline {
            validate_modeline(tokens)?;
        }
    }
    Ok(())
}

fn validate_modeline(tokens: &[String]) -> Result<(), Error> {
    if tokens.len() != 11 {
        return Err(Error::Invalid("output modeline needs 11 arguments".into()));
    }
    let clock = tokens[0]
        .parse::<f64>()
        .map_err(|_| Error::Invalid("output modeline clock must be a number".into()))?;
    if !clock.is_finite() || clock <= 0.0 {
        return Err(Error::Invalid(
            "output modeline clock must be finite and positive".into(),
        ));
    }
    let mut dimensions = [1u16; 8];
    for (index, token) in tokens[1..=8].iter().enumerate() {
        let value = token
            .parse::<u16>()
            .map_err(|_| Error::Invalid("output modeline dimensions must be integers".into()))?;
        if value == 0 {
            return Err(Error::Invalid(
                "output modeline dimensions must be positive".into(),
            ));
        }
        dimensions[index] = value;
    }
    let [
        hdisplay,
        hsync_start,
        hsync_end,
        htotal,
        vdisplay,
        vsync_start,
        vsync_end,
        vtotal,
    ] = dimensions;
    if !(hdisplay < hsync_start && hsync_start < hsync_end && hsync_end < htotal) {
        return Err(Error::Invalid(
            "output modeline horizontal timings must satisfy hdisplay < hsync-start < hsync-end < htotal"
                .into(),
        ));
    }
    if !(vdisplay < vsync_start && vsync_start < vsync_end && vsync_end < vtotal) {
        return Err(Error::Invalid(
            "output modeline vertical timings must satisfy vdisplay < vsync-start < vsync-end < vtotal"
                .into(),
        ));
    }
    if !matches!(tokens[9].as_str(), "+hsync" | "-hsync") {
        return Err(Error::Invalid(
            "output modeline horizontal sync must be +hsync or -hsync".into(),
        ));
    }
    if !matches!(tokens[10].as_str(), "+vsync" | "-vsync") {
        return Err(Error::Invalid(
            "output modeline vertical sync must be +vsync or -vsync".into(),
        ));
    }
    Ok(())
}

fn validate_workspaces(values: &NiriValues) -> Result<(), Error> {
    let mut names = HashSet::new();
    for workspace in &values.workspaces {
        check_name(&workspace.name, 128, "workspace name")?;
        if !names.insert(workspace.name.as_str()) {
            return Err(Error::Invalid(format!(
                "duplicate workspace name {}",
                workspace.name
            )));
        }
        check_optional_string(
            workspace.open_on_output.as_deref(),
            128,
            "workspace.open-on-output",
        )?;
    }
    Ok(())
}

fn validate_tablet(tablet: &NiriTablet, current: &NiriTablet) -> Result<(), Error> {
    check_optional_string(
        tablet.map_to_output.as_deref(),
        128,
        "input.tablet.map-to-output",
    )?;
    if tablet.calibration_matrix != current.calibration_matrix {
        validate_matrix(
            tablet.calibration_matrix.as_deref(),
            "input.tablet.calibration-matrix",
        )?;
    }
    Ok(())
}

fn validate_touch(touch: &NiriTouch, current: &NiriTouch) -> Result<(), Error> {
    check_optional_string(
        touch.map_to_output.as_deref(),
        128,
        "input.touch.map-to-output",
    )?;
    if touch.calibration_matrix != current.calibration_matrix {
        validate_matrix(
            touch.calibration_matrix.as_deref(),
            "input.touch.calibration-matrix",
        )?;
    }
    Ok(())
}

fn validate_matrix(matrix: Option<&[f64]>, name: &str) -> Result<(), Error> {
    if let Some(matrix) = matrix {
        super::validate_calibration_matrix(matrix)
            .map_err(|message| Error::Invalid(format!("{name}: {message}")))?;
    }
    Ok(())
}

fn validate_animations(values: &NiriValues) -> Result<(), Error> {
    for (name, animation, allow_custom_shader) in [
        (
            "workspace-switch",
            &values.animations_workspace_switch,
            false,
        ),
        (
            "horizontal-view-movement",
            &values.animations_horizontal_view_movement,
            false,
        ),
        ("window-movement", &values.animations_window_movement, false),
        ("window-resize", &values.animations_window_resize, true),
        (
            "config-notification-open-close",
            &values.animations_config_notification_open_close,
            false,
        ),
        (
            "exit-confirmation-open-close",
            &values.animations_exit_confirmation_open_close,
            false,
        ),
        (
            "screenshot-ui-open",
            &values.animations_screenshot_ui_open,
            false,
        ),
        (
            "overview-open-close",
            &values.animations_overview_open_close,
            false,
        ),
        (
            "recent-windows-close",
            &values.animations_recent_windows_close,
            false,
        ),
    ] {
        validate_animation_group(name, animation, allow_custom_shader)?;
    }
    let window_open = NiriAnimation {
        off: values.animations_window_open_off,
        duration_ms: values.animations_window_open_ms,
        curve: values.animations_window_open_curve.clone(),
        spring: values.animations_window_open_spring.clone(),
        custom_shader: values.animations_window_open_custom_shader.clone(),
    };
    validate_animation_group("window-open", &window_open, true)?;
    let window_close = NiriAnimation {
        off: values.animations_window_close_off,
        duration_ms: values.animations_window_close_ms,
        curve: values.animations_window_close_curve.clone(),
        spring: values.animations_window_close_spring.clone(),
        custom_shader: values.animations_window_close_custom_shader.clone(),
    };
    validate_animation_group("window-close", &window_close, true)?;
    Ok(())
}

fn validate_animation_group(
    name: &str,
    animation: &NiriAnimation,
    allow_custom_shader: bool,
) -> Result<(), Error> {
    if animation.spring.is_some() && (animation.duration_ms.is_some() || animation.curve.is_some())
    {
        return Err(Error::Invalid(format!(
            "animation {name} cannot mix spring and easing parameters"
        )));
    }
    if let Some(curve) = &animation.curve {
        super::validate_curve(curve, &format!("animation {name}")).map_err(Error::Invalid)?;
    }
    if let Some(spring) = &animation.spring {
        validate_spring(spring, &format!("animation {name}.spring"))?;
    }
    if let Some(shader) = &animation.custom_shader {
        if !allow_custom_shader {
            return Err(Error::Invalid(format!(
                "animation {name} does not support custom-shader"
            )));
        }
        check_string(shader, 4096, &format!("animation {name}.custom-shader"))?;
    }
    Ok(())
}

fn validate_spring(spring: &NiriSpring, name: &str) -> Result<(), Error> {
    let damping = spring
        .damping_ratio
        .ok_or_else(|| Error::Invalid(format!("{name}.damping-ratio is required")))?;
    if !damping.is_finite() || !(0.1..=10.0).contains(&damping) {
        return Err(Error::Invalid(format!(
            "{name}.damping-ratio must be between 0.1 and 10"
        )));
    }
    let stiffness = spring
        .stiffness
        .ok_or_else(|| Error::Invalid(format!("{name}.stiffness is required")))?;
    if stiffness < 1 {
        return Err(Error::Invalid(format!("{name}.stiffness must be >= 1")));
    }
    let epsilon = spring
        .epsilon
        .ok_or_else(|| Error::Invalid(format!("{name}.epsilon is required")))?;
    if !epsilon.is_finite() || !(0.00001..=0.1).contains(&epsilon) {
        return Err(Error::Invalid(format!(
            "{name}.epsilon must be between 0.00001 and 0.1"
        )));
    }
    Ok(())
}

fn check_unmodeled_gradient(
    name: &str,
    current: Option<&NiriGradient>,
    exists: bool,
) -> Result<(), Error> {
    if current.is_none() && exists {
        return Err(Error::Invalid(format!(
            "{name} is an unmodeled gradient; remove it manually before editing"
        )));
    }
    Ok(())
}

fn rule_gradient_node_exists(node: &KdlNode, group: &str, key: &str) -> bool {
    node.children()
        .and_then(|children| children.get(group))
        .and_then(|group| group.children())
        .is_some_and(|children| children.get(key).is_some())
}

fn validate_gradients(
    document: &KdlDocument,
    values: &NiriValues,
    current: &NiriValues,
) -> Result<(), Error> {
    let (pairs, _, _) =
        pair_window_rule_nodes(document, &current.window_rules, &values.window_rules);
    for (index, rule) in values.window_rules.iter().enumerate() {
        let pair = pairs.get(index).copied().flatten();
        let current_rule = pair.map(|(current_index, _)| &current.window_rules[current_index]);
        let node = pair.map(|(_, node_index)| &document.nodes()[node_index]);
        for (name, current_gradient, desired_gradient, group, key) in [
            (
                "border.active-gradient",
                current_rule.and_then(|rule| rule.border_active_gradient.as_ref()),
                rule.border_active_gradient.as_ref(),
                "border",
                "active-gradient",
            ),
            (
                "border.inactive-gradient",
                current_rule.and_then(|rule| rule.border_inactive_gradient.as_ref()),
                rule.border_inactive_gradient.as_ref(),
                "border",
                "inactive-gradient",
            ),
            (
                "border.urgent-gradient",
                current_rule.and_then(|rule| rule.border_urgent_gradient.as_ref()),
                rule.border_urgent_gradient.as_ref(),
                "border",
                "urgent-gradient",
            ),
            (
                "focus-ring.active-gradient",
                current_rule.and_then(|rule| rule.focus_ring_active_gradient.as_ref()),
                rule.focus_ring_active_gradient.as_ref(),
                "focus-ring",
                "active-gradient",
            ),
            (
                "focus-ring.inactive-gradient",
                current_rule.and_then(|rule| rule.focus_ring_inactive_gradient.as_ref()),
                rule.focus_ring_inactive_gradient.as_ref(),
                "focus-ring",
                "inactive-gradient",
            ),
            (
                "focus-ring.urgent-gradient",
                current_rule.and_then(|rule| rule.focus_ring_urgent_gradient.as_ref()),
                rule.focus_ring_urgent_gradient.as_ref(),
                "focus-ring",
                "urgent-gradient",
            ),
        ] {
            if let Some(gradient) = desired_gradient {
                let full_name = format!("window-rule[{index}].{name}");
                super::validate_gradient(gradient, &full_name).map_err(Error::Invalid)?;
                let exists = node.is_some_and(|node| rule_gradient_node_exists(node, group, key));
                check_unmodeled_gradient(&full_name, current_gradient, exists)?;
            }
        }
        let current_tab = current_rule.and_then(|rule| rule.tab_indicator.as_ref());
        if let Some(tab) = &rule.tab_indicator {
            for (name, current_gradient, desired_gradient) in [
                (
                    "active-gradient",
                    current_tab.and_then(|tab| tab.active_gradient.as_ref()),
                    tab.active_gradient.as_ref(),
                ),
                (
                    "inactive-gradient",
                    current_tab.and_then(|tab| tab.inactive_gradient.as_ref()),
                    tab.inactive_gradient.as_ref(),
                ),
                (
                    "urgent-gradient",
                    current_tab.and_then(|tab| tab.urgent_gradient.as_ref()),
                    tab.urgent_gradient.as_ref(),
                ),
            ] {
                if let Some(gradient) = desired_gradient {
                    let full_name = format!("window-rule[{index}].tab-indicator.{name}");
                    super::validate_gradient(gradient, &full_name).map_err(Error::Invalid)?;
                    let exists = node
                        .is_some_and(|node| rule_gradient_node_exists(node, "tab-indicator", name));
                    check_unmodeled_gradient(&full_name, current_gradient, exists)?;
                }
            }
        }
    }
    Ok(())
}

fn validate_output_mode(output: &NiriOutput) -> Result<(), Error> {
    let custom = output.mode_is_custom();
    let Some(mode) = output.mode.as_deref() else {
        if custom {
            return Err(Error::Invalid(
                "output custom mode requires a mode with refresh rate".into(),
            ));
        }
        return Ok(());
    };
    let Some((width, rest)) = mode.split_once('x') else {
        return Err(Error::Invalid("output.mode needs WxH syntax".into()));
    };
    let (height, refresh) = match rest.split_once('@') {
        Some((height, refresh)) => (height, Some(refresh)),
        None => (rest, None),
    };
    width
        .parse::<u16>()
        .map_err(|_| Error::Invalid("output.mode width is invalid".into()))?;
    height
        .parse::<u16>()
        .map_err(|_| Error::Invalid("output.mode height is invalid".into()))?;
    let refresh = refresh
        .map(|value| {
            value
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| Error::Invalid("output.mode refresh rate is invalid".into()))
        })
        .transpose()?;
    if custom {
        let Some(refresh) = refresh else {
            return Err(Error::Invalid(
                "output custom mode requires a refresh rate".into(),
            ));
        };
        if refresh <= 0.0 {
            return Err(Error::Invalid(
                "output custom mode refresh rate must be > 0".into(),
            ));
        }
    }
    Ok(())
}

fn check_safe_identifier(value: &str, max: usize, name: &str) -> Result<(), Error> {
    check_name(value, max, name)?;
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return Err(Error::Invalid(format!("{name} cannot be empty")));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !characters
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return Err(Error::Invalid(format!(
            "{name} must be a safe KDL identifier"
        )));
    }
    Ok(())
}

fn check_keybind(bind: &NiriKeybind) -> Result<(), Error> {
    if bind.key.is_empty() || bind.key.len() > 128 {
        return Err(Error::Invalid("invalid key combination".into()));
    }
    let mut characters = bind.key.chars();
    let Some(first) = characters.next() else {
        return Err(Error::Invalid("invalid key combination".into()));
    };
    let valid = (first.is_ascii_alphanumeric() || first == '_')
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '_' | ':')
        })
        && kdl::KdlIdentifier::parse(&bind.key).is_ok();
    if !valid {
        return Err(Error::Invalid("invalid key combination".into()));
    }
    if bind.actions.is_empty() {
        return Err(Error::Invalid("keybind needs at least one action".into()));
    }
    for action in &bind.actions {
        check_action(action)?;
    }
    Ok(())
}

fn validate_recent_window_binds(
    document: &KdlDocument,
    values: &NiriValues,
    current: &NiriValues,
) -> Result<(), Error> {
    let Some(binds) = &values.recent_windows_binds else {
        return Ok(());
    };
    if current.recent_windows_binds.is_none()
        && document
            .get("recent-windows")
            .and_then(|node| node.children())
            .and_then(|children| children.get("binds"))
            .is_some()
    {
        return Err(Error::Invalid(
            "recent-windows binds uses an unmanaged form; remove it manually first".into(),
        ));
    }
    let current_binds = current.recent_windows_binds.as_deref().unwrap_or_default();
    let mut current_counts: HashMap<String, usize> = HashMap::new();
    for bind in current_binds {
        if let Ok(identity) = bind.key_identity() {
            *current_counts.entry(identity).or_default() += 1;
        }
    }
    let unmanaged_keys: HashSet<String> = document
        .get("recent-windows")
        .and_then(|node| node.children())
        .and_then(|children| children.get("binds"))
        .and_then(|node| node.children())
        .map(|children| {
            children
                .nodes()
                .iter()
                .filter(|node| recent_window_bind_from_node(node).is_none())
                .filter_map(|node| recent_window_key_identity(node.name().value()).ok())
                .collect()
        })
        .unwrap_or_default();
    let mut desired_counts: HashMap<String, usize> = HashMap::new();
    for bind in binds {
        bind.validate().map_err(Error::Invalid)?;
        if kdl::KdlIdentifier::parse(&bind.key).is_err() {
            return Err(Error::Invalid(
                "recent-windows bind key is not a valid KDL identifier".into(),
            ));
        }
        let identity = bind.key_identity().map_err(Error::Invalid)?;
        if unmanaged_keys.contains(&identity)
            && current_counts.get(&identity).copied().unwrap_or(0) == 0
        {
            return Err(Error::Invalid(format!(
                "duplicate recent-windows bind key `{}`",
                bind.key
            )));
        }
        let count = desired_counts.entry(identity.clone()).or_default();
        *count += 1;
        let allowed = current_counts.get(&identity).copied().unwrap_or(0).max(1);
        if *count > allowed {
            return Err(Error::Invalid(format!(
                "duplicate recent-windows bind key `{}`",
                bind.key
            )));
        }
    }
    Ok(())
}

fn check_action(action: &NiriBindAction) -> Result<(), Error> {
    check_safe_identifier(&action.name, 128, "bind action")?;
    if action.args.len() > 64 {
        return Err(Error::Invalid("too many bind action arguments".into()));
    }
    for argument in &action.args {
        match argument {
            NiriBindArg::String(value) => check_string(value, 4096, "bind action argument")?,
            NiriBindArg::Float(value) if !value.is_finite() => {
                return Err(Error::Invalid("bind action argument must be finite".into()));
            }
            NiriBindArg::Bool(_)
            | NiriBindArg::Integer(_)
            | NiriBindArg::Float(_)
            | NiriBindArg::Null => {}
        }
    }
    Ok(())
}

fn check_edge_gesture(gesture: &NiriEdgeGesture, name: &str) -> Result<(), Error> {
    check_number(gesture.trigger_width, 0.0, 65535.0, name)?;
    check_number(gesture.trigger_height, 0.0, 65535.0, name)?;
    check_u32(gesture.delay_ms, u32::from(u16::MAX), name)?;
    check_number(gesture.max_speed, 0.0, 1_000_000.0, name)
}

fn check_name(value: &str, max: usize, name: &str) -> Result<(), Error> {
    check_string(value, max, name)?;
    if value.is_empty() {
        return Err(Error::Invalid(format!("{name} cannot be empty")));
    }
    Ok(())
}

fn check_string(value: &str, max: usize, name: &str) -> Result<(), Error> {
    if value.len() > max {
        return Err(Error::Invalid(format!("{name} is too long")));
    }
    if value.chars().any(char::is_control) {
        return Err(Error::Invalid(format!(
            "{name} contains control characters"
        )));
    }
    Ok(())
}

fn check_optional_string(value: Option<&str>, max: usize, name: &str) -> Result<(), Error> {
    if let Some(value) = value {
        check_string(value, max, name)?;
    }
    Ok(())
}

fn check_u32(value: Option<u32>, max: u32, name: &str) -> Result<(), Error> {
    if let Some(value) = value
        && value > max
    {
        return Err(Error::Invalid(format!("{name} is out of range")));
    }
    Ok(())
}

fn validate_rule_match(matched: &NiriRuleMatch, layer: bool) -> Result<(), Error> {
    for (value, name) in [
        (matched.app_id.as_deref(), "rule match app-id"),
        (matched.title.as_deref(), "rule match title"),
        (matched.namespace.as_deref(), "rule match namespace"),
    ] {
        if let Some(value) = value {
            check_string(value, 4096, name)?;
            if value.is_empty() {
                return Err(Error::Invalid(format!("{name} cannot be empty")));
            }
        }
    }
    let has_any = matched.app_id.is_some()
        || matched.title.is_some()
        || matched.namespace.is_some()
        || matched.is_active.is_some()
        || matched.is_urgent.is_some()
        || matched.is_focused.is_some()
        || matched.is_active_in_column.is_some()
        || matched.is_window_cast_target.is_some()
        || matched.is_floating.is_some()
        || matched.at_startup.is_some();
    if !has_any {
        return Err(Error::Invalid(
            "rule match/exclude has no predicates".to_owned(),
        ));
    }
    if layer {
        if matched.app_id.is_some()
            || matched.title.is_some()
            || matched.is_active.is_some()
            || matched.is_urgent.is_some()
            || matched.is_focused.is_some()
            || matched.is_active_in_column.is_some()
            || matched.is_window_cast_target.is_some()
            || matched.is_floating.is_some()
        {
            return Err(Error::Invalid(
                "layer rule match contains window-only predicates".to_owned(),
            ));
        }
    } else if matched.namespace.is_some() {
        return Err(Error::Invalid(
            "window rule match contains a layer-only predicate".to_owned(),
        ));
    }
    Ok(())
}

fn validate_rule_belonging_identity(window: bool, identity: &NiriRuleMatch) -> Result<(), Error> {
    if window {
        if identity.app_id.is_none() && identity.title.is_none() {
            return Err(Error::Invalid(
                "window-rule match needs app-id or title".to_owned(),
            ));
        }
    } else if identity.namespace.is_none() {
        return Err(Error::Invalid(
            "layer-rule match needs namespace".to_owned(),
        ));
    }
    validate_rule_match(identity, !window)
}

fn validate_shadow(shadow: &NiriRuleShadow, name: &str) -> Result<(), Error> {
    check_exclusive(shadow.off, shadow.on, name)?;
    if let Some(offset) = &shadow.offset {
        check_number(offset.x, -65535.0, 65535.0, &format!("{name}.offset.x"))?;
        check_number(offset.y, -65535.0, 65535.0, &format!("{name}.offset.y"))?;
    }
    check_number(shadow.softness, 0.0, 1024.0, &format!("{name}.softness"))?;
    check_number(shadow.spread, -1024.0, 1024.0, &format!("{name}.spread"))?;
    check_optional_string(shadow.color.as_deref(), 128, &format!("{name}.color"))?;
    Ok(())
}

fn validate_rules(values: &NiriValues, current: &NiriValues) -> Result<(), Error> {
    let current_window_keys = count_keys(current.window_rules.iter().map(window_rule_key));
    let current_layer_keys = count_keys(current.layer_rules.iter().map(layer_rule_key));
    let mut window_keys = HashMap::new();
    for rule in &values.window_rules {
        *window_keys.entry(window_rule_key(rule)).or_insert(0) += 1;
        let identity = NiriRuleMatch {
            app_id: rule.app_id.clone(),
            title: rule.title.clone(),
            is_active: rule.is_active,
            is_focused: rule.is_focused,
            is_active_in_column: rule.is_active_in_column,
            is_floating: rule.is_floating,
            is_window_cast_target: rule.is_window_cast_target,
            is_urgent: rule.is_urgent,
            at_startup: rule.at_startup,
            ..NiriRuleMatch::default()
        };
        validate_rule_belonging_identity(true, &identity)?;
        for exclude in &rule.excludes {
            validate_rule_match(exclude, false)?;
        }
        check_optional_string(rule.open_on_output.as_deref(), 128, "rule.open-on-output")?;
        check_optional_string(
            rule.open_on_workspace.as_deref(),
            128,
            "rule.open-on-workspace",
        )?;
        check_optional_string(
            rule.default_column_display.as_deref(),
            32,
            "rule.default-column-display",
        )?;
        check_optional_string(rule.block_out_from.as_deref(), 32, "rule.block-out-from")?;
        check_u32(rule.min_width, 65535, "rule.min-width")?;
        check_u32(rule.min_height, 65535, "rule.min-height")?;
        check_u32(rule.max_width, 65535, "rule.max-width")?;
        check_u32(rule.max_height, 65535, "rule.max-height")?;
        check_number(rule.border_width, 0.0, 65535.0, "rule.border.width")?;
        check_optional_string(
            rule.border_active_color.as_deref(),
            128,
            "rule.border.active-color",
        )?;
        check_optional_string(
            rule.border_inactive_color.as_deref(),
            128,
            "rule.border.inactive-color",
        )?;
        check_optional_string(
            rule.border_urgent_color.as_deref(),
            128,
            "rule.border.urgent-color",
        )?;
        check_number(rule.focus_ring_width, 0.0, 65535.0, "rule.focus-ring.width")?;
        check_optional_string(
            rule.focus_ring_active_color.as_deref(),
            128,
            "rule.focus-ring.active-color",
        )?;
        check_optional_string(
            rule.focus_ring_inactive_color.as_deref(),
            128,
            "rule.focus-ring.inactive-color",
        )?;
        check_optional_string(
            rule.focus_ring_urgent_color.as_deref(),
            128,
            "rule.focus-ring.urgent-color",
        )?;
        if let Some(tab) = &rule.tab_indicator {
            check_optional_string(tab.active_color.as_deref(), 128, "rule.tab.active-color")?;
            check_optional_string(
                tab.inactive_color.as_deref(),
                128,
                "rule.tab.inactive-color",
            )?;
            check_optional_string(tab.urgent_color.as_deref(), 128, "rule.tab.urgent-color")?;
        }
        validate_rule_size(
            rule.default_column_width.as_ref(),
            "rule.default-column-width",
        )?;
        validate_rule_size(
            rule.default_window_height.as_ref(),
            "rule.default-window-height",
        )?;
        if let Some(position) = &rule.default_floating_position {
            validate_floating_position(position)?;
        }
        check_number(
            rule.geometry_corner_radius,
            0.0,
            65535.0,
            "rule.geometry-corner-radius",
        )?;
        check_number(rule.opacity, 0.0, 1.0, "rule.opacity")?;
        check_number(rule.scroll_factor, 0.0, 100.0, "rule.scroll-factor")?;
        if let Some(shadow) = &rule.shadow {
            validate_shadow(shadow, "rule.shadow")?;
        }
    }
    for (key, count) in window_keys {
        if count > 1 && count > current_window_keys.get(&key).copied().unwrap_or(0) {
            return Err(Error::Invalid(
                "duplicate window-rule match identity".to_owned(),
            ));
        }
    }

    let mut layer_keys = HashMap::new();
    for rule in &values.layer_rules {
        *layer_keys.entry(layer_rule_key(rule)).or_insert(0) += 1;
        let identity = NiriRuleMatch {
            namespace: rule.namespace.clone(),
            at_startup: rule.at_startup,
            ..NiriRuleMatch::default()
        };
        validate_rule_belonging_identity(false, &identity)?;
        for exclude in &rule.excludes {
            validate_rule_match(exclude, true)?;
        }
        check_optional_string(
            rule.block_out_from.as_deref(),
            32,
            "layer-rule.block-out-from",
        )?;
        check_number(rule.opacity, 0.0, 1.0, "layer rule opacity")?;
        check_number(
            rule.geometry_corner_radius,
            0.0,
            65535.0,
            "layer rule corner radius",
        )?;
        if let Some(shadow) = &rule.shadow {
            validate_shadow(shadow, "layer-rule.shadow")?;
        }
    }
    for (key, count) in layer_keys {
        if count > 1 && count > current_layer_keys.get(&key).copied().unwrap_or(0) {
            return Err(Error::Invalid(
                "duplicate layer-rule match identity".to_owned(),
            ));
        }
    }
    Ok(())
}

fn count_keys(keys: impl Iterator<Item = String>) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for key in keys {
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

fn validate_floating_position(position: &NiriFloatingPosition) -> Result<(), Error> {
    if position.x.is_none() || position.y.is_none() {
        return Err(Error::Invalid(
            "default-floating-position needs both x and y".to_owned(),
        ));
    }
    check_number(position.x, -65535.0, 65535.0, "default-floating-position.x")?;
    check_number(position.y, -65535.0, 65535.0, "default-floating-position.y")?;
    if let Some(relative_to) = position.relative_to.as_deref() {
        check_string(relative_to, 32, "default-floating-position.relative-to")?;
        if !matches!(
            relative_to,
            "top-left"
                | "top-right"
                | "bottom-left"
                | "bottom-right"
                | "top"
                | "bottom"
                | "left"
                | "right"
        ) {
            return Err(Error::Invalid(
                "default-floating-position.relative-to is invalid".to_owned(),
            ));
        }
    }
    Ok(())
}

fn check_exclusive(off: Option<bool>, on: Option<bool>, name: &str) -> Result<(), Error> {
    if off == Some(true) && on == Some(true) {
        return Err(Error::Invalid(format!("{name} cannot be both off and on")));
    }
    Ok(())
}

fn validate_exclusivity(values: &NiriValues) -> Result<(), Error> {
    check_exclusive(values.animations_on, values.animations_off, "animations")?;
    check_exclusive(
        values.xwayland_satellite_off,
        values.xwayland_satellite_on,
        "xwayland-satellite",
    )?;
    check_exclusive(
        values.recent_windows_off,
        values.recent_windows_on,
        "recent-windows",
    )?;
    if let Some(shadow) = &values.overview_workspace_shadow {
        validate_shadow(shadow, "overview.workspace-shadow")?;
    }
    Ok(())
}

fn validate_strings(values: &NiriValues) -> Result<(), Error> {
    for (value, max, name) in [
        (
            values.touchpad_click_method.as_deref(),
            32,
            "input.touchpad.click-method",
        ),
        (
            values.touchpad_scroll_method.as_deref(),
            32,
            "input.touchpad.scroll-method",
        ),
        (
            values.touchpad_tap_button_map.as_deref(),
            32,
            "input.touchpad.tap-button-map",
        ),
        (
            values.mouse_scroll_method.as_deref(),
            32,
            "input.mouse.scroll-method",
        ),
        (
            values
                .input_focus_follows_mouse_max_scroll_amount
                .as_deref(),
            32,
            "input.focus-follows-mouse.max-scroll-amount",
        ),
        (
            values.input_warp_mouse_to_focus_mode.as_deref(),
            32,
            "input.warp-mouse-to-focus.mode",
        ),
        (
            values.keyboard_layout.as_deref(),
            256,
            "input.keyboard.xkb.layout",
        ),
        (
            values.keyboard_xkb_rules.as_deref(),
            256,
            "input.keyboard.xkb.rules",
        ),
        (
            values.keyboard_xkb_model.as_deref(),
            256,
            "input.keyboard.xkb.model",
        ),
        (
            values.keyboard_xkb_variant.as_deref(),
            256,
            "input.keyboard.xkb.variant",
        ),
        (
            values.keyboard_xkb_options.as_deref(),
            4096,
            "input.keyboard.xkb.options",
        ),
        (
            values.keyboard_xkb_file.as_deref(),
            4096,
            "input.keyboard.xkb.file",
        ),
        (values.cursor_theme.as_deref(), 256, "cursor.theme"),
        (values.screenshot_path.as_deref(), 4096, "screenshot-path"),
        (
            values.overview_backdrop_color.as_deref(),
            128,
            "overview.backdrop-color",
        ),
        (
            values.xwayland_satellite_path.as_deref(),
            4096,
            "xwayland-satellite.path",
        ),
        (
            values.recent_windows_highlight_active_color.as_deref(),
            128,
            "recent-windows.highlight.active-color",
        ),
        (
            values.recent_windows_highlight_urgent_color.as_deref(),
            128,
            "recent-windows.highlight.urgent-color",
        ),
        (values.input_mod_key.as_deref(), 32, "input.mod-key"),
        (
            values.input_mod_key_nested.as_deref(),
            32,
            "input.mod-key-nested",
        ),
        (
            values.debug.preview_render.as_deref(),
            32,
            "debug.preview-render",
        ),
        (
            values.debug.render_drm_device.as_deref(),
            4096,
            "debug.render-drm-device",
        ),
    ] {
        check_optional_string(value, max, name)?;
    }
    for item in &values.debug.ignored_drm_devices {
        check_string(item, 4096, "debug.ignore-drm-device")?;
    }
    for variable in &values.environment {
        check_name(&variable.name, 128, "environment name")?;
        check_string(&variable.value, 4096, "environment value")?;
    }
    for keybind in &values.keybinds {
        check_keybind(keybind)?;
    }
    check_edge_gesture(
        &values.gestures.dnd_edge_view_scroll,
        "dnd-edge-view-scroll",
    )?;
    check_edge_gesture(
        &values.gestures.dnd_edge_workspace_switch,
        "dnd-edge-workspace-switch",
    )?;
    Ok(())
}

fn check_number(value: Option<f64>, min: f64, max: f64, name: &str) -> Result<(), Error> {
    if let Some(value) = value
        && (!value.is_finite() || value < min || value > max)
    {
        return Err(Error::Invalid(format!("{name} is out of range")));
    }
    Ok(())
}

fn apply_pointer(
    document: &mut KdlDocument,
    device: &str,
    current: &NiriTrackpoint,
    desired: &NiriTrackpoint,
    full_state: bool,
) {
    for (desired_value, current_value, field) in [
        (desired.off, current.off, "off"),
        (
            desired.natural_scroll,
            current.natural_scroll,
            "natural-scroll",
        ),
        (
            desired.scroll_button_lock,
            current.scroll_button_lock,
            "scroll-button-lock",
        ),
        (desired.left_handed, current.left_handed, "left-handed"),
        (
            desired.middle_emulation,
            current.middle_emulation,
            "middle-emulation",
        ),
    ] {
        apply_flag_scalar(
            document,
            &["input", device, field],
            desired_value,
            current_value,
            full_state,
        );
    }
    apply_number_scalar(
        document,
        &["input", device, "accel-speed"],
        desired.accel_speed,
        current.accel_speed,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", device, "accel-profile"],
        desired.accel_profile.as_deref(),
        current.accel_profile.as_deref(),
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", device, "scroll-method"],
        desired.scroll_method.as_deref(),
        current.scroll_method.as_deref(),
        full_state,
    );
    apply_integer_scalar(
        document,
        &["input", device, "scroll-button"],
        desired.scroll_button,
        current.scroll_button,
        full_state,
    );
}

fn apply_tablet(
    document: &mut KdlDocument,
    current: &NiriTablet,
    desired: &NiriTablet,
    full_state: bool,
) {
    apply_flag_scalar(
        document,
        &["input", "tablet", "off"],
        desired.off,
        current.off,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "tablet", "map-to-output"],
        desired.map_to_output.as_deref(),
        current.map_to_output.as_deref(),
        full_state,
    );
    apply_flag_scalar(
        document,
        &["input", "tablet", "left-handed"],
        desired.left_handed,
        current.left_handed,
        full_state,
    );
    if scalar_changed_ref(
        desired.calibration_matrix.as_deref(),
        current.calibration_matrix.as_deref(),
        full_state,
    ) {
        set_calibration_matrix(
            document,
            &["input", "tablet", "calibration-matrix"],
            desired.calibration_matrix.as_deref(),
        );
    }
}

fn set_calibration_matrix(document: &mut KdlDocument, path: &[&str], matrix: Option<&[f64]>) {
    match matrix {
        Some(matrix) => {
            let node = ensure_path(document, path);
            node.entries_mut().clear();
            for value in matrix {
                push_arg(node, KdlValue::Float(*value));
            }
        }
        None => remove_path(document, path),
    }
}

fn apply_touch(
    document: &mut KdlDocument,
    current: &NiriTouch,
    desired: &NiriTouch,
    full_state: bool,
) {
    apply_flag_scalar(
        document,
        &["input", "touch", "off"],
        desired.off,
        current.off,
        full_state,
    );
    apply_string_scalar(
        document,
        &["input", "touch", "map-to-output"],
        desired.map_to_output.as_deref(),
        current.map_to_output.as_deref(),
        full_state,
    );
    if scalar_changed_ref(
        desired.calibration_matrix.as_deref(),
        current.calibration_matrix.as_deref(),
        full_state,
    ) {
        set_calibration_matrix(
            document,
            &["input", "touch", "calibration-matrix"],
            desired.calibration_matrix.as_deref(),
        );
    }
}

fn apply_workspaces(
    document: &mut KdlDocument,
    current: &[NiriWorkspace],
    desired: &[NiriWorkspace],
) {
    let names: HashSet<&str> = desired.iter().map(|item| item.name.as_str()).collect();
    document.nodes_mut().retain(|node| {
        if node.name().value() != "workspace" {
            return true;
        }
        positional_string(node).is_none_or(|name| names.contains(name.as_str()))
    });
    let mut current_by_name: HashMap<&str, &NiriWorkspace> = HashMap::new();
    for item in current {
        current_by_name.entry(item.name.as_str()).or_insert(item);
    }
    for workspace in desired {
        let previous = current_by_name.get(workspace.name.as_str()).copied();
        let node = ensure_workspace(document, &workspace.name);
        if previous.is_none_or(|item| item.open_on_output != workspace.open_on_output) {
            match &workspace.open_on_output {
                Some(output) => set_child_string(node, "open-on-output", output),
                None => remove_child(node, "open-on-output"),
            }
        }
        if previous.map_or(workspace.layout.is_some(), |item| {
            item.layout != workspace.layout
        }) {
            apply_layout_override_node(
                node,
                previous.and_then(|item| item.layout.as_ref()),
                workspace.layout.as_ref(),
            );
        }
    }
    let desired_names: Vec<String> = desired.iter().map(|item| item.name.clone()).collect();
    reorder_nodes_by_keys(
        document,
        |node| {
            (node.name().value() == "workspace")
                .then(|| positional_string(node))
                .flatten()
        },
        &desired_names,
    );
}

fn ensure_workspace<'a>(document: &'a mut KdlDocument, name: &str) -> &'a mut KdlNode {
    let index = document.nodes().iter().position(|node| {
        node.name().value() == "workspace" && positional_string(node).as_deref() == Some(name)
    });
    if let Some(index) = index {
        return &mut document.nodes_mut()[index];
    }
    let mut node = new_node("workspace");
    node.entries_mut().push(quoted_arg(name));
    document.nodes_mut().push(node);
    let index = document.nodes().len() - 1;
    &mut document.nodes_mut()[index]
}

#[derive(Default, Clone, PartialEq, Eq)]
struct RuleMatchParts {
    app_id: Option<String>,
    title: Option<String>,
    namespace: Option<String>,
    is_active: Option<bool>,
    is_focused: Option<bool>,
    is_active_in_column: Option<bool>,
    is_floating: Option<bool>,
    is_window_cast_target: Option<bool>,
    is_urgent: Option<bool>,
    at_startup: Option<bool>,
}

fn single_match_node(node: &KdlNode) -> Option<&KdlNode> {
    let mut matches = node
        .children()?
        .nodes()
        .iter()
        .filter(|child| child.name().value() == "match");
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

impl RuleMatchParts {
    fn from_rule(rule: &NiriWindowRule) -> Self {
        Self {
            app_id: rule.app_id.clone(),
            title: rule.title.clone(),
            namespace: None,
            is_active: rule.is_active,
            is_focused: rule.is_focused,
            is_active_in_column: rule.is_active_in_column,
            is_floating: rule.is_floating,
            is_window_cast_target: rule.is_window_cast_target,
            is_urgent: rule.is_urgent,
            at_startup: rule.at_startup,
        }
    }

    fn from_layer(rule: &NiriLayerRule) -> Self {
        Self {
            namespace: rule.namespace.clone(),
            at_startup: rule.at_startup,
            ..Self::default()
        }
    }

    fn from_match_node(match_node: &KdlNode, layer: bool) -> Option<Self> {
        let mut parts = Self::default();
        for entry in match_node.entries() {
            let name = entry.name()?.value();
            let text = || entry.value().as_string().map(str::to_owned);
            let flag = || entry.value().as_bool();
            match name {
                "app-id" if !layer => parts.app_id = Some(text()?),
                "title" if !layer => parts.title = Some(text()?),
                "namespace" if layer => parts.namespace = Some(text()?),
                "is-active" if !layer => parts.is_active = Some(flag()?),
                "is-focused" if !layer => parts.is_focused = Some(flag()?),
                "is-active-in-column" if !layer => parts.is_active_in_column = Some(flag()?),
                "is-floating" if !layer => parts.is_floating = Some(flag()?),
                "is-window-cast-target" if !layer => {
                    parts.is_window_cast_target = Some(flag()?);
                }
                "is-urgent" if !layer => parts.is_urgent = Some(flag()?),
                "at-startup" => parts.at_startup = Some(flag()?),
                _ => return None,
            }
        }
        Some(parts)
    }

    fn from_node(node: &KdlNode, layer: bool) -> Option<Self> {
        let match_node = single_match_node(node)?;
        let parts = Self::from_match_node(match_node, layer)?;
        if layer {
            parts.namespace.as_ref()?;
        } else if parts.app_id.is_none() && parts.title.is_none() {
            return None;
        }
        Some(parts)
    }

    fn key(&self) -> String {
        fn part(out: &mut String, name: &str, value: Option<String>) {
            out.push_str(name);
            out.push('=');
            match value {
                Some(value) => {
                    out.push_str(&value.len().to_string());
                    out.push(':');
                    out.push_str(&value);
                }
                None => out.push('-'),
            }
            out.push(';');
        }
        fn flag(value: Option<bool>) -> Option<String> {
            value.map(|value| value.to_string())
        }
        let mut key = String::new();
        part(&mut key, "app-id", self.app_id.clone());
        part(&mut key, "title", self.title.clone());
        part(&mut key, "namespace", self.namespace.clone());
        part(&mut key, "is-active", flag(self.is_active));
        part(&mut key, "is-focused", flag(self.is_focused));
        part(
            &mut key,
            "is-active-in-column",
            flag(self.is_active_in_column),
        );
        part(
            &mut key,
            "is-window-cast-target",
            flag(self.is_window_cast_target),
        );
        part(&mut key, "is-floating", flag(self.is_floating));
        part(&mut key, "is-urgent", flag(self.is_urgent));
        part(&mut key, "at-startup", flag(self.at_startup));
        key
    }
}

fn rule_key_with_excludes(main: &RuleMatchParts, excludes: &[RuleMatchParts]) -> String {
    let mut exclude_keys: Vec<String> = excludes.iter().map(RuleMatchParts::key).collect();
    exclude_keys.sort();
    let mut key = main.key();
    key.push_str("|excludes=");
    key.push_str(&exclude_keys.len().to_string());
    key.push(':');
    for exclude in exclude_keys {
        key.push_str(&exclude.len().to_string());
        key.push(':');
        key.push_str(&exclude);
    }
    key
}

fn rule_excludes_from_node(node: &KdlNode, layer: bool) -> Option<Vec<RuleMatchParts>> {
    let Some(children) = node.children() else {
        return Some(Vec::new());
    };
    children
        .nodes()
        .iter()
        .filter(|child| child.name().value() == "exclude")
        .map(|child| RuleMatchParts::from_match_node(child, layer))
        .collect()
}

fn node_rule_key(node: &KdlNode, name: &str, layer: bool) -> Option<String> {
    if node.name().value() != name {
        return None;
    }
    let main = RuleMatchParts::from_node(node, layer)?;
    let excludes = rule_excludes_from_node(node, layer)?;
    Some(rule_key_with_excludes(&main, &excludes))
}

fn window_rule_key(rule: &NiriWindowRule) -> String {
    let excludes: Vec<RuleMatchParts> = rule.excludes.iter().map(match_parts_from_match).collect();
    rule_key_with_excludes(&RuleMatchParts::from_rule(rule), &excludes)
}

fn layer_rule_key(rule: &NiriLayerRule) -> String {
    let excludes: Vec<RuleMatchParts> = rule.excludes.iter().map(match_parts_from_match).collect();
    rule_key_with_excludes(&RuleMatchParts::from_layer(rule), &excludes)
}

fn match_parts_from_match(matched: &NiriRuleMatch) -> RuleMatchParts {
    RuleMatchParts {
        app_id: matched.app_id.clone(),
        title: matched.title.clone(),
        namespace: matched.namespace.clone(),
        is_active: matched.is_active,
        is_focused: matched.is_focused,
        is_active_in_column: matched.is_active_in_column,
        is_floating: matched.is_floating,
        is_window_cast_target: matched.is_window_cast_target,
        is_urgent: matched.is_urgent,
        at_startup: matched.at_startup,
    }
}

fn reorder_managed_nodes(
    document: &mut KdlDocument,
    node_name: &str,
    layer: bool,
    desired_keys: &[String],
) {
    reorder_nodes_by_keys(
        document,
        |node| node_rule_key(node, node_name, layer),
        desired_keys,
    );
}

fn reorder_nodes_by_keys(
    document: &mut KdlDocument,
    key_of: impl Fn(&KdlNode) -> Option<String>,
    desired_keys: &[String],
) {
    let mut desired_counts: HashMap<&str, usize> = HashMap::new();
    for key in desired_keys {
        *desired_counts.entry(key.as_str()).or_insert(0) += 1;
    }
    let mut slots = Vec::new();
    let mut slot_keys = Vec::new();
    for (index, node) in document.nodes().iter().enumerate() {
        let Some(key) = key_of(node) else {
            continue;
        };
        if desired_counts.contains_key(key.as_str()) {
            slots.push(index);
            slot_keys.push(key);
        }
    }
    if slots.len() != desired_keys.len() {
        return;
    }
    let mut nodes = Vec::with_capacity(slots.len());
    for &index in &slots {
        nodes.push(std::mem::replace(
            &mut document.nodes_mut()[index],
            KdlNode::new("placeholder"),
        ));
    }
    let mut queues: HashMap<String, VecDeque<KdlNode>> = HashMap::new();
    for (node, key) in nodes.into_iter().zip(slot_keys) {
        queues.entry(key).or_default().push_back(node);
    }
    for (&slot, key) in slots.iter().zip(desired_keys) {
        if let Some(node) = queues.get_mut(key.as_str()).and_then(VecDeque::pop_front) {
            document.nodes_mut()[slot] = node;
        }
    }
}

fn set_rule_child_string(children: &mut KdlDocument, key: &str, value: Option<&str>) {
    match value {
        Some(value) => {
            let child = ensure_child(children, key);
            set_arg(child, KdlValue::String(value.to_owned()));
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != key),
    }
}

fn set_rule_child_number(children: &mut KdlDocument, key: &str, value: Option<f64>) {
    match value {
        Some(value) => {
            let child = ensure_child(children, key);
            set_arg(child, number_value(value));
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != key),
    }
}

fn set_rule_child_bool(children: &mut KdlDocument, key: &str, value: Option<bool>) {
    match value {
        Some(value) => {
            let child = ensure_child(children, key);
            set_arg(child, KdlValue::Bool(value));
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != key),
    }
}

fn push_match_props(node: &mut KdlNode, matched: &NiriRuleMatch, layer: bool) {
    if layer {
        if let Some(value) = &matched.namespace {
            node.entries_mut().push(quoted_prop("namespace", value));
        }
    } else {
        if let Some(value) = &matched.app_id {
            node.entries_mut().push(quoted_prop("app-id", value));
        }
        if let Some(value) = &matched.title {
            node.entries_mut().push(quoted_prop("title", value));
        }
    }
    if layer {
        if let Some(value) = matched.at_startup {
            node.entries_mut().push(bool_prop("at-startup", value));
        }
        return;
    }
    for (value, key) in [
        (matched.is_active, "is-active"),
        (matched.is_focused, "is-focused"),
        (matched.is_active_in_column, "is-active-in-column"),
        (matched.is_floating, "is-floating"),
        (matched.is_window_cast_target, "is-window-cast-target"),
        (matched.is_urgent, "is-urgent"),
        (matched.at_startup, "at-startup"),
    ] {
        if let Some(value) = value {
            node.entries_mut().push(bool_prop(key, value));
        }
    }
}

fn apply_rule_match(
    children: &mut KdlDocument,
    layer: bool,
    current: &NiriRuleMatch,
    desired: &NiriRuleMatch,
) {
    if match_parts_from_match(current) == match_parts_from_match(desired) {
        return;
    }
    let node = ensure_child(children, "match");
    apply_match_props(node, layer, current, desired);
}

fn apply_match_props(
    node: &mut KdlNode,
    layer: bool,
    current: &NiriRuleMatch,
    desired: &NiriRuleMatch,
) {
    let text = |value: &Option<String>| value.clone();
    let mut string_fields: Vec<(&str, Option<String>, Option<String>)> = Vec::new();
    let mut bool_fields: Vec<(&str, Option<bool>, Option<bool>)> = Vec::new();
    if layer {
        string_fields.push((
            "namespace",
            text(&current.namespace),
            text(&desired.namespace),
        ));
        bool_fields.push(("at-startup", current.at_startup, desired.at_startup));
    } else {
        string_fields.push(("app-id", text(&current.app_id), text(&desired.app_id)));
        string_fields.push(("title", text(&current.title), text(&desired.title)));
        bool_fields.extend([
            ("is-active", current.is_active, desired.is_active),
            ("is-focused", current.is_focused, desired.is_focused),
            (
                "is-active-in-column",
                current.is_active_in_column,
                desired.is_active_in_column,
            ),
            (
                "is-window-cast-target",
                current.is_window_cast_target,
                desired.is_window_cast_target,
            ),
            ("is-floating", current.is_floating, desired.is_floating),
            ("is-urgent", current.is_urgent, desired.is_urgent),
            ("at-startup", current.at_startup, desired.at_startup),
        ]);
    }
    for (key, old, new) in string_fields {
        if old == new {
            continue;
        }
        match new {
            Some(value) => set_property(node, key, KdlValue::String(value)),
            None => remove_property(node, key),
        }
    }
    for (key, old, new) in bool_fields {
        if old == new {
            continue;
        }
        match new {
            Some(value) => set_property(node, key, KdlValue::Bool(value)),
            None => remove_property(node, key),
        }
    }
}

fn apply_rule_excludes(
    children: &mut KdlDocument,
    layer: bool,
    current: &[NiriRuleMatch],
    desired: &[NiriRuleMatch],
) {
    let slots: Vec<usize> = children
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, node)| node.name().value() == "exclude")
        .map(|(index, _)| index)
        .collect();
    let current_keys: Vec<String> = current
        .iter()
        .map(|matched| match_parts_from_match(matched).key())
        .collect();
    let desired_keys: Vec<String> = desired
        .iter()
        .map(|matched| match_parts_from_match(matched).key())
        .collect();
    let mut current_by_key: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, key) in current_keys.iter().enumerate() {
        current_by_key
            .entry(key.as_str())
            .or_default()
            .push_back(index);
    }
    let mut used_current = vec![false; current.len()];
    let mut pairings: Vec<Option<usize>> = vec![None; desired.len()];
    for (desired_index, key) in desired_keys.iter().enumerate() {
        if let Some(current_index) =
            pop_unused_index(&mut current_by_key, key.as_str(), &used_current)
        {
            used_current[current_index] = true;
            pairings[desired_index] = Some(current_index);
        }
    }
    let mut remaining_current: VecDeque<usize> = (0..current.len())
        .filter(|index| !used_current[*index])
        .collect();
    for (desired_index, _) in desired_keys.iter().enumerate() {
        if pairings[desired_index].is_some() {
            continue;
        }
        if let Some(current_index) = remaining_current.pop_front() {
            used_current[current_index] = true;
            pairings[desired_index] = Some(current_index);
        }
    }

    let mut existing: Vec<Option<KdlNode>> = slots
        .iter()
        .map(|&slot| {
            Some(std::mem::replace(
                &mut children.nodes_mut()[slot],
                new_node("exclude"),
            ))
        })
        .collect();
    let mut replacement_nodes: Vec<Option<KdlNode>> = Vec::with_capacity(desired.len());
    for (desired_index, matched) in desired.iter().enumerate() {
        let node = pairings[desired_index].and_then(|current_index| {
            existing
                .get_mut(current_index)
                .and_then(Option::take)
                .map(|mut node| {
                    apply_match_props(&mut node, layer, &current[current_index], matched);
                    node
                })
        });
        let node = node.unwrap_or_else(|| {
            let mut node = new_node("exclude");
            push_match_props(&mut node, matched, layer);
            node
        });
        replacement_nodes.push(Some(node));
    }

    let insert_at = slots.first().copied().unwrap_or(children.nodes().len());
    for slot in slots.iter().rev() {
        children.nodes_mut().remove(*slot);
    }
    let insert_at = insert_at.min(children.nodes().len());
    for (offset, node) in replacement_nodes.into_iter().enumerate() {
        if let Some(node) = node {
            children.nodes_mut().insert(insert_at + offset, node);
        }
    }
    let _ = layer;
}

fn apply_floating_position(
    children: &mut KdlDocument,
    current: Option<&NiriFloatingPosition>,
    desired: Option<&NiriFloatingPosition>,
) {
    if current == desired {
        return;
    }
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    if desired.x == current.x
        && desired.y == current.y
        && desired.relative_to == current.relative_to
    {
        return;
    }
    if children.get("default-floating-position").is_none()
        && desired.x.is_none()
        && desired.y.is_none()
        && desired.relative_to.is_none()
    {
        return;
    }
    if desired.x.is_none() && desired.y.is_none() && desired.relative_to.is_none() {
        if let Some(node) = children.get_mut("default-floating-position") {
            if current.x != desired.x {
                remove_property(node, "x");
            }
            if current.y != desired.y {
                remove_property(node, "y");
            }
            if current.relative_to != desired.relative_to {
                remove_property(node, "relative-to");
            }
        }
        cleanup_rule_group(children, "default-floating-position");
        return;
    }
    let node = ensure_child(children, "default-floating-position");
    if current.x != desired.x {
        match desired.x {
            Some(x) => set_property(node, "x", number_value(x)),
            None => remove_property(node, "x"),
        }
    }
    if current.y != desired.y {
        match desired.y {
            Some(y) => set_property(node, "y", number_value(y)),
            None => remove_property(node, "y"),
        }
    }
    if current.relative_to != desired.relative_to {
        match desired.relative_to.as_deref() {
            Some(relative_to) => {
                set_property(
                    node,
                    "relative-to",
                    KdlValue::String(relative_to.to_owned()),
                );
            }
            None => remove_property(node, "relative-to"),
        }
    }
}

fn apply_rule_size_child(
    children: &mut KdlDocument,
    key: &str,
    current: Option<&NiriRuleSize>,
    desired: Option<&NiriRuleSize>,
    full_state: bool,
) {
    if current == desired || (desired.is_none() && !full_state) {
        return;
    }
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    if children
        .nodes()
        .iter()
        .all(|node| node.name().value() != key)
        && desired.fixed.is_none()
        && desired.proportion.is_none()
    {
        return;
    }
    if desired.fixed.is_none() && desired.proportion.is_none() {
        if let Some(node) = children.get_mut(key) {
            let inner = node.ensure_children();
            if current.fixed != desired.fixed {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "fixed");
            }
            if current.proportion != desired.proportion {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "proportion");
            }
        }
        cleanup_rule_group(children, key);
        return;
    }
    let node = ensure_child(children, key);
    let inner = node.ensure_children();
    if current.fixed != desired.fixed {
        match desired.fixed {
            Some(fixed) => {
                let child = ensure_child(inner, "fixed");
                set_arg(child, KdlValue::Integer(i128::from(fixed)));
            }
            None => inner
                .nodes_mut()
                .retain(|node| node.name().value() != "fixed"),
        }
    }
    if current.proportion != desired.proportion {
        match desired.proportion {
            Some(proportion) => {
                let child = ensure_child(inner, "proportion");
                set_arg(child, KdlValue::Float(proportion));
            }
            None => inner
                .nodes_mut()
                .retain(|node| node.name().value() != "proportion"),
        }
    }
}

fn remove_child_preserving_comments(children: &mut KdlDocument, name: &str) {
    let Some(index) = children
        .nodes()
        .iter()
        .position(|node| node.name().value() == name)
    else {
        return;
    };
    let mut removed = children.nodes_mut().remove(index);
    let Some(format) = removed.format_mut() else {
        return;
    };
    let preserved = format!(
        "{}{}",
        std::mem::take(&mut format.leading),
        std::mem::take(&mut format.trailing)
    );
    if preserved.trim().is_empty() {
        return;
    }
    if let Some(next) = children.nodes_mut().get_mut(index) {
        if let Some(next_format) = next.format_mut() {
            next_format.leading = format!("{preserved}{}", next_format.leading);
        } else {
            next.set_format(KdlNodeFormat {
                leading: preserved,
                ..KdlNodeFormat::default()
            });
        }
    } else if let Some(children_format) = children.format_mut() {
        children_format.leading = format!("{preserved}{}", children_format.leading);
    } else {
        children.set_format(KdlDocumentFormat {
            leading: preserved,
            trailing: String::new(),
        });
    }
}

fn cleanup_rule_group(children: &mut KdlDocument, group: &str) {
    let remove = children.get(group).is_some_and(|node| {
        node.entries().is_empty()
            && node
                .children()
                .is_none_or(|children| children.nodes().is_empty())
    });
    if remove {
        children
            .nodes_mut()
            .retain(|node| node.name().value() != group);
    }
}

fn apply_rule_tab_indicator(
    children: &mut KdlDocument,
    current: Option<&NiriTabIndicatorRule>,
    desired: Option<&NiriTabIndicatorRule>,
) {
    if current == desired {
        return;
    }
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    if desired.active_color == current.active_color
        && desired.inactive_color == current.inactive_color
        && desired.urgent_color == current.urgent_color
    {
        if desired.active_color.is_none()
            && desired.inactive_color.is_none()
            && desired.urgent_color.is_none()
        {
            if let Some(inner) = children
                .get_mut("tab-indicator")
                .and_then(|node| node.children_mut().as_mut())
            {
                inner.nodes_mut().retain(|node| {
                    !matches!(
                        node.name().value(),
                        "active-color" | "inactive-color" | "urgent-color"
                    )
                });
            }
            cleanup_rule_group(children, "tab-indicator");
        }
        return;
    }
    if desired.active_color.is_none()
        && desired.inactive_color.is_none()
        && desired.urgent_color.is_none()
        && children
            .nodes()
            .iter()
            .all(|node| node.name().value() != "tab-indicator")
    {
        return;
    }
    if desired.active_color.is_none()
        && desired.inactive_color.is_none()
        && desired.urgent_color.is_none()
    {
        if let Some(inner) = children
            .get_mut("tab-indicator")
            .and_then(|node| node.children_mut().as_mut())
        {
            for (value, key) in [
                (desired.active_color.as_deref(), "active-color"),
                (desired.inactive_color.as_deref(), "inactive-color"),
                (desired.urgent_color.as_deref(), "urgent-color"),
            ] {
                if value.is_none() {
                    inner.nodes_mut().retain(|node| node.name().value() != key);
                }
            }
        }
        cleanup_rule_group(children, "tab-indicator");
        return;
    }
    let node = ensure_child(children, "tab-indicator");
    let inner = node.ensure_children();
    for (current, desired, key) in [
        (
            current.active_color.as_deref(),
            desired.active_color.as_deref(),
            "active-color",
        ),
        (
            current.inactive_color.as_deref(),
            desired.inactive_color.as_deref(),
            "inactive-color",
        ),
        (
            current.urgent_color.as_deref(),
            desired.urgent_color.as_deref(),
            "urgent-color",
        ),
    ] {
        if current != desired {
            set_rule_child_string(inner, key, desired);
        }
    }
}

fn apply_opt_string_child(
    children: &mut KdlDocument,
    key: &str,
    current: Option<&str>,
    desired: Option<&str>,
) {
    if current == desired {
        return;
    }
    set_rule_child_string(children, key, desired);
}

fn apply_opt_number_child(
    children: &mut KdlDocument,
    key: &str,
    current: Option<f64>,
    desired: Option<f64>,
) {
    if current == desired {
        return;
    }
    set_rule_child_number(children, key, desired);
}

fn apply_opt_bool_child(
    children: &mut KdlDocument,
    key: &str,
    current: Option<bool>,
    desired: Option<bool>,
) {
    if current == desired {
        return;
    }
    set_rule_child_bool(children, key, desired);
}

fn apply_opt_u32_child(
    children: &mut KdlDocument,
    key: &str,
    current: Option<u32>,
    desired: Option<u32>,
) {
    if current == desired {
        return;
    }
    match desired {
        Some(value) => {
            let child = ensure_child(children, key);
            set_arg(child, KdlValue::Integer(i128::from(value)));
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != key),
    }
}

fn apply_rule_border_group(
    children: &mut KdlDocument,
    group: &str,
    current_width: Option<f64>,
    desired_width: Option<f64>,
    current_colors: [Option<&str>; 3],
    desired_colors: [Option<&str>; 3],
) {
    if current_width == desired_width && current_colors == desired_colors {
        return;
    }
    let keys = ["active-color", "inactive-color", "urgent-color"];
    let desired_any = desired_width.is_some() || desired_colors.iter().any(Option::is_some);
    if children
        .nodes()
        .iter()
        .all(|node| node.name().value() != group)
        && !desired_any
    {
        return;
    }
    if !desired_any {
        if let Some(node) = children.get_mut(group)
            && let Some(inner) = node.children_mut()
        {
            if current_width != desired_width {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "width");
            }
            for (index, key) in keys.iter().enumerate() {
                if current_colors[index] != desired_colors[index] {
                    inner.nodes_mut().retain(|node| node.name().value() != *key);
                }
            }
        }
        cleanup_rule_group(children, group);
        return;
    }
    let node = ensure_child(children, group);
    let inner = node.ensure_children();
    if current_width != desired_width {
        match desired_width {
            Some(width) => {
                let child = ensure_child(inner, "width");
                set_arg(child, number_value(width));
            }
            None => inner
                .nodes_mut()
                .retain(|node| node.name().value() != "width"),
        }
    }
    for (index, key) in keys.iter().enumerate() {
        if current_colors[index] != desired_colors[index] {
            match desired_colors[index] {
                Some(color) => {
                    let child = ensure_child(inner, key);
                    set_arg(child, KdlValue::String(color.to_owned()));
                }
                None => inner.nodes_mut().retain(|node| node.name().value() != *key),
            }
        }
    }
}

fn apply_rule_gradient_group(
    children: &mut KdlDocument,
    group: &str,
    current: [Option<&NiriGradient>; 3],
    desired: [Option<&NiriGradient>; 3],
) {
    if current == desired {
        return;
    }
    let keys = ["active-gradient", "inactive-gradient", "urgent-gradient"];
    for (index, key) in keys.iter().enumerate() {
        if current[index] == desired[index] {
            continue;
        }
        match desired[index] {
            Some(desired_gradient) => {
                let group_node = ensure_child(children, group);
                let inner = group_node.ensure_children();
                let node = ensure_child(inner, key);
                if current[index].is_none() {
                    node.entries_mut().clear();
                    if let Some(children) = node.children_mut() {
                        children.nodes_mut().clear();
                    }
                }
                update_gradient_node(node, current[index], desired_gradient, true);
            }
            None => {
                if let Some(inner) = children
                    .get_mut(group)
                    .and_then(|node| node.children_mut().as_mut())
                {
                    remove_child_preserving_comments(inner, key);
                }
            }
        }
    }
}

fn apply_rule_scroll_factor(
    children: &mut KdlDocument,
    current: Option<f64>,
    desired: Option<f64>,
) {
    if current == desired {
        return;
    }
    match desired {
        Some(value) => {
            let node = ensure_child(children, "scroll-factor");
            if node.entries().iter().any(|entry| entry.name().is_some()) {
                node.entries_mut().clear();
            }
            set_arg(node, number_value(value));
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != "scroll-factor"),
    }
}

fn rule_match_from_window(rule: &NiriWindowRule) -> NiriRuleMatch {
    NiriRuleMatch {
        app_id: rule.app_id.clone(),
        title: rule.title.clone(),
        is_active: rule.is_active,
        is_focused: rule.is_focused,
        is_active_in_column: rule.is_active_in_column,
        is_floating: rule.is_floating,
        is_window_cast_target: rule.is_window_cast_target,
        is_urgent: rule.is_urgent,
        at_startup: rule.at_startup,
        ..NiriRuleMatch::default()
    }
}

fn rule_match_from_layer(rule: &NiriLayerRule) -> NiriRuleMatch {
    NiriRuleMatch {
        namespace: rule.namespace.clone(),
        at_startup: rule.at_startup,
        ..NiriRuleMatch::default()
    }
}

fn apply_window_rule_fields(
    children: &mut KdlDocument,
    current: &NiriWindowRule,
    desired: &NiriWindowRule,
) {
    if current.excludes != desired.excludes {
        apply_rule_excludes(children, false, &current.excludes, &desired.excludes);
    }
    apply_rule_match(
        children,
        false,
        &rule_match_from_window(current),
        &rule_match_from_window(desired),
    );
    for (key, current, desired) in [
        (
            "open-on-output",
            current.open_on_output.as_deref(),
            desired.open_on_output.as_deref(),
        ),
        (
            "open-on-workspace",
            current.open_on_workspace.as_deref(),
            desired.open_on_workspace.as_deref(),
        ),
        (
            "default-column-display",
            current.default_column_display.as_deref(),
            desired.default_column_display.as_deref(),
        ),
        (
            "block-out-from",
            current.block_out_from.as_deref(),
            desired.block_out_from.as_deref(),
        ),
    ] {
        apply_opt_string_child(children, key, current, desired);
    }
    for (key, current, desired) in [
        (
            "default-column-width",
            current.default_column_width.as_ref(),
            desired.default_column_width.as_ref(),
        ),
        (
            "default-window-height",
            current.default_window_height.as_ref(),
            desired.default_window_height.as_ref(),
        ),
    ] {
        apply_rule_size_child(children, key, current, desired, true);
    }
    apply_rule_shadow_named(
        children,
        "shadow",
        current.shadow.as_ref(),
        desired.shadow.as_ref(),
    );
    apply_rule_tab_indicator(
        children,
        current.tab_indicator.as_ref(),
        desired.tab_indicator.as_ref(),
    );
    apply_rule_gradient_group(
        children,
        "border",
        [
            current.border_active_gradient.as_ref(),
            current.border_inactive_gradient.as_ref(),
            current.border_urgent_gradient.as_ref(),
        ],
        [
            desired.border_active_gradient.as_ref(),
            desired.border_inactive_gradient.as_ref(),
            desired.border_urgent_gradient.as_ref(),
        ],
    );
    apply_rule_gradient_group(
        children,
        "focus-ring",
        [
            current.focus_ring_active_gradient.as_ref(),
            current.focus_ring_inactive_gradient.as_ref(),
            current.focus_ring_urgent_gradient.as_ref(),
        ],
        [
            desired.focus_ring_active_gradient.as_ref(),
            desired.focus_ring_inactive_gradient.as_ref(),
            desired.focus_ring_urgent_gradient.as_ref(),
        ],
    );
    apply_rule_gradient_group(
        children,
        "tab-indicator",
        [
            current
                .tab_indicator
                .as_ref()
                .and_then(|tab| tab.active_gradient.as_ref()),
            current
                .tab_indicator
                .as_ref()
                .and_then(|tab| tab.inactive_gradient.as_ref()),
            current
                .tab_indicator
                .as_ref()
                .and_then(|tab| tab.urgent_gradient.as_ref()),
        ],
        [
            desired
                .tab_indicator
                .as_ref()
                .and_then(|tab| tab.active_gradient.as_ref()),
            desired
                .tab_indicator
                .as_ref()
                .and_then(|tab| tab.inactive_gradient.as_ref()),
            desired
                .tab_indicator
                .as_ref()
                .and_then(|tab| tab.urgent_gradient.as_ref()),
        ],
    );
    apply_floating_position(
        children,
        current.default_floating_position.as_ref(),
        desired.default_floating_position.as_ref(),
    );
    for (key, current, desired) in [
        ("opacity", current.opacity, desired.opacity),
        (
            "geometry-corner-radius",
            current.geometry_corner_radius,
            desired.geometry_corner_radius,
        ),
    ] {
        apply_opt_number_child(children, key, current, desired);
    }
    apply_rule_scroll_factor(children, current.scroll_factor, desired.scroll_factor);
    apply_rule_border_group(
        children,
        "border",
        current.border_width,
        desired.border_width,
        [
            current.border_active_color.as_deref(),
            current.border_inactive_color.as_deref(),
            current.border_urgent_color.as_deref(),
        ],
        [
            desired.border_active_color.as_deref(),
            desired.border_inactive_color.as_deref(),
            desired.border_urgent_color.as_deref(),
        ],
    );
    apply_rule_border_group(
        children,
        "focus-ring",
        current.focus_ring_width,
        desired.focus_ring_width,
        [
            current.focus_ring_active_color.as_deref(),
            current.focus_ring_inactive_color.as_deref(),
            current.focus_ring_urgent_color.as_deref(),
        ],
        [
            desired.focus_ring_active_color.as_deref(),
            desired.focus_ring_inactive_color.as_deref(),
            desired.focus_ring_urgent_color.as_deref(),
        ],
    );
    for (key, current, desired) in [
        ("min-width", current.min_width, desired.min_width),
        ("min-height", current.min_height, desired.min_height),
        ("max-width", current.max_width, desired.max_width),
        ("max-height", current.max_height, desired.max_height),
    ] {
        apply_opt_u32_child(children, key, current, desired);
    }
    for (key, current, desired) in [
        (
            "open-maximized",
            current.open_maximized,
            desired.open_maximized,
        ),
        (
            "open-maximized-to-edges",
            current.open_maximized_to_edges,
            desired.open_maximized_to_edges,
        ),
        (
            "open-fullscreen",
            current.open_fullscreen,
            desired.open_fullscreen,
        ),
        (
            "open-floating",
            current.open_floating,
            desired.open_floating,
        ),
        ("open-focused", current.open_focused, desired.open_focused),
        (
            "draw-border-with-background",
            current.draw_border_with_background,
            desired.draw_border_with_background,
        ),
        (
            "clip-to-geometry",
            current.clip_to_geometry,
            desired.clip_to_geometry,
        ),
        (
            "baba-is-float",
            current.baba_is_float,
            desired.baba_is_float,
        ),
        (
            "variable-refresh-rate",
            current.variable_refresh_rate,
            desired.variable_refresh_rate,
        ),
        ("tiled-state", current.tiled_state, desired.tiled_state),
    ] {
        apply_opt_bool_child(children, key, current, desired);
    }
    for group in ["border", "focus-ring", "tab-indicator"] {
        cleanup_rule_group(children, group);
    }
}

fn create_window_rule_node(rule: &NiriWindowRule) -> KdlNode {
    let mut node = new_node("window-rule");
    let mut match_node = new_node("match");
    if let Some(app_id) = &rule.app_id {
        match_node.entries_mut().push(quoted_prop("app-id", app_id));
    }
    if let Some(title) = &rule.title {
        match_node.entries_mut().push(quoted_prop("title", title));
    }
    for (value, key) in [
        (rule.is_active, "is-active"),
        (rule.is_focused, "is-focused"),
        (rule.is_active_in_column, "is-active-in-column"),
        (rule.is_floating, "is-floating"),
        (rule.is_window_cast_target, "is-window-cast-target"),
        (rule.is_urgent, "is-urgent"),
        (rule.at_startup, "at-startup"),
    ] {
        if let Some(value) = value {
            match_node.entries_mut().push(bool_prop(key, value));
        }
    }
    node.children_mut()
        .get_or_insert_with(KdlDocument::new)
        .nodes_mut()
        .push(match_node);
    let children = node.ensure_children();
    apply_window_rule_fields(children, &NiriWindowRule::default(), rule);
    node
}

fn managed_node_map(
    document: &KdlDocument,
    name: &str,
    layer: bool,
) -> HashMap<String, std::collections::VecDeque<usize>> {
    let mut map: HashMap<String, std::collections::VecDeque<usize>> = HashMap::new();
    for (index, node) in document.nodes().iter().enumerate() {
        if let Some(key) = node_rule_key(node, name, layer) {
            map.entry(key).or_default().push_back(index);
        }
    }
    map
}

type WindowRulePairingResult = (Vec<Option<(usize, usize)>>, Vec<Option<usize>>, Vec<String>);

fn pair_window_rule_nodes(
    document: &KdlDocument,
    current: &[NiriWindowRule],
    desired: &[NiriWindowRule],
) -> WindowRulePairingResult {
    let mut node_map = managed_node_map(document, "window-rule", false);
    let current_keys: Vec<String> = current.iter().map(window_rule_key).collect();
    let desired_keys: Vec<String> = desired.iter().map(window_rule_key).collect();
    let mut current_nodes: Vec<Option<usize>> = vec![None; current.len()];
    for (index, key) in current_keys.iter().enumerate() {
        if let Some(queue) = node_map.get_mut(key.as_str()) {
            current_nodes[index] = queue.pop_front();
        }
    }
    let mut current_by_key: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, key) in current_keys.iter().enumerate() {
        current_by_key
            .entry(key.as_str())
            .or_default()
            .push_back(index);
    }
    let current_main_keys: Vec<String> = current
        .iter()
        .map(|rule| RuleMatchParts::from_rule(rule).key())
        .collect();
    let mut main_counts: HashMap<&str, usize> = HashMap::new();
    let mut main_queues: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, key) in current_main_keys.iter().enumerate() {
        *main_counts.entry(key.as_str()).or_insert(0) += 1;
        main_queues
            .entry(key.as_str())
            .or_default()
            .push_back(index);
    }
    let mut used_current = vec![false; current.len()];
    let mut pairings: Vec<Option<(usize, usize)>> = vec![None; desired.len()];
    for (desired_index, key) in desired_keys.iter().enumerate() {
        if let Some(current_index) = current_by_key
            .get_mut(key.as_str())
            .and_then(VecDeque::pop_front)
            .filter(|index| !used_current[*index])
            && let Some(node_index) = current_nodes[current_index]
        {
            used_current[current_index] = true;
            if let Some(count) = main_counts.get_mut(current_main_keys[current_index].as_str()) {
                *count = count.saturating_sub(1);
            }
            pairings[desired_index] = Some((current_index, node_index));
        }
    }
    for (desired_index, rule) in desired.iter().enumerate() {
        if pairings[desired_index].is_some() {
            continue;
        }
        let main = RuleMatchParts::from_rule(rule).key();
        if main_counts.get(main.as_str()).copied() != Some(1) {
            continue;
        }
        let Some(current_index) = pop_unused_index(&mut main_queues, main.as_str(), &used_current)
        else {
            continue;
        };
        let Some(node_index) = current_nodes[current_index] else {
            continue;
        };
        used_current[current_index] = true;
        if let Some(count) = main_counts.get_mut(current_main_keys[current_index].as_str()) {
            *count = count.saturating_sub(1);
        }
        pairings[desired_index] = Some((current_index, node_index));
    }
    let mut remaining_current: VecDeque<usize> = (0..current.len())
        .filter(|index| !used_current[*index] && current_nodes[*index].is_some())
        .collect();
    for (desired_index, _) in desired.iter().enumerate() {
        if pairings[desired_index].is_some() {
            continue;
        }
        if let Some(current_index) = remaining_current.pop_front()
            && let Some(node_index) = current_nodes[current_index]
        {
            pairings[desired_index] = Some((current_index, node_index));
        }
    }
    (pairings, current_nodes, desired_keys)
}

fn apply_window_rules(
    document: &mut KdlDocument,
    current: &[NiriWindowRule],
    desired: &[NiriWindowRule],
) {
    let (pairings, current_nodes, desired_keys) =
        pair_window_rule_nodes(document, current, desired);
    let mut used_current = vec![false; current.len()];
    for &(current_index, _) in pairings.iter().flatten() {
        used_current[current_index] = true;
    }
    for (desired_index, pair) in pairings.iter().enumerate() {
        if let Some((current_index, node_index)) = *pair {
            let node = &mut document.nodes_mut()[node_index];
            let children = node.ensure_children();
            apply_window_rule_fields(children, &current[current_index], &desired[desired_index]);
        }
    }
    let mut remove_nodes: Vec<usize> = current_nodes
        .iter()
        .enumerate()
        .filter(|(index, node)| node.is_some() && !used_current[*index])
        .filter_map(|(_, node)| *node)
        .collect();
    remove_nodes.sort_unstable();
    remove_nodes.dedup();
    for node_index in remove_nodes.into_iter().rev() {
        document.nodes_mut().remove(node_index);
    }
    for (desired_index, pair) in pairings.iter().enumerate() {
        if pair.is_none() {
            document
                .nodes_mut()
                .push(create_window_rule_node(&desired[desired_index]));
        }
    }
    reorder_managed_nodes(document, "window-rule", false, &desired_keys);
}

fn quoted_prop(name: &str, value: &str) -> KdlEntry {
    let mut entry = KdlEntry::new_prop(name, KdlValue::String(value.to_owned()));
    let escaped = escape_kdl(value);
    entry.set_format(KdlEntryFormat {
        value_repr: format!("\"{escaped}\""),
        leading: " ".to_owned(),
        autoformat_keep: true,
        ..KdlEntryFormat::default()
    });
    entry
}

fn apply_rule_shadow_named(
    children: &mut KdlDocument,
    group: &str,
    current: Option<&NiriRuleShadow>,
    desired: Option<&NiriRuleShadow>,
) {
    if current == desired {
        return;
    }
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    let desired_any = desired.off == Some(true)
        || desired.on == Some(true)
        || desired.offset.is_some()
        || desired.softness.is_some()
        || desired.spread.is_some()
        || desired.color.is_some();
    if children
        .nodes()
        .iter()
        .all(|node| node.name().value() != group)
        && !desired_any
    {
        return;
    }
    if !desired_any {
        if let Some(node) = children.get_mut(group)
            && let Some(inner) = node.children_mut()
        {
            if current.off != desired.off {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "off");
            }
            if current.on != desired.on {
                inner.nodes_mut().retain(|node| node.name().value() != "on");
            }
            if current.offset != desired.offset {
                apply_shadow_offset(inner, current.offset.as_ref(), desired.offset.as_ref());
            }
            if current.softness != desired.softness {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "softness");
            }
            if current.spread != desired.spread {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "spread");
            }
            if current.color != desired.color {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "color");
            }
        }
        cleanup_rule_group(children, group);
        return;
    }
    let node = ensure_child(children, group);
    let inner = node.ensure_children();
    for (current, desired, key) in [
        (current.off, desired.off, "off"),
        (current.on, desired.on, "on"),
    ] {
        if current != desired {
            if desired == Some(true) {
                let child = ensure_child(inner, key);
                child.entries_mut().clear();
            } else {
                inner.nodes_mut().retain(|node| node.name().value() != key);
            }
        }
    }
    if current.offset != desired.offset {
        apply_shadow_offset(inner, current.offset.as_ref(), desired.offset.as_ref());
    }
    for (current, desired, key) in [
        (current.softness, desired.softness, "softness"),
        (current.spread, desired.spread, "spread"),
    ] {
        if current != desired {
            match desired {
                Some(value) => {
                    let child = ensure_child(inner, key);
                    set_arg(child, number_value(value));
                }
                None => inner.nodes_mut().retain(|node| node.name().value() != key),
            }
        }
    }
    if current.color != desired.color {
        match desired.color.as_deref() {
            Some(color) => {
                let child = ensure_child(inner, "color");
                set_arg(child, KdlValue::String(color.to_owned()));
            }
            None => inner
                .nodes_mut()
                .retain(|node| node.name().value() != "color"),
        }
    }
}

fn apply_shadow_offset(
    inner: &mut KdlDocument,
    current: Option<&NiriRuleShadowOffset>,
    desired: Option<&NiriRuleShadowOffset>,
) {
    if current == desired {
        return;
    }
    let current = current.cloned().unwrap_or_default();
    let desired = desired.cloned().unwrap_or_default();
    let desired_any = desired.x.is_some() || desired.y.is_some();
    if inner
        .nodes()
        .iter()
        .all(|node| node.name().value() != "offset")
        && !desired_any
    {
        return;
    }
    if !desired_any {
        if let Some(node) = inner.get_mut("offset") {
            if current.x != desired.x {
                remove_property(node, "x");
            }
            if current.y != desired.y {
                remove_property(node, "y");
            }
        }
        cleanup_rule_group(inner, "offset");
        return;
    }
    let node = ensure_child(inner, "offset");
    if current.x != desired.x {
        match desired.x {
            Some(x) => set_property(node, "x", number_value(x)),
            None => remove_property(node, "x"),
        }
    }
    if current.y != desired.y {
        match desired.y {
            Some(y) => set_property(node, "y", number_value(y)),
            None => remove_property(node, "y"),
        }
    }
}

fn apply_layer_rule_fields(
    children: &mut KdlDocument,
    current: &NiriLayerRule,
    desired: &NiriLayerRule,
) {
    if current.excludes != desired.excludes {
        apply_rule_excludes(children, true, &current.excludes, &desired.excludes);
    }
    apply_rule_match(
        children,
        true,
        &rule_match_from_layer(current),
        &rule_match_from_layer(desired),
    );
    apply_opt_string_child(
        children,
        "block-out-from",
        current.block_out_from.as_deref(),
        desired.block_out_from.as_deref(),
    );
    for (key, current, desired) in [
        ("opacity", current.opacity, desired.opacity),
        (
            "geometry-corner-radius",
            current.geometry_corner_radius,
            desired.geometry_corner_radius,
        ),
    ] {
        apply_opt_number_child(children, key, current, desired);
    }
    for (key, current, desired) in [
        (
            "place-within-backdrop",
            current.place_within_backdrop,
            desired.place_within_backdrop,
        ),
        (
            "baba-is-float",
            current.baba_is_float,
            desired.baba_is_float,
        ),
    ] {
        apply_opt_bool_child(children, key, current, desired);
    }
    apply_rule_shadow_named(
        children,
        "shadow",
        current.shadow.as_ref(),
        desired.shadow.as_ref(),
    );
}

fn create_layer_rule_node(rule: &NiriLayerRule) -> KdlNode {
    let mut node = new_node("layer-rule");
    let mut match_node = new_node("match");
    if let Some(namespace) = &rule.namespace {
        match_node
            .entries_mut()
            .push(quoted_prop("namespace", namespace));
    }
    if let Some(at_startup) = rule.at_startup {
        match_node
            .entries_mut()
            .push(bool_prop("at-startup", at_startup));
    }
    node.children_mut()
        .get_or_insert_with(KdlDocument::new)
        .nodes_mut()
        .push(match_node);
    let children = node.ensure_children();
    apply_layer_rule_fields(children, &NiriLayerRule::default(), rule);
    node
}

fn apply_layer_rules(
    document: &mut KdlDocument,
    current: &[NiriLayerRule],
    desired: &[NiriLayerRule],
) {
    let mut node_map = managed_node_map(document, "layer-rule", true);
    let current_keys: Vec<String> = current.iter().map(layer_rule_key).collect();
    let desired_keys: Vec<String> = desired.iter().map(layer_rule_key).collect();
    let mut current_nodes: Vec<Option<usize>> = vec![None; current.len()];
    for (index, key) in current_keys.iter().enumerate() {
        if let Some(queue) = node_map.get_mut(key.as_str()) {
            current_nodes[index] = queue.pop_front();
        }
    }
    let mut current_by_key: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, key) in current_keys.iter().enumerate() {
        current_by_key
            .entry(key.as_str())
            .or_default()
            .push_back(index);
    }
    let current_main_keys: Vec<String> = current
        .iter()
        .map(|rule| RuleMatchParts::from_layer(rule).key())
        .collect();
    let mut main_counts: HashMap<&str, usize> = HashMap::new();
    let mut main_queues: HashMap<&str, VecDeque<usize>> = HashMap::new();
    for (index, key) in current_main_keys.iter().enumerate() {
        *main_counts.entry(key.as_str()).or_insert(0) += 1;
        main_queues
            .entry(key.as_str())
            .or_default()
            .push_back(index);
    }
    let mut used_current = vec![false; current.len()];
    let mut pairings: Vec<Option<(usize, usize, usize)>> = vec![None; desired.len()];
    for (desired_index, key) in desired_keys.iter().enumerate() {
        if let Some(current_index) = current_by_key
            .get_mut(key.as_str())
            .and_then(VecDeque::pop_front)
            .filter(|index| !used_current[*index])
            && let Some(node_index) = current_nodes[current_index]
        {
            used_current[current_index] = true;
            if let Some(count) = main_counts.get_mut(current_main_keys[current_index].as_str()) {
                *count = count.saturating_sub(1);
            }
            pairings[desired_index] = Some((desired_index, current_index, node_index));
        }
    }
    for (desired_index, rule) in desired.iter().enumerate() {
        if pairings[desired_index].is_some() {
            continue;
        }
        let main = RuleMatchParts::from_layer(rule).key();
        if main_counts.get(main.as_str()).copied() != Some(1) {
            continue;
        }
        let Some(current_index) = pop_unused_index(&mut main_queues, main.as_str(), &used_current)
        else {
            continue;
        };
        let Some(node_index) = current_nodes[current_index] else {
            continue;
        };
        used_current[current_index] = true;
        if let Some(count) = main_counts.get_mut(current_main_keys[current_index].as_str()) {
            *count = count.saturating_sub(1);
        }
        pairings[desired_index] = Some((desired_index, current_index, node_index));
    }
    let mut remaining_current: VecDeque<usize> = (0..current.len())
        .filter(|index| !used_current[*index] && current_nodes[*index].is_some())
        .collect();
    for (desired_index, _) in desired.iter().enumerate() {
        if pairings[desired_index].is_some() {
            continue;
        }
        if let Some(current_index) = remaining_current.pop_front()
            && let Some(node_index) = current_nodes[current_index]
        {
            used_current[current_index] = true;
            pairings[desired_index] = Some((desired_index, current_index, node_index));
        }
    }
    for pair in pairings.iter().flatten() {
        let (desired_index, current_index, node_index) = *pair;
        let node = &mut document.nodes_mut()[node_index];
        let children = node.ensure_children();
        apply_layer_rule_fields(children, &current[current_index], &desired[desired_index]);
    }
    let mut remove_nodes: Vec<usize> = current_nodes
        .iter()
        .enumerate()
        .filter(|(index, node)| node.is_some() && !used_current[*index])
        .filter_map(|(_, node)| *node)
        .collect();
    remove_nodes.sort_unstable();
    remove_nodes.dedup();
    for node_index in remove_nodes.into_iter().rev() {
        document.nodes_mut().remove(node_index);
    }
    for (desired_index, pair) in pairings.iter().enumerate() {
        if pair.is_none() {
            document
                .nodes_mut()
                .push(create_layer_rule_node(&desired[desired_index]));
        }
    }
    reorder_managed_nodes(document, "layer-rule", true, &desired_keys);
}

fn apply_debug(
    document: &mut KdlDocument,
    current: &NiriDebug,
    desired: &NiriDebug,
    full_state: bool,
) {
    for (old, new, path) in [
        (
            current.preview_render.as_deref(),
            desired.preview_render.as_deref(),
            ["debug", "preview-render"],
        ),
        (
            current.render_drm_device.as_deref(),
            desired.render_drm_device.as_deref(),
            ["debug", "render-drm-device"],
        ),
    ] {
        apply_string_scalar(document, &path, new, old, full_state);
    }
    if current.ignored_drm_devices != desired.ignored_drm_devices
        && (full_state || !desired.ignored_drm_devices.is_empty())
    {
        let debug = ensure_node(document, "debug");
        let children = debug.ensure_children();
        let prototypes: Vec<KdlNode> = desired
            .ignored_drm_devices
            .iter()
            .map(|path| {
                let mut node = new_node("ignore-drm-device");
                push_arg(&mut node, KdlValue::String(path.clone()));
                node
            })
            .collect();
        reconcile_managed_nodes(
            children,
            |node| node.name().value() == "ignore-drm-device" && positional_string(node).is_some(),
            prototypes,
            |node| {
                (node.name().value() == "ignore-drm-device")
                    .then(|| positional_string(node))
                    .flatten()
            },
            |node| {
                (node.name().value() == "ignore-drm-device").then(|| "ignore-drm-device".to_owned())
            },
            |node, prototype| {
                set_positional_values(node, &node_positional_values(prototype));
            },
        );
    }
    for (key, old, new) in [
        (
            "dbus-interfaces-in-non-session-instances",
            current.dbus_interfaces_in_non_session_instances,
            desired.dbus_interfaces_in_non_session_instances,
        ),
        (
            "wait-for-frame-completion-before-queueing",
            current.wait_for_frame_completion_before_queueing,
            desired.wait_for_frame_completion_before_queueing,
        ),
        (
            "enable-overlay-planes",
            current.enable_overlay_planes,
            desired.enable_overlay_planes,
        ),
        (
            "disable-cursor-plane",
            current.disable_cursor_plane,
            desired.disable_cursor_plane,
        ),
        (
            "disable-direct-scanout",
            current.disable_direct_scanout,
            desired.disable_direct_scanout,
        ),
        (
            "keep-max-bpc-unchanged",
            current.keep_max_bpc_unchanged,
            desired.keep_max_bpc_unchanged,
        ),
        (
            "restrict-primary-scanout-to-matching-format",
            current.restrict_primary_scanout_to_matching_format,
            desired.restrict_primary_scanout_to_matching_format,
        ),
        (
            "force-pipewire-invalid-modifier",
            current.force_pipewire_invalid_modifier,
            desired.force_pipewire_invalid_modifier,
        ),
        (
            "emulate-zero-presentation-time",
            current.emulate_zero_presentation_time,
            desired.emulate_zero_presentation_time,
        ),
        (
            "disable-resize-throttling",
            current.disable_resize_throttling,
            desired.disable_resize_throttling,
        ),
        (
            "disable-transactions",
            current.disable_transactions,
            desired.disable_transactions,
        ),
        (
            "keep-laptop-panel-on-when-lid-is-closed",
            current.keep_laptop_panel_on_when_lid_is_closed,
            desired.keep_laptop_panel_on_when_lid_is_closed,
        ),
        (
            "disable-monitor-names",
            current.disable_monitor_names,
            desired.disable_monitor_names,
        ),
        (
            "strict-new-window-focus-policy",
            current.strict_new_window_focus_policy,
            desired.strict_new_window_focus_policy,
        ),
        (
            "honor-xdg-activation-with-invalid-serial",
            current.honor_xdg_activation_with_invalid_serial,
            desired.honor_xdg_activation_with_invalid_serial,
        ),
        (
            "deactivate-unfocused-windows",
            current.deactivate_unfocused_windows,
            desired.deactivate_unfocused_windows,
        ),
        (
            "skip-cursor-only-updates-during-vrr",
            current.skip_cursor_only_updates_during_vrr,
            desired.skip_cursor_only_updates_during_vrr,
        ),
    ] {
        apply_flag_scalar(document, &["debug", key], new, old, full_state);
    }
}

fn bool_prop(name: &str, value: bool) -> KdlEntry {
    let mut entry = KdlEntry::new_prop(name, KdlValue::Bool(value));
    entry.set_format(KdlEntryFormat {
        value_repr: if value { "true" } else { "false" }.to_owned(),
        leading: " ".to_owned(),
        autoformat_keep: true,
        ..KdlEntryFormat::default()
    });
    entry
}

fn quoted_arg(value: &str) -> KdlEntry {
    let escaped = escape_kdl(value);
    let mut entry = KdlEntry::new(KdlValue::String(value.to_owned()));
    entry.set_format(KdlEntryFormat {
        value_repr: format!("\"{escaped}\""),
        leading: " ".to_owned(),
        autoformat_keep: true,
        ..KdlEntryFormat::default()
    });
    entry
}
