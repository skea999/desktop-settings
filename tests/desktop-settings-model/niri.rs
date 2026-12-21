//! Niri managed-subset parsing, lossless apply, and validation.

use desktop_settings_model::Error;
use desktop_settings_model::niri::{
    NiriAnimation, NiriBindAction, NiriBindArg, NiriConfig, NiriDebug, NiriEdgeGesture, NiriEnvVar,
    NiriFloatingPosition, NiriGestures, NiriGradient, NiriHotCorners, NiriKeybind, NiriLayerRule,
    NiriLayoutBorder, NiriLayoutInsertHint, NiriLayoutPart, NiriLayoutShadow,
    NiriLayoutTabIndicator, NiriOutput, NiriPosition, NiriRecentWindowAction, NiriRecentWindowBind,
    NiriRecentWindowFilter, NiriRecentWindowScope, NiriRuleMatch, NiriRuleShadow,
    NiriRuleShadowOffset, NiriRuleSize, NiriSpawn, NiriSpring, NiriStruts, NiriTabIndicatorRule,
    NiriValues, NiriVrr, NiriWindowRule, NiriWorkspace,
    apply::{apply, apply_full},
};

const FULL: &str = include_str!("fixtures/niri-full.kdl");
const FERALOS_CONFIG: &str = include_str!("fixtures/feralos-niri-config.kdl");
const FERALOS_BASE: &str = include_str!("fixtures/feralos-niri-base.kdl");

fn parsed() -> NiriConfig {
    NiriConfig::parse(FULL).expect("parse fixture")
}

#[test]
fn feralos_niri_fixture_config_and_base_parse() {
    assert!(FERALOS_CONFIG.contains("include \"/usr/share/niri/base.kdl\""));
    let config = NiriConfig::parse(FERALOS_CONFIG).expect("parse FeralOS niri skel config");
    assert_eq!(config.values().cursor_size, Some(24));
    assert_eq!(config.values().cursor_theme.as_deref(), Some("Adwaita"));

    let base = NiriConfig::parse(FERALOS_BASE).expect("parse FeralOS niri base");
    assert!(!base.values().keybinds.is_empty());
    assert_eq!(
        base.values()
            .keybinds
            .iter()
            .find(|bind| bind.key == "Mod+T")
            .and_then(|bind| bind.actions.first())
            .map(|action| action.name.as_str()),
        Some("spawn")
    );
}

fn base_config() -> NiriConfig {
    NiriConfig::parse("layout {\n    gaps 8\n}\n").expect("parse")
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
        ..NiriOutput::default()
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
            args: vec!["foot".into()],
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
fn duplicate_environment_names_preserve_existing_entries_and_reject_new_ones() {
    let source = r#"environment {
    // keep first duplicate
    FOO "1"
    // keep second duplicate
    FOO "2"
    BAR "3"
}
layout {
    gaps 8
}
"#;
    let config = NiriConfig::parse(source).expect("parse duplicate environment");
    assert_eq!(
        config.values().environment,
        [
            NiriEnvVar {
                name: "FOO".to_owned(),
                value: "1".to_owned(),
            },
            NiriEnvVar {
                name: "FOO".to_owned(),
                value: "2".to_owned(),
            },
            NiriEnvVar {
                name: "BAR".to_owned(),
                value: "3".to_owned(),
            },
        ]
    );

    let mut unrelated = config.values().clone();
    unrelated.layout_gaps = Some(16.0);
    let rendered = apply(&config, &unrelated).expect("unrelated edit with duplicate environment");
    for marker in ["// keep first duplicate", "// keep second duplicate"] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse unrelated edit");
    assert_eq!(reparsed.values().environment, config.values().environment);
    assert_eq!(reparsed.values().layout_gaps, Some(16.0));

    let mut changed = config.values().clone();
    changed.environment = vec![
        NiriEnvVar {
            name: "FOO".to_owned(),
            value: "10".to_owned(),
        },
        NiriEnvVar {
            name: "FOO".to_owned(),
            value: "20".to_owned(),
        },
        NiriEnvVar {
            name: "BAR".to_owned(),
            value: "30".to_owned(),
        },
    ];
    let rendered = apply(&config, &changed).expect("update duplicate environment");
    let first_comment = rendered
        .find("// keep first duplicate")
        .expect("first comment");
    let first_value = rendered.find("FOO \"10\"").expect("first value");
    let second_comment = rendered
        .find("// keep second duplicate")
        .expect("second comment");
    let second_value = rendered.find("FOO \"20\"").expect("second value");
    assert!(
        first_comment < first_value
            && first_value < second_comment
            && second_comment < second_value,
        "{rendered}"
    );
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse changed environment")
            .values()
            .environment,
        changed.environment
    );

    let mut removed = config.values().clone();
    removed.environment = vec![
        NiriEnvVar {
            name: "FOO".to_owned(),
            value: "2".to_owned(),
        },
        NiriEnvVar {
            name: "BAR".to_owned(),
            value: "3".to_owned(),
        },
    ];
    let rendered = apply(&config, &removed).expect("remove one duplicate environment");
    assert!(rendered.contains("// keep second duplicate"), "{rendered}");
    assert!(!rendered.contains("// keep first duplicate"), "{rendered}");
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse removed environment")
            .values()
            .environment,
        removed.environment
    );

    let mut extra = config.values().clone();
    extra.environment.push(NiriEnvVar {
        name: "FOO".to_owned(),
        value: "3".to_owned(),
    });
    let error = apply(&config, &extra).expect_err("new duplicate environment name");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(
        error
            .to_string()
            .contains("duplicate environment name `FOO`"),
        "{error}"
    );

    let duplicate = NiriValues {
        environment: vec![
            NiriEnvVar {
                name: "FOO".to_owned(),
                value: "1".to_owned(),
            },
            NiriEnvVar {
                name: "FOO".to_owned(),
                value: "2".to_owned(),
            },
        ],
        ..NiriValues::default()
    };
    let error = apply(&NiriConfig::parse("").expect("empty"), &duplicate)
        .expect_err("duplicate environment in desired state");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(
        error
            .to_string()
            .contains("duplicate environment name `FOO`"),
        "{error}"
    );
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
fn duplicate_keybind_keys_are_rejected() {
    let source = r#"binds {
    Mod+Q { close-window; }
}
"#;
    let config = NiriConfig::parse(source).expect("parse binds");
    assert_eq!(config.values().keybinds.len(), 1);
    let mut duplicate = config.values().clone();
    duplicate.keybinds.push(NiriKeybind {
        key: "Mod+Q".to_owned(),
        actions: vec![NiriBindAction {
            name: "spawn".to_owned(),
            args: vec!["foot".into()],
        }],
    });
    let error = apply(&config, &duplicate).expect_err("duplicate keybind key");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(
        error.to_string().contains("duplicate keybind key `Mod+Q`"),
        "{error}"
    );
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
    let source = "input {\n    tablet {\n        map-to-output \"eDP-1\"\n        left-handed\n    }\n    touch {\n        off\n        calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0\n        map-to-output \"eDP-1\"\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    assert_eq!(config.values().input_tablet.left_handed, Some(true));
    assert_eq!(config.values().input_touch.off, Some(true));
    assert_eq!(
        config.values().input_touch.map_to_output.as_deref(),
        Some("eDP-1")
    );
    assert_eq!(
        config
            .values()
            .input_touch
            .calibration_matrix
            .as_ref()
            .unwrap()
            .len(),
        6
    );

    let mut desired = config.values().clone();
    desired.input_touch.map_to_output = Some("DP-1".to_owned());
    desired.input_touch.calibration_matrix = Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    desired.input_tablet.off = Some(true);
    let rendered = apply(&config, &desired).expect("apply niri");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().input_touch.map_to_output.as_deref(),
        Some("DP-1")
    );
    assert_eq!(
        reparsed.values().input_touch.calibration_matrix,
        desired.input_touch.calibration_matrix
    );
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
        layout: None,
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
    let source = "window-rule {\n    match app-id=\"firefox\"\n    border {\n        width 2\n        active-color \"#ff0000\"\n        inactive-color \"#00ff00\"\n        urgent-color \"#0000ff\"\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse niri");
    let rule = &config.values().window_rules[0];
    assert_eq!(rule.border_width, Some(2.0));
    assert_eq!(rule.border_active_color.as_deref(), Some("#ff0000"));
    assert_eq!(rule.border_inactive_color.as_deref(), Some("#00ff00"));
    assert_eq!(rule.border_urgent_color.as_deref(), Some("#0000ff"));
    let mut desired = config.values().clone();
    desired.window_rules[0].focus_ring_width = Some(3.0);
    desired.window_rules[0].focus_ring_active_color = Some("#abcdef".to_owned());
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    let rule = &reparsed.values().window_rules[0];
    assert_eq!(rule.focus_ring_width, Some(3.0));
    assert_eq!(rule.focus_ring_active_color.as_deref(), Some("#abcdef"));
    assert_eq!(rule.border_active_color.as_deref(), Some("#ff0000"));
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
fn partial_apply_preserves_unrelated_debug_values() {
    let source = r#"debug {
    preview-render "screencast"
    render-drm-device "/dev/dri/renderD129"
    enable-overlay-planes
    disable-direct-scanout
}
"#;
    let config = NiriConfig::parse(source).expect("parse debug");
    let partial = NiriValues {
        debug: NiriDebug {
            disable_transactions: Some(true),
            ..NiriDebug::default()
        },
        ..NiriValues::default()
    };
    let rendered = apply(&config, &partial).expect("partial debug apply");
    for marker in [
        "preview-render \"screencast\"",
        "render-drm-device \"/dev/dri/renderD129\"",
        "enable-overlay-planes",
        "disable-direct-scanout",
        "disable-transactions",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse partial debug");
    assert_eq!(
        reparsed.values().debug.preview_render.as_deref(),
        Some("screencast")
    );
    assert_eq!(
        reparsed.values().debug.render_drm_device.as_deref(),
        Some("/dev/dri/renderD129")
    );
    assert_eq!(reparsed.values().debug.enable_overlay_planes, Some(true));
    assert_eq!(reparsed.values().debug.disable_direct_scanout, Some(true));
    assert_eq!(reparsed.values().debug.disable_transactions, Some(true));

    let mut desired = config.values().clone();
    desired.debug.preview_render = None;
    let rendered = apply_full(&config, &desired).expect("full debug apply");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse full debug");
    assert_eq!(reparsed.values().debug.preview_render, None);
    assert_eq!(
        reparsed.values().debug.render_drm_device.as_deref(),
        Some("/dev/dri/renderD129")
    );
    assert_eq!(reparsed.values().debug.enable_overlay_planes, Some(true));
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
    assert_eq!(reparsed.values().window_rules[0].is_focused, Some(false));
}

#[test]
fn reads_and_writes_tablet_calibration_and_touch_extras() {
    let source = "input {\n    tablet {\n        calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0\n    }\n    touch {\n        off\n        calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0\n        map-to-output \"eDP-1\"\n    }\n}\n";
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
        config
            .values()
            .input_touch
            .calibration_matrix
            .as_ref()
            .unwrap(),
        &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
    );
    let mut desired = config.values().clone();
    desired.input_touch.calibration_matrix = Some(vec![0.5, 0.0, 0.0, 0.0, 0.5, 0.0]);
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().input_touch.calibration_matrix,
        desired.input_touch.calibration_matrix
    );
    assert_eq!(
        reparsed.values().input_touch.map_to_output.as_deref(),
        Some("eDP-1")
    );
}

#[test]
fn created_window_rule_round_trips() {
    let config = base_config();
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

#[test]
fn reads_and_writes_window_rule_extras_and_excludes() {
    let source = r##"window-rule {
    match app-id="firefox"
    exclude title="~" is-floating=false
    exclude is-active=true is-focused=false is-active-in-column=true is-window-cast-target=true is-urgent=true at-startup=true
    tab-indicator {
        active-color "#ff0000"
        inactive-color "#00ff00"
        urgent-color "#0000ff"
        active-gradient from="#000000" to="#ffffff"
    }
    shadow {
        draw-behind-window true
    }
    draw-border-with-background true
    default-column-display "tabbed"
    default-floating-position x=100 y=-200 relative-to="bottom-left"
    geometry-corner-radius 12
    clip-to-geometry true
    baba-is-float true
    block-out-from "screen-capture"
    variable-refresh-rate true
    scroll-factor 0.75
    tiled-state true
    unknown-child 42
}
"##;
    let config = NiriConfig::parse(source).expect("parse");
    let rule = &config.values().window_rules[0];
    assert_eq!(rule.excludes.len(), 2);
    assert_eq!(rule.excludes[0].title.as_deref(), Some("~"));
    assert_eq!(rule.excludes[0].is_floating, Some(false));
    assert_eq!(rule.excludes[1].is_active, Some(true));
    assert_eq!(rule.excludes[1].is_focused, Some(false));
    assert_eq!(rule.excludes[1].at_startup, Some(true));
    assert_eq!(
        rule.tab_indicator
            .as_ref()
            .and_then(|tab| tab.active_color.as_deref()),
        Some("#ff0000")
    );
    assert_eq!(
        rule.tab_indicator.as_ref().unwrap().urgent_color.as_deref(),
        Some("#0000ff")
    );
    assert_eq!(rule.draw_border_with_background, Some(true));
    assert_eq!(rule.default_column_display.as_deref(), Some("tabbed"));
    assert_eq!(
        rule.default_floating_position
            .as_ref()
            .unwrap()
            .relative_to
            .as_deref(),
        Some("bottom-left")
    );
    assert_eq!(
        rule.default_floating_position.as_ref().and_then(|p| p.x),
        Some(100.0)
    );
    assert_eq!(rule.geometry_corner_radius, Some(12.0));
    assert_eq!(rule.clip_to_geometry, Some(true));
    assert_eq!(rule.baba_is_float, Some(true));
    assert_eq!(rule.block_out_from.as_deref(), Some("screen-capture"));
    assert_eq!(rule.variable_refresh_rate, Some(true));
    assert_eq!(rule.scroll_factor, Some(0.75));
    assert_eq!(rule.tiled_state, Some(true));

    let mut desired = config.values().clone();
    let updated = &mut desired.window_rules[0];
    updated.excludes.push(NiriRuleMatch {
        app_id: Some("bar".to_owned()),
        ..Default::default()
    });
    updated.tab_indicator.as_mut().unwrap().inactive_color = Some("#123456".to_owned());
    updated.default_column_display = Some("normal".to_owned());
    updated.default_floating_position = Some(NiriFloatingPosition {
        x: Some(-10.0),
        y: Some(20.0),
        relative_to: Some("top-right".to_owned()),
    });
    updated.clip_to_geometry = Some(false);
    updated.scroll_factor = Some(1.5);
    updated.tiled_state = Some(false);
    updated.shadow = Some(NiriRuleShadow {
        offset: Some(NiriRuleShadowOffset {
            x: Some(3.0),
            y: Some(-4.0),
        }),
        softness: Some(8.0),
        ..Default::default()
    });

    let rendered = apply(&config, &desired).expect("apply");
    assert!(rendered.contains("unknown-child 42"), "{rendered}");
    assert!(rendered.contains("active-gradient"), "{rendered}");
    assert!(rendered.contains("draw-behind-window true"), "{rendered}");
    assert!(rendered.contains("clip-to-geometry false"), "{rendered}");
    assert!(rendered.contains("offset x=3 y=-4"), "{rendered}");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules, desired.window_rules);
}

#[test]
fn reads_and_writes_layer_rule_extras_and_shadow_offset() {
    let source = r##"layer-rule {
    match namespace="notifications"
    exclude namespace="osd" at-startup=true
    shadow {
        offset x=3 y=-4
        softness 8
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse");
    let rule = &config.values().layer_rules[0];
    assert_eq!(rule.excludes.len(), 1);
    assert_eq!(rule.excludes[0].namespace.as_deref(), Some("osd"));
    assert_eq!(rule.excludes[0].at_startup, Some(true));
    let offset = rule
        .shadow
        .as_ref()
        .and_then(|shadow| shadow.offset.as_ref())
        .expect("offset");
    assert_eq!(offset.x, Some(3.0));
    assert_eq!(offset.y, Some(-4.0));

    let mut desired = config.values().clone();
    desired.layer_rules[0].excludes.push(NiriRuleMatch {
        namespace: Some("bar".to_owned()),
        ..Default::default()
    });
    desired.layer_rules[0]
        .shadow
        .get_or_insert_with(Default::default)
        .offset = Some(NiriRuleShadowOffset {
        x: Some(10.0),
        y: Some(20.0),
    });
    let rendered = apply(&config, &desired).expect("apply");
    assert!(
        rendered.contains("exclude namespace=\"osd\" at-startup=true"),
        "{rendered}"
    );
    assert!(rendered.contains("offset x=10 y=20"), "{rendered}");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().layer_rules, desired.layer_rules);
}

#[test]
fn unsupported_rules_and_excludes_are_preserved_untouched() {
    let source = r#"window-rule {
    match app-id="firefox"
    exclude unknown-prop=true
}
window-rule {
    match app-id="managed"
    default-column-width {}
    opacity 0.9
}
layer-rule {
    match namespace="notifications"
    exclude layer-shell=true
}
"#;
    let config = NiriConfig::parse(source).expect("parse");
    assert_eq!(config.values().window_rules.len(), 1);
    assert!(config.values().layer_rules.is_empty());

    let mut desired = config.values().clone();
    desired.window_rules[0].opacity = Some(0.5);
    let rendered = apply(&config, &desired).expect("apply");
    assert!(rendered.contains("exclude unknown-prop=true"), "{rendered}");
    assert!(rendered.contains("exclude layer-shell=true"), "{rendered}");
    assert!(rendered.contains("default-column-width"), "{rendered}");
    assert!(rendered.contains("opacity 0.5"), "{rendered}");
}

#[test]
fn layout_style_and_preset_fields_round_trip() {
    let config = parsed();
    let mut values = config.values().clone();
    values.layout_border_off = Some(true);
    values.layout_border_active_color = Some("#112233".to_owned());
    values.layout_border_inactive_color = Some("#223344".to_owned());
    values.layout_border_urgent_color = Some("#334455".to_owned());
    values.layout_focus_ring_on = Some(true);
    values.layout_focus_ring_active_color = Some("#445566".to_owned());
    values.layout_focus_ring_inactive_color = Some("#556677".to_owned());
    values.layout_focus_ring_urgent_color = Some("#667788".to_owned());
    values.layout_shadow_off = Some(true);
    values.layout_shadow_offset_x = Some(3.0);
    values.layout_shadow_offset_y = Some(-4.0);
    values.layout_shadow_softness = Some(12.0);
    values.layout_shadow_spread = Some(2.0);
    values.layout_shadow_draw_behind_window = Some(true);
    values.layout_shadow_color = Some("#00000080".to_owned());
    values.layout_shadow_inactive_color = Some("#00000040".to_owned());
    values.layout_tab_indicator_on = Some(true);
    values.layout_tab_indicator_hide_when_single_tab = Some(true);
    values.layout_tab_indicator_place_within_column = Some(true);
    values.layout_tab_indicator_gap = Some(6.0);
    values.layout_tab_indicator_width = Some(4.0);
    values.layout_tab_indicator_length_total_proportion = Some(0.75);
    values.layout_tab_indicator_position = Some("right".to_owned());
    values.layout_tab_indicator_gaps_between_tabs = Some(3.0);
    values.layout_tab_indicator_corner_radius = Some(8.0);
    values.layout_tab_indicator_active_color = Some("#aa0000".to_owned());
    values.layout_tab_indicator_inactive_color = Some("#00aa00".to_owned());
    values.layout_tab_indicator_urgent_color = Some("#0000aa".to_owned());
    values.layout_insert_hint_off = Some(true);
    values.layout_insert_hint_color = Some("#ffcc0080".to_owned());
    values.layout_preset_column_widths =
        Some(vec!["proportion 0.5".to_owned(), "fixed 1920".to_owned()]);
    values.layout_default_column_width = Some(NiriRuleSize {
        fixed: Some(1200),
        proportion: None,
    });
    values.layout_preset_window_heights = Some(vec!["proportion 0.25".to_owned()]);
    values.layout_center_focused_column = Some("on-overflow".to_owned());
    values.layout_always_center_single_column = Some(true);
    values.layout_empty_workspace_above_first = Some(true);
    values.layout_default_column_display = Some("tabbed".to_owned());
    values.layout_background_color = Some("#003300".to_owned());

    let rendered = apply(&config, &values).expect("apply layout extras");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse layout extras");
    assert_eq!(reparsed.values(), &values);
    assert!(rendered.contains("preset-column-widths"));
    assert!(rendered.contains("fixed 1920"));
    assert!(rendered.contains("on-overflow"));
}

#[test]
fn animation_groups_round_trip() {
    let config = parsed();
    let mut values = config.values().clone();
    let groups = [
        &mut values.animations_workspace_switch,
        &mut values.animations_horizontal_view_movement,
        &mut values.animations_window_movement,
        &mut values.animations_window_resize,
        &mut values.animations_config_notification_open_close,
        &mut values.animations_exit_confirmation_open_close,
        &mut values.animations_screenshot_ui_open,
        &mut values.animations_overview_open_close,
        &mut values.animations_recent_windows_close,
    ];
    for (index, group) in groups.into_iter().enumerate() {
        group.off = Some(true);
        group.duration_ms = Some(100 + index as u32);
        group.curve = Some("linear".to_owned());
    }

    let rendered = apply(&config, &values).expect("apply animation groups");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse animation groups");
    assert_eq!(reparsed.values(), &values);
    assert!(rendered.contains("config-notification-open-close"));
    assert!(rendered.contains("recent-windows-close"));
}

#[test]
fn input_extras_round_trip() {
    let config = parsed();
    let mut values = config.values().clone();
    values.touchpad_off = Some(true);
    values.touchpad_drag = Some(true);
    values.touchpad_drag_lock = Some(true);
    values.touchpad_dwtp = Some(true);
    values.touchpad_click_method = Some("clickfinger".to_owned());
    values.touchpad_scroll_method = Some("edge".to_owned());
    values.touchpad_scroll_button = Some(273);
    values.touchpad_scroll_button_lock = Some(true);
    values.touchpad_tap_button_map = Some("left-middle-right".to_owned());
    values.touchpad_left_handed = Some(true);
    values.touchpad_disabled_on_external_mouse = Some(true);
    values.touchpad_middle_emulation = Some(true);
    values.touchpad_scroll_factor = Some(1.25);
    values.mouse_off = Some(true);
    values.mouse_scroll_method = Some("on-button-down".to_owned());
    values.mouse_scroll_button = Some(274);
    values.mouse_scroll_button_lock = Some(true);
    values.mouse_left_handed = Some(true);
    values.mouse_middle_emulation = Some(true);
    values.mouse_scroll_factor = Some(0.75);
    values.input_focus_follows_mouse = Some(true);
    values.input_focus_follows_mouse_max_scroll_amount = Some("0%".to_owned());
    values.input_warp_mouse_to_focus = Some(true);
    values.input_warp_mouse_to_focus_mode = Some("center-xy".to_owned());
    values.keyboard_xkb_rules = Some("evdev".to_owned());
    values.keyboard_xkb_model = Some("pc105".to_owned());
    values.keyboard_xkb_variant = Some("colemak".to_owned());
    values.keyboard_xkb_options = Some("compose:ralt".to_owned());
    values.keyboard_xkb_file = Some("~/.config/keymap.xkb".to_owned());

    let rendered = apply(&config, &values).expect("apply input extras");
    let reparsed = NiriConfig::parse(&rendered)
        .unwrap_or_else(|error| panic!("reparse input extras: {error}\n{rendered}"));
    assert_eq!(reparsed.values(), &values);
    assert!(rendered.contains("focus-follows-mouse max-scroll-amount=\"0%\""));
    assert!(rendered.contains("warp-mouse-to-focus mode=\"center-xy\""));
}

#[test]
fn output_misc_switch_events_and_recent_windows_round_trip() {
    let config = parsed();
    let mut values = config.values().clone();
    values.cursor_hide_when_typing = Some(true);
    values.cursor_hide_after_inactive_ms = Some(1500);
    values.hotkey_overlay_hide_not_bound = Some(true);
    values.xwayland_satellite_on = Some(true);
    values.overview_workspace_shadow = Some(NiriRuleShadow {
        on: Some(true),
        offset: Some(NiriRuleShadowOffset {
            x: Some(2.0),
            y: Some(4.0),
        }),
        softness: Some(5.0),
        spread: Some(1.0),
        color: Some("#00000050".to_owned()),
        ..NiriRuleShadow::default()
    });
    values.switch_events.lid_open = Some(vec!["notify-send".to_owned(), "open".to_owned()]);
    values.switch_events.lid_close = Some(vec!["notify-send".to_owned(), "close".to_owned()]);
    values.switch_events.tablet_mode_on = Some(vec!["true".to_owned()]);
    values.switch_events.tablet_mode_off = Some(vec!["false".to_owned()]);
    values.recent_windows_off = Some(true);
    values.recent_windows_debounce_ms = Some(500);
    values.recent_windows_open_delay_ms = Some(100);
    values.recent_windows_highlight_active_color = Some("#999999ff".to_owned());
    values.recent_windows_highlight_urgent_color = Some("#ff9999ff".to_owned());
    values.recent_windows_highlight_padding = Some(20.0);
    values.recent_windows_highlight_corner_radius = Some(8.0);
    values.recent_windows_previews_max_height = Some(360.0);
    values.recent_windows_previews_max_scale = Some(0.4);
    values.outputs[0].off = Some(true);
    values.outputs[0].focus_at_startup = Some(true);
    values.outputs[0].background_color = Some("#003300".to_owned());
    values.outputs[0].backdrop_color = Some("#001100".to_owned());
    values.outputs[0].hot_corners = Some(NiriHotCorners {
        off: false,
        corners: vec!["bottom-left".to_owned(), "bottom-right".to_owned()],
    });
    values.outputs[0].modeline = Some(vec![
        "173".to_owned(),
        "1920".to_owned(),
        "2048".to_owned(),
        "2248".to_owned(),
        "2576".to_owned(),
        "1080".to_owned(),
        "1083".to_owned(),
        "1088".to_owned(),
        "1120".to_owned(),
        "-hsync".to_owned(),
        "+vsync".to_owned(),
    ]);

    let rendered = apply(&config, &values).expect("apply misc extras");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse misc extras");
    assert_eq!(reparsed.values(), &values);
    assert!(rendered.contains("hot-corners"));
    assert!(rendered.contains("modeline"));
    assert!(rendered.contains("switch-events"));
    assert!(rendered.contains("recent-windows"));
}

#[test]
fn duplicate_rule_identities_and_same_app_id_flag_variants() {
    let source = r#"window-rule {
    match app-id="firefox" title="Gmail" is-floating=true
    opacity 0.9
}
window-rule {
    match app-id="firefox" title="Gmail" is-floating=false
    opacity 0.5
}
layer-rule {
    match namespace="notifications" at-startup=true
    opacity 0.8
}
layer-rule {
    match namespace="notifications" at-startup=false
    opacity 0.4
}
"#;
    let config = NiriConfig::parse(source).expect("parse same-name rules");
    assert_eq!(config.values().window_rules.len(), 2);
    assert_eq!(config.values().layer_rules.len(), 2);
    assert_eq!(config.values().window_rules[0].is_floating, Some(true));
    assert_eq!(config.values().window_rules[1].is_floating, Some(false));

    let mut values = config.values().clone();
    values.window_rules[1].opacity = Some(0.7);
    values.layer_rules[1].opacity = Some(0.3);
    let rendered = apply(&config, &values).expect("update matching flag variant");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse flag variants");
    assert_eq!(reparsed.values(), &values);

    let mut duplicate = config.values().clone();
    duplicate
        .window_rules
        .push(duplicate.window_rules[0].clone());
    let error = apply(&config, &duplicate).expect_err("duplicate window identity");
    assert!(matches!(error, Error::Invalid(_)));
    let mut duplicate = config.values().clone();
    duplicate.layer_rules.push(duplicate.layer_rules[0].clone());
    let error = apply(&config, &duplicate).expect_err("duplicate layer identity");
    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn multiple_match_directives_keep_rules_unmanaged() {
    let source = r#"window-rule {
    match app-id="firefox"
    match app-id="chromium"
    opacity 0.9
}
window-rule {
    match app-id="managed"
    opacity 0.8
}
layer-rule {
    match namespace="notifications"
    match namespace="osd"
    opacity 0.7
}
layout {
    gaps 8
}
"#;
    let config = NiriConfig::parse(source).expect("parse multi-match rules");
    assert_eq!(config.values().window_rules.len(), 1);
    assert_eq!(
        config.values().window_rules[0].app_id.as_deref(),
        Some("managed")
    );
    assert!(config.values().layer_rules.is_empty());
    let mut desired = config.values().clone();
    desired.layout_gaps = Some(16.0);
    desired.window_rules[0].opacity = Some(0.5);
    let rendered = apply(&config, &desired).expect("edit managed rule and layout");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse multi-match rules");
    assert_eq!(reparsed.values().window_rules.len(), 1);
    assert_eq!(reparsed.values().window_rules[0].opacity, Some(0.5));
    assert!(reparsed.values().layer_rules.is_empty());
    for marker in [
        "match app-id=\"firefox\"",
        "match app-id=\"chromium\"",
        "match namespace=\"notifications\"",
        "match namespace=\"osd\"",
        "opacity 0.9",
        "opacity 0.7",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
}

#[test]
fn reordering_rules_reorders_kdl_nodes_and_keeps_unmanaged_rules() {
    let source = r#"window-rule {
    match app-id="alpha"
    opacity 0.9
}
window-rule {
    match app-id="preserved" unknown-match=true
    opacity 0.1
}
window-rule {
    match app-id="beta"
    opacity 0.8
}
layer-rule {
    match namespace="bar"
    opacity 0.7
}
layer-rule {
    match namespace="notifications"
    opacity 0.6
}
"#;
    let config = NiriConfig::parse(source).expect("parse ordered rules");
    let mut values = config.values().clone();
    values.window_rules.reverse();
    values.layer_rules.reverse();
    let rendered = apply(&config, &values).expect("reorder rules");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse ordered rules");
    assert_eq!(
        reparsed
            .values()
            .window_rules
            .iter()
            .map(|rule| rule.app_id.as_deref())
            .collect::<Vec<_>>(),
        [Some("beta"), Some("alpha")]
    );
    assert_eq!(
        reparsed
            .values()
            .layer_rules
            .iter()
            .map(|rule| rule.namespace.as_deref())
            .collect::<Vec<_>>(),
        [Some("notifications"), Some("bar")]
    );
    let alpha = rendered.find("app-id=\"alpha\"").expect("alpha");
    let beta = rendered.find("app-id=\"beta\"").expect("beta");
    assert!(
        beta < alpha,
        "window-rule nodes were not reordered:\n{rendered}"
    );
    assert!(rendered.contains("unknown-match=true"), "{rendered}");
}

#[test]
fn rule_edit_preserves_unmodeled_fields_and_formatting() {
    let source = r##"window-rule {
    match app-id="firefox"
    exclude title="~" // keep exclude comment
    geometry-corner-radius 10 20 30 40
    border {
        width 2
        // keep border comment
        active-gradient from="#000000" to="#ffffff"
    }
    focus-ring {
        width 3
        inactive-gradient from="#111111" to="#222222"
    }
    opacity 0.9
}
window-rule {
    match app-id="untouched"
    opacity 0.4
}
"##;
    let config = NiriConfig::parse(source).expect("parse");
    assert_eq!(config.values().window_rules[0].geometry_corner_radius, None);
    let mut desired = config.values().clone();
    desired.window_rules[0].opacity = Some(0.8);

    let rendered = apply(&config, &desired).expect("apply");
    assert!(
        rendered.contains("geometry-corner-radius 10 20 30 40"),
        "{rendered}"
    );
    assert!(rendered.contains("// keep exclude comment"), "{rendered}");
    assert!(rendered.contains("// keep border comment"), "{rendered}");
    assert!(
        rendered.contains("active-gradient from=\"#000000\" to=\"#ffffff\""),
        "{rendered}"
    );
    assert!(
        rendered.contains("inactive-gradient from=\"#111111\" to=\"#222222\""),
        "{rendered}"
    );
    assert!(rendered.contains("opacity 0.8"), "{rendered}");
    assert!(
        rendered.contains("window-rule {\n    match app-id=\"untouched\"\n    opacity 0.4\n}"),
        "{rendered}"
    );
}

#[test]
fn multi_arg_colors_are_unmanaged_and_cubic_bezier_round_trips() {
    let source = r##"window-rule {
    match app-id="firefox"
    border {
        active-color 0.1 0.2 0.3 1.0
    }
    opacity 0.9
}
animations {
    window-open {
        duration-ms 120
        curve "cubic-bezier" 0.1 0.2 0.3 1.0
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse multi-arg forms");
    assert_eq!(config.values().window_rules[0].border_active_color, None);
    assert_eq!(
        config.values().animations_window_open_curve.as_deref(),
        Some("cubic-bezier 0.1 0.2 0.3 1")
    );

    let mut desired = config.values().clone();
    desired.window_rules[0].opacity = Some(0.7);
    desired.window_rules[0].border_width = Some(2.0);
    desired.animations_window_open_ms = Some(200);
    let rendered = apply(&config, &desired).expect("apply");
    assert!(
        rendered.contains("active-color 0.1 0.2 0.3 1.0"),
        "{rendered}"
    );
    assert!(rendered.contains("width 2"), "{rendered}");
    assert!(
        rendered.contains("curve \"cubic-bezier\" 0.1 0.2 0.3 1.0"),
        "{rendered}"
    );
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .window_rules[0]
            .border_active_color,
        None
    );
}

#[test]
fn bool_argument_fields_write_explicit_true_false() {
    let config = NiriConfig::parse("").expect("parse empty");
    let mut desired = NiriValues {
        layout_shadow_draw_behind_window: Some(true),
        touchpad_drag: Some(true),
        ..NiriValues::default()
    };
    let rendered = apply(&config, &desired).expect("apply true bool args");
    assert!(rendered.contains("draw-behind-window true"), "{rendered}");
    assert!(rendered.contains("drag true"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse");
    assert_eq!(
        reparsed.values().layout_shadow_draw_behind_window,
        Some(true)
    );
    assert_eq!(reparsed.values().touchpad_drag, Some(true));

    let next = NiriConfig::parse(&rendered).expect("reparse");
    desired.layout_shadow_draw_behind_window = Some(false);
    desired.touchpad_drag = Some(false);
    let rendered = apply(&next, &desired).expect("apply false bool args");
    assert!(rendered.contains("draw-behind-window false"), "{rendered}");
    assert!(rendered.contains("drag false"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse false");
    assert_eq!(
        reparsed.values().layout_shadow_draw_behind_window,
        Some(false)
    );
    assert_eq!(reparsed.values().touchpad_drag, Some(false));
}

#[test]
fn positional_args_replace_and_clear_surplus_arguments() {
    let source = "layout {\n    gaps extra=1 8 9\n}\n";
    let config = NiriConfig::parse(source).expect("parse surplus args");
    assert_eq!(config.values().layout_gaps, None);
    let mut desired = config.values().clone();
    desired.layout_gaps = Some(16.0);
    let rendered = apply(&config, &desired).expect("apply gaps");
    assert!(rendered.contains("extra=1"), "{rendered}");
    assert!(rendered.contains("gaps extra=1 16"), "{rendered}");
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .layout_gaps,
        Some(16.0)
    );

    let source = "layout {\n    gaps extra=1 8\n}\n";
    let config = NiriConfig::parse(source).expect("parse named plus positional");
    assert_eq!(config.values().layout_gaps, Some(8.0));
    let mut desired = config.values().clone();
    desired.layout_gaps = Some(20.0);
    let rendered = apply(&config, &desired).expect("apply gaps");
    assert!(rendered.contains("gaps extra=1 20"), "{rendered}");
}

#[test]
fn non_base_scroll_factor_property_form_is_preserved() {
    let source = r#"window-rule {
    match app-id="firefox"
    scroll-factor horizontal=0.5 vertical=1.5
    opacity 0.9
}
"#;
    let config = NiriConfig::parse(source).expect("parse scroll-factor properties");
    assert_eq!(config.values().window_rules[0].scroll_factor, None);
    let mut desired = config.values().clone();
    desired.window_rules[0].opacity = Some(0.6);
    let rendered = apply(&config, &desired).expect("edit opacity");
    assert!(
        rendered.contains("scroll-factor horizontal=0.5 vertical=1.5"),
        "{rendered}"
    );
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .window_rules[0]
            .scroll_factor,
        None
    );
}

#[test]
fn validation_rejects_control_chars_and_bad_values() {
    let config = NiriConfig::parse("").expect("parse empty");
    let invalid = [
        NiriValues {
            screenshot_path: Some("bad\u{7}path".to_owned()),
            ..NiriValues::default()
        },
        NiriValues {
            layout_tab_indicator_length_total_proportion: Some(f64::NAN),
            ..NiriValues::default()
        },
        NiriValues {
            layout_tab_indicator_length_total_proportion: Some(1.5),
            ..NiriValues::default()
        },
        NiriValues {
            layout_preset_column_widths: Some(vec!["fixed 1.5".to_owned()]),
            ..NiriValues::default()
        },
        NiriValues {
            layout_preset_column_widths: Some(vec!["fixed NaN".to_owned()]),
            ..NiriValues::default()
        },
        NiriValues {
            layout_preset_window_heights: Some(vec!["proportion NaN".to_owned()]),
            ..NiriValues::default()
        },
        NiriValues {
            layout_preset_window_heights: Some(vec!["proportion inf".to_owned()]),
            ..NiriValues::default()
        },
        NiriValues {
            layout_default_column_width: Some(NiriRuleSize {
                fixed: Some(100),
                proportion: Some(0.5),
            }),
            ..NiriValues::default()
        },
        NiriValues {
            gestures: desktop_settings_model::niri::NiriGestures {
                hot_corners: vec!["middle".to_owned()],
                ..Default::default()
            },
            ..NiriValues::default()
        },
        NiriValues {
            outputs: vec![
                NiriOutput {
                    name: "eDP-1".to_owned(),
                    ..Default::default()
                },
                NiriOutput {
                    name: "eDP-1".to_owned(),
                    ..Default::default()
                },
            ],
            ..NiriValues::default()
        },
        NiriValues {
            workspaces: vec![
                NiriWorkspace {
                    name: "web".to_owned(),
                    open_on_output: None,
                    layout: None,
                },
                NiriWorkspace {
                    name: "web".to_owned(),
                    open_on_output: None,
                    layout: None,
                },
            ],
            ..NiriValues::default()
        },
        NiriValues {
            layout_border_off: Some(true),
            layout_border_on: Some(true),
            ..NiriValues::default()
        },
        NiriValues {
            recent_windows_off: Some(true),
            recent_windows_on: Some(true),
            ..NiriValues::default()
        },
        NiriValues {
            animations_window_open_curve: Some("cubic-bezier".to_owned()),
            ..NiriValues::default()
        },
    ];
    for values in invalid {
        assert!(
            matches!(apply(&config, &values), Err(Error::Invalid(_))),
            "accepted invalid values: {values:?}"
        );
    }
}

#[test]
fn validation_rejects_bad_positions_modelines_and_shadows() {
    let config = NiriConfig::parse("").expect("parse empty");
    let valid_rule = NiriWindowRule {
        app_id: Some("firefox".to_owned()),
        ..NiriWindowRule::default()
    };
    let invalid_rules = [
        NiriWindowRule::default(),
        NiriWindowRule {
            default_floating_position: Some(NiriFloatingPosition {
                x: Some(f64::NAN),
                y: Some(0.0),
                relative_to: None,
            }),
            ..valid_rule.clone()
        },
        NiriWindowRule {
            default_floating_position: Some(NiriFloatingPosition {
                x: Some(0.0),
                y: Some(0.0),
                relative_to: Some("diagonal".to_owned()),
            }),
            ..valid_rule.clone()
        },
        NiriWindowRule {
            shadow: Some(NiriRuleShadow {
                offset: Some(NiriRuleShadowOffset {
                    x: Some(f64::INFINITY),
                    y: Some(0.0),
                }),
                ..Default::default()
            }),
            ..valid_rule.clone()
        },
        NiriWindowRule {
            shadow: Some(NiriRuleShadow {
                off: Some(true),
                on: Some(true),
                ..Default::default()
            }),
            ..valid_rule.clone()
        },
    ];
    for rule in invalid_rules {
        let values = NiriValues {
            window_rules: vec![rule],
            ..NiriValues::default()
        };
        assert!(
            matches!(apply(&config, &values), Err(Error::Invalid(_))),
            "accepted invalid rule"
        );
    }
    let invalid_outputs = [
        NiriOutput {
            name: "eDP-1".to_owned(),
            hot_corners: Some(NiriHotCorners {
                off: false,
                corners: vec!["diagonal".to_owned()],
            }),
            ..Default::default()
        },
        NiriOutput {
            name: "eDP-1".to_owned(),
            modeline: Some(vec!["173".to_owned(), "1920".to_owned()]),
            ..Default::default()
        },
        NiriOutput {
            name: "eDP-1".to_owned(),
            modeline: Some(vec![
                "173".to_owned(),
                "1920".to_owned(),
                "2048".to_owned(),
                "2248".to_owned(),
                "2576".to_owned(),
                "1080".to_owned(),
                "1083".to_owned(),
                "1088".to_owned(),
                "1120".to_owned(),
                "-vsync".to_owned(),
                "-hsync".to_owned(),
            ]),
            ..Default::default()
        },
    ];
    for output in invalid_outputs {
        let values = NiriValues {
            outputs: vec![output],
            ..NiriValues::default()
        };
        assert!(
            matches!(apply(&config, &values), Err(Error::Invalid(_))),
            "accepted invalid output"
        );
    }
    let values = NiriValues {
        layer_rules: vec![NiriLayerRule::default()],
        ..NiriValues::default()
    };
    assert!(matches!(apply(&config, &values), Err(Error::Invalid(_))));
}

#[test]
fn spring_and_easing_conflicts_are_rejected() {
    let source = "animations {\n    window-open {\n        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse spring");
    let mut desired = config.values().clone();
    desired.animations_window_open_curve = Some("linear".to_owned());
    let error = apply(&config, &desired).expect_err("spring + curve");
    assert!(matches!(error, Error::Invalid(_)));
    let mut desired = config.values().clone();
    desired.animations_window_open_ms = Some(150);
    let error = apply(&config, &desired).expect_err("spring + duration");
    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn rules_with_same_match_and_different_excludes_are_distinct() {
    let source = r#"window-rule {
    match app-id="firefox"
    exclude title="A"
    opacity 0.9
}
window-rule {
    match app-id="firefox"
    exclude title="B"
    opacity 0.8
}
"#;
    let config = NiriConfig::parse(source).expect("parse rules with excludes");
    assert_eq!(config.values().window_rules.len(), 2);
    let mut desired = config.values().clone();
    desired.window_rules[1].opacity = Some(0.6);
    let rendered = apply(&config, &desired).expect("edit distinct exclude rule");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules, desired.window_rules);

    let mut duplicate = desired.clone();
    duplicate
        .window_rules
        .push(duplicate.window_rules[0].clone());
    assert!(matches!(apply(&config, &duplicate), Err(Error::Invalid(_))));
}

#[test]
fn existing_duplicate_rules_do_not_block_unrelated_edits() {
    let source = r#"window-rule {
    match app-id="firefox"
    opacity 0.9
}
window-rule {
    match app-id="firefox"
    opacity 0.5
}
layout {
    gaps 8
}
"#;
    let config = NiriConfig::parse(source).expect("parse duplicate rules");
    assert_eq!(config.values().window_rules.len(), 2);
    let mut desired = config.values().clone();
    desired.layout_gaps = Some(16.0);
    let rendered = apply(&config, &desired).expect("edit unrelated scalar");
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .window_rules,
        config.values().window_rules
    );
    let unchanged = apply(&config, config.values()).expect("unchanged duplicate");
    assert_eq!(unchanged, source);

    let duplicate = NiriValues {
        window_rules: vec![
            NiriWindowRule {
                app_id: Some("firefox".to_owned()),
                opacity: Some(0.9),
                ..Default::default()
            },
            NiriWindowRule {
                app_id: Some("firefox".to_owned()),
                opacity: Some(0.5),
                ..Default::default()
            },
            NiriWindowRule {
                app_id: Some("firefox".to_owned()),
                opacity: Some(0.1),
                ..Default::default()
            },
        ],
        ..NiriValues::default()
    };
    assert!(matches!(
        apply(&NiriConfig::parse("").expect("empty"), &duplicate),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn unmanaged_rule_with_unknown_exclude_is_not_overwritten() {
    let source = r#"window-rule {
    match app-id="firefox"
    exclude unknown-prop=true
    opacity 0.9
}
"#;
    let config = NiriConfig::parse(source).expect("parse unmanaged rule");
    assert!(config.values().window_rules.is_empty());
    let desired = NiriValues {
        window_rules: vec![NiriWindowRule {
            app_id: Some("firefox".to_owned()),
            opacity: Some(0.5),
            ..Default::default()
        }],
        ..NiriValues::default()
    };
    let rendered = apply(&config, &desired).expect("add managed rule");
    assert!(rendered.contains("exclude unknown-prop=true"), "{rendered}");
    assert!(rendered.contains("opacity 0.9"), "{rendered}");
    assert!(rendered.contains("opacity 0.5"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules.len(), 1);
    assert_eq!(reparsed.values().window_rules[0].opacity, Some(0.5));
}

#[test]
fn rendered_config_passes_real_niri_validate_when_available() {
    use std::process::Command;

    let available = Command::new("niri")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !available {
        assert!(
            std::env::var_os("CI").is_none(),
            "niri is required to run the validation test in CI"
        );
    }
    let source = r##"layout {
    gaps 8
    shadow {
        draw-behind-window true
    }
}
input {
    touchpad {
        drag false
    }
    touch {
        off
        calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0
        map-to-output "eDP-1"
    }
}
window-rule {
    match app-id="firefox"
    border {
        width 2
        active-color "#ff0000"
        inactive-color "#00ff00"
        urgent-color "#0000ff"
    }
    focus-ring {
        width 3
        active-color "#abcdef"
    }
    shadow {
        draw-behind-window false
    }
}
output "eDP-1" {
    layout {
        gaps 4
        border {
            width 1
        }
    }
}
workspace "web" {
    layout {
        gaps 4
        focus-ring {
            width 2
        }
    }
}
recent-windows {
    debounce-ms 500
    binds {
        Alt+Tab { next-window; }
        Alt+grave { next-window filter="app-id"; }
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse real config");
    let mut desired = config.values().clone();
    desired.layout_shadow_draw_behind_window = Some(false);
    desired.touchpad_drag = Some(true);
    desired.window_rules[0].focus_ring_inactive_color = Some("#123456".to_owned());
    desired.window_rules[0].border_urgent_color = Some("#0000ff".to_owned());
    desired.window_rules[0].geometry_corner_radius = Some(12.0);
    desired.outputs[0]
        .layout
        .as_mut()
        .expect("output layout")
        .gaps = Some(6.0);
    desired.outputs[0]
        .layout
        .as_mut()
        .expect("output layout")
        .border
        .as_mut()
        .expect("output border")
        .width = Some(2.0);
    desired.workspaces[0]
        .layout
        .as_mut()
        .expect("workspace layout")
        .gaps = Some(8.0);
    desired.workspaces[0]
        .layout
        .as_mut()
        .expect("workspace layout")
        .focus_ring
        .as_mut()
        .expect("workspace focus ring")
        .width = Some(3.0);
    desired.recent_windows_debounce_ms = Some(600);
    desired.recent_windows_binds = Some(vec![
        recent_bind(
            "Alt+Tab",
            NiriRecentWindowAction::NextWindow,
            Some(NiriRecentWindowScope::Output),
            NiriRecentWindowFilter::All,
            false,
            Some(Some("Switch windows".to_owned())),
        ),
        recent_bind(
            "Alt+Shift+Tab",
            NiriRecentWindowAction::PreviousWindow,
            Some(NiriRecentWindowScope::Workspace),
            NiriRecentWindowFilter::AppId,
            true,
            Some(None),
        ),
        recent_bind(
            "Mod+grave",
            NiriRecentWindowAction::NextWindow,
            Some(NiriRecentWindowScope::All),
            NiriRecentWindowFilter::AppId,
            true,
            None,
        ),
    ]);
    let rendered = apply(&config, &desired).expect("render real config");
    if !available {
        let document = kdl::KdlDocument::parse(&rendered).expect("rendered config is valid KDL");
        assert_eq!(document.nodes().len(), 6);
        let reparsed = NiriConfig::parse(&rendered).expect("reparse rendered config");
        assert_eq!(reparsed.values(), &desired);
        return;
    }
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("niri-real-validate.kdl");
    std::fs::write(&path, rendered).expect("write temp config");
    let output = Command::new("niri")
        .arg("validate")
        .arg("-c")
        .arg(&path)
        .output()
        .expect("run niri validate");
    let _ = std::fs::remove_file(&path);
    assert!(
        output.status.success(),
        "niri validate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn created_rule_with_every_new_field_round_trips() {
    let config = base_config();
    let mut desired = config.values().clone();
    desired.window_rules.push(NiriWindowRule {
        app_id: Some("firefox".to_owned()),
        excludes: vec![NiriRuleMatch {
            app_id: Some("skip".to_owned()),
            title: Some("popup".to_owned()),
            is_focused: Some(false),
            ..Default::default()
        }],
        tab_indicator: Some(NiriTabIndicatorRule {
            active_color: Some("#ff0000".to_owned()),
            inactive_color: Some("#00ff00".to_owned()),
            urgent_color: Some("#0000ff".to_owned()),
            ..NiriTabIndicatorRule::default()
        }),
        draw_border_with_background: Some(true),
        default_column_display: Some("tabbed".to_owned()),
        default_floating_position: Some(NiriFloatingPosition {
            x: Some(100.0),
            y: Some(-200.0),
            relative_to: Some("bottom-left".to_owned()),
        }),
        geometry_corner_radius: Some(12.0),
        clip_to_geometry: Some(true),
        baba_is_float: Some(true),
        block_out_from: Some("screencast".to_owned()),
        variable_refresh_rate: Some(true),
        scroll_factor: Some(0.5),
        tiled_state: Some(true),
        shadow: Some(NiriRuleShadow {
            offset: Some(NiriRuleShadowOffset {
                x: Some(1.0),
                y: Some(2.0),
            }),
            softness: Some(4.0),
            ..Default::default()
        }),
        ..NiriWindowRule::default()
    });
    desired.layer_rules.push(NiriLayerRule {
        namespace: Some("notifications".to_owned()),
        excludes: vec![NiriRuleMatch {
            namespace: Some("osd".to_owned()),
            at_startup: Some(true),
            ..Default::default()
        }],
        shadow: Some(NiriRuleShadow {
            offset: Some(NiriRuleShadowOffset {
                x: Some(-3.0),
                y: Some(6.0),
            }),
            ..Default::default()
        }),
        ..NiriLayerRule::default()
    });
    let rendered = apply(&config, &desired).expect("apply");
    let reparsed = NiriConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules, desired.window_rules);
    assert_eq!(reparsed.values().layer_rules, desired.layer_rules);
}

#[test]
fn validation_matches_upstream_ranges_and_changed_only() {
    let empty = NiriConfig::parse("").expect("empty");
    let valid = [
        NiriValues {
            overview_zoom: Some(0.0),
            ..NiriValues::default()
        },
        NiriValues {
            overview_zoom: Some(1.0),
            ..NiriValues::default()
        },
        NiriValues {
            animations_slowdown: Some(25.5),
            ..NiriValues::default()
        },
        NiriValues {
            animations_slowdown: Some(f64::from(i32::MAX)),
            ..NiriValues::default()
        },
        NiriValues {
            keyboard_repeat_delay: Some(u32::from(u16::MAX)),
            keyboard_repeat_rate: Some(u32::from(u8::MAX)),
            cursor_size: Some(u32::from(u8::MAX)),
            ..NiriValues::default()
        },
        NiriValues {
            animations_window_open_ms: Some(100_000),
            animations_window_close_ms: Some(100_000),
            animations_workspace_switch: NiriAnimation {
                duration_ms: Some(u32::MAX),
                ..NiriAnimation::default()
            },
            ..NiriValues::default()
        },
        NiriValues {
            gestures: NiriGestures {
                dnd_edge_view_scroll: NiriEdgeGesture {
                    delay_ms: Some(u32::from(u16::MAX)),
                    ..NiriEdgeGesture::default()
                },
                ..NiriGestures::default()
            },
            ..NiriValues::default()
        },
        NiriValues {
            input_tablet: desktop_settings_model::niri::NiriTablet {
                calibration_matrix: Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
                ..Default::default()
            },
            ..NiriValues::default()
        },
    ];
    for values in valid {
        apply(&empty, &values).expect("upstream-valid values should be accepted");
    }
    let invalid = [
        NiriValues {
            overview_zoom: Some(1.5),
            ..NiriValues::default()
        },
        NiriValues {
            overview_zoom: Some(-0.1),
            ..NiriValues::default()
        },
        NiriValues {
            overview_zoom: Some(f64::NAN),
            ..NiriValues::default()
        },
        NiriValues {
            animations_slowdown: Some(-0.1),
            ..NiriValues::default()
        },
        NiriValues {
            animations_slowdown: Some(f64::INFINITY),
            ..NiriValues::default()
        },
        NiriValues {
            animations_slowdown: Some(f64::from(i32::MAX) + 1.0),
            ..NiriValues::default()
        },
        NiriValues {
            keyboard_repeat_delay: Some(u32::from(u16::MAX) + 1),
            ..NiriValues::default()
        },
        NiriValues {
            keyboard_repeat_rate: Some(u32::from(u8::MAX) + 1),
            ..NiriValues::default()
        },
        NiriValues {
            cursor_size: Some(u32::from(u8::MAX) + 1),
            ..NiriValues::default()
        },
        NiriValues {
            gestures: NiriGestures {
                dnd_edge_view_scroll: NiriEdgeGesture {
                    delay_ms: Some(u32::from(u16::MAX) + 1),
                    ..NiriEdgeGesture::default()
                },
                ..NiriGestures::default()
            },
            ..NiriValues::default()
        },
        NiriValues {
            input_touch: desktop_settings_model::niri::NiriTouch {
                calibration_matrix: Some(vec![1.0, 0.0, 0.0, 0.0, 1.0]),
                ..Default::default()
            },
            ..NiriValues::default()
        },
        NiriValues {
            input_touch: desktop_settings_model::niri::NiriTouch {
                calibration_matrix: Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, f64::NAN]),
                ..Default::default()
            },
            ..NiriValues::default()
        },
    ];
    for values in invalid {
        assert!(
            matches!(apply(&empty, &values), Err(Error::Invalid(_))),
            "accepted invalid values: {values:?}"
        );
    }

    let source = "animations {\n    slowdown 20\n}\ninput {\n    touch {\n        calibration-matrix 1.0 0.0\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse upstream-valid config");
    let mut desired = config.values().clone();
    desired.layout_gaps = Some(8.0);
    let rendered =
        apply(&config, &desired).expect("unrelated edit must not validate unchanged fields");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().layout_gaps, Some(8.0));
    assert_eq!(reparsed.values().animations_slowdown, Some(20.0));
    assert_eq!(
        reparsed.values().input_touch.calibration_matrix,
        Some(vec![1.0, 0.0])
    );
}

#[test]
fn modeline_ordering_is_validated() {
    let config = NiriConfig::parse("").expect("empty");
    let base = [
        "173", "1920", "2048", "2248", "2576", "1080", "1083", "1088", "1120", "-hsync", "+vsync",
    ];
    let output = |tokens: &[&str]| NiriValues {
        outputs: vec![NiriOutput {
            name: "eDP-1".to_owned(),
            modeline: Some(tokens.iter().map(|token| (*token).to_owned()).collect()),
            ..NiriOutput::default()
        }],
        ..NiriValues::default()
    };
    apply(&config, &output(&base)).expect("valid modeline");
    let cases: [(&str, usize, &str); 6] = [
        ("hdisplay == hsync-start", 2, "1920"),
        ("hsync-start > hsync-end", 3, "2040"),
        ("hsync-end == htotal", 4, "2248"),
        ("vdisplay == vsync-start", 6, "1080"),
        ("vsync-start > vsync-end", 7, "1082"),
        ("vsync-end == vtotal", 8, "1088"),
    ];
    for (label, index, value) in cases {
        let mut tokens = base;
        tokens[index] = value;
        assert!(
            matches!(apply(&config, &output(&tokens)), Err(Error::Invalid(_))),
            "accepted invalid modeline: {label}"
        );
    }
}

#[test]
fn changing_match_predicates_updates_existing_rule_nodes() {
    let source = r#"window-rule {
    match app-id="firefox"
    // keep window comment
    geometry-corner-radius 10 20 30 40
    opacity 0.9
}
layer-rule {
    match namespace="waybar"
    // keep layer comment
    unknown-child 42
    opacity 0.5
}
"#;
    let config = NiriConfig::parse(source).expect("parse rules");
    let mut desired = config.values().clone();
    desired.window_rules[0].app_id = Some("chromium".to_owned());
    desired.window_rules[0].opacity = Some(0.8);
    desired.layer_rules[0].namespace = Some("notifications".to_owned());
    desired.layer_rules[0].opacity = Some(0.7);
    let rendered = apply(&config, &desired).expect("change match predicates");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().window_rules.len(), 1);
    assert_eq!(
        reparsed.values().window_rules[0].app_id.as_deref(),
        Some("chromium")
    );
    assert_eq!(reparsed.values().window_rules[0].opacity, Some(0.8));
    assert_eq!(reparsed.values().layer_rules.len(), 1);
    assert_eq!(
        reparsed.values().layer_rules[0].namespace.as_deref(),
        Some("notifications")
    );
    assert_eq!(reparsed.values().layer_rules[0].opacity, Some(0.7));
    assert!(rendered.contains("// keep window comment"), "{rendered}");
    assert!(
        rendered.contains("geometry-corner-radius 10 20 30 40"),
        "{rendered}"
    );
    assert!(rendered.contains("// keep layer comment"), "{rendered}");
    assert!(rendered.contains("unknown-child 42"), "{rendered}");
    assert_eq!(rendered.matches("window-rule {").count(), 1);
    assert_eq!(rendered.matches("layer-rule {").count(), 1);
}

#[test]
fn exclude_changes_diff_per_item_and_preserve_nodes() {
    let source = r#"window-rule {
    match app-id="firefox"
    exclude title="A" // first exclude
    exclude title="B" // second exclude
    opacity 0.9
}
layer-rule {
    match namespace="bar"
    exclude at-startup=true // layer exclude
    opacity 0.5
}
"#;
    let config = NiriConfig::parse(source).expect("parse excludes");
    let mut desired = config.values().clone();
    desired.window_rules[0].excludes[1].title = Some("B2".to_owned());
    desired.layer_rules[0].excludes[0].at_startup = Some(false);
    let rendered = apply(&config, &desired).expect("update excludes");
    assert!(rendered.contains("// first exclude"), "{rendered}");
    assert!(rendered.contains("// second exclude"), "{rendered}");
    assert!(rendered.contains("// layer exclude"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse excludes");
    assert_eq!(
        reparsed.values().window_rules[0]
            .excludes
            .iter()
            .map(|exclude| exclude.title.as_deref())
            .collect::<Vec<_>>(),
        [Some("A"), Some("B2")]
    );
    assert_eq!(
        reparsed.values().layer_rules[0].excludes[0].at_startup,
        Some(false)
    );
    assert_eq!(rendered.matches("exclude title=").count(), 2);

    let config = NiriConfig::parse(&rendered).expect("reparse for delete");
    let mut desired = config.values().clone();
    desired.window_rules[0].excludes.remove(0);
    let rendered = apply(&config, &desired).expect("delete first exclude");
    assert!(!rendered.contains("// first exclude"), "{rendered}");
    assert!(rendered.contains("// second exclude"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse deleted exclude");
    assert_eq!(reparsed.values().window_rules[0].excludes.len(), 1);
    assert_eq!(
        reparsed.values().window_rules[0].excludes[0]
            .title
            .as_deref(),
        Some("B2")
    );
}

#[test]
fn identifiers_and_hot_corner_conflicts_are_validated() {
    let config = NiriConfig::parse("").expect("empty");
    let valid = NiriValues {
        environment: vec![NiriEnvVar {
            name: "MY_VAR".to_owned(),
            value: "1".to_owned(),
        }],
        keybinds: vec![NiriKeybind {
            key: "Mod+Shift+Q".to_owned(),
            actions: vec![NiriBindAction {
                name: "spawn".to_owned(),
                args: vec!["foot".into()],
            }],
        }],
        gestures: NiriGestures {
            hot_corners: vec!["top-left".to_owned()],
            hot_corners_off: false,
            ..NiriGestures::default()
        },
        ..NiriValues::default()
    };
    let rendered = apply(&config, &valid).expect("valid identifiers");
    assert!(rendered.contains("MY_VAR"), "{rendered}");
    let invalid = [
        NiriValues {
            environment: vec![NiriEnvVar {
                name: "BAD NAME".to_owned(),
                value: "1".to_owned(),
            }],
            ..NiriValues::default()
        },
        NiriValues {
            environment: vec![NiriEnvVar {
                name: "BAD;NAME".to_owned(),
                value: "1".to_owned(),
            }],
            ..NiriValues::default()
        },
        NiriValues {
            environment: vec![NiriEnvVar {
                name: "1BAD".to_owned(),
                value: "1".to_owned(),
            }],
            ..NiriValues::default()
        },
        NiriValues {
            keybinds: vec![NiriKeybind {
                key: "Mod+Q;".to_owned(),
                actions: vec![NiriBindAction {
                    name: "spawn".to_owned(),
                    args: vec!["foot".into()],
                }],
            }],
            ..NiriValues::default()
        },
        NiriValues {
            keybinds: vec![NiriKeybind {
                key: "Mod+ Q".to_owned(),
                actions: vec![NiriBindAction {
                    name: "spawn".to_owned(),
                    args: vec!["foot".into()],
                }],
            }],
            ..NiriValues::default()
        },
        NiriValues {
            keybinds: vec![NiriKeybind {
                key: "Mod+Q".to_owned(),
                actions: vec![NiriBindAction {
                    name: "bad action".to_owned(),
                    args: vec!["foot".into()],
                }],
            }],
            ..NiriValues::default()
        },
        NiriValues {
            gestures: NiriGestures {
                hot_corners: vec!["top-left".to_owned()],
                hot_corners_off: true,
                ..NiriGestures::default()
            },
            ..NiriValues::default()
        },
    ];
    for values in invalid {
        assert!(
            matches!(apply(&config, &values), Err(Error::Invalid(_))),
            "accepted invalid identifiers: {values:?}"
        );
    }
    let off = NiriValues {
        gestures: NiriGestures {
            hot_corners_off: true,
            ..NiriGestures::default()
        },
        ..NiriValues::default()
    };
    let rendered = apply(&config, &off).expect("off with no corners");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse gestures");
    assert!(reparsed.values().gestures.hot_corners_off);
}

#[test]
fn keybind_apply_preserves_unchanged_binds_and_action_properties() {
    let source = r#"binds {
    // keep bind comment
    Mod+A repeat=false cooldown-ms=250 {
        spawn "a" custom="keep"
    }
    // keep second bind
    Mod+B {
        spawn "b"
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse binds");
    let mut desired = config.values().clone();
    desired.keybinds[0].actions[0].args = vec!["a2".into()];
    let rendered = apply(&config, &desired).expect("update bind");
    assert!(rendered.contains("// keep bind comment"), "{rendered}");
    assert!(
        rendered.contains("repeat=false cooldown-ms=250"),
        "{rendered}"
    );
    assert!(rendered.contains("custom=\"keep\""), "{rendered}");
    assert!(rendered.contains("// keep second bind"), "{rendered}");
    assert!(rendered.contains("spawn \"b\""), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse binds");
    assert_eq!(reparsed.values().keybinds[0].actions[0].args, ["a2".into()]);
    assert_eq!(reparsed.values().keybinds[1].actions[0].args, ["b".into()]);
}

#[test]
fn gradients_round_trip_and_preserve_unmodeled_nodes() {
    let source = r##"// keep top comment
layout {
    gaps 8
    border {
        width 2
        // keep gradient comment
        active-gradient from="#101010" to="#202020" angle=90 relative-to="workspace-view" in="oklch longer hue"
        inactive-gradient from="#000000" to="#ffffff" unknown-prop="keep"
    }
    focus-ring {
        urgent-gradient from="#111111" to="#222222" {
            stop 0.5 "#333333"
        }
    }
    tab-indicator {
        active-gradient from="#123456" to="#abcdef" angle=-45 in="srgb-linear"
    }
    insert-hint {
        gradient from="#ff0000" to="#00ff00" relative-to="window" in="oklab"
    }
}
window-rule {
    match app-id="firefox"
    border {
        active-gradient from="#000000" to="#ffffff" angle=180
    }
    focus-ring {
        urgent-gradient from="#111111" to="#222222" in="oklch increasing hue"
    }
    tab-indicator {
        inactive-gradient from="#333333" to="#444444" relative-to="workspace-view"
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse gradients");
    let values = config.values();
    let active = values
        .layout_border_active_gradient
        .as_ref()
        .expect("layout border active gradient");
    assert_eq!(active.from.as_deref(), Some("#101010"));
    assert_eq!(active.to.as_deref(), Some("#202020"));
    assert_eq!(active.angle, Some(90));
    assert_eq!(active.relative_to.as_deref(), Some("workspace-view"));
    assert_eq!(active.in_.as_deref(), Some("oklch longer hue"));
    assert!(values.layout_focus_ring_urgent_gradient.is_none());
    assert!(
        values
            .layout_tab_indicator_active_gradient
            .as_ref()
            .is_some_and(|gradient| gradient.angle == Some(-45))
    );
    assert_eq!(
        values
            .layout_insert_hint_gradient
            .as_ref()
            .and_then(|gradient| gradient.in_.as_deref()),
        Some("oklab")
    );
    let rule = &values.window_rules[0];
    assert_eq!(
        rule.border_active_gradient
            .as_ref()
            .and_then(|gradient| gradient.angle),
        Some(180)
    );
    assert_eq!(
        rule.focus_ring_urgent_gradient
            .as_ref()
            .and_then(|gradient| gradient.in_.as_deref()),
        Some("oklch increasing hue")
    );
    assert_eq!(
        rule.tab_indicator
            .as_ref()
            .and_then(|tab| tab.inactive_gradient.as_ref())
            .and_then(|gradient| gradient.relative_to.as_deref()),
        Some("workspace-view")
    );

    let mut desired = config.values().clone();
    desired.layout_gaps = Some(12.0);
    desired.layout_border_active_gradient = Some(NiriGradient {
        from: Some("#00ff00".to_owned()),
        to: Some("#0000ff".to_owned()),
        angle: Some(45),
        relative_to: Some("window".to_owned()),
        in_: Some("oklch decreasing hue".to_owned()),
    });
    desired
        .layout_border_inactive_gradient
        .as_mut()
        .expect("inactive")
        .from = Some("#222222".to_owned());
    desired.layout_tab_indicator_inactive_gradient = Some(NiriGradient {
        from: Some("#444444".to_owned()),
        to: Some("#555555".to_owned()),
        ..NiriGradient::default()
    });
    desired.window_rules[0].border_active_gradient = Some(NiriGradient {
        from: Some("#abcdef".to_owned()),
        to: Some("#123456".to_owned()),
        angle: Some(270),
        relative_to: Some("workspace-view".to_owned()),
        in_: Some("srgb".to_owned()),
    });
    desired.window_rules[0]
        .tab_indicator
        .as_mut()
        .expect("tab indicator")
        .urgent_gradient = Some(NiriGradient {
        from: Some("#111111".to_owned()),
        to: Some("#eeeeee".to_owned()),
        ..NiriGradient::default()
    });

    let rendered = apply(&config, &desired).expect("apply gradients");
    assert!(rendered.contains("// keep top comment"), "{rendered}");
    assert!(rendered.contains("// keep gradient comment"), "{rendered}");
    assert!(rendered.contains("unknown-prop=\"keep\""), "{rendered}");
    assert!(rendered.contains("stop 0.5 \"#333333\""), "{rendered}");
    assert!(
        rendered.contains("active-gradient from=\"#00ff00\" to=\"#0000ff\""),
        "{rendered}"
    );
    assert!(!rendered.contains("active-gradient {\n"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse gradients");
    assert_eq!(reparsed.values(), &desired);
}

#[test]
fn unmodeled_gradients_reject_edits_and_preserve_children() {
    let source = r##"layout {
    gaps 8
    focus-ring {
        // keep stop comment
        urgent-gradient from="#111111" to="#222222" {
            stop 0.5 "#333333"
        }
    }
}
window-rule {
    match app-id="firefox"
    border {
        active-gradient from="#000000" to="#ffffff" {
            stop 0.4 "#444444"
        }
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse unmodeled gradients");
    assert!(config.values().layout_focus_ring_urgent_gradient.is_none());
    assert!(
        config.values().window_rules[0]
            .border_active_gradient
            .is_none()
    );
    let replacement = NiriGradient {
        from: Some("#000000".to_owned()),
        to: Some("#ffffff".to_owned()),
        ..NiriGradient::default()
    };
    let mut layout_edit = config.values().clone();
    layout_edit.layout_focus_ring_urgent_gradient = Some(replacement.clone());
    let error = apply(&config, &layout_edit).expect_err("reject unmodeled layout gradient edit");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("unmodeled"), "{error}");
    let mut rule_edit = config.values().clone();
    rule_edit.window_rules[0].border_active_gradient = Some(replacement);
    let error = apply(&config, &rule_edit).expect_err("reject unmodeled rule gradient edit");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("unmodeled"), "{error}");

    let mut unrelated = config.values().clone();
    unrelated.layout_gaps = Some(12.0);
    unrelated.window_rules[0].opacity = Some(0.8);
    let rendered = apply(&config, &unrelated).expect("unrelated edit keeps unmodeled nodes");
    assert!(rendered.contains("// keep stop comment"), "{rendered}");
    assert!(rendered.contains("stop 0.5 \"#333333\""), "{rendered}");
    assert!(rendered.contains("stop 0.4 \"#444444\""), "{rendered}");
    assert_eq!(
        NiriConfig::parse(&rendered).expect("reparse").values(),
        &unrelated
    );
}

#[test]
fn converting_rule_gradient_to_color_preserves_group_comments() {
    let source = r##"window-rule {
    match app-id="firefox"
    border {
        // keep border comment
        active-gradient from="#000000" to="#ffffff"
    }
    focus-ring {
        width 3
        // keep focus comment
        active-gradient from="#111111" to="#222222"
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse rule gradients");
    let mut desired = config.values().clone();
    desired.window_rules[0].border_active_gradient = None;
    desired.window_rules[0].border_active_color = Some("#ff0000".to_owned());
    desired.window_rules[0].focus_ring_active_gradient = None;
    desired.window_rules[0].focus_ring_active_color = Some("#00ff00".to_owned());
    let rendered = apply(&config, &desired).expect("convert gradients to colors");
    assert!(rendered.contains("// keep border comment"), "{rendered}");
    assert!(rendered.contains("// keep focus comment"), "{rendered}");
    assert!(rendered.contains("active-color \"#ff0000\""), "{rendered}");
    assert!(rendered.contains("active-color \"#00ff00\""), "{rendered}");
    assert!(!rendered.contains("active-gradient"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse converted rule");
    assert_eq!(reparsed.values(), &desired);
}

#[test]
fn gradient_validation_rejects_bad_properties_and_new_gradients_are_inline() {
    let config = NiriConfig::parse("layout {\n    gaps 8\n}\n").expect("parse empty");
    let invalid = [
        NiriGradient {
            from: None,
            to: Some("#ffffff".to_owned()),
            ..NiriGradient::default()
        },
        NiriGradient {
            from: Some(String::new()),
            to: Some("#ffffff".to_owned()),
            ..NiriGradient::default()
        },
        NiriGradient {
            from: Some("#000000".to_owned()),
            to: Some("#ffffff".to_owned()),
            relative_to: Some("window-edge".to_owned()),
            ..NiriGradient::default()
        },
        NiriGradient {
            from: Some("#000000".to_owned()),
            to: Some("#ffffff".to_owned()),
            in_: Some("srgb shorter hue".to_owned()),
            ..NiriGradient::default()
        },
        NiriGradient {
            from: Some("#000000".to_owned()),
            to: Some("#ffffff".to_owned()),
            in_: Some("oklch shorter".to_owned()),
            ..NiriGradient::default()
        },
        NiriGradient {
            from: Some("#000000".to_owned()),
            to: Some("#ffffff".to_owned()),
            in_: Some("oklch shorter h".to_owned()),
            ..NiriGradient::default()
        },
        NiriGradient {
            from: Some("#000000".to_owned()),
            to: Some("#ffffff".to_owned()),
            in_: Some("oklch a hue".to_owned()),
            ..NiriGradient::default()
        },
    ];
    for gradient in invalid {
        let mut values = config.values().clone();
        values.layout_border_active_gradient = Some(gradient);
        assert!(matches!(apply(&config, &values), Err(Error::Invalid(_))));
    }
    let values = NiriValues {
        layout_border_active_gradient: Some(NiriGradient {
            from: Some("#000000".to_owned()),
            to: Some("#ffffff".to_owned()),
            ..NiriGradient::default()
        }),
        ..NiriValues::default()
    };
    let rendered = apply(&config, &values).expect("apply new gradient");
    assert!(
        rendered.contains("active-gradient from=\"#000000\" to=\"#ffffff\""),
        "{rendered}"
    );
    assert!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .layout_border_active_gradient
            .is_some()
    );
}

#[test]
fn partial_gradient_apply_preserves_unspecified_properties_and_full_clears_them() {
    let source = r##"layout {
    border {
        active-gradient from="#101010" to="#202020" angle=90 relative-to="workspace-view" in="oklch longer hue"
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse partial gradient");
    let partial = NiriValues {
        layout_border_active_gradient: Some(NiriGradient {
            from: Some("#303030".to_owned()),
            to: Some("#202020".to_owned()),
            ..NiriGradient::default()
        }),
        ..NiriValues::default()
    };

    let rendered = apply(&config, &partial).expect("partial apply gradient");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse partial gradient");
    let active = reparsed
        .values()
        .layout_border_active_gradient
        .as_ref()
        .expect("active gradient");
    assert_eq!(active.from.as_deref(), Some("#303030"));
    assert_eq!(active.to.as_deref(), Some("#202020"));
    assert_eq!(active.angle, Some(90));
    assert_eq!(active.relative_to.as_deref(), Some("workspace-view"));
    assert_eq!(active.in_.as_deref(), Some("oklch longer hue"));

    let rendered = apply_full(&config, &partial).expect("full apply gradient");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse full gradient");
    let active = reparsed
        .values()
        .layout_border_active_gradient
        .as_ref()
        .expect("active gradient");
    assert_eq!(active.from.as_deref(), Some("#303030"));
    assert_eq!(active.to.as_deref(), Some("#202020"));
    assert_eq!(active.angle, None);
    assert_eq!(active.relative_to, None);
    assert_eq!(active.in_, None);
}

#[test]
fn partial_gradient_endpoints_inherit_current_and_full_requires_both() {
    let source = r##"layout {
    border {
        active-gradient from="#101010" to="#202020" angle=90 relative-to="workspace-view" in="oklch longer hue"
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse partial gradient endpoints");

    let from_only = NiriValues {
        layout_border_active_gradient: Some(NiriGradient {
            from: Some("#303030".to_owned()),
            ..NiriGradient::default()
        }),
        ..NiriValues::default()
    };
    let rendered = apply(&config, &from_only).expect("partial gradient from only");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse from-only gradient");
    let active = reparsed
        .values()
        .layout_border_active_gradient
        .as_ref()
        .expect("active gradient");
    assert_eq!(active.from.as_deref(), Some("#303030"));
    assert_eq!(active.to.as_deref(), Some("#202020"));
    assert_eq!(active.angle, Some(90));
    assert!(matches!(
        apply_full(&config, &from_only),
        Err(Error::Invalid(_))
    ));

    let to_only = NiriValues {
        layout_border_active_gradient: Some(NiriGradient {
            to: Some("#404040".to_owned()),
            ..NiriGradient::default()
        }),
        ..NiriValues::default()
    };
    let rendered = apply(&config, &to_only).expect("partial gradient to only");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse to-only gradient");
    let active = reparsed
        .values()
        .layout_border_active_gradient
        .as_ref()
        .expect("active gradient");
    assert_eq!(active.from.as_deref(), Some("#101010"));
    assert_eq!(active.to.as_deref(), Some("#404040"));
    assert_eq!(active.angle, Some(90));
    assert!(matches!(
        apply_full(&config, &to_only),
        Err(Error::Invalid(_))
    ));

    let empty = NiriConfig::parse("layout {\n    gaps 8\n}\n").expect("parse empty layout");
    assert!(matches!(apply(&empty, &from_only), Err(Error::Invalid(_))));
    assert!(matches!(apply(&empty, &to_only), Err(Error::Invalid(_))));
}

#[test]
fn spring_cubic_bezier_custom_shader_and_animations_on_round_trip() {
    let source = r#"animations {
    off
    workspace-switch {
        // keep spring comment
        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001
    }
    window-open {
        spring damping-ratio=0.6 stiffness=900 epsilon=0.001
        custom-shader "open.glsl"
    }
    window-close {
        duration-ms 140
        curve "cubic-bezier" 0.1 0.2 0.3 1.0
        custom-shader "close.glsl"
    }
    window-resize {
        duration-ms 160
        curve "ease-out-cubic"
        custom-shader "resize.glsl"
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse animation extras");
    let values = config.values();
    assert_eq!(values.animations_off, Some(true));
    let spring = values
        .animations_workspace_switch
        .spring
        .as_ref()
        .expect("workspace spring");
    assert_eq!(spring.damping_ratio, Some(1.0));
    assert_eq!(spring.stiffness, Some(1000));
    assert_eq!(spring.epsilon, Some(0.0001));
    assert!(values.animations_workspace_switch.duration_ms.is_none());
    assert_eq!(
        values.animations_window_open_custom_shader.as_deref(),
        Some("open.glsl")
    );
    assert_eq!(
        values
            .animations_window_open_spring
            .as_ref()
            .and_then(|spring| spring.damping_ratio),
        Some(0.6)
    );
    assert_eq!(
        values.animations_window_close_curve.as_deref(),
        Some("cubic-bezier 0.1 0.2 0.3 1")
    );
    assert_eq!(
        values.animations_window_close_custom_shader.as_deref(),
        Some("close.glsl")
    );
    assert_eq!(
        values.animations_window_resize.custom_shader.as_deref(),
        Some("resize.glsl")
    );

    let mut desired = config.values().clone();
    desired
        .animations_workspace_switch
        .spring
        .as_mut()
        .expect("spring")
        .damping_ratio = Some(0.8);
    desired
        .animations_workspace_switch
        .spring
        .as_mut()
        .expect("spring")
        .epsilon = Some(0.001);
    desired
        .animations_workspace_switch
        .spring
        .as_mut()
        .expect("spring")
        .stiffness = Some(800);
    desired.animations_window_close_curve = Some("cubic-bezier 0.25 0.1 0.25 1".to_owned());
    desired.animations_window_resize.custom_shader = Some("new.glsl".to_owned());
    desired.animations_on = Some(true);
    desired.animations_off = None;

    let rendered = apply(&config, &desired).expect("apply animation extras");
    assert!(rendered.contains("// keep spring comment"), "{rendered}");
    assert!(rendered.contains("spring damping-ratio=0.8"), "{rendered}");
    assert!(
        rendered.contains("curve \"cubic-bezier\" 0.25 0.1 0.25 1.0"),
        "{rendered}"
    );
    assert!(!rendered.contains("    off\n"), "{rendered}");
    assert!(rendered.contains("    on\n"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse animation extras");
    assert_eq!(reparsed.values(), &desired);
}

#[test]
fn spring_and_easing_can_switch_when_exclusive_values_are_cleared() {
    let config = NiriConfig::parse(
        "animations {\n    window-movement {\n        duration-ms 120\n        curve \"linear\"\n    }\n}\n",
    )
    .expect("parse easing");
    let mut desired = config.values().clone();
    desired.animations_window_movement.duration_ms = None;
    desired.animations_window_movement.curve = None;
    desired.animations_window_movement.spring = Some(NiriSpring {
        damping_ratio: Some(0.7),
        stiffness: Some(850),
        epsilon: Some(0.002),
    });
    let rendered = apply(&config, &desired).expect("switch to spring");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse spring");
    assert_eq!(reparsed.values(), &desired);
    assert!(!rendered.contains("duration-ms 120"), "{rendered}");
    assert!(!rendered.contains("curve \"linear\""), "{rendered}");

    let mut back = reparsed.values().clone();
    back.animations_window_movement.spring = None;
    back.animations_window_movement.duration_ms = Some(200);
    back.animations_window_movement.curve = Some("ease-out-cubic".to_owned());
    let rendered = apply(&reparsed, &back).expect("switch to easing");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse easing");
    assert_eq!(reparsed.values(), &back);
    assert!(!rendered.contains("spring"), "{rendered}");
}

#[test]
fn animation_validation_rejects_bad_springs_and_curves() {
    let config = NiriConfig::parse("").expect("empty");
    let valid_spring = NiriSpring {
        damping_ratio: Some(1.0),
        stiffness: Some(1000),
        epsilon: Some(0.0001),
    };
    let mut bad_springs = Vec::new();
    for damping_ratio in [Some(0.05), Some(10.1), Some(f64::NAN), None] {
        bad_springs.push(NiriSpring {
            damping_ratio,
            ..valid_spring.clone()
        });
    }
    for stiffness in [Some(0), None] {
        bad_springs.push(NiriSpring {
            stiffness,
            ..valid_spring.clone()
        });
    }
    for epsilon in [Some(0.000001), Some(0.2), Some(f64::INFINITY), None] {
        bad_springs.push(NiriSpring {
            epsilon,
            ..valid_spring.clone()
        });
    }
    for spring in bad_springs {
        let values = NiriValues {
            animations_overview_open_close: NiriAnimation {
                spring: Some(spring),
                ..NiriAnimation::default()
            },
            ..NiriValues::default()
        };
        assert!(matches!(apply(&config, &values), Err(Error::Invalid(_))));
    }
    let bounded = NiriValues {
        animations_window_open_curve: Some("cubic-bezier 0 2147483647 1 -2147483648".to_owned()),
        ..NiriValues::default()
    };
    apply(&config, &bounded).expect("cubic-bezier y coordinates accept i32 limits");
    for curve in [
        "cubic-bezier",
        "cubic-bezier 0.1 0.2 0.3",
        "cubic-bezier 0.1 0.2 0.3 1 0.5",
        "cubic-bezier 1.1 0.2 0.3 1",
        "cubic-bezier 0.1 0.2 -0.1 1",
        "cubic-bezier 0.1 NaN 0.3 1",
        "cubic-bezier 0.1 2147483648 0.3 1",
        "cubic-bezier 0.1 -2147483649 0.3 1",
        "cubic-bezier 0.1 0.2 0.9 2147483648",
        "cubic-bezier 0.1 0.2 0.9 -2147483649",
        "cubic-bezier 0.1 2147483647.5 0.3 1",
        "bounce",
    ] {
        let values = NiriValues {
            animations_window_open_curve: Some(curve.to_owned()),
            ..NiriValues::default()
        };
        assert!(
            matches!(apply(&config, &values), Err(Error::Invalid(_))),
            "accepted curve {curve}"
        );
    }
    let mixed = NiriValues {
        animations_overview_open_close: NiriAnimation {
            duration_ms: Some(150),
            spring: Some(valid_spring.clone()),
            ..NiriAnimation::default()
        },
        ..NiriValues::default()
    };
    assert!(matches!(apply(&config, &mixed), Err(Error::Invalid(_))));
    let mixed_open = NiriValues {
        animations_window_open_ms: Some(150),
        animations_window_open_spring: Some(valid_spring),
        ..NiriValues::default()
    };
    assert!(matches!(
        apply(&config, &mixed_open),
        Err(Error::Invalid(_))
    ));
    let bad_shader = NiriValues {
        animations_workspace_switch: NiriAnimation {
            custom_shader: Some("shader.glsl".to_owned()),
            ..NiriAnimation::default()
        },
        ..NiriValues::default()
    };
    assert!(matches!(
        apply(&config, &bad_shader),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn output_mode_custom_round_trip_and_validation() {
    let source = "output \"eDP-1\" {\n    mode custom=true \"1920x1080@100\"\n}\n";
    let config = NiriConfig::parse(source).expect("parse custom mode");
    let output = &config.values().outputs[0];
    assert_eq!(output.mode.as_deref(), Some("1920x1080@100"));
    assert_eq!(output.mode_custom, Some(true));
    assert_eq!(apply(&config, config.values()).expect("unchanged"), source);

    let created = apply(
        &config,
        &NiriValues {
            outputs: vec![NiriOutput {
                name: "HDMI-A-1".to_owned(),
                mode: Some("2560x1440@143.912".to_owned()),
                mode_custom: Some(true),
                ..NiriOutput::default()
            }],
            ..NiriValues::default()
        },
    )
    .expect("create custom output");
    assert!(
        created.contains("mode custom=true \"2560x1440@143.912\""),
        "{created}"
    );
    let reparsed = NiriConfig::parse(&created).expect("reparse custom output");
    assert_eq!(reparsed.values().outputs[0].mode_custom, Some(true));

    let mut plain = config.values().clone();
    plain.outputs[0].mode = Some("1920x1080".to_owned());
    plain.outputs[0].mode_custom = Some(false);
    let rendered = apply(&config, &plain).expect("plain mode");
    assert!(rendered.contains("mode \"1920x1080\""), "{rendered}");
    assert!(!rendered.contains("custom=true"), "{rendered}");

    for (mode, custom) in [
        (None, Some(true)),
        (Some("1920x1080".to_owned()), Some(true)),
        (Some("1920x1080@".to_owned()), Some(true)),
        (Some("1920x1080@0".to_owned()), Some(true)),
        (Some("1920x1080@-1".to_owned()), Some(true)),
        (Some("1920x1080@NaN".to_owned()), Some(true)),
        (Some("bad".to_owned()), Some(false)),
    ] {
        let values = NiriValues {
            outputs: vec![NiriOutput {
                name: "eDP-1".to_owned(),
                mode,
                mode_custom: custom,
                ..NiriOutput::default()
            }],
            ..NiriValues::default()
        };
        assert!(matches!(apply(&config, &values), Err(Error::Invalid(_))));
    }
}

#[test]
fn full_state_apply_removes_scalars_while_partial_apply_preserves_absent_fields() {
    let source = r##"layout {
    gaps 8
    border {
        width 2
        active-color "#ff0000"
        active-gradient from="#000000" to="#ffffff"
    }
    shadow {
        draw-behind-window true
        offset x=1 y=2
        softness 3
    }
    struts {
        left 10
    }
}

animations {
    off
    slowdown 1.5
    window-open {
        duration-ms 120
        curve "ease-out-expo"
        custom-shader "shader.kdl"
    }
}

input {
    touchpad {
        tap
        accel-speed 0.2
    }
}

gestures {
    dnd-edge-view-scroll {
        trigger-width 30
        trigger-height 40
        delay-ms 100
        max-speed 1500
    }
    dnd-edge-workspace-switch {
        trigger-width 25
        trigger-height 50
        delay-ms 100
        max-speed 1500
    }
}

overview {
    backdrop-color "#112233"
}
"##;
    let config = NiriConfig::parse(source).expect("parse scalars");
    let partial = NiriValues {
        layout_gaps: Some(12.0),
        ..NiriValues::default()
    };
    let partial_rendered = apply(&config, &partial).expect("partial apply");
    for marker in [
        "gaps 12",
        "active-color \"#ff0000\"",
        "active-gradient",
        "curve \"ease-out-expo\"",
        "custom-shader \"shader.kdl\"",
        "trigger-width 30",
        "backdrop-color \"#112233\"",
    ] {
        assert!(
            partial_rendered.contains(marker),
            "missing {marker}: {partial_rendered}"
        );
    }

    let mut desired = config.values().clone();
    desired.layout_gaps = None;
    desired.layout_border_active_color = None;
    desired.layout_border_active_gradient = None;
    desired.layout_shadow_draw_behind_window = None;
    desired.layout_shadow_offset_x = None;
    desired.layout_shadow_softness = None;
    desired.layout_struts.left = None;
    desired.animations_slowdown = None;
    desired.animations_window_open_ms = None;
    desired.animations_window_open_curve = None;
    desired.animations_window_open_custom_shader = None;
    desired.touchpad_tap = None;
    desired.touchpad_accel_speed = None;
    desired.gestures.dnd_edge_view_scroll.trigger_width = None;
    desired.gestures.dnd_edge_view_scroll.trigger_height = None;
    desired.gestures.dnd_edge_workspace_switch.trigger_width = None;
    desired.gestures.dnd_edge_workspace_switch.trigger_height = None;
    desired.overview_backdrop_color = None;

    let rendered = apply_full(&config, &desired).expect("full apply");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse full apply");
    let values = reparsed.values();
    assert_eq!(values.layout_gaps, None);
    assert_eq!(values.layout_border_active_color, None);
    assert_eq!(values.layout_border_active_gradient, None);
    assert_eq!(values.layout_shadow_draw_behind_window, None);
    assert_eq!(values.layout_shadow_offset_x, None);
    assert_eq!(values.layout_shadow_softness, None);
    assert_eq!(values.layout_struts.left, None);
    assert_eq!(values.animations_slowdown, None);
    assert_eq!(values.animations_window_open_ms, None);
    assert_eq!(values.animations_window_open_curve, None);
    assert_eq!(values.animations_window_open_custom_shader, None);
    assert_eq!(values.touchpad_tap, None);
    assert_eq!(values.touchpad_accel_speed, None);
    assert_eq!(values.gestures.dnd_edge_view_scroll.trigger_width, None);
    assert_eq!(values.gestures.dnd_edge_view_scroll.trigger_height, None);
    assert_eq!(
        values.gestures.dnd_edge_workspace_switch.trigger_width,
        None
    );
    assert_eq!(
        values.gestures.dnd_edge_workspace_switch.trigger_height,
        None
    );
    assert_eq!(values.overview_backdrop_color, None);
    assert_eq!(values.layout_border_width, Some(2.0));
    assert_eq!(values.layout_shadow_offset_y, Some(2.0));
    assert_eq!(values.animations_off, Some(true));
    for marker in [
        "gaps",
        "active-color",
        "active-gradient",
        "draw-behind-window",
        "softness",
        "curve",
        "custom-shader",
        "trigger-width",
        "trigger-height",
        "backdrop-color",
    ] {
        assert!(
            !rendered.contains(marker),
            "marker remained: {marker}\n{rendered}"
        );
    }
}

#[test]
fn typed_keybind_arguments_round_trip_and_preserve_types_on_other_edits() {
    let source = r#"binds {
    Mod+W {
        focus-workspace 2
    }
    Mod+F {
        toggle-window-floating true
    }
    Mod+C {
        set-column-width "0.5" false
    }
    Mod+Q {
        close-window
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse typed binds");
    let binds = &config.values().keybinds;
    assert_eq!(binds[0].actions[0].args, [NiriBindArg::Integer(2)]);
    assert_eq!(binds[1].actions[0].args, [NiriBindArg::Bool(true)]);
    assert_eq!(
        binds[2].actions[0].args,
        [
            NiriBindArg::String("0.5".to_owned()),
            NiriBindArg::Bool(false)
        ]
    );

    let mut desired = config.values().clone();
    desired.keybinds[0].actions[0].args = vec![NiriBindArg::Integer(3)];
    desired.keybinds[3].actions = vec![NiriBindAction {
        name: "spawn".to_owned(),
        args: vec!["foot".into()],
    }];
    let rendered = apply(&config, &desired).expect("edit typed arg and other bind");
    assert!(rendered.contains("focus-workspace 3"), "{rendered}");
    assert!(
        rendered.contains("toggle-window-floating true"),
        "{rendered}"
    );
    assert!(
        rendered.contains("set-column-width \"0.5\" false"),
        "{rendered}"
    );
    assert!(!rendered.contains("focus-workspace \"3\""), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse typed binds");
    let binds = &reparsed.values().keybinds;
    assert_eq!(binds[0].actions[0].args, [NiriBindArg::Integer(3)]);
    assert_eq!(binds[1].actions[0].args, [NiriBindArg::Bool(true)]);
    assert_eq!(
        binds[2].actions[0].args,
        [
            NiriBindArg::String("0.5".to_owned()),
            NiriBindArg::Bool(false)
        ]
    );
    assert_eq!(
        binds[3].actions[0].args,
        [NiriBindArg::String("foot".to_owned())]
    );
}

#[test]
fn spawn_reconcile_preserves_untouched_entries_comments_and_properties() {
    let source = r#"// keep top comment
spawn-at-startup "waybar" "-b" "top" custom="keep"

// keep swaybg comment
spawn-at-startup "swaybg" "-i" "old.png" tag="keep"

layout {
    gaps 8
}
"#;
    let config = NiriConfig::parse(source).expect("parse spawns");
    let mut desired = config.values().clone();
    desired.spawn_at_startup[1].command =
        vec!["swaybg".to_owned(), "-i".to_owned(), "new.png".to_owned()];
    desired.spawn_at_startup.push(NiriSpawn {
        command: vec!["mako".to_owned()],
    });
    let rendered = apply(&config, &desired).expect("reconcile spawns");
    assert!(rendered.contains("// keep top comment"), "{rendered}");
    assert!(rendered.contains("// keep swaybg comment"), "{rendered}");
    assert!(
        rendered.contains("spawn-at-startup \"waybar\" \"-b\" \"top\" custom=\"keep\""),
        "{rendered}"
    );
    assert!(
        rendered.contains("spawn-at-startup \"swaybg\" \"-i\" \"new.png\" tag=\"keep\""),
        "{rendered}"
    );
    assert!(rendered.contains("spawn-at-startup \"mako\""), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse spawns");
    assert_eq!(reparsed.values().spawn_at_startup, desired.spawn_at_startup);
}

#[test]
fn spawn_swap_preserves_comment_and_property_ownership() {
    let source = r#"// keep b comment
spawn-at-startup "b" custom="keep-b"

// keep a comment
spawn-at-startup "a" custom="keep-a"
"#;
    let config = NiriConfig::parse(source).expect("parse spawn swap");
    let mut desired = config.values().clone();
    desired.spawn_at_startup = vec![
        NiriSpawn {
            command: vec!["a".to_owned(), "changed".to_owned()],
        },
        NiriSpawn {
            command: vec!["b".to_owned()],
        },
    ];
    let rendered = apply(&config, &desired).expect("swap spawns");
    for (comment, args, property) in [
        (
            "// keep a comment",
            &["\"a\"", "\"changed\""][..],
            "custom=\"keep-a\"",
        ),
        ("// keep b comment", &["\"b\""][..], "custom=\"keep-b\""),
    ] {
        let comment_index = rendered
            .find(comment)
            .unwrap_or_else(|| panic!("missing {comment}: {rendered}"));
        let line = rendered[comment_index..]
            .lines()
            .find(|line| line.contains("spawn-at-startup"))
            .unwrap_or_else(|| panic!("missing spawn after {comment}: {rendered}"));
        for arg in args {
            assert!(
                line.contains(arg),
                "missing {arg} after {comment}: {rendered}"
            );
        }
        assert!(
            line.contains(property),
            "missing {property} after {comment}: {rendered}"
        );
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse swapped spawns");
    assert_eq!(reparsed.values().spawn_at_startup, desired.spawn_at_startup);
}

#[test]
fn reconcile_two_phase_matching_reserves_exact_candidates() {
    let source = r#"environment {
    // keep env owner
    FOO "keep"
    // move env owner
    FOO "old"
}
debug {
    // keep card0 owner
    ignore-drm-device "/dev/dri/card0" reason="keep"
    // rename card1 owner
    ignore-drm-device "/dev/dri/card1" reason="rename"
}
layout {
    preset-column-widths {
        // keep fixed owner
        fixed 1000 tag="keep"
        // rename fixed owner
        fixed 1200 tag="rename"
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse reconcile owners");
    let mut desired = config.values().clone();
    desired.environment = vec![
        NiriEnvVar {
            name: "FOO".to_owned(),
            value: "new".to_owned(),
        },
        NiriEnvVar {
            name: "FOO".to_owned(),
            value: "keep".to_owned(),
        },
    ];
    desired.debug.ignored_drm_devices =
        vec!["/dev/dri/card2".to_owned(), "/dev/dri/card0".to_owned()];
    desired.layout_preset_column_widths =
        Some(vec!["fixed 1600".to_owned(), "fixed 1000".to_owned()]);

    let rendered = apply(&config, &desired).expect("reconcile two-phase owners");
    for (comment, expected) in [
        ("// move env owner", "FOO \"new\""),
        ("// keep env owner", "FOO \"keep\""),
        (
            "// rename card1 owner",
            "ignore-drm-device \"/dev/dri/card2\" reason=\"rename\"",
        ),
        (
            "// keep card0 owner",
            "ignore-drm-device \"/dev/dri/card0\" reason=\"keep\"",
        ),
        ("// rename fixed owner", "fixed 1600 tag=\"rename\""),
        ("// keep fixed owner", "fixed 1000 tag=\"keep\""),
    ] {
        let comment_index = rendered
            .find(comment)
            .unwrap_or_else(|| panic!("missing {comment}: {rendered}"));
        let after = &rendered[comment_index + comment.len()..];
        assert!(
            after.contains(expected),
            "missing {expected} after {comment}: {rendered}"
        );
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse reconcile owners");
    assert_eq!(reparsed.values().environment, desired.environment);
    assert_eq!(
        reparsed.values().debug.ignored_drm_devices,
        desired.debug.ignored_drm_devices
    );
    assert_eq!(
        reparsed.values().layout_preset_column_widths,
        desired.layout_preset_column_widths
    );
}

#[test]
fn switch_events_reconcile_preserves_untouched_events_and_properties() {
    let source = r#"switch-events {
    // keep lid open comment
    lid-open event-prop="keep" {
        spawn "notify-send" "open" hook="keep"
    }

    // keep lid close comment
    lid-close {
        spawn "notify-send" "close" hook="close"
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse switch events");
    let mut desired = config.values().clone();
    desired.switch_events.lid_open = Some(vec!["notify-send".to_owned(), "opened".to_owned()]);
    let rendered = apply(&config, &desired).expect("reconcile switch events");
    for marker in [
        "// keep lid open comment",
        "// keep lid close comment",
        "event-prop=\"keep\"",
        "hook=\"keep\"",
        "hook=\"close\"",
        "spawn \"notify-send\" \"opened\"",
        "spawn \"notify-send\" \"close\"",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse switch events");
    assert_eq!(reparsed.values().switch_events, desired.switch_events);
}

#[test]
fn ignored_drm_reconcile_preserves_untouched_nodes_and_properties() {
    let source = r#"debug {
    preview-render "screencast"
    // keep card0 comment
    ignore-drm-device "/dev/dri/card0" reason="keep"
    ignore-drm-device "/dev/dri/card1" reason="change"
    // keep flag comment
    disable-transactions
}
"#;
    let config = NiriConfig::parse(source).expect("parse debug");
    let mut desired = config.values().clone();
    desired.debug.ignored_drm_devices = vec![
        "/dev/dri/card0".to_owned(),
        "/dev/dri/card2".to_owned(),
        "/dev/dri/card3".to_owned(),
    ];
    let rendered = apply(&config, &desired).expect("reconcile ignored DRM");
    for marker in [
        "// keep card0 comment",
        "// keep flag comment",
        "ignore-drm-device \"/dev/dri/card0\" reason=\"keep\"",
        "ignore-drm-device \"/dev/dri/card2\" reason=\"change\"",
        "ignore-drm-device \"/dev/dri/card3\"",
        "disable-transactions",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse debug");
    assert_eq!(
        reparsed.values().debug.ignored_drm_devices,
        desired.debug.ignored_drm_devices
    );
}

#[test]
fn preset_sizes_reconcile_preserves_untouched_entries_comments_and_properties() {
    let source = r#"layout {
    // keep preset group comment
    preset-column-widths {
        // keep proportion comment
        proportion 0.5 width="keep"
        fixed 1000 tag="keep"
    }
    gaps 8
}
"#;
    let config = NiriConfig::parse(source).expect("parse presets");
    let mut desired = config.values().clone();
    desired.layout_preset_column_widths = Some(vec![
        "proportion 0.5".to_owned(),
        "fixed 1600".to_owned(),
        "proportion 0.25".to_owned(),
    ]);
    let rendered = apply(&config, &desired).expect("reconcile presets");
    for marker in [
        "// keep preset group comment",
        "// keep proportion comment",
        "proportion 0.5 width=\"keep\"",
        "fixed 1600 tag=\"keep\"",
        "proportion 0.25",
        "gaps 8",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse presets");
    assert_eq!(
        reparsed.values().layout_preset_column_widths,
        desired.layout_preset_column_widths
    );
}

fn full_layout_override() -> NiriLayoutPart {
    let gradient = || NiriGradient {
        from: Some("#000000".to_owned()),
        to: Some("#ffffff".to_owned()),
        angle: Some(90),
        relative_to: Some("window".to_owned()),
        in_: Some("oklab".to_owned()),
    };
    NiriLayoutPart {
        gaps: Some(12.0),
        border: Some(NiriLayoutBorder {
            off: None,
            on: Some(true),
            width: Some(2.0),
            active_color: Some("#112233".to_owned()),
            inactive_color: Some("#223344".to_owned()),
            urgent_color: Some("#334455".to_owned()),
            active_gradient: Some(gradient()),
            inactive_gradient: Some(gradient()),
            urgent_gradient: Some(gradient()),
        }),
        focus_ring: Some(NiriLayoutBorder {
            off: Some(true),
            on: None,
            width: Some(3.0),
            active_color: Some("#445566".to_owned()),
            inactive_color: Some("#556677".to_owned()),
            urgent_color: Some("#667788".to_owned()),
            active_gradient: Some(gradient()),
            inactive_gradient: Some(gradient()),
            urgent_gradient: Some(gradient()),
        }),
        shadow: Some(NiriLayoutShadow {
            off: None,
            on: Some(true),
            offset: Some(NiriRuleShadowOffset {
                x: Some(4.0),
                y: Some(-5.0),
            }),
            softness: Some(8.0),
            spread: Some(2.0),
            draw_behind_window: Some(true),
            color: Some("#00000080".to_owned()),
            inactive_color: Some("#00000040".to_owned()),
        }),
        tab_indicator: Some(NiriLayoutTabIndicator {
            off: None,
            on: Some(true),
            hide_when_single_tab: Some(true),
            place_within_column: Some(true),
            gap: Some(4.0),
            width: Some(2.0),
            length_total_proportion: Some(0.75),
            position: Some("right".to_owned()),
            gaps_between_tabs: Some(3.0),
            corner_radius: Some(8.0),
            active_color: Some("#aa0000".to_owned()),
            inactive_color: Some("#00aa00".to_owned()),
            urgent_color: Some("#0000aa".to_owned()),
            active_gradient: Some(gradient()),
            inactive_gradient: Some(gradient()),
            urgent_gradient: Some(gradient()),
        }),
        insert_hint: Some(NiriLayoutInsertHint {
            off: None,
            on: Some(true),
            color: Some("#ffcc0080".to_owned()),
            gradient: Some(gradient()),
        }),
        preset_column_widths: Some(vec!["proportion 0.5".to_owned(), "fixed 1920".to_owned()]),
        default_column_width: Some(NiriRuleSize {
            fixed: Some(1200),
            proportion: None,
        }),
        preset_window_heights: Some(vec!["proportion 0.25".to_owned()]),
        center_focused_column: Some("on-overflow".to_owned()),
        always_center_single_column: Some(true),
        empty_workspace_above_first: Some(true),
        default_column_display: Some("tabbed".to_owned()),
        struts: Some(NiriStruts {
            left: Some(10.0),
            right: Some(12.0),
            top: Some(14.0),
            bottom: Some(16.0),
        }),
        background_color: Some("#003300".to_owned()),
    }
}

fn workspace_layout_override() -> NiriLayoutPart {
    NiriLayoutPart {
        insert_hint: None,
        empty_workspace_above_first: None,
        ..full_layout_override()
    }
}

#[test]
fn output_and_workspace_layout_overrides_round_trip_all_fields() {
    let source = r#"layout {
    gaps 8
}
output "eDP-1" {
    scale 1
}
workspace "web" {
    open-on-output "eDP-1"
}
"#;
    let config = NiriConfig::parse(source).expect("parse base overrides");
    let mut desired = config.values().clone();
    desired.outputs[0].layout = Some(full_layout_override());
    desired.workspaces[0].layout = Some(workspace_layout_override());
    let rendered = apply(&config, &desired).expect("write layout overrides");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse layout overrides");
    assert_eq!(reparsed.values(), &desired);
    assert!(rendered.contains("output \"eDP-1\""));
    assert!(rendered.contains("workspace \"web\""));
    assert!(rendered.contains("preset-column-widths"));
    assert!(rendered.contains("active-gradient"));
    assert_eq!(
        apply(&reparsed, reparsed.values()).expect("unchanged override"),
        rendered
    );
}

#[test]
fn layout_override_edits_preserve_unknown_nodes_comments_and_untouched_overrides() {
    let source = r#"output "eDP-1" {
    // keep output comment
    layout {
        // keep layout comment
        gaps 8
        border {
            width 2
            custom-border-prop "keep"
        }
        unknown-layout-node "keep"
    }
}
output "HDMI-A-1" {
    layout {
        // untouched override comment
        gaps 24
        unknown-only "keep"
    }
}
workspace "web" {
    // keep workspace comment
    layout {
        gaps 10
        custom-node {
            keep "yes"
        }
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse override comments");
    let mut desired = config.values().clone();
    let output_layout = desired.outputs[0].layout.as_mut().expect("output layout");
    output_layout.gaps = Some(16.0);
    output_layout.border.as_mut().expect("output border").width = Some(4.0);
    desired.workspaces[0]
        .layout
        .as_mut()
        .expect("workspace layout")
        .gaps = Some(20.0);
    let rendered = apply(&config, &desired).expect("edit layout overrides");
    for marker in [
        "// keep output comment",
        "// keep layout comment",
        "// untouched override comment",
        "// keep workspace comment",
        "custom-border-prop \"keep\"",
        "unknown-layout-node \"keep\"",
        "unknown-only \"keep\"",
        "custom-node",
        "keep \"yes\"",
        "gaps 16",
        "width 4",
        "gaps 24",
        "gaps 20",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse edited overrides");
    assert_eq!(reparsed.values(), &desired);

    desired.outputs[0].layout = None;
    let cleared = apply(&reparsed, &desired).expect("clear output layout override");
    assert!(!cleared.contains("custom-border-prop"), "{cleared}");
    assert!(cleared.contains("unknown-only \"keep\""), "{cleared}");
    assert!(cleared.contains("custom-node"), "{cleared}");
}

#[test]
fn workspace_layout_rejects_forbidden_fields() {
    let source = "workspace \"web\"\n";
    let config = NiriConfig::parse(source).expect("parse workspace");
    for layout in [
        NiriLayoutPart {
            insert_hint: Some(Default::default()),
            ..Default::default()
        },
        NiriLayoutPart {
            empty_workspace_above_first: Some(true),
            ..Default::default()
        },
    ] {
        let mut values = config.values().clone();
        values.workspaces[0].layout = Some(layout);
        assert!(matches!(apply(&config, &values), Err(Error::Invalid(_))));
    }

    let output_config = NiriConfig::parse("output \"eDP-1\"\n").expect("parse output");
    let mut values = output_config.values().clone();
    values.outputs[0].layout = Some(full_layout_override());
    apply(&output_config, &values).expect("output allows both fields");
}

fn recent_bind(
    key: &str,
    action: NiriRecentWindowAction,
    scope: Option<NiriRecentWindowScope>,
    filter: NiriRecentWindowFilter,
    allow_inhibiting: bool,
    hotkey_overlay_title: Option<Option<String>>,
) -> NiriRecentWindowBind {
    NiriRecentWindowBind {
        key: key.to_owned(),
        action,
        scope,
        filter,
        allow_inhibiting,
        hotkey_overlay_title,
    }
}

#[test]
fn recent_window_binds_round_trip_all_fields() {
    let source = r#"recent-windows {
    // keep recent comment
    debounce-ms 750
    highlight {
        padding 30
    }
    previews {
        max-height 480
    }
    binds {
        // keep alt tab comment
        Alt+Tab allow-inhibiting=false hotkey-overlay-title="Switch" {
            next-window scope="output" filter="app-id"
        }
        Alt+Shift+Tab hotkey-overlay-title=null {
            previous-window
        }
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse recent binds");
    let values = config.values();
    assert_eq!(values.recent_windows_debounce_ms, Some(750));
    assert_eq!(values.recent_windows_highlight_padding, Some(30.0));
    assert_eq!(values.recent_windows_previews_max_height, Some(480.0));
    let binds = values
        .recent_windows_binds
        .as_ref()
        .expect("explicit binds block");
    assert_eq!(binds.len(), 2);
    assert_eq!(binds[0].key, "Alt+Tab");
    assert_eq!(binds[0].action, NiriRecentWindowAction::NextWindow);
    assert_eq!(binds[0].scope, Some(NiriRecentWindowScope::Output));
    assert_eq!(binds[0].filter, NiriRecentWindowFilter::AppId);
    assert!(!binds[0].allow_inhibiting);
    assert_eq!(
        binds[0].hotkey_overlay_title,
        Some(Some("Switch".to_owned()))
    );
    assert_eq!(binds[1].action, NiriRecentWindowAction::PreviousWindow);
    assert_eq!(binds[1].hotkey_overlay_title, Some(None));

    let mut desired = values.clone();
    desired.recent_windows_debounce_ms = Some(500);
    let edited = desired.recent_windows_binds.as_mut().expect("binds");
    edited[0].action = NiriRecentWindowAction::PreviousWindow;
    edited[0].scope = Some(NiriRecentWindowScope::Workspace);
    edited[0].filter = NiriRecentWindowFilter::All;
    edited[0].allow_inhibiting = true;
    edited[0].hotkey_overlay_title = None;
    edited.push(recent_bind(
        "Mod+grave",
        NiriRecentWindowAction::NextWindow,
        Some(NiriRecentWindowScope::All),
        NiriRecentWindowFilter::AppId,
        false,
        Some(Some("Cycle".to_owned())),
    ));
    let rendered = apply(&config, &desired).expect("apply recent binds");
    assert!(rendered.contains("// keep recent comment"), "{rendered}");
    assert!(rendered.contains("// keep alt tab comment"), "{rendered}");
    assert!(
        rendered.contains("previous-window scope=\"workspace\""),
        "{rendered}"
    );
    assert!(
        !rendered.contains("hotkey-overlay-title=\"Switch\""),
        "{rendered}"
    );
    assert!(
        rendered.contains("Alt+Shift+Tab hotkey-overlay-title=null"),
        "{rendered}"
    );
    assert!(rendered.contains("Mod+grave"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse recent binds");
    assert_eq!(reparsed.values(), &desired);

    let mut cleared = desired.clone();
    cleared.recent_windows_binds = Some(Vec::new());
    let cleared = apply(&reparsed, &cleared).expect("write explicit empty binds");
    assert!(cleared.contains("recent-windows"), "{cleared}");
    assert!(cleared.contains("binds"), "{cleared}");
    let reparsed = NiriConfig::parse(&cleared).expect("reparse empty binds");
    assert_eq!(reparsed.values().recent_windows_binds, Some(Vec::new()));
}

#[test]
fn recent_window_off_on_switch_clears_the_other_flag() {
    let config = NiriConfig::parse("recent-windows {\n    on\n}\n").expect("parse on");
    assert_eq!(config.values().recent_windows_on, Some(true));
    let mut desired = config.values().clone();
    desired.recent_windows_off = Some(true);
    desired.recent_windows_on = None;
    let rendered = apply(&config, &desired).expect("switch to off");
    assert!(rendered.contains("off"), "{rendered}");
    assert!(!rendered.contains("on\n"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse off");
    assert_eq!(reparsed.values().recent_windows_off, Some(true));
    assert_eq!(reparsed.values().recent_windows_on, None);
}

#[test]
fn recent_window_binds_presence_and_empty_block_semantics() {
    let without = NiriConfig::parse("layout {\n    gaps 8\n}\n").expect("parse no binds");
    assert_eq!(without.values().recent_windows_binds, None);
    let mut desired = without.values().clone();
    desired.recent_windows_debounce_ms = Some(500);
    let rendered = apply(&without, &desired).expect("apply without binds");
    assert!(!rendered.contains("binds"), "{rendered}");
    assert!(rendered.contains("recent-windows"), "{rendered}");
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .recent_windows_binds,
        None
    );

    let mut desired = without.values().clone();
    desired.recent_windows_binds = Some(Vec::new());
    let rendered = apply(&without, &desired).expect("materialize empty binds");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse empty binds");
    assert_eq!(reparsed.values().recent_windows_binds, Some(Vec::new()));
    assert!(rendered.contains("binds"), "{rendered}");

    let explicit_empty = NiriConfig::parse("recent-windows {\n    binds {}\n}\n").expect("parse");
    assert_eq!(
        explicit_empty.values().recent_windows_binds,
        Some(Vec::new())
    );
    let mut touched = explicit_empty.values().clone();
    touched.recent_windows_debounce_ms = Some(250);
    let rendered = apply(&explicit_empty, &touched).expect("edit other field");
    assert!(rendered.contains("binds"), "{rendered}");
    assert_eq!(
        NiriConfig::parse(&rendered)
            .expect("reparse")
            .values()
            .recent_windows_binds,
        Some(Vec::new())
    );
    let mut cleared = explicit_empty.values().clone();
    cleared.recent_windows_binds = None;
    let partial = apply(&explicit_empty, &cleared).expect("partial preserve");
    assert!(partial.contains("binds"), "{partial}");
    let full = apply_full(&explicit_empty, &cleared).expect("full remove");
    assert!(!full.contains("binds"), "{full}");
    assert_eq!(
        NiriConfig::parse(&full)
            .expect("reparse cleared")
            .values()
            .recent_windows_binds,
        None
    );
}

#[test]
fn recent_window_binds_preserve_unmanaged_forms_and_properties() {
    let source = r#"recent-windows {
    binds {
        // keep unsupported repeat bind
        Alt+Tab repeat=false {
            next-window
        }
        // keep cooldown bind
        Alt+grave cooldown-ms=150 {
            next-window
        }
        // keep locked bind
        Super+Tab allow-when-locked=true {
            next-window
        }
        // keep managed bind comment
        Mod+Tab allow-inhibiting=false {
            next-window scope="output" custom="keep"
        }
        Mod+grave {
            next-window
        }
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse mixed recent binds");
    let binds = config
        .values()
        .recent_windows_binds
        .as_ref()
        .expect("binds present");
    assert_eq!(binds.len(), 1);
    assert_eq!(binds[0].key, "Mod+grave");
    let mut desired = config.values().clone();
    desired.recent_windows_binds.as_mut().expect("binds")[0].scope =
        Some(NiriRecentWindowScope::Output);
    let rendered = apply(&config, &desired).expect("edit managed bind");
    for marker in [
        "// keep unsupported repeat bind",
        "Alt+Tab repeat=false",
        "// keep cooldown bind",
        "Alt+grave cooldown-ms=150",
        "// keep locked bind",
        "Super+Tab allow-when-locked=true",
        "// keep managed bind comment",
        "Mod+Tab allow-inhibiting=false",
        "custom=\"keep\"",
        "Mod+grave",
        "scope=\"output\"",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse mixed binds");
    assert_eq!(reparsed.values(), &desired);
}

#[test]
fn recent_window_binds_reject_bad_keys_and_duplicates() {
    let config = NiriConfig::parse(
        "recent-windows {\n    binds {\n        Alt+Tab { next-window; }\n    }\n}\n",
    )
    .expect("parse");
    let base = config.values().recent_windows_binds.clone().expect("binds");
    let cases = [
        ("Tab", "recent-windows bind key must have a modifier key"),
        ("Mod+MouseLeft", "keyboard key"),
        ("Mod+WheelScrollDown", "keyboard key"),
        ("Mod+TouchpadScrollUp", "keyboard key"),
        (
            "Mod+UnknownModifier+Tab",
            "invalid recent-windows bind modifier",
        ),
    ];
    for (key, expected) in cases {
        let mut desired = config.values().clone();
        let mut bind = base[0].clone();
        bind.key = key.to_owned();
        desired.recent_windows_binds = Some(vec![bind]);
        let error = apply(&config, &desired).expect_err("invalid key must fail");
        let Error::Invalid(message) = error else {
            panic!("expected invalid error");
        };
        assert!(message.contains(expected), "{message}");
    }

    let mut duplicate = config.values().clone();
    duplicate.recent_windows_binds = Some(vec![
        recent_bind(
            "Alt+Tab",
            NiriRecentWindowAction::NextWindow,
            None,
            NiriRecentWindowFilter::All,
            true,
            None,
        ),
        recent_bind(
            "alt+tab",
            NiriRecentWindowAction::NextWindow,
            None,
            NiriRecentWindowFilter::All,
            true,
            None,
        ),
    ]);
    let error = apply(&config, &duplicate).expect_err("duplicate key must fail");
    let Error::Invalid(message) = error else {
        panic!("expected duplicate error");
    };
    assert!(message.contains("duplicate"), "{message}");

    let unmanaged = NiriConfig::parse(
        "recent-windows {\n    binds {\n        Alt+Tab repeat=false {\n            next-window\n        }\n    }\n}\n",
    )
    .expect("parse unmanaged bind");
    let mut collision = unmanaged.values().clone();
    collision.recent_windows_binds = Some(vec![recent_bind(
        "alt+tab",
        NiriRecentWindowAction::NextWindow,
        None,
        NiriRecentWindowFilter::All,
        true,
        None,
    )]);
    let error = apply(&unmanaged, &collision).expect_err("collision with unmanaged bind");
    let Error::Invalid(message) = error else {
        panic!("expected duplicate error against unmanaged bind");
    };
    assert!(message.contains("duplicate"), "{message}");
}

#[test]
fn unmodeled_nested_layout_gradient_rejects_slot_edits() {
    let source = r##"output "eDP-1" {
    layout {
        border {
            active-gradient {
                from "#000000"
                to "#ffffff"
            }
        }
    }
}
"##;
    let config = NiriConfig::parse(source).expect("parse unmodeled nested gradient");
    let mut desired = config.values().clone();
    desired.outputs[0].layout = Some(NiriLayoutPart {
        border: Some(NiriLayoutBorder {
            active_gradient: Some(NiriGradient::template()),
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(matches!(apply(&config, &desired), Err(Error::Invalid(_))));
}

#[test]
fn kdl_escapes_line_and_format_separators_and_round_trips() {
    let config =
        NiriConfig::parse("spawn-at-startup \"echo\" \"old\"\n").expect("parse spawn source");
    let tricky = "a\u{2028}b\u{2029}c\u{202e}d\u{2066}e\u{200f}f\u{061c}g";
    let mut values = config.values().clone();
    values.spawn_at_startup[0].command[1] = tricky.to_owned();

    let rendered = apply_full(&config, &values).expect("apply tricky separators");

    for needle in [
        "\\u{2028}",
        "\\u{2029}",
        "\\u{202e}",
        "\\u{2066}",
        "\\u{200f}",
        "\\u{61c}",
    ] {
        assert!(rendered.contains(needle), "{needle}: {rendered}");
    }
    assert!(
        !rendered.chars().any(|character| {
            matches!(
                character,
                '\u{2028}' | '\u{2029}' | '\u{202E}' | '\u{2066}' | '\u{200F}' | '\u{061C}'
            )
        }),
        "{rendered}"
    );
    let reparsed = NiriConfig::parse(&rendered).expect("reparse escaped KDL");
    assert_eq!(reparsed.values().spawn_at_startup[0].command[1], tricky);

    let raw =
        NiriConfig::parse("spawn-at-startup \"echo\" \"a\u{2028}b\"\nlayout {\n    gaps 8\n}\n")
            .expect("parse raw line separator");
    let mut raw_values = raw.values().clone();
    raw_values.layout_gaps = Some(10.0);
    let normalized = apply_full(&raw, &raw_values).expect("apply with raw line separator");
    assert!(!normalized.contains('\u{2028}'), "{normalized}");
    assert!(normalized.contains("\\u{2028}"), "{normalized}");
    let raw_reparsed = NiriConfig::parse(&normalized).expect("reparse normalized raw");
    assert_eq!(
        raw_reparsed.values().spawn_at_startup[0].command[1],
        "a\u{2028}b"
    );
}

#[test]
fn partial_debug_edit_preserves_ignored_drm_devices_until_full_apply() {
    let source = r#"debug {
    // keep card comment
    ignore-drm-device "/dev/dri/card1" reason="keep"
    ignore-drm-device "/dev/dri/card2"
    preview-render "screencast"
}
"#;
    let config = NiriConfig::parse(source).expect("parse debug");
    assert_eq!(config.values().debug.ignored_drm_devices.len(), 2);
    let partial = NiriValues {
        debug: NiriDebug {
            disable_transactions: Some(true),
            ..NiriDebug::default()
        },
        ..NiriValues::default()
    };
    let rendered = apply(&config, &partial).expect("partial debug apply");
    for marker in [
        "// keep card comment",
        "ignore-drm-device \"/dev/dri/card1\" reason=\"keep\"",
        "ignore-drm-device \"/dev/dri/card2\"",
        "preview-render \"screencast\"",
        "disable-transactions",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse partial debug");
    assert_eq!(
        reparsed.values().debug.ignored_drm_devices,
        vec!["/dev/dri/card1".to_owned(), "/dev/dri/card2".to_owned()]
    );
    assert_eq!(reparsed.values().debug.disable_transactions, Some(true));

    let mut cleared = config.values().clone();
    cleared.debug.ignored_drm_devices.clear();
    let rendered = apply_full(&config, &cleared).expect("full debug apply");
    assert!(!rendered.contains("ignore-drm-device"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse full debug");
    assert!(reparsed.values().debug.ignored_drm_devices.is_empty());
    assert_eq!(
        reparsed.values().debug.preview_render.as_deref(),
        Some("screencast")
    );
}

#[test]
fn partial_apply_preserves_layout_defaults_calibration_and_spring() {
    let source = r#"layout {
    // keep layout presets
    preset-column-widths {
        fixed 1000
        proportion 0.5
    }
    preset-window-heights {
        proportion 0.25
    }
    default-column-width {
        fixed 1200
    }
    gaps 8
}
animations {
    window-movement {
        // keep spring comment
        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001
    }
}
input {
    tablet {
        calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0
    }
    touch {
        calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0
        map-to-output "eDP-1"
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse partial source");
    let partial = NiriValues {
        layout_gaps: Some(12.0),
        animations_window_movement: NiriAnimation {
            off: Some(true),
            ..NiriAnimation::default()
        },
        ..NiriValues::default()
    };
    let rendered = apply(&config, &partial).expect("partial apply");
    for marker in [
        "gaps 12",
        "preset-column-widths",
        "fixed 1000",
        "preset-window-heights",
        "proportion 0.25",
        "default-column-width",
        "fixed 1200",
        "// keep spring comment",
        "spring damping-ratio=1.0",
        "calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0",
        "map-to-output \"eDP-1\"",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse partial apply");
    let values = reparsed.values();
    assert_eq!(values.layout_gaps, Some(12.0));
    assert_eq!(
        values
            .layout_default_column_width
            .as_ref()
            .and_then(|size| size.fixed),
        Some(1200)
    );
    assert_eq!(
        values.layout_preset_column_widths,
        config.values().layout_preset_column_widths
    );
    assert_eq!(
        values.layout_preset_window_heights,
        config.values().layout_preset_window_heights
    );
    assert_eq!(values.animations_window_movement.off, Some(true));
    assert_eq!(
        values.animations_window_movement.spring,
        config.values().animations_window_movement.spring
    );
    assert_eq!(values.input_tablet, config.values().input_tablet);
    assert_eq!(values.input_touch, config.values().input_touch);
}

#[test]
fn partial_easing_switch_removes_spring_only_when_easing_is_explicit() {
    let source = "animations {\n    window-movement {\n        // keep spring comment\n        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001\n    }\n}\n";
    let config = NiriConfig::parse(source).expect("parse spring");
    let partial = NiriValues {
        animations_window_movement: NiriAnimation {
            duration_ms: Some(180),
            curve: Some("linear".to_owned()),
            ..NiriAnimation::default()
        },
        ..NiriValues::default()
    };
    let rendered = apply(&config, &partial).expect("partial easing switch");
    assert!(!rendered.contains("spring damping-ratio"), "{rendered}");
    assert!(rendered.contains("duration-ms 180"), "{rendered}");
    assert!(rendered.contains("curve \"linear\""), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse easing switch");
    let movement = &reparsed.values().animations_window_movement;
    assert_eq!(movement.duration_ms, Some(180));
    assert_eq!(movement.curve.as_deref(), Some("linear"));
    assert_eq!(movement.spring, None);
}

#[test]
fn existing_duplicate_keybinds_allow_unrelated_edits_but_new_duplicates_fail() {
    let source = r#"binds {
    // keep first duplicate
    Mod+Q {
        close-window
    }
    // keep second duplicate
    Mod+Q {
        spawn "foot"
    }
}
layout {
    gaps 8
}
"#;
    let config = NiriConfig::parse(source).expect("parse duplicate keybinds");
    assert_eq!(config.values().keybinds.len(), 2);
    let mut desired = config.values().clone();
    desired.layout_gaps = Some(16.0);
    let rendered = apply(&config, &desired).expect("unrelated edit with duplicate keybinds");
    for marker in [
        "// keep first duplicate",
        "// keep second duplicate",
        "close-window",
        "spawn \"foot\"",
        "gaps 16",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let reparsed = NiriConfig::parse(&rendered).expect("reparse duplicate keybinds");
    assert_eq!(reparsed.values().keybinds, config.values().keybinds);
    assert_eq!(reparsed.values().layout_gaps, Some(16.0));

    let mut extra = config.values().clone();
    extra.keybinds.push(NiriKeybind {
        key: "Mod+Q".to_owned(),
        actions: vec![NiriBindAction {
            name: "spawn".to_owned(),
            args: vec!["true".into()],
        }],
    });
    let error = apply(&config, &extra).expect_err("new duplicate keybind must fail");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(
        error.to_string().contains("duplicate keybind key `Mod+Q`"),
        "{error}"
    );
}

#[test]
fn recent_bind_matching_uses_normalized_key_identity_for_comments_and_bindings() {
    let source = r#"recent-windows {
    binds {
        // tab comment
        Alt+Tab allow-inhibiting=false {
            previous-window scope="output" filter="app-id"
        }
        // grave comment
        Alt+grave hotkey-overlay-title="Switch" {
            next-window
        }
    }
}
"#;
    let config = NiriConfig::parse(source).expect("parse recent binds");
    let binds = config
        .values()
        .recent_windows_binds
        .as_ref()
        .expect("binds")
        .clone();
    let mut tab = binds[0].clone();
    tab.key = "alt+tab".to_owned();
    let mut grave = binds[1].clone();
    grave.key = "alt+grave".to_owned();
    let mut desired = config.values().clone();
    desired.recent_windows_binds = Some(vec![grave, tab]);
    let rendered = apply(&config, &desired).expect("apply normalized recent binds");
    let grave_comment = rendered.find("// grave comment").expect("grave comment");
    let grave_key = rendered.find("alt+grave").expect("alt+grave key");
    let tab_comment = rendered.find("// tab comment").expect("tab comment");
    let tab_key = rendered.find("alt+tab").expect("alt+tab key");
    assert!(
        grave_comment < grave_key && grave_key < tab_comment && tab_comment < tab_key,
        "{rendered}"
    );
    assert!(
        rendered.contains("previous-window scope=\"output\" filter=\"app-id\""),
        "{rendered}"
    );
    assert!(rendered.contains("next-window"), "{rendered}");
    let reparsed = NiriConfig::parse(&rendered).expect("reparse normalized recent binds");
    assert_eq!(reparsed.values(), &desired);
}

#[test]
fn animations_on_and_off_both_true_are_rejected() {
    let config = NiriConfig::parse("").expect("empty");
    let values = NiriValues {
        animations_on: Some(true),
        animations_off: Some(true),
        ..NiriValues::default()
    };
    let error = apply(&config, &values).expect_err("animations both on and off");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(
        error
            .to_string()
            .contains("animations cannot be both off and on"),
        "{error}"
    );
}
