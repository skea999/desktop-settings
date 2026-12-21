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
    for reserved in ["ac", "battery", "end", "default", "bad:name", "bad\nname"] {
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
    for bad_name in ["ac", "battery", "end", "default", "bad:name", "bad\nname"] {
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

#[test]
fn renaming_first_action_keeps_order_and_inline_comments() {
    let source = "default: # keep default header\n  startup: # keep first action\n    timeout 0 # keep timeout\n    command \"old\"\n  end # keep first end\n  lock_screen:\n    timeout 300\n    command \"lock\"\n  end\nend # keep default end\n";
    let config = StasisConfig::parse(source).expect("parse commented actions");
    let mut values = config.values().clone();
    values.default.actions[0].name = "early_dpms".to_owned();
    values.default.actions[0].command = Some("new".to_owned());

    let rendered = apply(&config, &values).expect("rename first action");

    assert!(
        rendered.contains("early_dpms: # keep first action"),
        "{rendered}"
    );
    assert!(rendered.contains("end # keep first end"), "{rendered}");
    assert!(rendered.contains("command \"new\""), "{rendered}");
    let early = rendered.find("early_dpms:").expect("renamed action");
    let lock = rendered.find("lock_screen:").expect("second action");
    assert!(
        early < lock,
        "renamed action moved after sibling: {rendered}"
    );
    let reparsed = StasisConfig::parse(&rendered).expect("reparse renamed action");
    let actions = &reparsed.values().default.actions;
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].name, "early_dpms");
    assert_eq!(actions[0].command.as_deref(), Some("new"));
    assert_eq!(actions[1].name, "lock_screen");
}

#[test]
fn profile_rename_preserves_header_and_end_comments() {
    let source = "default: # base\n  monitor_games true\nend # base end\n\ngaming: # profile\n  mode \"overlay\" # mode comment\nend # profile end\n";
    let config = StasisConfig::parse(source).expect("parse commented profile");
    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    let profile = values.profiles.remove("gaming").expect("gaming profile");
    values.profiles.insert("travel".to_owned(), profile);

    let rendered = apply(&config, &values).expect("rename commented profile");

    for marker in [
        "default: # base",
        "end # base end",
        "travel: # profile",
        "mode \"overlay\" # mode comment",
        "end # profile end",
        "monitor_games false",
    ] {
        assert!(rendered.contains(marker), "missing {marker:?}: {rendered}");
    }
    let reparsed = StasisConfig::parse(&rendered).expect("reparse commented profile");
    assert_eq!(
        reparsed
            .values()
            .profiles
            .get("travel")
            .and_then(|profile| profile.mode.as_deref()),
        Some("overlay")
    );
}

#[test]
fn stasis_strings_support_single_quotes_and_stasis_escapes() {
    let source = concat!(
        "default:\n",
        "  pre_suspend_command 'single \\$ \\{ \\} \\' \\q'\n",
        "  lid_close_action \"\\$HOME \\{x\\}\"\n",
        "  game_blacklist [ 'pat\\$' \"\\{re\\}\" ]\n",
        "end\n",
    );
    let config = StasisConfig::parse(source).expect("parse Stasis strings");
    assert_eq!(
        config.values().default.pre_suspend_command.as_deref(),
        Some("single $ { } ' q")
    );
    assert_eq!(
        config.values().default.lid_close_action.as_deref(),
        Some("$HOME {x}")
    );
    assert_eq!(
        config.values().default.game_blacklist,
        Some(vec![
            StasisPattern::Literal("pat$".to_owned()),
            StasisPattern::Literal("{re}".to_owned()),
        ])
    );

    let mut values = config.values().clone();
    values.default.pre_suspend_command = Some("cost $5 {a} 'q'".to_owned());
    values.default.game_blacklist = Some(vec![
        StasisPattern::Literal("lit${\\}".to_owned()),
        StasisPattern::Regex(r"^a\$b$".to_owned()),
    ]);
    let rendered = apply(&config, &values).expect("render Stasis escapes");
    assert!(
        rendered.contains(r#"pre_suspend_command "cost \$5 \{a\} 'q'""#),
        "{rendered}"
    );
    let reparsed = StasisConfig::parse(&rendered).expect("reparse Stasis escapes");
    assert_eq!(reparsed.values(), &values);
}

#[test]
fn top_level_globals_and_env_references_parse_and_round_trip() {
    let source = include_str!("../stasis-validate/fixtures/valid-variables.rune");
    let config = StasisConfig::parse(source).expect("parse variable fixture");
    let actions = &config.values().default.actions;
    assert_eq!(actions.len(), 2);
    assert_eq!(actions[0].timeout, Some(0));
    assert_eq!(actions[0].command.as_deref(), Some("notify-send 'Ready'"));
    assert_eq!(actions[1].timeout, Some(17));
    assert_eq!(
        apply(&config, config.values()).expect("unchanged fixture"),
        source
    );

    let mut values = config.values().clone();
    values.default.monitor_games = Some(true);
    let rendered = apply(&config, &values).expect("apply over globals");
    assert!(
        rendered.contains("notice \"notify-send 'Ready'\""),
        "{rendered}"
    );
    assert!(rendered.contains("delay 17"), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse globals");
    assert_eq!(reparsed.values().default.monitor_games, Some(true));
    assert_eq!(reparsed.values().default.actions[1].timeout, Some(17));
}

#[test]
fn quoted_interpolation_resolves_env_and_rejects_invalid_refs() {
    let unset = "DESKTOP_SETTINGS_STASIS_UNSET_ENV_TEST";
    let home = std::env::var("HOME").unwrap_or_default();
    let source =
        format!("default:\n  lid_close_action \"home=$env.HOME unset=$env.{unset}\"\nend\n");
    let config = StasisConfig::parse(source).expect("parse env interpolation");
    assert_eq!(
        config.values().default.lid_close_action,
        Some(format!("home={home} unset="))
    );

    let bare =
        "stage 12\ndefault:\n  startup:\n    timeout stage\n    command $env.HOME\n  end\nend\n";
    let config = StasisConfig::parse(bare).expect("parse bare env and variable ref");
    let startup = &config.values().default.actions[0];
    assert_eq!(startup.timeout, Some(12));
    assert_eq!(startup.command.as_deref(), Some(home.as_str()));

    for bad in [
        "default:\n  pre_suspend_command \"$missing\"\nend\n",
        "default:\n  startup:\n    timeout $unknown\n  end\nend\n",
        "stage 12\ndefault:\n  startup:\n    timeout $stage\n  end\nend\n",
    ] {
        assert!(
            StasisConfig::parse(bad).is_err(),
            "invalid reference accepted: {bad:?}"
        );
    }
}

#[test]
fn quoted_strings_decode_before_reference_scanning() {
    let os = std::env::consts::OS;
    let source = "delay 17\ndefault:\n  notification_icon \"$sys.o\\s\"\n  lid_close_action \"$runtime.\\x\"\n  pre_suspend_command \"\\$sys.o\\s|\\$delay\"\n  startup:\n    timeout 1\n    command \"$runtime.\\x\"\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse decoded reference strings");
    let defaults = &config.values().default;
    assert_eq!(defaults.notification_icon.as_deref(), Some(os));
    assert_eq!(
        defaults.lid_close_action.as_deref(),
        Some("runtime_placeholder:x")
    );
    assert_eq!(
        defaults.pre_suspend_command.as_deref(),
        Some("$sys.os|$delay")
    );
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some("runtime_placeholder:x")
    );

    let cr = StasisConfig::parse("default:\n  pre_suspend_command \"$\\runtime.x\"\nend\n")
        .expect("parse escaped carriage return before literal dollar");
    assert_eq!(
        cr.values().default.pre_suspend_command.as_deref(),
        Some(concat!("$", "\r", "untime.x"))
    );

    let lone = StasisConfig::parse("default:\n  pre_suspend_command \"bad $\"\nend\n")
        .expect("lone dollar is literal");
    assert_eq!(
        lone.values().default.pre_suspend_command.as_deref(),
        Some("bad $")
    );
    let only = StasisConfig::parse("default:\n  pre_suspend_command \"$\"\nend\n")
        .expect("single dollar is literal");
    assert_eq!(
        only.values().default.pre_suspend_command.as_deref(),
        Some("$")
    );
}

#[test]
fn optional_equals_and_float_u64_values_match_validator() {
    let source = "notice = \"notify-send 'Ready'\"\ndelay=17\ninterval=60.0\ndefault:\n  debounce_seconds = interval\n  startup:\n    timeout=0\n    command = \"$notice\"\n  end\n  suspend:\n    timeout = $var.delay\n    notify_seconds_before = 60.0\n  end\n  dpms:\n    timeout 18446744073709551616.0\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse equals and float u64 values");
    let defaults = &config.values().default;
    assert_eq!(defaults.debounce_seconds, Some(60));
    assert_eq!(defaults.actions[0].timeout, Some(0));
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some("notify-send 'Ready'")
    );
    assert_eq!(defaults.actions[1].timeout, Some(17));
    assert_eq!(defaults.actions[1].notify_seconds_before, Some(60));
    assert_eq!(defaults.actions[2].timeout, Some(u64::MAX));

    let mut values = config.values().clone();
    values.default.monitor_games = Some(true);
    let rendered = apply(&config, &values).expect("apply over equals syntax");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse equals syntax");
    assert_eq!(reparsed.values(), &values);

    for bad in [
        "default:\n  suspend:\n    timeout -1.5\n  end\nend\n",
        "default:\n  suspend:\n    timeout -1\n  end\nend\n",
        "default:\n  suspend:\n    timeout 184467440737095516160\n  end\nend\n",
        "default:\n  suspend:\n    timeout 99999999999999999999999999999999999999999.0\n  end\nend\n",
        "default:\n  suspend:\n    timeout 1.2.3\n  end\nend\n",
        "default:\n  suspend:\n    timeout NaN\n  end\nend\n",
        "default:\n  suspend:\n    timeout inf\n  end\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("invalid u64 accepted");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
    for bad in [
        "default:\n  debounce_seconds -1.5\nend\n",
        "default:\n  debounce_seconds 184467440737095516160\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("invalid unsigned integer accepted");
        assert!(
            error.to_string().contains("unsigned integer"),
            "{bad:?}: {error}"
        );
    }
}

#[test]
fn list_keys_resolve_global_array_references() {
    let source = "apps [\n  \"mpv\"\n  r\"firefox.*\"\n]\nextra [ \"vlc\" ]\ndefault:\n  inhibit_apps apps\n  suspend_inhibit_apps $var.apps\n  media_blacklist $var.apps\n  suspend_inhibit_media extra\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse array references");
    let expected = Some(vec![
        StasisPattern::Literal("mpv".to_owned()),
        StasisPattern::Regex("firefox.*".to_owned()),
    ]);
    let defaults = &config.values().default;
    assert_eq!(defaults.inhibit_apps, expected);
    assert_eq!(defaults.suspend_inhibit_apps, expected);
    assert_eq!(defaults.media_blacklist, expected);
    assert_eq!(
        defaults.suspend_inhibit_media,
        Some(vec![StasisPattern::Literal("vlc".to_owned())])
    );

    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    let rendered = apply(&config, &values).expect("apply over array references");
    assert!(rendered.contains("inhibit_apps apps"), "{rendered}");
    assert!(
        rendered.contains("suspend_inhibit_apps $var.apps"),
        "{rendered}"
    );
    let reparsed = StasisConfig::parse(&rendered).expect("reparse array references");
    assert_eq!(reparsed.values(), &values);
}

#[test]
fn sys_runtime_and_var_namespaces_match_validator() {
    let env_name = "DESKTOP_SETTINGS_STASIS_NAMESPACE_TEST";
    let env_value = std::env::var(env_name).unwrap_or_default();
    let os = std::env::consts::OS;
    let expected_prefix = format!("prefix-{os}");
    let source = format!(
        "delay 17\ncommand_text \"true\"\ndefault:\n  pre_suspend_command \"$env.{env_name}\"\n  notification_icon \"$sys.os\"\n  startup:\n    timeout $var.delay\n    command \"prefix-$sys.os\"\n  end\n  suspend:\n    timeout 1\n    command $var.command_text\n    resume_command $runtime.resume\n  end\n  dpms:\n    timeout 1\n    command \"$runtime.a.b\"\n  end\nend\n"
    );
    let config = StasisConfig::parse(&source).expect("parse namespaces");
    let defaults = &config.values().default;
    assert_eq!(
        defaults.pre_suspend_command.as_deref(),
        Some(env_value.as_str())
    );
    assert_eq!(defaults.notification_icon.as_deref(), Some(os));
    assert_eq!(defaults.actions[0].name, "startup");
    assert_eq!(defaults.actions[0].timeout, Some(17));
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some(expected_prefix.as_str())
    );
    assert_eq!(defaults.actions[1].name, "suspend");
    assert_eq!(defaults.actions[1].command.as_deref(), Some("true"));
    assert_eq!(
        defaults.actions[1].resume_command.as_deref(),
        Some("runtime_placeholder:resume")
    );
    assert_eq!(
        defaults.actions[2].command.as_deref(),
        Some("runtime_placeholder:a.b")
    );

    let mut values = config.values().clone();
    values.default.monitor_games = Some(true);
    let rendered = apply(&config, &values).expect("apply over namespaces");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse namespaces");
    assert_eq!(reparsed.values(), &values);

    let bare = StasisConfig::parse("default:\n  pre_suspend_command $runtime\nend\n")
        .expect("parse bare runtime");
    assert_eq!(
        bare.values().default.pre_suspend_command.as_deref(),
        Some("runtime_placeholder:")
    );
    let bare_quoted = StasisConfig::parse("default:\n  pre_suspend_command \"$runtime\"\nend\n")
        .expect("parse quoted bare runtime");
    assert_eq!(
        bare_quoted.values().default.pre_suspend_command.as_deref(),
        Some("runtime_placeholder:")
    );

    for bad in [
        "default:\n  pre_suspend_command $sys.not_a_sys_key\nend\n",
        "default:\n  pre_suspend_command \"$sys.not_a_sys_key\"\nend\n",
        "default:\n  pre_suspend_command $env.A.B\nend\n",
        "default:\n  pre_suspend_command \"$env.A.B\"\nend\n",
        "default:\n  pre_suspend_command $bogus.value\nend\n",
        "default:\n  startup:\n    timeout 1\n    command \"$env\"\n  end\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("invalid namespace accepted");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
}

#[test]
fn quoted_shell_punctuation_survives_inline_interpolation() {
    let source = "default:\n  pre_suspend_command \"printf '%s' '$UNSET_SHELL_NAME.' '${UNSET_SHELL_NAME}' '$(date)' '$?' '$1' '$$' 'cost $5'\"\nend\n";
    let config = StasisConfig::parse(source).expect("parse shell punctuation");
    assert_eq!(
        config.values().default.pre_suspend_command.as_deref(),
        Some(
            "printf '%s' '$UNSET_SHELL_NAME.' '${UNSET_SHELL_NAME}' '$(date)' '$?' '$1' '$$' 'cost $5'"
        )
    );
}

#[test]
fn doubling_reference_expansion_is_rejected_within_depth_limit() {
    let mut source = String::from("v0 [ \"x\" ]\n");
    for index in 1..=18 {
        let previous = index - 1;
        source.push_str(&format!("v{index} [ $var.v{previous} $var.v{previous} ]\n"));
    }
    source.push_str("default:\n  pre_suspend_command \"x\"\nend\n");
    let error = StasisConfig::parse(source).expect_err("doubling bomb must fail");
    assert!(error.to_string().contains("expansion"), "{error}");
}

#[test]
fn resolved_byte_expansion_budget_matches_validator() {
    let payload = "x".repeat(2048);
    let mut accepted = format!("big \"{payload}\"\ndefault:\n  game_blacklist [");
    for _ in 0..1200 {
        accepted.push_str(" \"$big\"");
    }
    accepted.push_str(" ]\nend\n");
    let config = StasisConfig::parse(accepted).expect("2.46MB expansion is under budget");
    let list = config
        .values()
        .default
        .game_blacklist
        .as_ref()
        .expect("pattern list");
    assert_eq!(list.len(), 1200);
    assert_eq!(list[0], StasisPattern::Literal(payload.clone()));

    let mut rejected = format!("big \"{payload}\"\ndefault:\n  game_blacklist [");
    for _ in 0..2048 {
        rejected.push_str(" \"$big\"");
    }
    rejected.push_str(" ]\nend\n");
    let error = StasisConfig::parse(rejected).expect_err("byte expansion must fail");
    assert!(error.to_string().contains("expansion"), "{error}");
    assert!(error.to_string().contains("bytes"), "{error}");
}

#[test]
fn wide_regex_array_references_share_expansion_budget() {
    let mut source = String::from("wide [ ");
    for _ in 0..4096 {
        source.push_str("r\"\" ");
    }
    source.push_str("]\ndefault:\n  inhibit_apps [");
    for _ in 0..32 {
        source.push_str(" $var.wide");
    }
    source.push_str(" ]\nend\n");
    let error = StasisConfig::parse(source).expect_err("wide regex array must fail");
    assert!(error.to_string().contains("expansion"), "{error}");
    assert!(error.to_string().contains("nodes"), "{error}");
}

#[test]
fn shared_budget_large_global_arrays_validate_once_and_expand_per_use() {
    let mut global = String::from("apps [ ");
    for _ in 0..4096 {
        global.push_str("\"item\" ");
    }
    global.push_str("]\n");

    let mut accepted = global.clone();
    accepted.push_str("default:\n");
    for key in [
        "game_blacklist",
        "extra_games",
        "media_blacklist",
        "inhibit_apps",
        "suspend_inhibit_apps",
        "suspend_inhibit_media",
    ] {
        accepted.push_str(&format!("  {key} apps\n"));
    }
    accepted
        .push_str("work:\n  mode \"overlay\"\n  game_blacklist apps\n  extra_games apps\nend\n");
    let config = StasisConfig::parse(accepted).expect("eight references fit the shared budget");
    assert_eq!(
        config
            .values()
            .default
            .game_blacklist
            .as_ref()
            .map(Vec::len),
        Some(4096)
    );

    let mut rejected = global;
    rejected.push_str("default:\n");
    for key in [
        "game_blacklist",
        "extra_games",
        "media_blacklist",
        "inhibit_apps",
        "suspend_inhibit_apps",
        "suspend_inhibit_media",
    ] {
        rejected.push_str(&format!("  {key} apps\n"));
    }
    for profile in 1..=3 {
        rejected.push_str(&format!(
            "p{profile}:\n  mode \"overlay\"\n  game_blacklist apps\n  extra_games apps\n  media_blacklist apps\n  inhibit_apps apps\n  suspend_inhibit_apps apps\n  suspend_inhibit_media apps\nend\n"
        ));
    }
    let error = StasisConfig::parse(rejected).expect_err("shared expansion must fail");
    assert!(error.to_string().contains("expansion"), "{error}");
}

#[test]
fn invalid_regex_syntax_is_rejected_when_parsed_or_applied() {
    for source in [
        "default:\n  game_blacklist [ r\"(\" ]\nend\n",
        "default:\n  game_blacklist [ /(/ ]\nend\n",
        "bad [ r\"[\" ]\ndefault:\n  game_blacklist bad\nend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("invalid regex must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
        assert!(error.to_string().contains("regex"), "{source:?}: {error}");
    }
    let source = "default:\n  game_blacklist [ r\"steam.*\" ]\nend\n";
    let config = StasisConfig::parse(source).expect("parse valid regex");
    let mut values = config.values().clone();
    values.default.game_blacklist = Some(vec![StasisPattern::Regex("(".to_owned())]);
    let error = apply(&config, &values).expect_err("invalid regex must fail on apply");
    assert!(error.to_string().contains("regex"), "{error}");

    let repeated = "apps [ r\"^firefox$\" r\"^chromium$\" ]\ndefault:\n  game_blacklist apps\n  extra_games apps\nend\n";
    let config = StasisConfig::parse(repeated).expect("cached global regex list");
    assert_eq!(
        config.values().default.game_blacklist,
        Some(vec![
            StasisPattern::Regex("^firefox$".to_owned()),
            StasisPattern::Regex("^chromium$".to_owned()),
        ])
    );
    assert_eq!(
        config.values().default.extra_games,
        config.values().default.game_blacklist
    );
}

#[test]
fn rune_assignments_require_whitespace_or_equals_and_no_tab_indentation() {
    for source in [
        "delay=17\ndefault:\n  debounce_seconds=delay\n  startup:\n    timeout = 0\n    command\t\"ok\"\n  end\nend\n",
        "delay 17\ndefault:\n  debounce_seconds delay\n  startup:\n    timeout 0\n    command \"ok\"\n  end\nend\n",
    ] {
        let config = StasisConfig::parse(source).expect("valid RUNE assignment syntax");
        assert_eq!(config.values().default.debounce_seconds, Some(17));
        assert_eq!(config.values().default.actions[0].timeout, Some(0));
        assert_eq!(
            config.values().default.actions[0].command.as_deref(),
            Some("ok")
        );
    }
    for source in [
        "default:\n  monitor_games: true\nend\n",
        "default:\n  monitor_games : true\nend\n",
        "delay: 17\ndefault:\n  monitor_games true\nend\n",
        "default:\n  startup:\n    timeout: 1\n  end\nend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("colon assignment must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
    }
    for source in [
        "default:\n\tmonitor_games true\nend\n",
        "default:\n  \tmonitor_games true\nend\n",
        "default:\n  monitor_games true\n\tend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("tab indentation must fail");
        assert!(error.to_string().contains("tabs"), "{source:?}: {error}");
    }
}

#[test]
fn multiline_metadata_arrays_are_validated_and_preserved_on_apply() {
    let source = "@tags [\n  \"alpha\"\n  # keep metadata comment\n  \"beta\"\n]\n@author \"Test\"\n\ndefault:\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse multiline metadata");
    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    let rendered = apply(&config, &values).expect("apply over multiline metadata");
    assert!(
        rendered.contains("@tags [\n  \"alpha\"\n  # keep metadata comment\n  \"beta\"\n]"),
        "{rendered}"
    );
    assert!(rendered.contains("monitor_games false"), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse multiline metadata");
    assert_eq!(reparsed.values(), &values);

    let unindented = "@tags [\n\"gamma\"\n]\ndefault:\n  monitor_games true\nend\n";
    StasisConfig::parse(unindented).expect("unindented metadata array continuation");

    for bad in [
        "@tags [\n  \"alpha\"\n",
        "@tags [\n  \"alpha\"\n] extra\ndefault:\n  monitor_games true\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("malformed multiline metadata must fail");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
}

#[test]
fn multiline_array_edits_preserve_array_comments() {
    let source = "default:\n  game_blacklist [ # head keep\n    \"alpha\" # item keep\n    # inner keep\n    \"beta\"\n  ] # close keep\nend\n";
    let config = StasisConfig::parse(source).expect("parse commented multiline array");
    assert_eq!(
        config.values().default.game_blacklist,
        Some(vec![
            StasisPattern::Literal("alpha".to_owned()),
            StasisPattern::Literal("beta".to_owned()),
        ])
    );

    let mut values = config.values().clone();
    values.default.game_blacklist = Some(vec![
        StasisPattern::Regex("gamma".to_owned()),
        StasisPattern::Literal("delta".to_owned()),
    ]);
    let rendered = apply(&config, &values).expect("edit commented multiline array");
    for marker in ["# head keep", "# item keep", "# inner keep", "# close keep"] {
        assert!(rendered.contains(marker), "missing {marker:?}: {rendered}");
    }
    assert!(!rendered.contains("] # close keep]"), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse edited multiline array");
    assert_eq!(
        reparsed.values().default.game_blacklist,
        values.default.game_blacklist
    );

    let mut removed = config.values().clone();
    removed.default.game_blacklist = None;
    let rendered = apply(&config, &removed).expect("remove commented multiline array");
    for marker in ["# head keep", "# item keep", "# inner keep", "# close keep"] {
        assert!(rendered.contains(marker), "missing {marker:?}: {rendered}");
    }
    let reparsed = StasisConfig::parse(&rendered).expect("reparse removed multiline array");
    assert_eq!(reparsed.values().default.game_blacklist, None);
}

#[test]
fn regex_literal_comments_survive_list_edits() {
    let source = "default:\n  game_blacklist [ /don't#x/ ] # keep\nend\n";
    let config = StasisConfig::parse(source).expect("parse regex with apostrophe and hash");
    assert_eq!(
        config.values().default.game_blacklist,
        Some(vec![StasisPattern::Regex("don't#x".to_owned())])
    );
    let mut values = config.values().clone();
    values.default.game_blacklist = Some(vec![StasisPattern::Literal("chess".to_owned())]);
    let rendered = apply(&config, &values).expect("edit regex list comment");
    assert!(
        rendered.contains("game_blacklist [ \"chess\" ] # keep"),
        "{rendered}"
    );
    let reparsed = StasisConfig::parse(&rendered).expect("reparse edited regex list");
    assert_eq!(
        reparsed.values().default.game_blacklist,
        values.default.game_blacklist
    );

    let mut removed = config.values().clone();
    removed.default.game_blacklist = None;
    let rendered = apply(&config, &removed).expect("remove regex list comment");
    assert!(!rendered.contains("game_blacklist"), "{rendered}");
    assert!(rendered.contains("# keep"), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse removed regex list");
    assert_eq!(reparsed.values().default.game_blacklist, None);
}

#[test]
fn default_is_rejected_as_an_action_block_name() {
    assert!(!desktop_settings_model::stasis::valid_action_name(
        "default"
    ));
    for source in [
        "default:\n  default:\n    timeout 1\n  end\nend\n",
        "default:\n  monitor_games true\nend\nwork:\n  default:\n    timeout 1\n  end\nend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("default action block must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
    }
    let config = StasisConfig::parse("default:\n  monitor_games true\nend\n").expect("parse");
    let mut values = config.values().clone();
    values.default.actions.push(StasisAction {
        name: "default".to_owned(),
        timeout: Some(1),
        ..StasisAction::default()
    });
    let error = apply(&config, &values).expect_err("default action must fail on apply");
    assert!(matches!(error, Error::Invalid(_)), "{error}");
}

#[test]
fn inline_interpolation_only_resolves_env_and_sys() {
    let home = std::env::var("HOME").unwrap_or_default();
    let os = std::env::consts::OS;
    let source = "base \"value\"\ndefault:\n  pre_suspend_command \"runtime=$runtime.x var=$var.base global=$base env=$env.HOME sys=$sys.os\"\n  lid_close_action \"$base\"\n  notification_icon \"$sys.os\"\n  startup:\n    timeout 1\n    command \"$sys.os $runtime.x\"\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse inline interpolation");
    let defaults = &config.values().default;
    let expected = format!("runtime=$runtime.x var=$var.base global=$base env={home} sys={os}");
    assert_eq!(
        defaults.pre_suspend_command.as_deref(),
        Some(expected.as_str())
    );
    assert_eq!(defaults.lid_close_action.as_deref(), Some("value"));
    assert_eq!(defaults.notification_icon.as_deref(), Some(os));
    let expected_command = format!("{os} $runtime.x");
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some(expected_command.as_str())
    );

    let mut values = config.values().clone();
    values.default.monitor_games = Some(true);
    let rendered = apply(&config, &values).expect("apply inline interpolation");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse inline interpolation");
    assert_eq!(
        reparsed.values().default.pre_suspend_command.as_deref(),
        Some(expected.as_str())
    );
}

#[test]
fn repeated_sys_references_resolve_consistently() {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let source = "default:\n  notification_icon \"$sys.os\"\n  lid_close_action \"$sys.os\"\n  pre_suspend_command \"os=$sys.os arch=$sys.cpu_arch\"\n  startup:\n    timeout 1\n    command \"$sys.os $sys.cpu_arch\"\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse repeated sys references");
    let defaults = &config.values().default;
    assert_eq!(defaults.notification_icon.as_deref(), Some(os));
    assert_eq!(defaults.lid_close_action.as_deref(), Some(os));
    let expected = format!("os={os} arch={arch}");
    assert_eq!(
        defaults.pre_suspend_command.as_deref(),
        Some(expected.as_str())
    );
    let expected_command = format!("{os} {arch}");
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some(expected_command.as_str())
    );
}

#[test]
fn unquoted_dollar_globals_require_valid_namespaces() {
    let source = "stage 12\nlabel \"hi\"\ndefault:\n  startup:\n    timeout stage\n    command \"$label\"\n  end\n  suspend:\n    timeout \"$stage\"\n    command $var.label\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse valid global references");
    let actions = &config.values().default.actions;
    assert_eq!(actions[0].timeout, Some(12));
    assert_eq!(actions[0].command.as_deref(), Some("hi"));
    assert_eq!(actions[1].timeout, Some(12));
    assert_eq!(actions[1].command.as_deref(), Some("hi"));

    for bad in [
        "stage 12\ndefault:\n  startup:\n    timeout $stage\n  end\nend\n",
        "label \"hi\"\ndefault:\n  pre_suspend_command $label\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("unquoted bare global must fail");
        assert!(error.to_string().contains("unknown namespace"), "{error}");
    }
}

#[test]
fn duplicate_and_unreferenced_globals_are_validated_eagerly() {
    for source in [
        "value 1\nVALUE 2\ndefault:\n  monitor_games true\nend\n",
        "foo-bar 1\nfoo_bar 2\ndefault:\n  monitor_games true\nend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("duplicate global must fail");
        assert!(
            error.to_string().contains("duplicate"),
            "{source:?}: {error}"
        );
    }

    for source in [
        "bad $var.missing\ndefault:\n  monitor_games true\nend\n",
        "a $var.b\nb $var.a\ndefault:\n  monitor_games true\nend\n",
        "bad 1.2.3\ndefault:\n  monitor_games true\nend\n",
        "bad unknown_global\ndefault:\n  monitor_games true\nend\n",
        "bad [ \"x\" ] extra\ndefault:\n  monitor_games true\nend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("invalid unreferenced global must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
    }
}

#[test]
fn pattern_arrays_enforce_maximum_length_direct_and_global() {
    let entries = " \"x\"".repeat(4_096);
    let source = format!("default:\n  game_blacklist [{entries} ]\nend\n");
    let config = StasisConfig::parse(&source).expect("4096 direct entries allowed");
    assert_eq!(
        config
            .values()
            .default
            .game_blacklist
            .as_ref()
            .map(Vec::len),
        Some(4_096)
    );

    let too_many = " \"x\"".repeat(4_097);
    let source = format!("default:\n  game_blacklist [{too_many} ]\nend\n");
    let error = StasisConfig::parse(&source).expect_err("4097 direct entries rejected");
    assert!(error.to_string().contains("maximum length 4096"), "{error}");

    let entries = " \"y\"".repeat(4_096);
    let source =
        format!("apps [{entries} ]\ndefault:\n  inhibit_apps apps\n  monitor_games true\nend\n");
    let config = StasisConfig::parse(&source).expect("4096 global entries allowed");
    assert_eq!(
        config.values().default.inhibit_apps.as_ref().map(Vec::len),
        Some(4_096)
    );

    let too_many = " \"y\"".repeat(4_097);
    let source =
        format!("apps [{too_many} ]\ndefault:\n  inhibit_apps apps\n  monitor_games true\nend\n");
    let error = StasisConfig::parse(&source).expect_err("4097 global entries rejected");
    assert!(error.to_string().contains("maximum length 4096"), "{error}");
}

#[test]
fn pattern_lists_accept_string_references_and_reject_non_strings() {
    let source = "base \"mpv\"\nnumber 7\nalias [ \"vlc\" r\"firefox.*\" ]\ndefault:\n  game_blacklist [ base ]\n  media_blacklist [ $var.base ]\n  inhibit_apps [ \"$base\" ]\n  extra_games alias\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse pattern references");
    let mpv = Some(vec![StasisPattern::Literal("mpv".to_owned())]);
    assert_eq!(config.values().default.game_blacklist, mpv);
    assert_eq!(config.values().default.media_blacklist, mpv);
    assert_eq!(config.values().default.inhibit_apps, mpv);
    assert_eq!(
        config.values().default.extra_games,
        Some(vec![
            StasisPattern::Literal("vlc".to_owned()),
            StasisPattern::Regex("firefox.*".to_owned()),
        ])
    );

    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    let rendered = apply(&config, &values).expect("apply pattern references");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse pattern references");
    assert_eq!(reparsed.values(), &values);

    for bad in [
        "number 7\ndefault:\n  game_blacklist [ number ]\nend\n",
        "number 7\ndefault:\n  game_blacklist [ \"$number\" ]\nend\n",
        "alias [ \"vlc\" ]\ndefault:\n  game_blacklist [ alias ]\nend\n",
        "flag true\ndefault:\n  game_blacklist [ flag ]\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("non-string pattern entry must fail");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
}

#[test]
fn child_block_discovery_survives_never_key_arrays() {
    let source = "default:\n  __never__ [ \"keep\" ]\n  startup:\n    timeout 5\n    command \"old\"\n  end\n  lock_screen:\n    timeout 2\n    command \"lock\"\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse __never__ source");
    assert_eq!(config.values().default.actions.len(), 2);
    let mut values = config.values().clone();
    values.default.actions[0].command = Some("new".to_owned());
    let rendered = apply(&config, &values).expect("apply after __never__ array");
    assert!(rendered.contains("__never__ [ \"keep\" ]"), "{rendered}");
    assert!(rendered.contains("command \"new\""), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse __never__ source");
    let startup = reparsed
        .values()
        .default
        .actions
        .iter()
        .find(|action| action.name == "startup")
        .expect("startup action");
    assert_eq!(startup.timeout, Some(5));
    assert_eq!(startup.command.as_deref(), Some("new"));
}

#[test]
fn section_and_action_keys_normalize_and_reject_normalized_duplicates() {
    let source = "default:\n  MONITOR-GAMES true\n  Notify-On-Unpause false\n  startup:\n    Timeout 5\n    NOTIFY-SECONDS-BEFORE 2\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse normalized keys");
    let defaults = &config.values().default;
    assert_eq!(defaults.monitor_games, Some(true));
    assert_eq!(defaults.notify_on_unpause, Some(false));
    assert_eq!(defaults.actions[0].timeout, Some(5));
    assert_eq!(defaults.actions[0].notify_seconds_before, Some(2));

    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    values.default.actions[0].timeout = Some(9);
    let rendered = apply(&config, &values).expect("apply normalized keys");
    assert!(rendered.contains("MONITOR-GAMES false"), "{rendered}");
    assert!(rendered.contains("Timeout 9"), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse normalized keys");
    assert_eq!(reparsed.values(), &values);

    for source in [
        "default:\n  monitor-games true\n  MONITOR_GAMES false\nend\n",
        "default:\n  startup:\n    timeout 1\n    TIMEOUT 2\n  end\nend\n",
        "default:\n  unknown-key 1\n  UNKNOWN_KEY 2\nend\n",
        "monitor-games true\ndefault:\n  monitor_games true\nend\n",
    ] {
        let error = StasisConfig::parse(source).expect_err("normalized duplicate must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
    }
}

#[test]
fn slash_regex_closing_scan_honors_escapes() {
    let source = "default:\n  game_blacklist [ /a\\/b/ ]\nend\n";
    let config = StasisConfig::parse(source).expect("parse escaped slash regex");
    assert_eq!(
        config.values().default.game_blacklist,
        Some(vec![StasisPattern::Regex(r"a\/b".to_owned())])
    );
    let mut values = config.values().clone();
    values.default.game_blacklist = Some(vec![
        StasisPattern::Regex(r"a\/b".to_owned()),
        StasisPattern::Literal("z".to_owned()),
    ]);
    let rendered = apply(&config, &values).expect("apply escaped slash regex");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse escaped slash regex");
    assert_eq!(reparsed.values(), &values);
}

#[test]
fn action_reordering_moves_leading_comments_with_actions() {
    let source = "default:\n  # startup comment\n  startup:\n    timeout 1\n    command \"one\"\n  end\n  # suspend comment\n  suspend:\n    timeout 2\n    command \"two\"\n  end\nend\n";
    let config = StasisConfig::parse(source).expect("parse commented actions");
    let mut values = config.values().clone();
    values.default.actions.reverse();
    let rendered = apply(&config, &values).expect("reorder commented actions");
    let suspend_comment = rendered.find("# suspend comment").expect("suspend comment");
    let suspend_header = rendered.find("suspend:").expect("suspend header");
    let startup_comment = rendered.find("# startup comment").expect("startup comment");
    let startup_header = rendered.find("startup:").expect("startup header");
    assert!(
        suspend_comment < suspend_header
            && suspend_header < startup_comment
            && startup_comment < startup_header,
        "{rendered}"
    );
    let reparsed = StasisConfig::parse(&rendered).expect("reparse reordered actions");
    let names: Vec<&str> = reparsed
        .values()
        .default
        .actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    assert_eq!(names, vec!["suspend", "startup"]);
}

#[test]
fn metadata_is_validated_and_preserved_on_apply() {
    let source = "@author \"Test\"\n@version 2\n@tags [ \"alpha\", \"beta\" ]\n@enabled true\n\ndefault:\n  monitor_games true\nend\n";
    let config = StasisConfig::parse(source).expect("parse metadata");
    let mut values = config.values().clone();
    values.default.monitor_games = Some(false);
    let rendered = apply(&config, &values).expect("apply metadata");
    for line in [
        "@author \"Test\"",
        "@version 2",
        "@tags [ \"alpha\", \"beta\" ]",
        "@enabled true",
    ] {
        assert!(rendered.contains(line), "missing {line:?}: {rendered}");
    }
    assert!(rendered.contains("monitor_games false"), "{rendered}");
    let reparsed = StasisConfig::parse(&rendered).expect("reparse metadata");
    assert_eq!(reparsed.values(), &values);

    for bad in [
        "@\ndefault:\n  monitor_games true\nend\n",
        "@author\ndefault:\n  monitor_games true\nend\n",
        "@bad.name \"x\"\ndefault:\n  monitor_games true\nend\n",
        "@author \"unterminated\ndefault:\n  monitor_games true\nend\n",
        "@author \"x\" extra\ndefault:\n  monitor_games true\nend\n",
        "@author $bogus.value\ndefault:\n  monitor_games true\nend\n",
        "default:\n  @author \"x\"\n  monitor_games true\nend\n",
    ] {
        let error = StasisConfig::parse(bad).expect_err("malformed metadata must fail");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
}
