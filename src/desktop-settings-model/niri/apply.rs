//! Lossless Niri KDL applier.

use kdl::{KdlDocument, KdlEntry, KdlEntryFormat, KdlNode, KdlNodeFormat, KdlValue};

use super::read::NiriConfig;
use super::values::{
    NiriBindAction, NiriDebug, NiriEdgeGesture, NiriEnvVar, NiriFloatingPosition, NiriGestures,
    NiriKeybind, NiriLayerRule, NiriOutput, NiriPosition, NiriRuleMatch, NiriRuleShadow, NiriSpawn,
    NiriStruts, NiriTabIndicatorRule, NiriTablet, NiriTouch, NiriTrackpoint, NiriValues, NiriVrr,
    NiriWindowRule, NiriWorkspace,
};
use crate::error::Error;

/// Render `values` into the document, changing only fields that differ.
pub fn apply(config: &NiriConfig, values: &NiriValues) -> Result<String, Error> {
    validate(values)?;
    if &config.values == values {
        return Ok(config.source.clone());
    }

    let mut document = config.document.clone();
    apply_scalars(&mut document, &config.values, values);
    if values.workspaces != config.values.workspaces {
        apply_workspaces(&mut document, &values.workspaces);
    }
    if differs_ref(
        values.overview_backdrop_color.as_deref(),
        config.values.overview_backdrop_color.as_deref(),
    ) {
        match values.overview_backdrop_color.as_deref() {
            Some(color) => set_string(&mut document, &["overview", "backdrop-color"], color),
            None => remove_path(&mut document, &["overview", "backdrop-color"]),
        }
    }
    if values.overview_workspace_shadow != config.values.overview_workspace_shadow {
        let overview = ensure_path(&mut document, &["overview"]);
        let children = overview.ensure_children();
        match values.overview_workspace_shadow.as_ref() {
            Some(shadow) => apply_rule_shadow_named(children, "workspace-shadow", Some(shadow)),
            None => children
                .nodes_mut()
                .retain(|node| node.name().value() != "workspace-shadow"),
        }
    }
    if values.layer_rules != config.values.layer_rules {
        apply_layer_rules(
            &mut document,
            &config.values.layer_rules,
            &values.layer_rules,
        );
    }
    if values.debug != config.values.debug {
        apply_debug(&mut document, &config.values.debug, &values.debug);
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
    if values.environment != config.values.environment {
        apply_environment(&mut document, &values.environment);
    }
    if values.spawn_at_startup != config.values.spawn_at_startup {
        apply_spawn(&mut document, &values.spawn_at_startup);
    }
    if values.keybinds != config.values.keybinds {
        apply_keybinds(&mut document, &values.keybinds);
    }
    apply_gestures(&mut document, &config.values.gestures, &values.gestures);

    Ok(document.to_string())
}

fn apply_scalars(document: &mut KdlDocument, current: &NiriValues, desired: &NiriValues) {
    if differs(desired.layout_gaps, current.layout_gaps) {
        set_number(
            document,
            &["layout", "gaps"],
            desired.layout_gaps.expect("checked"),
        );
    }
    if differs(desired.animations_off, current.animations_off) {
        set_flag(
            document,
            &["animations", "off"],
            desired.animations_off == Some(true),
        );
    }
    if differs(desired.animations_slowdown, current.animations_slowdown) {
        set_number(
            document,
            &["animations", "slowdown"],
            desired.animations_slowdown.expect("checked"),
        );
    }
    if differs(
        desired.animations_window_open_ms,
        current.animations_window_open_ms,
    ) {
        set_integer(
            document,
            &["animations", "window-open", "duration-ms"],
            desired.animations_window_open_ms.expect("checked"),
        );
    }
    if differs_ref(
        desired.animations_window_open_curve.as_deref(),
        current.animations_window_open_curve.as_deref(),
    ) {
        set_string(
            document,
            &["animations", "window-open", "curve"],
            desired
                .animations_window_open_curve
                .as_deref()
                .expect("checked"),
        );
    }
    if differs(
        desired.animations_window_close_ms,
        current.animations_window_close_ms,
    ) {
        set_integer(
            document,
            &["animations", "window-close", "duration-ms"],
            desired.animations_window_close_ms.expect("checked"),
        );
    }
    if differs_ref(
        desired.animations_window_close_curve.as_deref(),
        current.animations_window_close_curve.as_deref(),
    ) {
        set_string(
            document,
            &["animations", "window-close", "curve"],
            desired
                .animations_window_close_curve
                .as_deref()
                .expect("checked"),
        );
    }
    if differs(
        desired.clipboard_disable_primary,
        current.clipboard_disable_primary,
    ) {
        set_flag(
            document,
            &["clipboard", "disable-primary"],
            desired.clipboard_disable_primary == Some(true),
        );
    }
    if differs(
        desired.input_disable_power_key,
        current.input_disable_power_key,
    ) {
        set_flag(
            document,
            &["input", "disable-power-key-handling"],
            desired.input_disable_power_key == Some(true),
        );
    }
    if differs(
        desired.input_workspace_back_and_forth,
        current.input_workspace_back_and_forth,
    ) {
        set_flag(
            document,
            &["input", "workspace-auto-back-and-forth"],
            desired.input_workspace_back_and_forth == Some(true),
        );
    }
    if differs_ref(
        desired.input_mod_key.as_deref(),
        current.input_mod_key.as_deref(),
    ) {
        set_string(
            document,
            &["input", "mod-key"],
            desired.input_mod_key.as_deref().expect("checked"),
        );
    }
    if differs_ref(
        desired.input_mod_key_nested.as_deref(),
        current.input_mod_key_nested.as_deref(),
    ) {
        set_string(
            document,
            &["input", "mod-key-nested"],
            desired.input_mod_key_nested.as_deref().expect("checked"),
        );
    }
    if desired.input_trackpoint != current.input_trackpoint {
        apply_pointer(
            document,
            "trackpoint",
            &current.input_trackpoint,
            &desired.input_trackpoint,
        );
    }
    if desired.input_trackball != current.input_trackball {
        apply_pointer(
            document,
            "trackball",
            &current.input_trackball,
            &desired.input_trackball,
        );
    }
    if desired.input_tablet != current.input_tablet {
        apply_tablet(document, &current.input_tablet, &desired.input_tablet);
    }
    if desired.input_touch != current.input_touch {
        apply_touch(document, &current.input_touch, &desired.input_touch);
    }
    if differs(desired.overview_zoom, current.overview_zoom) {
        set_number(
            document,
            &["overview", "zoom"],
            desired.overview_zoom.expect("checked"),
        );
    }
    if differs(
        desired.xwayland_satellite_off,
        current.xwayland_satellite_off,
    ) {
        set_flag(
            document,
            &["xwayland-satellite", "off"],
            desired.xwayland_satellite_off == Some(true),
        );
    }
    if differs_ref(
        desired.xwayland_satellite_path.as_deref(),
        current.xwayland_satellite_path.as_deref(),
    ) {
        set_string(
            document,
            &["xwayland-satellite", "path"],
            desired.xwayland_satellite_path.as_deref().expect("checked"),
        );
    }
    for (desired, current, path) in [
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
    ] {
        if differs(desired, current) {
            set_flag(document, path, desired == Some(true));
        }
    }
    if differs(desired.touchpad_accel_speed, current.touchpad_accel_speed) {
        set_number(
            document,
            &["input", "touchpad", "accel-speed"],
            desired.touchpad_accel_speed.expect("checked"),
        );
    }
    if differs_ref(
        desired.touchpad_accel_profile.as_deref(),
        current.touchpad_accel_profile.as_deref(),
    ) {
        set_string(
            document,
            &["input", "touchpad", "accel-profile"],
            desired.touchpad_accel_profile.as_deref().expect("checked"),
        );
    }
    if differs(desired.mouse_accel_speed, current.mouse_accel_speed) {
        set_number(
            document,
            &["input", "mouse", "accel-speed"],
            desired.mouse_accel_speed.expect("checked"),
        );
    }
    if differs_ref(
        desired.mouse_accel_profile.as_deref(),
        current.mouse_accel_profile.as_deref(),
    ) {
        set_string(
            document,
            &["input", "mouse", "accel-profile"],
            desired.mouse_accel_profile.as_deref().expect("checked"),
        );
    }
    if differs(desired.cursor_size, current.cursor_size) {
        set_integer(
            document,
            &["cursor", "xcursor-size"],
            desired.cursor_size.expect("checked"),
        );
    }
    if differs_ref(
        desired.cursor_theme.as_deref(),
        current.cursor_theme.as_deref(),
    ) {
        set_string(
            document,
            &["cursor", "xcursor-theme"],
            desired.cursor_theme.as_deref().expect("checked"),
        );
    }
    if differs_ref(
        desired.keyboard_layout.as_deref(),
        current.keyboard_layout.as_deref(),
    ) {
        let path = ["input", "keyboard", "xkb", "layout"];
        let layout = desired.keyboard_layout.as_deref().expect("checked");
        if layout.is_empty() {
            remove_path(document, &path);
        } else {
            set_string(document, &path, layout);
        }
    }
    if differs(desired.keyboard_repeat_delay, current.keyboard_repeat_delay) {
        set_integer(
            document,
            &["input", "keyboard", "repeat-delay"],
            desired.keyboard_repeat_delay.expect("checked"),
        );
    }
    if differs(desired.keyboard_repeat_rate, current.keyboard_repeat_rate) {
        set_integer(
            document,
            &["input", "keyboard", "repeat-rate"],
            desired.keyboard_repeat_rate.expect("checked"),
        );
    }
    if differs_ref(
        desired.keyboard_track_layout.as_deref(),
        current.keyboard_track_layout.as_deref(),
    ) {
        set_string(
            document,
            &["input", "keyboard", "track-layout"],
            desired.keyboard_track_layout.as_deref().expect("checked"),
        );
    }
    if differs(desired.layout_border_width, current.layout_border_width) {
        set_number(
            document,
            &["layout", "border", "width"],
            desired.layout_border_width.expect("checked"),
        );
    }
    if differs(
        desired.layout_focus_ring_width,
        current.layout_focus_ring_width,
    ) {
        set_number(
            document,
            &["layout", "focus-ring", "width"],
            desired.layout_focus_ring_width.expect("checked"),
        );
    }
    if differs_ref(
        desired.screenshot_path.as_deref(),
        current.screenshot_path.as_deref(),
    ) {
        set_string(
            document,
            &["screenshot-path"],
            desired.screenshot_path.as_deref().expect("checked"),
        );
    }
    apply_struts(document, &current.layout_struts, &desired.layout_struts);
}

fn apply_struts(document: &mut KdlDocument, current: &NiriStruts, desired: &NiriStruts) {
    for (desired, current, name) in [
        (desired.left, current.left, "left"),
        (desired.right, current.right, "right"),
        (desired.top, current.top, "top"),
        (desired.bottom, current.bottom, "bottom"),
    ] {
        if differs(desired, current) {
            set_number(
                document,
                &["layout", "struts", name],
                desired.expect("checked"),
            );
        }
    }
}

fn apply_outputs(document: &mut KdlDocument, current: &[NiriOutput], desired: &[NiriOutput]) {
    let names: Vec<&str> = desired.iter().map(|output| output.name.as_str()).collect();
    document.nodes_mut().retain(|node| {
        if node.name().value() != "output" {
            return true;
        }
        node.entries()
            .first()
            .and_then(|entry| entry.value().as_string())
            .is_none_or(|name| names.contains(&name))
    });

    for output in desired {
        let previous = current.iter().find(|item| item.name == output.name);
        let node = ensure_output(document, &output.name);
        if previous.map_or(output.mode.is_some(), |item| item.mode != output.mode) {
            match &output.mode {
                Some(mode) => set_child_string(node, "mode", mode),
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
    }
}

fn ensure_output<'a>(document: &'a mut KdlDocument, name: &str) -> &'a mut KdlNode {
    let existing = document.nodes().iter().position(|node| {
        node.name().value() == "output"
            && node
                .entries()
                .first()
                .and_then(|entry| entry.value().as_string())
                == Some(name)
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
    let names: Vec<&str> = desired.iter().map(|item| item.name.as_str()).collect();
    children
        .nodes_mut()
        .retain(|node| names.contains(&node.name().value()));
    for variable in desired {
        let node = ensure_child(children, &variable.name);
        set_arg(node, KdlValue::String(variable.value.clone()));
    }
}

fn apply_spawn(document: &mut KdlDocument, desired: &[NiriSpawn]) {
    let index = document
        .nodes()
        .iter()
        .position(|node| node.name().value() == "spawn-at-startup");
    document
        .nodes_mut()
        .retain(|node| node.name().value() != "spawn-at-startup");
    let nodes: Vec<KdlNode> = desired
        .iter()
        .map(|spawn| {
            let mut node = new_node("spawn-at-startup");
            for argument in &spawn.command {
                push_arg(&mut node, KdlValue::String(argument.clone()));
            }
            node
        })
        .collect();
    match index {
        Some(index) => {
            for (offset, node) in nodes.into_iter().enumerate() {
                document.nodes_mut().insert(index + offset, node);
            }
        }
        None => document.nodes_mut().extend(nodes),
    }
}

fn apply_keybinds(document: &mut KdlDocument, desired: &[NiriKeybind]) {
    let root = ensure_node(document, "binds");
    let children = root.ensure_children();
    let keys: Vec<&str> = desired.iter().map(|bind| bind.key.as_str()).collect();
    children
        .nodes_mut()
        .retain(|node| keys.contains(&node.name().value()));
    for bind in desired {
        let index = children
            .nodes()
            .iter()
            .position(|node| node.name().value() == bind.key);
        let node = match index {
            Some(index) => &mut children.nodes_mut()[index],
            None => {
                children.nodes_mut().push(new_node(bind.key.as_str()));
                let last = children.nodes().len() - 1;
                &mut children.nodes_mut()[last]
            }
        };
        let mut actions = KdlDocument::new();
        for action in &bind.actions {
            let mut action_node = new_node(action.name.as_str());
            for argument in &action.args {
                push_arg(&mut action_node, KdlValue::String(argument.clone()));
            }
            actions.nodes_mut().push(action_node);
        }
        node.set_children(actions);
    }
}

fn apply_gestures(document: &mut KdlDocument, current: &NiriGestures, desired: &NiriGestures) {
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
    );
    apply_edge_gesture(
        document,
        "dnd-edge-workspace-switch",
        &current.dnd_edge_workspace_switch,
        &desired.dnd_edge_workspace_switch,
    );
}

fn apply_edge_gesture(
    document: &mut KdlDocument,
    name: &str,
    current: &NiriEdgeGesture,
    desired: &NiriEdgeGesture,
) {
    for (desired, current, field) in [
        (
            desired.trigger_width,
            current.trigger_width,
            "trigger-width",
        ),
        (
            desired.trigger_height,
            current.trigger_height,
            "trigger-height",
        ),
        (
            desired.delay_ms.map(f64::from),
            current.delay_ms.map(f64::from),
            "delay-ms",
        ),
        (desired.max_speed, current.max_speed, "max-speed"),
    ] {
        if differs(desired, current) {
            let value = desired.expect("checked");
            let path = ["gestures", name, field];
            if field == "delay-ms" {
                set_integer(
                    document,
                    &path,
                    u32::try_from(value as i128).expect("validated delay"),
                );
            } else {
                set_number(document, &path, value);
            }
        }
    }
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
    if let Some(entry) = node.entries_mut().first_mut() {
        update_entry(entry, value);
    } else {
        node.push(value.clone());
        if let Some(entry) = node.entries_mut().last_mut() {
            update_entry(entry, value);
        }
    }
}

fn set_property(node: &mut KdlNode, name: &str, value: KdlValue) {
    if let Some(entry) = node.entries_mut().iter_mut().find(|entry| {
        entry
            .name()
            .is_some_and(|entry_name| entry_name.value() == name)
    }) {
        update_entry(entry, value);
    } else {
        node.push(KdlEntry::new_prop(name, value));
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
        KdlValue::String(value) => {
            let mut repr = String::from("\"");
            for character in value.chars() {
                match character {
                    '\\' => repr.push_str("\\\\"),
                    '"' => repr.push_str("\\\""),
                    '\n' => repr.push_str("\\n"),
                    '\r' => repr.push_str("\\r"),
                    '\t' => repr.push_str("\\t"),
                    _ => repr.push(character),
                }
            }
            repr.push('"');
            repr
        }
        KdlValue::Integer(_) | KdlValue::Float(_) | KdlValue::Null => value.to_string(),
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

fn differs<T: PartialEq>(desired: Option<T>, current: Option<T>) -> bool {
    desired.is_some_and(|value| current != Some(value))
}

fn differs_ref<T: PartialEq + ?Sized>(desired: Option<&T>, current: Option<&T>) -> bool {
    desired.is_some_and(|value| current != Some(value))
}

fn validate(values: &NiriValues) -> Result<(), Error> {
    validate_rules(values)?;
    check_number(values.layout_gaps, 0.0, 65535.0, "layout.gaps")?;
    check_number(values.animations_slowdown, 0.0, 10.0, "animations.slowdown")?;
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
    check_number(
        values.layout_border_width,
        0.0,
        65535.0,
        "layout.border.width",
    )?;
    check_number(
        values.layout_focus_ring_width,
        0.0,
        65535.0,
        "layout.focus-ring.width",
    )?;
    for (value, name) in [
        (values.layout_struts.left, "layout.struts.left"),
        (values.layout_struts.right, "layout.struts.right"),
        (values.layout_struts.top, "layout.struts.top"),
        (values.layout_struts.bottom, "layout.struts.bottom"),
    ] {
        check_number(value, -65535.0, 65535.0, name)?;
    }
    check_u32(values.animations_window_open_ms, 60_000, "window-open")?;
    check_u32(values.animations_window_close_ms, 60_000, "window-close")?;
    check_u32(values.cursor_size, 512, "cursor.size")?;
    check_u32(values.keyboard_repeat_delay, 5000, "keyboard.repeat-delay")?;
    check_u32(values.keyboard_repeat_rate, 5000, "keyboard.repeat-rate")?;
    check_optional_string(
        values.animations_window_open_curve.as_deref(),
        64,
        "window-open.curve",
    )?;
    check_optional_string(
        values.animations_window_close_curve.as_deref(),
        64,
        "window-close.curve",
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
        check_optional_string(output.transform.as_deref(), 32, "output.transform")?;
        check_number(output.scale, 0.0, 10.0, "output.scale")?;
    }
    for variable in &values.environment {
        check_name(&variable.name, 128, "environment name")?;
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
    for bind in &values.keybinds {
        check_keybind(bind)?;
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

fn check_keybind(bind: &NiriKeybind) -> Result<(), Error> {
    if bind.key.is_empty()
        || bind.key.len() > 128
        || !bind
            .key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "+-_ :".contains(character))
    {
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

fn check_action(action: &NiriBindAction) -> Result<(), Error> {
    if action.name.is_empty()
        || action.name.len() > 128
        || !action
            .name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character))
    {
        return Err(Error::Invalid("invalid bind action".into()));
    }
    if action.args.len() > 64 {
        return Err(Error::Invalid("too many bind action arguments".into()));
    }
    for argument in &action.args {
        check_string(argument, 4096, "bind action argument")?;
    }
    Ok(())
}

fn check_edge_gesture(gesture: &NiriEdgeGesture, name: &str) -> Result<(), Error> {
    check_number(gesture.trigger_width, 0.0, 65535.0, name)?;
    check_number(gesture.trigger_height, 0.0, 65535.0, name)?;
    check_u32(gesture.delay_ms, 60_000, name)?;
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

fn validate_rules(values: &NiriValues) -> Result<(), Error> {
    for rule in &values.window_rules {
        for exclude in &rule.excludes {
            validate_rule_match(exclude, false)?;
        }
        if let Some(position) = &rule.default_floating_position
            && (position.x.is_none() || position.y.is_none())
        {
            return Err(Error::Invalid(
                "default-floating-position needs both x and y".to_owned(),
            ));
        }
        if let Some(opacity) = rule.opacity
            && !(0.0..=1.0).contains(&opacity)
        {
            return Err(Error::Invalid(
                "window rule opacity must be 0..1".to_owned(),
            ));
        }
        if let Some(factor) = rule.scroll_factor
            && !(0.0..=100.0).contains(&factor)
        {
            return Err(Error::Invalid(
                "window rule scroll-factor must be 0..100".to_owned(),
            ));
        }
        if let Some(radius) = rule.geometry_corner_radius
            && radius < 0.0
        {
            return Err(Error::Invalid(
                "window rule corner radius cannot be negative".to_owned(),
            ));
        }
    }
    for rule in &values.layer_rules {
        for exclude in &rule.excludes {
            validate_rule_match(exclude, true)?;
        }
        if let Some(opacity) = rule.opacity
            && !(0.0..=1.0).contains(&opacity)
        {
            return Err(Error::Invalid("layer rule opacity must be 0..1".to_owned()));
        }
        if let Some(radius) = rule.geometry_corner_radius
            && radius < 0.0
        {
            return Err(Error::Invalid(
                "layer rule corner radius cannot be negative".to_owned(),
            ));
        }
    }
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
) {
    set_flag(
        document,
        &["input", device, "off"],
        desired.off == Some(true),
    );
    set_flag(
        document,
        &["input", device, "natural-scroll"],
        desired.natural_scroll == Some(true),
    );
    set_flag(
        document,
        &["input", device, "scroll-button-lock"],
        desired.scroll_button_lock == Some(true),
    );
    set_flag(
        document,
        &["input", device, "left-handed"],
        desired.left_handed == Some(true),
    );
    set_flag(
        document,
        &["input", device, "middle-emulation"],
        desired.middle_emulation == Some(true),
    );
    if differs(desired.accel_speed, current.accel_speed) {
        set_number(
            document,
            &["input", device, "accel-speed"],
            desired.accel_speed.expect("checked"),
        );
    }
    if differs_ref(
        desired.accel_profile.as_deref(),
        current.accel_profile.as_deref(),
    ) {
        set_string(
            document,
            &["input", device, "accel-profile"],
            desired.accel_profile.as_deref().expect("checked"),
        );
    }
    if differs_ref(
        desired.scroll_method.as_deref(),
        current.scroll_method.as_deref(),
    ) {
        set_string(
            document,
            &["input", device, "scroll-method"],
            desired.scroll_method.as_deref().expect("checked"),
        );
    }
    if differs(desired.scroll_button, current.scroll_button) {
        set_integer(
            document,
            &["input", device, "scroll-button"],
            desired.scroll_button.expect("checked"),
        );
    }
}

fn apply_tablet(document: &mut KdlDocument, current: &NiriTablet, desired: &NiriTablet) {
    if differs(desired.off, current.off) {
        set_flag(
            document,
            &["input", "tablet", "off"],
            desired.off == Some(true),
        );
    }
    if differs_ref(
        desired.map_to_output.as_deref(),
        current.map_to_output.as_deref(),
    ) {
        set_string(
            document,
            &["input", "tablet", "map-to-output"],
            desired.map_to_output.as_deref().expect("checked"),
        );
    }
    if differs(desired.left_handed, current.left_handed) {
        set_flag(
            document,
            &["input", "tablet", "left-handed"],
            desired.left_handed == Some(true),
        );
    }
    if desired.calibration_matrix != current.calibration_matrix {
        match &desired.calibration_matrix {
            Some(matrix) => {
                let node = ensure_path(document, &["input", "tablet", "calibration-matrix"]);
                node.entries_mut().clear();
                for value in matrix {
                    node.push(KdlEntry::new(KdlValue::Float(*value)));
                }
            }
            None => remove_path(document, &["input", "tablet", "calibration-matrix"]),
        }
    }
}

fn apply_touch(document: &mut KdlDocument, current: &NiriTouch, desired: &NiriTouch) {
    for (desired, current, key) in [
        (desired.off, current.off, "off"),
        (desired.tap, current.tap, "tap"),
        (desired.dwt, current.dwt, "dwt"),
        (desired.dwtp, current.dwtp, "dwtp"),
        (desired.drag_lock, current.drag_lock, "drag-lock"),
        (
            desired.natural_scroll,
            current.natural_scroll,
            "natural-scroll",
        ),
        (desired.left_handed, current.left_handed, "left-handed"),
        (
            desired.disabled_on_external_mouse,
            current.disabled_on_external_mouse,
            "disabled-on-external-mouse",
        ),
        (
            desired.middle_emulation,
            current.middle_emulation,
            "middle-emulation",
        ),
    ] {
        if differs(desired, current) {
            set_flag(document, &["input", "touch", key], desired == Some(true));
        }
    }
    for (value, key) in [
        (desired.click_method.as_deref(), "click-method"),
        (desired.accel_profile.as_deref(), "accel-profile"),
        (desired.scroll_method.as_deref(), "scroll-method"),
        (desired.tap_button_map.as_deref(), "tap-button-map"),
    ] {
        match value {
            Some(value) => set_string(document, &["input", "touch", key], value),
            None => remove_path(document, &["input", "touch", key]),
        }
    }
    for (value, key) in [
        (desired.accel_speed, "accel-speed"),
        (desired.scroll_factor, "scroll-factor"),
    ] {
        match value {
            Some(value) => set_number(document, &["input", "touch", key], value),
            None => remove_path(document, &["input", "touch", key]),
        }
    }
    match desired.scroll_button {
        Some(value) => set_integer(document, &["input", "touch", "scroll-button"], value),
        None => remove_path(document, &["input", "touch", "scroll-button"]),
    }
    for (value, key) in [
        (desired.drag, "drag"),
        (desired.scroll_button_lock, "scroll-button-lock"),
    ] {
        if differs(
            value,
            if key == "drag" {
                current.drag
            } else {
                current.scroll_button_lock
            },
        ) {
            set_flag(document, &["input", "touch", key], value == Some(true));
        }
    }
}

fn apply_workspaces(document: &mut KdlDocument, desired: &[NiriWorkspace]) {
    let names: Vec<&str> = desired.iter().map(|item| item.name.as_str()).collect();
    document.nodes_mut().retain(|node| {
        if node.name().value() != "workspace" {
            return true;
        }
        node.entries()
            .first()
            .and_then(|entry| entry.value().as_string())
            .is_none_or(|name| names.contains(&name))
    });
    for workspace in desired {
        let node = ensure_workspace(document, &workspace.name);
        match &workspace.open_on_output {
            Some(output) => set_child_string(node, "open-on-output", output),
            None => remove_child(node, "open-on-output"),
        }
    }
}

fn ensure_workspace<'a>(document: &'a mut KdlDocument, name: &str) -> &'a mut KdlNode {
    let index = document.nodes().iter().position(|node| {
        node.name().value() == "workspace"
            && node
                .entries()
                .first()
                .and_then(|entry| entry.value().as_string())
                == Some(name)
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

fn match_identity(node: &KdlNode) -> Option<(Option<String>, Option<String>)> {
    let match_node = node.children()?.get("match")?;
    let mut app_id = None;
    let mut title = None;
    for entry in match_node.entries() {
        match entry.name()?.value() {
            "app-id" => app_id = entry.value().as_string().map(str::to_owned),
            "title" => title = entry.value().as_string().map(str::to_owned),
            "is-active"
            | "is-focused"
            | "is-active-in-column"
            | "is-floating"
            | "is-window-cast-target"
            | "is-urgent"
            | "at-startup" => {}
            _ => return None,
        }
    }
    (app_id.is_some() || title.is_some()).then_some((app_id, title))
}

fn window_rule_index(document: &KdlDocument, rule: &NiriWindowRule) -> Option<usize> {
    document.nodes().iter().position(|node| {
        node.name().value() == "window-rule"
            && match_identity(node) == Some((rule.app_id.clone(), rule.title.clone()))
    })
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

fn apply_rule_excludes(children: &mut KdlDocument, layer: bool, excludes: &[NiriRuleMatch]) {
    children
        .nodes_mut()
        .retain(|node| node.name().value() != "exclude");
    for matched in excludes {
        let mut node = new_node("exclude");
        push_match_props(&mut node, matched, layer);
        children.nodes_mut().push(node);
    }
}

fn apply_floating_position(children: &mut KdlDocument, position: Option<&NiriFloatingPosition>) {
    match position {
        Some(position) => {
            let node = ensure_child(children, "default-floating-position");
            node.entries_mut().retain(|entry| {
                entry
                    .name()
                    .is_none_or(|name| !matches!(name.value(), "x" | "y" | "relative-to"))
            });
            if let Some(x) = position.x {
                node.entries_mut().push(number_prop("x", x));
            }
            if let Some(y) = position.y {
                node.entries_mut().push(number_prop("y", y));
            }
            if let Some(relative_to) = &position.relative_to {
                node.entries_mut()
                    .push(quoted_prop("relative-to", relative_to));
            }
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != "default-floating-position"),
    }
}

fn apply_rule_tab_indicator(children: &mut KdlDocument, tab: Option<&NiriTabIndicatorRule>) {
    match tab {
        Some(tab) => {
            let node = ensure_child(children, "tab-indicator");
            let inner = node.ensure_children();
            for (value, key) in [
                (tab.active_color.as_deref(), "active-color"),
                (tab.inactive_color.as_deref(), "inactive-color"),
                (tab.urgent_color.as_deref(), "urgent-color"),
            ] {
                set_rule_child_string(inner, key, value);
            }
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != "tab-indicator"),
    }
}

fn apply_window_rules(
    document: &mut KdlDocument,
    current: &[NiriWindowRule],
    desired: &[NiriWindowRule],
) {
    for removed in current.iter().filter(|rule| {
        !desired
            .iter()
            .any(|candidate| candidate.app_id == rule.app_id && candidate.title == rule.title)
    }) {
        if let Some(index) = window_rule_index(document, removed) {
            document.nodes_mut().remove(index);
        }
    }
    for rule in desired {
        let index = window_rule_index(document, rule).unwrap_or_else(|| {
            let mut node = new_node("window-rule");
            let mut match_node = new_node("match");
            if let Some(app_id) = &rule.app_id {
                match_node.entries_mut().push(quoted_prop("app-id", app_id));
            }
            if let Some(title) = &rule.title {
                match_node.entries_mut().push(quoted_prop("title", title));
            }
            node.children_mut()
                .get_or_insert_with(KdlDocument::new)
                .nodes_mut()
                .push(match_node);
            document.nodes_mut().push(node);
            document.nodes().len() - 1
        });
        let node = &mut document.nodes_mut()[index];
        let children = node.ensure_children();
        let match_node = ensure_child(children, "match");
        match_node.entries_mut().retain(|entry| {
            entry.name().is_none_or(|name| {
                !matches!(
                    name.value(),
                    "app-id"
                        | "title"
                        | "is-active"
                        | "is-focused"
                        | "is-active-in-column"
                        | "is-floating"
                        | "is-window-cast-target"
                        | "is-urgent"
                        | "at-startup"
                )
            })
        });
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
        apply_rule_excludes(children, false, &rule.excludes);
        for (value, key) in [
            (rule.open_on_output.as_deref(), "open-on-output"),
            (rule.open_on_workspace.as_deref(), "open-on-workspace"),
            (
                rule.default_column_display.as_deref(),
                "default-column-display",
            ),
            (rule.block_out_from.as_deref(), "block-out-from"),
        ] {
            set_rule_child_string(children, key, value);
        }
        for (size, key) in [
            (rule.default_column_width.as_ref(), "default-column-width"),
            (rule.default_window_height.as_ref(), "default-window-height"),
        ] {
            match size {
                Some(size) => {
                    let node = ensure_child(children, key);
                    let inner = node.ensure_children();
                    inner
                        .nodes_mut()
                        .retain(|node| !matches!(node.name().value(), "fixed" | "proportion"));
                    if let Some(fixed) = size.fixed {
                        let child = ensure_child(inner, "fixed");
                        set_arg(child, KdlValue::Integer(i128::from(fixed)));
                    }
                    if let Some(proportion) = size.proportion {
                        let child = ensure_child(inner, "proportion");
                        set_arg(child, KdlValue::Float(proportion));
                    }
                }
                None => children
                    .nodes_mut()
                    .retain(|node| node.name().value() != key),
            }
        }
        apply_rule_shadow(children, rule.shadow.as_ref());
        apply_rule_tab_indicator(children, rule.tab_indicator.as_ref());
        apply_floating_position(children, rule.default_floating_position.as_ref());
        for (value, key) in [
            (rule.opacity, "opacity"),
            (rule.geometry_corner_radius, "geometry-corner-radius"),
            (rule.scroll_factor, "scroll-factor"),
        ] {
            set_rule_child_number(children, key, value);
        }
        for (group, width, color) in [
            ("border", rule.border_width, rule.border_color.as_deref()),
            (
                "focus-ring",
                rule.focus_ring_width,
                rule.focus_ring_color.as_deref(),
            ),
        ] {
            if width.is_none() && color.is_none() {
                children
                    .nodes_mut()
                    .retain(|node| node.name().value() != group);
            } else {
                let node = ensure_child(children, group);
                let inner = node.ensure_children();
                match width {
                    Some(width) => {
                        let child = ensure_child(inner, "width");
                        set_arg(child, KdlValue::Float(width));
                    }
                    None => inner
                        .nodes_mut()
                        .retain(|node| node.name().value() != "width"),
                }
                match color {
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
        for (value, key) in [
            (rule.min_width, "min-width"),
            (rule.min_height, "min-height"),
            (rule.max_width, "max-width"),
            (rule.max_height, "max-height"),
        ] {
            match value {
                Some(value) => {
                    let child = ensure_child(children, key);
                    set_arg(child, KdlValue::Integer(i128::from(value)));
                }
                None => children
                    .nodes_mut()
                    .retain(|node| node.name().value() != key),
            }
        }
        for (value, key) in [
            (rule.open_maximized, "open-maximized"),
            (rule.open_maximized_to_edges, "open-maximized-to-edges"),
            (rule.open_fullscreen, "open-fullscreen"),
            (rule.open_floating, "open-floating"),
            (rule.open_focused, "open-focused"),
            (
                rule.draw_border_with_background,
                "draw-border-with-background",
            ),
            (rule.clip_to_geometry, "clip-to-geometry"),
            (rule.baba_is_float, "baba-is-float"),
            (rule.variable_refresh_rate, "variable-refresh-rate"),
            (rule.tiled_state, "tiled-state"),
        ] {
            set_rule_child_bool(children, key, value);
        }
    }
}

fn escape_kdl(value: &str) -> String {
    let mut escaped = String::new();
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control() => escaped.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => escaped.push(c),
        }
    }
    escaped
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

fn number_prop(name: &str, value: f64) -> KdlEntry {
    let value = number_value(value);
    let repr = value_repr(&value);
    let mut entry = KdlEntry::new_prop(name, value);
    entry.set_format(KdlEntryFormat {
        value_repr: repr,
        leading: " ".to_owned(),
        autoformat_keep: true,
        ..KdlEntryFormat::default()
    });
    entry
}

fn apply_rule_shadow(children: &mut KdlDocument, shadow: Option<&NiriRuleShadow>) {
    apply_rule_shadow_named(children, "shadow", shadow);
}

fn apply_rule_shadow_named(
    children: &mut KdlDocument,
    group: &str,
    shadow: Option<&NiriRuleShadow>,
) {
    match shadow {
        Some(shadow) => {
            let node = ensure_child(children, group);
            let inner = node.ensure_children();
            if shadow.off == Some(true) {
                let child = ensure_child(inner, "off");
                child.entries_mut().clear();
            } else {
                inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "off");
            }
            match &shadow.offset {
                Some(offset) => {
                    let node = ensure_child(inner, "offset");
                    node.entries_mut().retain(|entry| {
                        entry
                            .name()
                            .is_none_or(|name| !matches!(name.value(), "x" | "y"))
                    });
                    if let Some(x) = offset.x {
                        node.entries_mut().push(number_prop("x", x));
                    }
                    if let Some(y) = offset.y {
                        node.entries_mut().push(number_prop("y", y));
                    }
                }
                None => inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "offset"),
            }
            for (value, key) in [(shadow.softness, "softness"), (shadow.spread, "spread")] {
                match value {
                    Some(value) => {
                        let child = ensure_child(inner, key);
                        set_arg(child, KdlValue::Float(value));
                    }
                    None => inner.nodes_mut().retain(|node| node.name().value() != key),
                }
            }
            match shadow.color.as_deref() {
                Some(color) => {
                    let child = ensure_child(inner, "color");
                    set_arg(child, KdlValue::String(color.to_owned()));
                }
                None => inner
                    .nodes_mut()
                    .retain(|node| node.name().value() != "color"),
            }
        }
        None => children
            .nodes_mut()
            .retain(|node| node.name().value() != group),
    }
}

fn layer_identity(node: &KdlNode) -> Option<String> {
    let match_node = node.children()?.get("match")?;
    let mut namespace = None;
    for entry in match_node.entries() {
        match entry.name()?.value() {
            "namespace" => namespace = entry.value().as_string().map(str::to_owned),
            "at-startup" => {}
            _ => return None,
        }
    }
    namespace
}

fn layer_rule_index(document: &KdlDocument, rule: &NiriLayerRule) -> Option<usize> {
    document.nodes().iter().position(|node| {
        node.name().value() == "layer-rule" && layer_identity(node) == rule.namespace.clone()
    })
}

fn apply_layer_rules(
    document: &mut KdlDocument,
    current: &[NiriLayerRule],
    desired: &[NiriLayerRule],
) {
    for removed in current.iter().filter(|rule| {
        !desired
            .iter()
            .any(|candidate| candidate.namespace == rule.namespace)
    }) {
        if let Some(index) = layer_rule_index(document, removed) {
            document.nodes_mut().remove(index);
        }
    }
    for rule in desired {
        let index = layer_rule_index(document, rule).unwrap_or_else(|| {
            let mut node = new_node("layer-rule");
            let mut match_node = new_node("match");
            if let Some(namespace) = &rule.namespace {
                match_node
                    .entries_mut()
                    .push(quoted_prop("namespace", namespace));
            }
            node.children_mut()
                .get_or_insert_with(KdlDocument::new)
                .nodes_mut()
                .push(match_node);
            document.nodes_mut().push(node);
            document.nodes().len() - 1
        });
        let node = &mut document.nodes_mut()[index];
        let children = node.ensure_children();
        let match_node = ensure_child(children, "match");
        match_node
            .entries_mut()
            .retain(|entry| entry.name().is_none_or(|name| name.value() != "at-startup"));
        if let Some(value) = rule.at_startup {
            match_node
                .entries_mut()
                .push(bool_prop("at-startup", value));
        }
        apply_rule_excludes(children, true, &rule.excludes);
        for (value, key) in [
            (rule.opacity, "opacity"),
            (rule.geometry_corner_radius, "geometry-corner-radius"),
        ] {
            set_rule_child_number(children, key, value);
        }
        set_rule_child_string(children, "block-out-from", rule.block_out_from.as_deref());
        for (value, key) in [
            (rule.place_within_backdrop, "place-within-backdrop"),
            (rule.baba_is_float, "baba-is-float"),
        ] {
            set_rule_child_bool(children, key, value);
        }
        apply_rule_shadow(children, rule.shadow.as_ref());
    }
}

fn apply_debug(document: &mut KdlDocument, current: &NiriDebug, desired: &NiriDebug) {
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
        if old != new {
            match new {
                Some(value) => set_string(document, &path, value),
                None => remove_path(document, &path),
            }
        }
    }
    if current.ignored_drm_devices != desired.ignored_drm_devices {
        let debug = ensure_node(document, "debug");
        let children = debug.ensure_children();
        children
            .nodes_mut()
            .retain(|node| node.name().value() != "ignore-drm-device");
        for path in &desired.ignored_drm_devices {
            let mut node = new_node("ignore-drm-device");
            node.push(KdlEntry::new(KdlValue::String(path.clone())));
            children.nodes_mut().push(node);
        }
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
        if old != new {
            set_flag(document, &["debug", key], new == Some(true));
        }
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
