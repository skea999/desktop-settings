//! GUI state and CLI argument tests. Tests live outside `src/` by policy.

use std::path::PathBuf;

use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_gui::{App, Args, Message, Section};

fn args() -> Args {
    Args {
        ashell_config: None,
        niri_config: None,
        lang: None,
    }
}

fn app_with(detection: Detection) -> App {
    App::for_test(args(), detection)
}

fn ashell_detected() -> Detection {
    Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        niri: None,
    }
}

#[test]
fn selecting_an_unavailable_component_does_nothing() {
    let mut app = app_with(Detection::default());

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn selecting_an_available_component_changes_section() {
    let mut app = app_with(ashell_detected());

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Ashell);
}

#[test]
fn ashell_without_validator_is_hidden() {
    let mut app = app_with(Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: None,
        niri: None,
    });

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn refresh_hides_a_section_that_disappeared() {
    let mut app = app_with(ashell_detected());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(app.section(), Section::Ashell);

    app.set_detection(Detection::default());

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn cli_defaults_have_no_overrides() {
    use clap::Parser;

    let parsed = Args::try_parse_from(["desktop-settings"]).expect("parse defaults");

    assert!(parsed.ashell_config.is_none());
    assert!(parsed.niri_config.is_none());
    assert!(parsed.lang.is_none());
}

#[test]
fn cli_accepts_explicit_paths_and_language() {
    use clap::Parser;

    let parsed = Args::try_parse_from([
        "desktop-settings",
        "--ashell-config",
        "/tmp/ashell.toml",
        "--niri-config",
        "/tmp/niri.kdl",
        "--lang",
        "it-IT",
    ])
    .expect("parse explicit values");

    assert_eq!(
        parsed.ashell_config.as_deref(),
        Some(std::path::Path::new("/tmp/ashell.toml"))
    );
    assert_eq!(
        parsed.niri_config.as_deref(),
        Some(std::path::Path::new("/tmp/niri.kdl"))
    );
    assert_eq!(parsed.lang.as_deref(), Some("it-IT"));
}

#[test]
fn explicit_language_selects_the_catalog() {
    let args = Args {
        ashell_config: None,
        niri_config: None,
        lang: Some("it-IT".to_owned()),
    };

    let app = App::for_test(args, Detection::default());

    assert_eq!(app.locale(), desktop_settings_i18n::Locale::ItIt);
}

#[test]
fn validation_uses_the_detected_validator() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = workspace.join("tests/ashell-validate/fixtures/ashell-full.toml");
    let validator = workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/ashell-validate");
    let mut app = App::for_test(
        Args {
            ashell_config: Some(fixture),
            niri_config: None,
            lang: None,
        },
        Detection {
            ashell: Some(PathBuf::from("/bin/ashell")),
            ashell_validate: Some(validator),
            niri: None,
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::ValidateCurrent);

    let state = app.validation().expect("validation state");
    assert_eq!(state.component, Component::Ashell);
    assert!(state.result.as_ref().is_ok_and(|report| report.is_valid()));
}
