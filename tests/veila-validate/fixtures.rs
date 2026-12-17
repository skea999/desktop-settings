//! Fixture-path and upstream-derived source compatibility checks.

use veila_validate::validate_content;

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text};

fn load(name: &str) -> String {
    read_text(&fixture("veila-validate", name))
}

#[test]
fn full_fixture_is_valid_without_warnings() {
    let report = validate_content(&load("valid-full.toml"), None);
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn unknown_fixture_is_valid_with_warnings() {
    let report = validate_content(&load("unknown-key.toml"), None);
    assert!(report.valid);
    assert_eq!(report.warnings.len(), 2);
}

#[test]
fn invalid_fixtures_are_rejected() {
    for name in [
        "invalid-color.toml",
        "invalid-enum.toml",
        "invalid-idle.toml",
        "invalid-type.toml",
        "invalid-theme-name.toml",
        "invalid-include.toml",
        "invalid-syntax.toml",
        "invalid-fingerprint.toml",
    ] {
        let report = validate_content(&load(name), None);
        assert!(!report.valid, "{name} was accepted");
        assert!(!report.errors.is_empty(), "{name} had no error");
    }
}

#[test]
fn relative_layer_fixture_resolves_from_config_dir() {
    let layers = fixture("veila-validate", "layers");
    let report = validate_content(&read_text(&layers.join("config.toml")), Some(&layers));
    assert!(report.valid, "errors: {:?}", report.errors);
}
