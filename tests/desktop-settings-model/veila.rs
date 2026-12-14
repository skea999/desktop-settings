//! Veila typed model round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::veila::{VeilaConfig, apply::apply};

const SAMPLE: &str = "# keep\ntheme = \"normandy\"\n\n[lock]\nacquire_timeout_seconds = 5\nauto_reload_config = true\nlog_to_file = false\nhide_cursor = true\nscreen_off_seconds = 30\navatar_path = \"/home/alice/avatar.png\"\n\n[idle]\nenabled = true\nlock_after_seconds = 300\nlock_before_sleep = true\n\n[battery]\nenabled = true\nrefresh_seconds = 30\n\n[fingerprint]\nenabled = false\nmax_failed_attempts = 3\n\n[weather]\nenabled = true\nlocation = \"Rome,IT\"\nrefresh_minutes = 30\nunit = \"celsius\"\n\n[background]\nmode = \"gradient\"\n";

#[test]
fn reads_the_managed_subset() {
    let config = VeilaConfig::parse(SAMPLE).expect("parse Veila");
    let values = config.values();

    assert_eq!(values.theme.as_deref(), Some("normandy"));
    let lock = values.lock.as_ref().unwrap();
    assert_eq!(lock.acquire_timeout_seconds, Some(5));
    assert_eq!(lock.hide_cursor, Some(true));
    assert_eq!(lock.screen_off_seconds, Some(30));
    let idle = values.idle.as_ref().unwrap();
    assert_eq!(idle.lock_after_seconds, Some(300));
    assert_eq!(values.battery.as_ref().unwrap().refresh_seconds, Some(30));
    assert_eq!(
        values.fingerprint.as_ref().unwrap().max_failed_attempts,
        Some(3)
    );
    let weather = values.weather.as_ref().unwrap();
    assert_eq!(weather.location.as_deref(), Some("Rome,IT"));
    assert_eq!(weather.unit.as_deref(), Some("celsius"));
}

#[test]
fn apply_preserves_comments_and_unmanaged_groups() {
    let config = VeilaConfig::parse(SAMPLE).expect("parse Veila");
    let mut values = config.values().clone();
    values.theme = Some("catppuccin".to_owned());
    values.idle.as_mut().unwrap().lock_after_seconds = Some(600);

    let rendered = apply(&config, &values).expect("apply Veila");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("[background]"));
    assert!(rendered.contains("mode = \"gradient\""));
    let reparsed = VeilaConfig::parse(rendered).expect("reparse Veila");
    let reparsed = reparsed.values();
    assert_eq!(reparsed.theme.as_deref(), Some("catppuccin"));
    assert_eq!(
        reparsed.idle.as_ref().unwrap().lock_after_seconds,
        Some(600)
    );
}

#[test]
fn clearing_an_optional_value_removes_the_key() {
    let config = VeilaConfig::parse(SAMPLE).expect("parse Veila");
    let mut values = config.values().clone();
    values.lock.as_mut().unwrap().suspend_seconds = None;

    let rendered = apply(&config, &values).expect("apply Veila");

    assert!(!rendered.contains("suspend_seconds"));
}

#[test]
fn invalid_toml_is_an_error() {
    let error = VeilaConfig::parse("[lock\n").expect_err("invalid TOML");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn reads_and_writes_background_and_now_playing() {
    let source = "[background]\nmode = \"gradient\"\nscaling = \"fill\"\nblur_strength = 5\n[background.gradient]\ntop_left = \"#112233\"\nbottom_right = \"#445566\"\n[[background.outputs]]\nname = \"eDP-1\"\npath = \"/wall.png\"\n[now_playing]\ninclude_players = [\"spotify\"]\n";
    let config = VeilaConfig::parse(source).expect("parse veila");
    let values = config.values();
    assert_eq!(
        values.background.as_ref().unwrap().mode.as_deref(),
        Some("gradient")
    );
    assert_eq!(values.background.as_ref().unwrap().outputs.len(), 1);
    assert_eq!(
        values.now_playing.as_ref().unwrap().include_players,
        vec!["spotify"]
    );

    let mut desired = values.clone();
    desired.background.as_mut().unwrap().blur_strength = Some(9);
    let rendered =
        desktop_settings_model::veila::apply::apply(&config, &desired).expect("apply veila");
    let reparsed = VeilaConfig::parse(rendered).expect("reparse");
    assert_eq!(
        reparsed.values().background.as_ref().unwrap().blur_strength,
        Some(9)
    );
}
