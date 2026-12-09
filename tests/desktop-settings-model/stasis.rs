//! Stasis RUNE managed-subset round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::stasis::{StasisConfig, apply::apply};

const SAMPLE: &str = "@author \"Test\"\n\ndefault:\n  # keep this comment\n  enable_loginctl_integration false\n  enable_dbus_inhibit true\n  monitor_gamepad true\n  debounce_seconds 5\n  lid_close_action \"hyprlock\"\n\n  startup:\n    timeout 0\n    command \"notify-send hi\"\n  end\n\n  dpms:\n    timeout 60\n    command \"hyprctl dispatch dpms off\"\n  end\nend\n";

#[test]
fn reads_the_managed_scalars() {
    let config = StasisConfig::parse(SAMPLE).expect("parse Stasis");
    let defaults = &config.values().default;

    assert_eq!(defaults.enable_loginctl_integration, Some(false));
    assert_eq!(defaults.enable_dbus_inhibit, Some(true));
    assert_eq!(defaults.monitor_gamepad, Some(true));
    assert_eq!(defaults.debounce_seconds, Some(5));
    assert_eq!(defaults.lid_close_action.as_deref(), Some("hyprlock"));
    assert_eq!(defaults.monitor_games, None);
}

#[test]
fn apply_changes_only_the_touched_keys() {
    let config = StasisConfig::parse(SAMPLE).expect("parse Stasis");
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
    let reparsed = StasisConfig::parse(rendered).expect("reparse Stasis");
    let defaults = &reparsed.values().default;
    assert_eq!(defaults.enable_dbus_inhibit, Some(false));
    assert_eq!(defaults.debounce_seconds, Some(10));
    assert_eq!(defaults.monitor_games, Some(true));
}

#[test]
fn clearing_a_command_removes_the_line() {
    let config = StasisConfig::parse(SAMPLE).expect("parse Stasis");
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
