//! Niri managed-subset parsing, lossless apply, and validation.

use desktop_settings_model::Error;
use desktop_settings_model::niri::{
    NiriBindAction, NiriConfig, NiriEnvVar, NiriKeybind, NiriLayerRule, NiriOutput, NiriPosition,
    NiriRuleSize, NiriSpawn, NiriValues, NiriVrr, NiriWindowRule, NiriWorkspace, apply::apply,
};

const FULL: &str = include_str!("fixtures/niri-full.kdl");

fn parsed() -> NiriConfig {
    NiriConfig::parse(FULL).expect("parse fixture")
}

#[test]
fn reads_every_managed_field() {
    let config = parsed();
    let values = config.values();

    assert_eq!(values.layout_gaps, Some(8.0));
    assert_eq!(values.layout_border_width, Some(2.0));
    assert_eq!(values.layout_focus_ring_width, Some(4.0));
    assert_eq!(values.layout_struts.left, Some(10.0));
    assert_eq!(values.layout_struts.bottom, Some(20.0));
    assert_eq!(values.animations_slowdown, Some(1.5));
    assert_eq!(values.animations_window_open_ms, Some(120));
    assert_eq!(
        values.animations_window_open_curve.as_deref(),
        Some("ease-out-expo")
    );
    assert_eq!(values.animations_window_close_ms, Some(140));
    assert_eq!(
        values.animations_window_close_curve.as_deref(),
        Some("ease-out-quad")
    );
    assert_eq!(values.keyboard_layout.as_deref(), Some("us,it"));
    assert_eq!(values.keyboard_repeat_delay, Some(300));
    assert_eq!(values.keyboard_repeat_rate, Some(40));
    assert_eq!(values.keyboard_track_layout.as_deref(), Some("global"));
    assert_eq!(values.keyboard_numlock, Some(true));
    assert_eq!(values.touchpad_tap, Some(true));
    assert_eq!(values.touchpad_natural_scroll, Some(true));
    assert_eq!(values.touchpad_dwt, Some(true));
    assert_eq!(values.touchpad_accel_speed, Some(0.2));
    assert_eq!(values.touchpad_accel_profile.as_deref(), Some("adaptive"));
    assert_eq!(values.mouse_accel_speed, Some(-0.1));
    assert_eq!(values.cursor_size, Some(24));
    assert_eq!(values.cursor_theme.as_deref(), Some("Adwaita"));
    assert_eq!(
        values.screenshot_path.as_deref(),
        Some("~/Pictures/Screenshots/%Y.png")
    );
    assert_eq!(values.hotkey_overlay_skip_at_startup, Some(true));
    assert_eq!(values.outputs.len(), 2);
    assert_eq!(values.outputs[0].name, "eDP-1");
    assert_eq!(values.outputs[0].scale, Some(1.5));
    assert_eq!(
        values.outputs[0].variable_refresh_rate,
        Some(NiriVrr::OnDemand)
    );
    assert_eq!(
        values.outputs[1].variable_refresh_rate,
        Some(NiriVrr::Always)
    );
    assert_eq!(values.environment.len(), 2);
    assert_eq!(values.environment[1].name, "DISPLAY");
    assert_eq!(values.spawn_at_startup.len(), 1);
    assert_eq!(values.keybinds.len(), 2);
    assert_eq!(values.keybinds[0].actions[0].name, "spawn");
    assert_eq!(values.gestures.hot_corners, ["top-left", "top-right"]);
    assert_eq!(values.gestures.dnd_edge_view_scroll.delay_ms, Some(100));
    assert_eq!(
        values.gestures.dnd_edge_workspace_switch.trigger_height,
        Some(50.0)
    );
}

#[test]
fn unchanged_apply_is_byte_identical() {
    let config = parsed();

    let rendered = apply(&config, config.values()).expect("apply unchanged");

    assert_eq!(rendered, FULL);
}

#[test]
fn changing_scalars_preserves_comments_and_unknown_nodes() {
    let config = parsed();
    let mut values = config.values().clone();
    values.layout_gaps = Some(24.0);
    values.screenshot_path = Some("~/Pictures/new.png".to_owned());
    values.touchpad_tap = Some(false);
    values.animations_window_open_ms = Some(200);

    let rendered = apply(&config, &values).expect("apply changes");

    assert!(rendered.contains("gaps 24"));
    assert!(rendered.contains("duration-ms 200"));
    assert!(rendered.contains("screenshot-path \"~/Pictures/new.png\""));
    assert!(rendered.contains("// keep me"));
    assert!(rendered.contains("include \"extra.kdl\""));
    assert!(rendered.contains("background-color \"#000000\""));
    assert!(!rendered.contains("        tap\n"));

    let reparsed = NiriConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().layout_gaps, Some(24.0));
    assert_eq!(reparsed.values().touchpad_tap, None);
    assert_eq!(
        reparsed.values().screenshot_path.as_deref(),
        Some("~/Pictures/new.png")
    );
}

#[test]
fn all_scalar_fields_round_trip() {
    let config = parsed();
    let mut values = config.values().clone();
    values.layout_gaps = Some(21.0);
    values.layout_border_width = Some(3.0);
    values.layout_focus_ring_width = Some(5.0);
    values.layout_struts.left = Some(11.0);
    values.layout_struts.right = Some(12.0);
    values.layout_struts.top = Some(13.0);
    values.layout_struts.bottom = Some(14.0);
    values.animations_off = Some(true);
    values.animations_slowdown = Some(2.0);
    values.animations_window_open_ms = Some(210);
    values.animations_window_open_curve = Some("linear".to_owned());
    values.animations_window_close_ms = Some(220);
    values.animations_window_close_curve = Some("linear".to_owned());
    values.keyboard_layout = Some("us".to_owned());
    values.keyboard_repeat_delay = Some(400);
    values.keyboard_repeat_rate = Some(50);
    values.keyboard_track_layout = Some("window".to_owned());
    values.keyboard_numlock = Some(true);
    values.touchpad_tap = Some(true);
    values.touchpad_natural_scroll = Some(true);
    values.touchpad_dwt = Some(true);
    values.touchpad_accel_speed = Some(0.5);
    values.touchpad_accel_profile = Some("flat".to_owned());
    values.mouse_accel_speed = Some(0.4);
    values.mouse_accel_profile = Some("adaptive".to_owned());
    values.mouse_natural_scroll = Some(true);
    values.cursor_size = Some(32);
    values.cursor_theme = Some("Breeze".to_owned());
    values.screenshot_path = Some("~/Pictures/new.png".to_owned());
    values.hotkey_overlay_skip_at_startup = Some(true);
    values.gestures.hot_corners = vec!["bottom-right".to_owned()];
    values.gestures.dnd_edge_view_scroll.trigger_width = Some(40.0);
    values.gestures.dnd_edge_view_scroll.delay_ms = Some(120);
    values.gestures.dnd_edge_view_scroll.max_speed = Some(1600.0);
    values.gestures.dnd_edge_workspace_switch.trigger_height = Some(60.0);
    values.gestures.dnd_edge_workspace_switch.delay_ms = Some(120);
    values.gestures.dnd_edge_workspace_switch.max_speed = Some(1600.0);

    let rendered = apply(&config, &values).expect("apply all scalars");
    let reparsed = match NiriConfig::parse(&rendered) {
        Ok(config) => config,
        Err(error) => {
            let diagnostics = kdl::KdlDocument::parse(&rendered).err().map(|error| {
                error
                    .diagnostics
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{:?} at {:?}: {}",
                            diagnostic.severity,
                            diagnostic.span,
                            diagnostic.message.as_deref().unwrap_or("?")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            });
            panic!("{error}\n{diagnostics:?}\n---\n{rendered}")
        }
    };

    assert_eq!(reparsed.values(), &values);
}

#[test]
fn output_optional_fields_can_be_cleared() {
    let config = parsed();
    let mut values = config.values().clone();
    values.outputs[0].scale = None;
    values.outputs[0].mode = None;
    values.outputs[0].transform = None;
    values.outputs[0].position = None;
    values.outputs[0].variable_refresh_rate = None;

    let rendered = apply(&config, &values).expect("clear output fields");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse cleared output");

    assert_eq!(reparsed.values().outputs[0].scale, None);
    assert_eq!(reparsed.values().outputs[0].mode, None);
    assert_eq!(reparsed.values().outputs[0].transform, None);
    assert_eq!(reparsed.values().outputs[0].position, None);
    assert_eq!(reparsed.values().outputs[0].variable_refresh_rate, None);
}

#[test]
fn enabling_a_flag_clears_a_false_argument() {
    let config = NiriConfig::parse("input {\n    touchpad {\n        tap false\n    }\n}\n")
        .expect("parse flag");
    let mut values = config.values().clone();
    values.touchpad_tap = Some(true);

    let rendered = apply(&config, &values).expect("enable flag");

    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse flag")
            .values()
            .touchpad_tap,
        Some(true)
    );
}

#[test]
fn missing_managed_nodes_are_inserted() {
    let config = NiriConfig::parse("// empty\n").expect("parse empty");
    let values = NiriValues {
        layout_gaps: Some(16.0),
        keyboard_layout: Some("us".to_owned()),
        animations_off: Some(true),
        screenshot_path: Some("~/shot.png".to_owned()),
        ..NiriValues::default()
    };

    let rendered = apply(&config, &values).expect("apply into empty");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse inserted config");

    assert!(rendered.starts_with("// empty\n"));
    assert_eq!(reparsed.values().layout_gaps, Some(16.0));
    assert_eq!(reparsed.values().keyboard_layout.as_deref(), Some("us"));
    assert_eq!(reparsed.values().animations_off, Some(true));
    assert_eq!(
        reparsed.values().screenshot_path.as_deref(),
        Some("~/shot.png")
    );
}

#[test]
fn outputs_environment_spawn_and_binds_round_trip() {
    let config = parsed();
    let mut values = config.values().clone();
    values.outputs[0].scale = Some(2.0);
    values.outputs[0].position = Some(NiriPosition { x: 100, y: 50 });
    values.outputs[0].variable_refresh_rate = Some(NiriVrr::Always);
    values.outputs.push(NiriOutput {
        name: "DP-1".to_owned(),
        mode: Some("2560x1440@144".to_owned()),
        scale: Some(1.0),
        position: Some(NiriPosition { x: 1920, y: 0 }),
        transform: Some("normal".to_owned()),
        variable_refresh_rate: Some(NiriVrr::OnDemand),
    });
    values.environment.push(NiriEnvVar {
        name: "MOZ_ENABLE_WAYLAND".to_owned(),
        value: "1".to_owned(),
    });
    values.spawn_at_startup.push(NiriSpawn {
        command: vec!["swaybg".to_owned(), "-i".to_owned(), "wall.png".to_owned()],
    });
    values.keybinds.push(NiriKeybind {
        key: "Mod+Return".to_owned(),
        actions: vec![NiriBindAction {
            name: "spawn".to_owned(),
            args: vec!["foot".to_owned()],
        }],
    });
    values.gestures.hot_corners = vec!["bottom-right".to_owned()];
    values.gestures.dnd_edge_view_scroll.max_speed = Some(2000.0);

    let rendered = apply(&config, &values).expect("apply lists");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse lists");

    assert_eq!(reparsed.values(), &values);
    assert!(rendered.contains("// unknown output setting, preserved"));
}

#[test]
fn removing_an_output_keeps_the_rest() {
    let config = parsed();
    let mut values = config.values().clone();
    values.outputs.retain(|output| output.name == "eDP-1");

    let rendered = apply(&config, &values).expect("remove output");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse removed output");

    assert_eq!(reparsed.values().outputs, values.outputs);
    assert!(!rendered.contains("HDMI-A-1"));
}

#[test]
fn invalid_kdl_is_an_error() {
    let error = NiriConfig::parse("layout {\n").expect_err("invalid KDL");

    assert!(matches!(error, Error::Kdl(_)));
}

#[test]
fn invalid_values_are_rejected_before_rendering() {
    let config = NiriConfig::parse("").expect("parse empty");
    let values = NiriValues {
        layout_gaps: Some(-1.0),
        ..NiriValues::default()
    };

    let error = apply(&config, &values).expect_err("negative gaps");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn malformed_keybind_is_rejected() {
    let config = NiriConfig::parse("").expect("parse empty");
    let values = NiriValues {
        keybinds: vec![NiriKeybind {
            key: "Mod+Q".to_owned(),
            actions: Vec::new(),
        }],
        ..NiriValues::default()
    };

    let error = apply(&config, &values).expect_err("empty action list");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn reads_and_writes_misc_scalars() {
    let source = "clipboard {\n    disable-primary\n}\noverview {\n    zoom 0.5\n}\nxwayland-satellite {\n    off\n    path \"/usr/bin/xwayland-satellite\"\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    let values = config.values();
    assert_eq!(values.clipboard_disable_primary, Some(true));
    assert_eq!(values.overview_zoom, Some(0.5));
    assert_eq!(values.xwayland_satellite_off, Some(true));

    let mut desired = values.clone();
    desired.clipboard_disable_primary = Some(false);
    desired.overview_zoom = Some(0.75);
    desired.xwayland_satellite_path = Some("/opt/xwayland".to_owned());
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse niri");
    assert_eq!(reparsed.values().overview_zoom, Some(0.75));
}

#[test]
fn reads_and_writes_input_extras() {
    let source = "input {\n    disable-power-key-handling\n    workspace-auto-back-and-forth\n    mod-key \"Super\"\n    mod-key-nested \"Alt\"\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    let values = config.values();
    assert_eq!(values.input_disable_power_key, Some(true));
    assert_eq!(values.input_mod_key.as_deref(), Some("Super"));

    let mut desired = values.clone();
    desired.input_mod_key = Some("Alt".to_owned());
    desired.input_workspace_back_and_forth = Some(false);
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().input_mod_key.as_deref(), Some("Alt"));
}

#[test]
fn reads_and_writes_trackpoint() {
    let source = "input {\n    trackpoint {\n        natural-scroll\n        accel-speed 0.2\n        accel-profile \"adaptive\"\n        left-handed\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().input_trackpoint.natural_scroll, Some(true));
    assert_eq!(config.values().input_trackpoint.accel_speed, Some(0.2));

    let mut desired = config.values().clone();
    desired.input_trackpoint.scroll_button = Some(2);
    desired.input_trackpoint.middle_emulation = Some(true);
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().input_trackpoint.scroll_button, Some(2));
}

#[test]
fn reads_and_writes_trackball() {
    let source = "input {\n    trackball {\n        left-handed\n        scroll-method \"button\"\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().input_trackball.left_handed, Some(true));
    let mut desired = config.values().clone();
    desired.input_trackball.middle_emulation = Some(true);
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().input_trackball.middle_emulation,
        Some(true)
    );
}

#[test]
fn reads_and_writes_tablet_and_touch() {
    let source = "input {\n    tablet {\n        map-to-output \"eDP-1\"\n        left-handed\n    }\n    touch {\n        tap\n        dwt\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().input_tablet.left_handed, Some(true));
    assert_eq!(config.values().input_touch.tap, Some(true));

    let mut desired = config.values().clone();
    desired.input_touch.middle_emulation = Some(true);
    desired.input_tablet.off = Some(true);
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().input_touch.middle_emulation, Some(true));
}

#[test]
fn reads_and_writes_named_workspaces() {
    let source = "workspace \"web\" {\n    open-on-output \"eDP-1\"\n}\nworkspace \"code\"\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().workspaces.len(), 2);
    assert_eq!(
        config.values().workspaces[0].open_on_output.as_deref(),
        Some("eDP-1")
    );

    let mut desired = config.values().clone();
    desired.workspaces.push(NiriWorkspace {
        name: "chat".to_owned(),
        open_on_output: None,
    });
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().workspaces.len(), 3);
}

#[test]
fn reads_and_writes_window_rules_and_preserves_unsupported() {
    let source = "window-rule {\n    match app-id=\"firefox\"\n    open-floating true\n}\nwindow-rule {\n    match is-active=true\n    open-maximized true\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().window_rules.len(), 1);
    assert_eq!(config.values().window_rules[0].open_floating, Some(true));

    let mut desired = config.values().clone();
    desired.window_rules[0].open_floating = Some(false);
    desired.window_rules.push(NiriWindowRule {
        app_id: Some("Alacritty".to_owned()),
        title: None,
        open_on_workspace: Some("web".to_owned()),
        ..NiriWindowRule::default()
    });
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered.clone()).expect("reparse");
    assert!(rendered.contains("match is-active=true"), "{rendered}");
    assert_eq!(reparsed.values().window_rules.len(), 2);
}

#[test]
fn parses_rendered_window_rules() {
    let source = "window-rule {\n    match is-active=true\n    open-maximized true\n}\n\n    window-rule {\n\n    match app-id=\"firefox\"\n}\n\n    window-rule {\n\n    match app-id=\"Alacritty\"\n\n    open-on-workspace \"web\"\n}\n";
    NiriConfig::parse(source).expect("rendered rules");
}

#[test]
fn parses_minimal_window_rule() {
    let source = "    window-rule {\n\n    match app-id=\"firefox\"\n}\n";
    NiriConfig::parse(source).expect("minimal rule");
}

#[test]
fn reads_and_writes_window_rule_sizes() {
    let source =
        "window-rule {\n    match app-id=\"firefox\"\n    min-width 400\n    max-width 1600\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().window_rules[0].min_width, Some(400));
    let mut desired = config.values().clone();
    desired.window_rules[0].max_height = Some(900);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules[0].max_height, Some(900));
}

#[test]
fn reads_and_writes_window_rule_border() {
    let source = "window-rule {\n    match app-id=\"firefox\"\n    border {\n        width 2\n        color \"#ff0000\"\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().window_rules[0].border_width, Some(2.0));
    let mut desired = config.values().clone();
    desired.window_rules[0].focus_ring_width = Some(3.0);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().window_rules[0].focus_ring_width,
        Some(3.0)
    );
}

#[test]
fn reads_and_writes_window_rule_default_sizes_and_opacity() {
    let source = "window-rule {\n    match app-id=\"firefox\"\n    default-column-width { fixed 1200; }\n    opacity 0.9\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    let rule = &config.values().window_rules[0];
    assert_eq!(
        rule.default_column_width.as_ref().unwrap().fixed,
        Some(1200)
    );
    assert_eq!(rule.opacity, Some(0.9));
    let mut desired = config.values().clone();
    desired.window_rules[0].default_window_height = Some(NiriRuleSize {
        fixed: None,
        proportion: Some(0.5),
    });
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().window_rules[0]
            .default_window_height
            .as_ref()
            .unwrap()
            .proportion,
        Some(0.5)
    );
}

#[test]
fn reads_and_writes_window_rule_shadow() {
    let source = "window-rule {\n    match app-id=\"firefox\"\n    shadow {\n        softness 10\n        color \"#000000\"\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(
        config.values().window_rules[0]
            .shadow
            .as_ref()
            .unwrap()
            .softness,
        Some(10.0)
    );
    let mut desired = config.values().clone();
    desired.window_rules[0]
        .shadow
        .get_or_insert_with(Default::default)
        .off = Some(true);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().window_rules[0]
            .shadow
            .as_ref()
            .unwrap()
            .off,
        Some(true)
    );
}

#[test]
fn reads_and_writes_layer_rules() {
    let source = "layer-rule {\n    match namespace=\"notifications\"\n    opacity 0.8\n    block-out-from \"screen-capture\"\n    shadow {\n        softness 5\n    }\n}\nlayer-rule {\n    match layer-shell=true\n    opacity 1.0\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().layer_rules.len(), 1);
    assert_eq!(config.values().layer_rules[0].opacity, Some(0.8));
    let mut desired = config.values().clone();
    desired.layer_rules[0].geometry_corner_radius = Some(12.0);
    desired.layer_rules.push(NiriLayerRule {
        namespace: Some("bar".to_owned()),
        opacity: Some(0.5),
        ..NiriLayerRule::default()
    });
    let rendered = apply(&config, &desired).expect("apply");
    assert!(rendered.contains("layer-shell=true"));
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().layer_rules.len(), 2);
}

#[test]
fn reads_and_writes_overview_backdrop_and_shadow() {
    let source = "overview {\n    backdrop-color \"#112233\"\n    workspace-shadow {\n        softness 5\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(
        config.values().overview_backdrop_color.as_deref(),
        Some("#112233")
    );
    let mut desired = config.values().clone();
    desired
        .overview_workspace_shadow
        .get_or_insert_with(Default::default)
        .off = Some(true);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    let shadow = reparsed
        .values()
        .overview_workspace_shadow
        .clone()
        .expect("shadow");
    assert!(shadow.off.unwrap_or(false));
}

#[test]
fn reads_and_writes_debug_flags() {
    let source = "debug {\n    enable-overlay-planes\n    disable-direct-scanout\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().debug.enable_overlay_planes, Some(true));
    let mut desired = config.values().clone();
    desired.debug.disable_transactions = Some(true);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().debug.disable_transactions, Some(true));
}

#[test]
fn reads_and_writes_debug_paths() {
    let source = "debug {\n    preview-render \"screencast\"\n    render-drm-device \"/dev/dri/renderD129\"\n    ignore-drm-device \"/dev/dri/card1\"\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(
        config.values().debug.preview_render.as_deref(),
        Some("screencast")
    );
    let mut desired = config.values().clone();
    desired
        .debug
        .ignored_drm_devices
        .push("/dev/dri/card2".to_owned());
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().debug.ignored_drm_devices.len(), 2);
}

#[test]
fn reads_and_writes_window_rule_match_flags() {
    let source = "window-rule {\n    match app-id=\"firefox\" is-active=true is-urgent=true\n    opacity 0.9\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().window_rules[0].is_active, Some(true));
    let mut desired = config.values().clone();
    desired.window_rules[0].is_focused = Some(false);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert!(reparsed.values().window_rules[0].is_focused.is_none());
}

#[test]
fn reads_and_writes_tablet_calibration_and_touch_extras() {
    let source = "input {\n    tablet {\n        calibration-matrix 1 0 0 0 1 0\n    }\n    touch {\n        click-method \"button-areas\"\n        accel-speed 0.2\n        scroll-method \"edge\"\n        drag\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(
        config
            .values()
            .input_tablet
            .calibration_matrix
            .as_ref()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        config.values().input_touch.click_method.as_deref(),
        Some("button-areas")
    );
    let mut desired = config.values().clone();
    desired.input_touch.scroll_factor = Some(1.5);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().input_touch.scroll_factor, Some(1.5));
}

#[test]
fn created_window_rule_round_trips() {
    let config = NiriConfig::parse("layout {\n    gaps 8\n}\n").expect("parse");
    let mut desired = config.values().clone();
    desired.window_rules.push(NiriWindowRule {
        app_id: Some("firefox".to_owned()),
        title: Some("Gmail".to_owned()),
        open_floating: Some(true),
        ..NiriWindowRule::default()
    });
    let rendered = apply(&config, &desired).expect("apply");
    println!("{rendered}");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules.len(), 1);
    assert_eq!(
        reparsed.values().window_rules[0].app_id.as_deref(),
        Some("firefox")
    );
}
