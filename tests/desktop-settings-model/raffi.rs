//! Raffi YAML managed-subset round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::raffi::{RaffiConfig, apply::apply};

const SAMPLE: &str = "# keep\nversion: 1\n\ngeneral:\n  theme: dark\n  font_size: 20\n  opacity: 0.95\n  show_preview: true\n  launch: auto\n  sort_mode: hybrid\n\naddons:\n  clipboard:\n    enabled: true\n";

#[test]
fn reads_the_managed_scalars() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse Raffi");
    let general = &config.values().general;

    assert_eq!(general.theme.as_deref(), Some("dark"));
    assert_eq!(general.font_size, Some(20));
    assert_eq!(general.opacity, Some(0.95));
    assert_eq!(general.show_preview, Some(true));
    assert_eq!(general.launch.as_deref(), Some("auto"));
    assert_eq!(general.sort_mode.as_deref(), Some("hybrid"));
    assert_eq!(general.padding, None);
}

#[test]
fn apply_changes_only_the_touched_keys() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse Raffi");
    let mut values = config.values().clone();
    values.general.font_size = Some(24);
    values.general.padding = Some(12);
    values.general.close_on_action = Some(false);

    let rendered = apply(&config, &values).expect("apply Raffi");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("addons:"));
    assert!(rendered.contains("font_size: 24"));
    assert!(rendered.contains("padding: 12"));
    assert!(rendered.contains("close_on_action: false"));
    let reparsed = RaffiConfig::parse(rendered).expect("reparse Raffi");
    let general = &reparsed.values().general;
    assert_eq!(general.font_size, Some(24));
    assert_eq!(general.padding, Some(12));
    assert_eq!(general.close_on_action, Some(false));
}

#[test]
fn clearing_a_value_removes_the_key() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse Raffi");
    let mut values = config.values().clone();
    values.general.theme = None;

    let rendered = apply(&config, &values).expect("apply Raffi");

    assert!(!rendered.contains("theme: dark"));
}

#[test]
fn a_missing_general_mapping_is_an_error() {
    let error = RaffiConfig::parse("version: 1\n").expect_err("missing general");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn reads_and_writes_new_general_scalars() {
    let source = "general:\n  ui_type: native\n  renderer: gpu\n  blur: false\n  vim_mode: true\n";
    let config = RaffiConfig::parse(source).expect("parse raffi");
    let general = &config.values().general;
    assert_eq!(general.ui_type.as_deref(), Some("native"));
    assert_eq!(general.renderer.as_deref(), Some("gpu"));
    assert_eq!(general.blur, Some(false));
    assert_eq!(general.vim_mode, Some(true));

    let mut values = config.values().clone();
    values.general.ui_type = Some("fuzzel".to_owned());
    values.general.blur = Some(true);
    let rendered = desktop_settings_model::raffi::apply::apply(&config, &values).unwrap();
    assert!(rendered.contains("ui_type: fuzzel"));
    assert!(rendered.contains("blur: true"));
}
