//! Stasis RUNE managed-subset round-trips and validation.

use std::collections::BTreeMap;

use desktop_settings_model::Error;
use desktop_settings_model::stasis::{
    StasisAction, StasisConfig, StasisDefaults, StasisPattern, StasisProfile, StasisValues,
    apply::apply,
};

#[path = "../support/controls.rs"]
mod controls;

const SAMPLE: &str = "@author \"Test\"\n\ndefault:\n  # keep this comment\n  enable_loginctl_integration false\n  enable_dbus_inhibit true\n  monitor_gamepad true\n  debounce_seconds 5\n  lid_close_action \"hyprlock\"\n  inhibit_apps [\n    \"mpv\"\n    \"vlc\"\n    r\"firefox.*\"\n  ]\n\n  unknown_thing \"keep me\"\n\n  mystery:\n    alpha 1\n    beta \"two\"\n  end\n\n  startup:\n    timeout 0\n    command \"notify-send hi\"\n  end\n\n  lock_screen:\n    timeout 300\n    command \"hyprlock\"\n    notification \"Locking\"\n    notify_seconds_before 10\n  end\n\n  ac:\n    suspend:\n      timeout 300\n      command \"systemctl suspend\"\n    end\n  end\nend\n\ngaming:\n  mode \"overlay\"\n  monitor_games true\n  game_blacklist [ r\"steam.*\" ]\n  suspend:\n    timeout 600\n    command \"systemctl suspend\"\n  end\nend\n";

fn sample_config() -> StasisConfig {
    StasisConfig::parse(SAMPLE).expect("parse Stasis")
}

#[test]
fn reads_the_managed_scalars() {
    let config = sample_config();
    let defaults = &config.values().default;

    assert_eq!(defaults.enable_loginctl_integration, Some(false));
    assert_eq!(defaults.enable_dbus_inhibit, Some(true));
    assert_eq!(defaults.monitor_gamepad, Some(true));
    assert_eq!(defaults.debounce_seconds, Some(5));
    assert_eq!(defaults.lid_close_action.as_deref(), Some("hyprlock"));
    assert_eq!(defaults.monitor_games, None);
}

#[test]
fn reads_lists_actions_chassis_and_profiles() {
    let config = sample_config();
    let defaults = &config.values().default;
    assert_eq!(
        defaults.inhibit_apps,
        Some(vec![
            StasisPattern::Literal("mpv".to_owned()),
            StasisPattern::Literal("vlc".to_owned()),
            StasisPattern::Regex("firefox.*".to_owned()),
        ])
    );
    assert_eq!(defaults.actions.len(), 2);
    assert_eq!(defaults.actions[0].name, "startup");
    assert_eq!(defaults.actions[0].timeout, Some(0));
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some("notify-send hi")
    );
    assert_eq!(defaults.actions[1].name, "lock_screen");
    assert_eq!(defaults.actions[1].notification.as_deref(), Some("Locking"));
    assert_eq!(defaults.actions[1].notify_seconds_before, Some(10));
    let ac = defaults.ac.as_ref().expect("ac container");
    assert_eq!(ac.len(), 1);
    assert_eq!(ac[0].name, "suspend");
    assert_eq!(ac[0].timeout, Some(300));
    let gaming = config
        .values()
        .profiles
        .get("gaming")
        .expect("gaming profile");
    assert_eq!(gaming.mode.as_deref(), Some("overlay"));
    assert_eq!(gaming.values.monitor_games, Some(true));
    assert_eq!(gaming.values.actions.len(), 1);
}

#[test]
fn apply_changes_only_the_touched_keys() {
    let config = sample_config();
    let mut values = config.values().clone();
    values.default.enable_dbus_inhibit = Some(false);
    values.default.debounce_seconds = Some(10);
    values.default.monitor_games = Some(true);

    let rendered = apply(&config, &values).expect("apply Stasis");

    assert!(rendered.contains("# keep this comment"));
    assert!(rendered.contains("startup:"));
    assert!(rendered.contains("enable_dbus_inhibit false"));
    assert!(rendered.contains("debounce_seconds 10"));
    assert!(rendered.contains("monitor_games true"));
    assert!(rendered.contains("alpha 1"));
    assert!(rendered.contains("mystery:"));
    let reparsed = StasisConfig::parse(rendered).expect("reparse Stasis");
    let defaults = &reparsed.values().default;
    assert_eq!(defaults.enable_dbus_inhibit, Some(false));
    assert_eq!(defaults.debounce_seconds, Some(10));
    assert_eq!(defaults.monitor_games, Some(true));
}

#[test]
fn unchanged_apply_is_byte_identical() {
    let config = sample_config();
    let values = config.values().clone();
    assert_eq!(apply(&config, &values).expect("apply Stasis"), SAMPLE);
}

#[test]
fn list_items_add_update_delete_and_move_line_preserving() {
    let config = sample_config();
    let mut values = config.values().clone();
    let list = values.default.inhibit_apps.as_mut().expect("list");
    list.push(StasisPattern::Literal("zoom".to_owned()));
    list.swap(0, 2);
    list.remove(1);
    values.default.game_blacklist = Some(vec![StasisPattern::Literal("chess".to_owned())]);

    let rendered = apply(&config, &values).expect("apply lists");

    assert!(rendered.contains("inhibit_apps ["));
    assert!(rendered.contains("\"zoom\""));
    assert!(!rendered.contains("\"vlc\""));
    assert!(rendered.contains("game_blacklist [ \"chess\" ]"));
    assert!(rendered.contains("# keep this comment"));
    assert!(rendered.contains("unknown_thing \"keep me\""));
    let reparsed = StasisConfig::parse(rendered).expect("reparse");
    let defaults = &reparsed.values().default;
    assert_eq!(
        defaults.inhibit_apps,
        Some(vec![
            StasisPattern::Regex("firefox.*".to_owned()),
            StasisPattern::Literal("mpv".to_owned()),
            StasisPattern::Literal("zoom".to_owned()),
        ])
    );
    assert_eq!(
        defaults.game_blacklist,
        Some(vec![StasisPattern::Literal("chess".to_owned())])
    );
    let mut cleared = values.clone();
    cleared.default.inhibit_apps = None;
    let rendered = apply(&config, &cleared).expect("remove list");
    assert!(!rendered.contains("inhibit_apps"));
}

#[test]
fn action_block_fields_add_update_delete() {
    let config = sample_config();
    let mut values = config.values().clone();
    let startup = &mut values.default.actions[0];
    startup.timeout = Some(5);
    startup.command = Some("notify-send changed".to_owned());
    startup.notification = Some("Started".to_owned());
    startup.notify_seconds_before = Some(2);
    values.default.actions[1].notification = None;
    values
        .default
        .actions
        .retain(|action| action.name != "lock_screen");
    values.default.actions.push(StasisAction {
        name: "early_dpms".to_owned(),
        timeout: Some(120),
        command: Some("hyprctl dispatch dpms off".to_owned()),
        resume_command: Some("hyprctl dispatch dpms on".to_owned()),
        ..StasisAction::default()
    });

    let rendered = apply(&config, &values).expect("apply actions");

    assert!(rendered.contains("startup:"));
    assert!(rendered.contains("timeout 5"));
    assert!(rendered.contains("command \"notify-send changed\""));
    assert!(rendered.contains("notification \"Started\""));
    assert!(rendered.contains("notify_seconds_before 2"));
    assert!(!rendered.contains("lock_screen:"));
    assert!(rendered.contains("early_dpms:"));
    let reparsed = StasisConfig::parse(&rendered).expect("reparse");
    let actions = &reparsed.values().default.actions;
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].notification.as_deref(), Some("Started"));
    assert_eq!(actions[1].name, "early_dpms");
    assert!(rendered.contains("mystery:"));
}

#[test]
fn chassis_and_profiles_round_trip_and_render() {
    let config = sample_config();
    let mut values = config.values().clone();
    let ac = values.default.ac.as_mut().expect("ac");
    ac[0].timeout = Some(600);
    values.default.battery = Some(vec![StasisAction {
        name: "suspend".to_owned(),
        timeout: Some(120),
        command: Some("systemctl suspend".to_owned()),
        ..StasisAction::default()
    }]);
    let gaming = values.profiles.get_mut("gaming").expect("profile");
    gaming.mode = Some("fresh".to_owned());
    gaming.values.monitor_games = Some(false);
    values.profiles.insert(
        "work".to_owned(),
        StasisProfile {
            mode: Some("overlay".to_owned()),
            values: desktop_settings_model::stasis::StasisDefaults {
                debounce_seconds: Some(30),
                ..Default::default()
            },
        },
    );

    let rendered = apply(&config, &values).expect("apply chassis/profiles");

    assert!(rendered.contains("timeout 600"));
    assert!(rendered.contains("battery:"));
    assert!(rendered.contains("mode \"fresh\""));
    assert!(rendered.contains("work:"));
    assert!(rendered.contains("debounce_seconds 30"));
    let reparsed = StasisConfig::parse(&rendered).expect("reparse");
    assert_eq!(
        reparsed.values().default.ac.as_ref().unwrap()[0].timeout,
        Some(600)
    );
    assert_eq!(reparsed.values().default.battery.as_ref().unwrap().len(), 1);
    assert_eq!(
        reparsed
            .values()
            .profiles
            .get("work")
            .unwrap()
            .values
            .debounce_seconds,
        Some(30)
    );
    assert_eq!(
        reparsed
            .values()
            .profiles
            .get("gaming")
            .unwrap()
            .mode
            .as_deref(),
        Some("fresh")
    );
    let mut removed = values.clone();
    removed.profiles.remove("work");
    removed.default.battery = None;
    let rendered = apply(&config, &removed).expect("remove chassis/profile");
    assert!(!rendered.contains("work:"));
    assert!(!rendered.contains("battery:"));
}

#[test]
fn action_field_removal_and_multiple_chassis_actions_render() {
    let source = "default:\n  startup:\n    timeout 0 # keep inline comment\n    command \"old\"\n    notification_icon \"icon\"\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse");
    let mut values = config.values().clone();
    values.default.actions[0].command = None;
    values.default.actions[0].timeout = Some(5);
    values.default.actions[0].notification = Some("ready".to_owned());
    values.default.battery = Some(vec![
        StasisAction {
            name: "dpms".to_owned(),
            timeout: Some(30),
            command: Some("dpms off".to_owned()),
            ..StasisAction::default()
        },
        StasisAction {
            name: "suspend".to_owned(),
            timeout: Some(120),
            command: Some("systemctl suspend".to_owned()),
            ..StasisAction::default()
        },
    ]);
    let rendered = apply(&config, &values).expect("apply");
    assert!(rendered.contains("timeout 5 # keep inline comment"));
    assert!(!rendered.contains("command \"old\""));
    assert!(rendered.contains("notification \"ready\""));
    assert!(rendered.contains("notification_icon \"icon\""));
    let reparsed = StasisConfig::parse(&rendered).expect("reparse");
    let battery = reparsed.values().default.battery.as_ref().expect("battery");
    assert_eq!(battery.len(), 2);
    assert_eq!(battery[0].name, "dpms");
    assert_eq!(battery[1].name, "suspend");
}

#[test]
fn clearing_a_command_removes_the_line() {
    let config = StasisConfig::parse("default:\n  lid_close_action \"hyprlock\"\n").expect("parse");
    let mut values = config.values().clone();
    values.default.lid_close_action = None;

    let rendered = apply(&config, &values).expect("apply Stasis");

    assert!(!rendered.contains("lid_close_action"));
}

#[test]
fn a_missing_default_block_is_an_error() {
    let error = StasisConfig::parse("startup:\nend\n").expect_err("missing default");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn rejects_malformed_managed_structures() {
    for source in [
        "default:\n  monitor_games yes\n",
        "default:\n  debounce_seconds many\n",
        "default:\n  inhibit_apps \"mpv\"\n",
        "default:\n  inhibit_apps [ \"mpv\" 42 ]\n",
        "default:\n  inhibit_apps [\n    \"mpv\"\n",
        "default:\n  startup:\n    timeout 0\n   command \"bad\"\n  end\nend\n",
        "default:\n  startup:\n    timeout 0\n  timeout 5\nend\n",
        "default:\n  startup:\n    command 123\n  end\nend\n",
        "default:\n  startup:\n    timeout \"ten\"\n  end\nend\n",
        "default:\n  mode \"overlay\"\nend\n",
        "gaming:\n  mode \"sometimes\"\nend\n",
        "default:\n  monitor_games true\n  monitor_games false\nend\n",
        "default:\n  timeout 0\nend\n",
    ] {
        assert!(
            StasisConfig::parse(source).is_err(),
            "expected invalid: {source:?}"
        );
    }
}

#[test]
fn unknown_blocks_and_top_level_metadata_survive() {
    let source = "@author \"x\"\n\ndefault:\n  custom_block:\n    whatever [\n      \"a\"\n    ]\n  end\n  monitor_games true\nend\n\nextra_metadata \"value\"\n";
    let config = StasisConfig::parse(source).expect("parse unknown");
    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    let rendered = apply(&config, &values).expect("apply");
    assert!(rendered.contains("custom_block:"));
    assert!(rendered.contains("whatever ["));
    assert!(rendered.contains("extra_metadata \"value\""));
    assert!(rendered.contains("@author \"x\""));
    assert!(rendered.contains("monitor_games false"));
}

#[test]
fn mode_only_profile_is_managed_and_reloads() {
    let source = "default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n";
    let config = StasisConfig::parse(source).expect("parse mode-only profile");
    let gaming = config
        .values()
        .profiles
        .get("gaming")
        .expect("mode-only profile retained");
    assert_eq!(gaming.mode.as_deref(), Some("overlay"));
    assert_eq!(
        gaming.values,
        desktop_settings_model::stasis::StasisDefaults::default()
    );
    assert_eq!(
        apply(&config, config.values()).expect("unchanged apply"),
        source
    );

    let mut values = config.values().clone();
    values.profiles.get_mut("gaming").expect("profile").mode = Some("fresh".to_owned());
    let rendered = apply(&config, &values).expect("render mode-only profile");
    assert!(rendered.contains("gaming:"));
    assert!(rendered.contains("mode \"fresh\""));
    let reparsed = StasisConfig::parse(&rendered).expect("reload mode-only profile");
    assert_eq!(
        reparsed
            .values()
            .profiles
            .get("gaming")
            .unwrap()
            .mode
            .as_deref(),
        Some("fresh")
    );
}

#[test]
fn profile_rename_preserves_header_body_comments_and_unknowns() {
    let source = "default:\n  monitor_games true\nend\n\ngaming:\n  # keep profile comment\n  mode \"overlay\"\n  unknown_key \"keep me\"\n  mystery:\n    alpha 1\n  end\n  monitor_games true\nend\n\nwork:\n  mode \"fresh\"\nend\n";
    let config = StasisConfig::parse(source).expect("parse rename source");
    let mut values = config.values().clone();
    let profile = values.profiles.remove("gaming").expect("gaming profile");
    values.profiles.insert("travel".to_owned(), profile);

    let rendered = apply(&config, &values).expect("rename profile");
    assert!(rendered.contains("travel:"));
    assert!(!rendered.contains("gaming:"));
    assert_eq!(rendered.matches("travel:").count(), 1);
    assert!(rendered.contains("# keep profile comment"));
    assert!(rendered.contains("unknown_key \"keep me\""));
    assert!(rendered.contains("mystery:"));
    assert!(rendered.contains("alpha 1"));
    let reparsed = StasisConfig::parse(&rendered).expect("reparse renamed profile");
    let travel = reparsed
        .values()
        .profiles
        .get("travel")
        .expect("renamed profile");
    assert_eq!(travel.mode.as_deref(), Some("overlay"));
    assert_eq!(travel.values.monitor_games, Some(true));
    assert!(reparsed.values().profiles.contains_key("work"));
}

#[test]
fn profile_delete_and_unrelated_add_replaces_without_carrying_unknowns() {
    let source = "default:\n  monitor_games true\nend\n\ngaming:\n  # keep gaming comment\n  mode \"overlay\"\n  unknown_key \"keep me\"\n  mystery:\n    alpha 1\n  end\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse delete/add source");
    let mut values = config.values().clone();
    values.profiles.remove("gaming");
    values.profiles.insert(
        "work".to_owned(),
        StasisProfile {
            mode: Some("fresh".to_owned()),
            values: StasisDefaults {
                monitor_games: Some(false),
                ..StasisDefaults::default()
            },
        },
    );

    let rendered = apply(&config, &values).expect("delete and add profiles");

    assert!(rendered.contains("work:"));
    assert!(rendered.contains("mode \"fresh\""));
    assert!(rendered.contains("monitor_games false"));
    assert!(!rendered.contains("gaming:"));
    assert!(!rendered.contains("keep gaming comment"));
    assert!(!rendered.contains("unknown_key \"keep me\""));
    assert!(!rendered.contains("mystery:"));
    assert!(!rendered.contains("alpha 1"));
    let reparsed = StasisConfig::parse(&rendered).expect("reparse delete/add");
    assert!(!reparsed.values().profiles.contains_key("gaming"));
    assert_eq!(
        reparsed
            .values()
            .profiles
            .get("work")
            .expect("new work profile")
            .values
            .monitor_games,
        Some(false)
    );
}

#[test]
fn profile_rename_with_body_edit_does_not_carry_unknowns() {
    let source = "default:\n  monitor_games true\nend\n\ngaming:\n  # keep gaming comment\n  unknown_key \"keep me\"\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse rename/edit source");
    let mut values = config.values().clone();
    let mut profile = values.profiles.remove("gaming").expect("gaming profile");
    profile.values.debounce_seconds = Some(20);
    values.profiles.insert("desk".to_owned(), profile);

    let rendered = apply(&config, &values).expect("rename with edit");

    assert!(rendered.contains("desk:"));
    assert!(rendered.contains("debounce_seconds 20"));
    assert!(!rendered.contains("gaming:"));
    assert!(!rendered.contains("keep gaming comment"));
    assert!(!rendered.contains("unknown_key \"keep me\""));
}

#[test]
fn apply_preserves_crlf_line_endings() {
    let source = "default:\r\n  # keep comment\r\n  monitor_games true\r\nend\r\n\r\ngaming:\r\n  mode \"overlay\"\r\nend\r\n";
    let config = StasisConfig::parse(source).expect("parse CRLF Stasis");
    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    values
        .profiles
        .get_mut("gaming")
        .expect("gaming profile")
        .mode = Some("fresh".to_owned());

    let rendered = apply(&config, &values).expect("apply CRLF Stasis");

    let expected = source
        .replace("monitor_games true", "monitor_games false")
        .replace("mode \"overlay\"", "mode \"fresh\"");
    assert_eq!(rendered, expected);
    assert!(rendered.lines().all(|line| !line.ends_with('\r')));

    let mut added = config.values().clone();
    added.profiles.insert(
        "work".to_owned(),
        StasisProfile {
            mode: Some("fresh".to_owned()),
            values: StasisDefaults::default(),
        },
    );
    let rendered = apply(&config, &added).expect("insert CRLF profile");
    let expected = format!("{source}\r\nwork:\r\n  mode \"fresh\"\r\nend\r\n");
    assert_eq!(rendered, expected);
}

#[test]
fn quoted_values_escape_controls_and_round_trip_without_injection() {
    let source = "default:\n  pre_suspend_command \"old\"\n  game_blacklist [ \"seed\" ]\nend\n";
    let config = StasisConfig::parse(source).expect("parse string source");
    let mut values = config.values().clone();
    let tricky = "quote \" slash \\ newline \n tab \t cr \r";
    values.default.pre_suspend_command = Some(tricky.to_owned());
    values.default.game_blacklist = Some(vec![
        StasisPattern::Literal("a\"b\\c\nd\te".to_owned()),
        StasisPattern::Regex(r"^firefox\d+$".to_owned()),
    ]);
    values.default.actions.push(StasisAction {
        name: "early_dpms".to_owned(),
        command: Some("echo hi\n  monitor_games true".to_owned()),
        ..StasisAction::default()
    });

    let rendered = apply(&config, &values).expect("apply quoted values");

    assert!(
        rendered.contains(r#"pre_suspend_command "quote \" slash \\ newline \n tab \t cr \r""#),
        "{rendered}"
    );
    assert!(
        rendered.contains(r#"command "echo hi\n  monitor_games true""#),
        "{rendered}"
    );
    assert!(rendered.contains(r"^firefox\d+$"), "{rendered}");
    assert!(!rendered.contains('\r'), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse quoted values");
    assert_eq!(
        reparsed.values().default.pre_suspend_command.as_deref(),
        Some(tricky)
    );
    assert_eq!(
        reparsed.values().default.game_blacklist,
        values.default.game_blacklist
    );
    assert_eq!(reparsed.values().default.monitor_games, None);
    let action = reparsed
        .values()
        .default
        .actions
        .iter()
        .find(|action| action.name == "early_dpms")
        .expect("inserted action");
    assert_eq!(
        action.command.as_deref(),
        Some("echo hi\n  monitor_games true")
    );
}

#[test]
fn disallowed_controls_and_line_separators_are_rejected() {
    let source = "default:\n  game_blacklist [ ]\nend\n";
    let config = StasisConfig::parse(source).expect("parse control source");
    let base = config.values().clone();
    for bad in controls::DISALLOWED {
        let mut scalar = base.clone();
        scalar.default.pre_suspend_command = Some(bad.to_owned());
        let error = apply(&config, &scalar).expect_err("control scalar must be rejected");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");

        let mut literal = base.clone();
        literal.default.game_blacklist = Some(vec![StasisPattern::Literal(bad.to_owned())]);
        let error = apply(&config, &literal).expect_err("control literal must be rejected");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");

        let mut regex = base.clone();
        regex.default.game_blacklist = Some(vec![StasisPattern::Regex(bad.to_owned())]);
        let error = apply(&config, &regex).expect_err("control regex must be rejected");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
    let mut regex_newline = base.clone();
    regex_newline.default.game_blacklist = Some(vec![StasisPattern::Regex("a\nb".to_owned())]);
    assert!(apply(&config, &regex_newline).is_err());
}

#[test]
fn regex_quote_is_rejected_and_backslash_round_trips() {
    let source = "default:\n  game_blacklist [ r\"steam.*\" ]\nend\n";
    let config = StasisConfig::parse(source).expect("parse regex source");
    let mut values = config.values().clone();
    values.default.game_blacklist = Some(vec![StasisPattern::Regex(r"a\b\\c".to_owned())]);
    let rendered = apply(&config, &values).expect("apply backslash regex");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse backslash regex");
    assert_eq!(
        reparsed.values().default.game_blacklist,
        Some(vec![StasisPattern::Regex(r"a\b\\c".to_owned())])
    );

    let mut quoted = config.values().clone();
    quoted.default.game_blacklist = Some(vec![StasisPattern::Regex("a\"b".to_owned())]);
    let error = apply(&config, &quoted).expect_err("quote regex must be rejected");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("double quote"), "{error}");

    let error = StasisConfig::parse("default:\n  game_blacklist [ /a\"b/ ]\nend\n")
        .expect_err("parsed quote regex must be rejected");
    assert!(error.to_string().contains("double quote"), "{error}");
}

#[test]
fn profile_add_and_rename_reject_unknown_top_level_block_collisions() {
    let source = "default:\n  monitor_games true\nend\n\nextra:\n  alpha 1\nend\n";
    let config = StasisConfig::parse(source).expect("parse collision source");
    let mut values = config.values().clone();
    values.profiles.insert(
        "extra".to_owned(),
        StasisProfile {
            mode: Some("overlay".to_owned()),
            values: desktop_settings_model::stasis::StasisDefaults::default(),
        },
    );
    let error = apply(&config, &values).expect_err("collision must fail");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("extra"));

    let source = "default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n\nextra:\n  alpha 1\nend\n";
    let config = StasisConfig::parse(source).expect("parse rename collision source");
    let mut values = config.values().clone();
    let profile = values.profiles.remove("gaming").expect("gaming profile");
    values.profiles.insert("extra".to_owned(), profile);
    let error = apply(&config, &values).expect_err("rename collision must fail");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("extra"));
}

#[test]
fn profile_names_use_the_shared_validator() {
    assert!(desktop_settings_model::stasis::valid_profile_name("gaming"));
    assert!(desktop_settings_model::stasis::valid_profile_name(
        "work-2_x"
    ));
    assert!(!desktop_settings_model::stasis::valid_profile_name(""));
    assert!(!desktop_settings_model::stasis::valid_profile_name(
        "default"
    ));
    assert!(!desktop_settings_model::stasis::valid_profile_name(
        "bad name"
    ));
    for reserved in ["ac", "battery", "end", "bad:name", "bad\nname"] {
        assert!(
            !desktop_settings_model::stasis::valid_profile_name(reserved),
            "{reserved:?} must be reserved"
        );
        assert!(
            !desktop_settings_model::stasis::valid_action_name(reserved),
            "{reserved:?} must be reserved"
        );
    }

    let config = StasisConfig::parse("default:\nend\n").expect("parse");
    let mut values = config.values().clone();
    values.profiles.insert(
        "bad name".to_owned(),
        StasisProfile {
            mode: Some("overlay".to_owned()),
            values: Default::default(),
        },
    );
    assert!(apply(&config, &values).is_err());
}

#[test]
fn apply_rejects_reserved_duplicate_and_fieldless_actions_and_empty_profiles() {
    let source = "default:\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse base");
    for bad_name in ["ac", "battery", "end", "bad:name", "bad\nname"] {
        let mut values = config.values().clone();
        values.default.actions.push(StasisAction {
            name: bad_name.to_owned(),
            timeout: Some(1),
            ..StasisAction::default()
        });
        let error = apply(&config, &values).expect_err("reserved or unsafe action name");
        assert!(matches!(error, Error::Invalid(_)), "{bad_name:?}: {error}");
    }

    let mut duplicate = config.values().clone();
    duplicate.default.actions = vec![
        StasisAction {
            name: "startup".to_owned(),
            timeout: Some(1),
            ..StasisAction::default()
        },
        StasisAction {
            name: "startup".to_owned(),
            timeout: Some(2),
            ..StasisAction::default()
        },
    ];
    assert!(apply(&config, &duplicate).is_err());

    let mut fieldless = config.values().clone();
    fieldless.default.actions.push(StasisAction {
        name: "custom".to_owned(),
        ..StasisAction::default()
    });
    let error = apply(&config, &fieldless).expect_err("fieldless custom action must fail");
    assert!(
        error.to_string().contains("needs at least one field"),
        "{error}"
    );

    for (name, values) in [
        (
            "empty profile",
            StasisValues {
                default: config.values().default.clone(),
                profiles: BTreeMap::from([(
                    "ghost".to_owned(),
                    StasisProfile {
                        mode: None,
                        values: StasisDefaults::default(),
                    },
                )]),
            },
        ),
        (
            "reserved profile",
            StasisValues {
                default: config.values().default.clone(),
                profiles: BTreeMap::from([(
                    "ac".to_owned(),
                    StasisProfile {
                        mode: Some("overlay".to_owned()),
                        values: StasisDefaults::default(),
                    },
                )]),
            },
        ),
    ] {
        let error = apply(&config, &values).expect_err(name);
        assert!(matches!(error, Error::Invalid(_)), "{name}: {error}");
    }
}

#[test]
fn regex_trailing_backslash_is_rejected_and_render_round_trips() {
    let source = "default:\n  game_blacklist [ r\"steam.*\" ]\nend\n";
    let config = StasisConfig::parse(source).expect("parse regex base");
    for bad in [r"abc\", r"a\b\\"] {
        let mut values = config.values().clone();
        values.default.game_blacklist = Some(vec![StasisPattern::Regex(bad.to_owned())]);
        let error = apply(&config, &values).expect_err("trailing backslash regex must fail");
        assert!(error.to_string().contains("backslash"), "{bad:?}: {error}");
    }
    let error = StasisConfig::parse("default:\n  game_blacklist [ r\"abc\\\" ]\nend\n")
        .expect_err("parsing a trailing-backslash regex must fail");
    assert!(matches!(error, Error::Invalid(_)));

    let mut valid = config.values().clone();
    valid.default.game_blacklist = Some(vec![StasisPattern::Regex(r"a\b\\c".to_owned())]);
    let rendered = apply(&config, &valid).expect("render regex");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse regex");
    assert_eq!(
        reparsed.values().default.game_blacklist,
        valid.default.game_blacklist
    );
}
