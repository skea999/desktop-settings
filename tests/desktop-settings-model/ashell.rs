//! Ashell model reading and lossless apply.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use desktop_settings_model::Error;
use desktop_settings_model::ashell::{
    AshellConfig, AshellValues, CustomButton, Settings, apply::apply,
};

const FULL: &str = include_str!("../ashell-validate/fixtures/ashell-full.toml");

fn parsed() -> AshellConfig {
    AshellConfig::parse(FULL).expect("parse fixture")
}

fn validator() -> PathBuf {
    let executable = std::env::current_exe().expect("test executable path");
    let profile = executable
        .parent()
        .and_then(|path| path.parent())
        .expect("cargo profile directory");
    let candidate = profile.join("ashell-validate");
    assert!(
        candidate.is_file(),
        "ashell-validate binary missing at {}",
        candidate.display()
    );
    candidate
}

#[test]
fn reads_the_full_config() {
    let config = parsed();
    let values = config.values();

    let sections = [
        values.logging.is_some(),
        values.modules.is_some(),
        values.updates.is_some(),
        values.workspaces.is_some(),
        values.window_title.is_some(),
        values.keyboard_layout.is_some(),
        values.keyboard_locks.is_some(),
        values.system_info.is_some(),
        values.notifications.is_some(),
        values.tray.is_some(),
        values.tempo.is_some(),
        values.settings.is_some(),
        values.appearance.is_some(),
        values.media_player.is_some(),
        values.animations.is_some(),
        values.osd.is_some(),
    ];
    assert!(
        sections.iter().all(|present| *present),
        "full fixture must populate every section"
    );
    assert!(
        values
            .custom_modules
            .as_ref()
            .is_some_and(|modules| !modules.is_empty())
    );
    assert_eq!(values.language.as_deref(), Some("en-US"));
    assert_eq!(values.region.as_deref(), Some("it-IT"));
    assert_eq!(values.position.as_deref(), Some("Bottom"));
    assert_eq!(values.layer.as_deref(), Some("Overlay"));
    assert_eq!(values.enable_esc_key, Some(true));
    assert_eq!(
        values
            .logging
            .as_ref()
            .and_then(|value| value.level.as_deref()),
        Some("debug")
    );
    assert_eq!(values.custom_modules.as_ref().map(Vec::len), Some(1));
    assert_eq!(
        values.custom_modules.as_ref().unwrap()[0].kind.as_deref(),
        Some("Text")
    );
    assert_eq!(values.workspaces.as_ref().unwrap().max_workspaces, Some(10));
    assert_eq!(values.system_info.as_ref().unwrap().interval, Some(10));
    assert_eq!(
        values.notifications.as_ref().unwrap().toast_timeout,
        Some(4000)
    );
    assert_eq!(values.settings.as_ref().unwrap().max_volume, Some(150));
    assert_eq!(
        values
            .settings
            .as_ref()
            .unwrap()
            .custom_buttons
            .as_ref()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        values.appearance.as_ref().unwrap().blur.as_deref(),
        Some("always")
    );
    assert_eq!(
        values.media_player.as_ref().unwrap().visualizer_framerate,
        Some(60)
    );
    assert_eq!(values.osd.as_ref().unwrap().timeout, Some(2000));
}

#[test]
fn unchanged_apply_is_byte_identical() {
    let config = parsed();

    let rendered = apply(&config, config.values()).expect("apply unchanged");

    assert_eq!(rendered, FULL);
}

#[test]
fn changing_scalars_preserves_comments_and_unknown_keys() {
    let source = r#"# keep this comment
language = "en-US"
unknown_key = { nested = [1, 2, 3] }

[settings]
max_volume = 100 # inline note
volume_step = 5
"#;
    let config = AshellConfig::parse(source).expect("parse source");
    let mut values = config.values().clone();
    values.language = Some("it-IT".to_owned());
    values.settings = Some(Settings {
        max_volume: Some(150),
        ..values.settings.clone().unwrap_or_default()
    });

    let rendered = apply(&config, &values).expect("apply changes");

    assert!(rendered.contains("# keep this comment"));
    assert!(rendered.contains("unknown_key = { nested = [1, 2, 3] }"));
    assert!(
        rendered.contains("max_volume = 150 # inline note"),
        "rendered:\n{rendered}"
    );
    assert!(rendered.contains("volume_step = 5"));
    let reparsed = AshellConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().language.as_deref(), Some("it-IT"));
    assert_eq!(
        reparsed.values().settings.as_ref().unwrap().max_volume,
        Some(150)
    );
}

#[test]
fn missing_sections_are_inserted() {
    let config = AshellConfig::parse("").expect("parse empty");
    let values = AshellValues {
        language: Some("it-IT".to_owned()),
        settings: Some(Settings {
            max_volume: Some(120),
            ..Settings::default()
        }),
        ..AshellValues::default()
    };

    let rendered = apply(&config, &values).expect("apply into empty");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse inserted config");

    assert_eq!(reparsed.values(), &values);
}

#[test]
fn removed_known_key_is_removed_but_unknown_stays() {
    let source = "language = \"en-US\"\nunknown = 1\n";
    let config = AshellConfig::parse(source).expect("parse source");
    let mut values = config.values().clone();
    values.language = None;

    let rendered = apply(&config, &values).expect("remove language");

    assert!(!rendered.contains("language"));
    assert!(rendered.contains("unknown = 1"));
}

#[test]
fn invalid_toml_is_an_error() {
    let error = AshellConfig::parse("settings = [\n").expect_err("invalid TOML");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn validator_accepts_the_rendered_full_config() {
    let config = parsed();
    let mut values = config.values().clone();
    values.language = Some("it-IT".to_owned());
    let rendered = apply(&config, &values).expect("apply change");

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ashell-sync.toml");
    fs::write(&path, &rendered).expect("write rendered config");
    let output = Command::new(validator())
        .arg(&path)
        .arg("--json")
        .output()
        .expect("run ashell-validate");

    assert!(
        output.status.success(),
        "validator rejected the model output: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("\"valid\": true"),
        "unexpected report: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let reparsed = AshellConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().language.as_deref(), Some("it-IT"));
}
#[test]
fn every_typed_field_survives_serialize_and_apply() {
    let values = parsed().values().clone();
    let serialized = toml::to_string(&values).expect("serialize values");
    let reparsed = AshellConfig::parse(serialized).expect("reparse values");
    assert_eq!(reparsed.values(), &values);

    let empty = AshellConfig::parse("").expect("parse empty");
    let rendered = apply(&empty, &values).expect("apply values into empty");
    let reparsed = AshellConfig::parse(rendered).expect("reparse applied values");
    assert_eq!(reparsed.values(), &values);
}

#[test]
fn custom_buttons_round_trip() {
    let config = AshellConfig::parse("[settings]\n").expect("parse settings");
    let mut values = config.values().clone();
    values.settings = Some(Settings {
        custom_buttons: Some(vec![CustomButton {
            name: Some("Test".to_owned()),
            command: Some("true".to_owned()),
            ..CustomButton::default()
        }]),
        ..Settings::default()
    });

    let serialized = toml::to_string(&values).expect("serialize values");
    let rendered = apply(&config, &values).expect("apply buttons");

    assert!(
        rendered.contains("[[settings.CustomButton]]"),
        "serialized:\n{serialized}\nrendered:\n{rendered}"
    );
    assert!(rendered.contains("name = \"Test\""));
    let reparsed = AshellConfig::parse(&rendered).expect("reparse buttons");
    assert_eq!(
        reparsed
            .values()
            .settings
            .as_ref()
            .unwrap()
            .custom_buttons
            .as_ref()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn custom_module_reorder_updates_array_of_tables_in_place() {
    let source = "# head\n[[CustomModule]]\n# a comment\nname = \"a\"\ncustom = 1\n[[CustomModule]]\n# b comment\nname = \"b\"\n";
    let config = AshellConfig::parse(source).expect("parse modules");
    let mut values = config.values().clone();
    values.custom_modules.as_mut().unwrap().swap(0, 1);
    let rendered = apply(&config, &values).expect("reorder modules");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse");
    let names: Vec<_> = reparsed
        .values()
        .custom_modules
        .as_ref()
        .unwrap()
        .iter()
        .map(|module| module.name.clone())
        .collect();
    assert_eq!(names, vec![Some("b".to_owned()), Some("a".to_owned())]);
    assert!(rendered.contains("# a comment"));
    assert!(rendered.contains("# b comment"));
    assert!(rendered.contains("custom = 1"));
}
