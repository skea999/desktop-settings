//! Fixture-path and upstream-derived source compatibility checks.

use raffi_validate::validate_content;

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text};

fn load(name: &str) -> String {
    read_text(&fixture("raffi-validate", name))
}

#[test]
fn full_fixture_is_valid_without_warnings() {
    let report = validate_content(&load("valid-full.yaml"));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn unknown_fixture_is_valid_with_warnings() {
    let report = validate_content(&load("unknown-key.yaml"));
    assert!(report.valid);
    assert_eq!(report.warnings.len(), 2);
}

#[test]
fn v0_flat_fixture_is_valid_and_not_rewritten() {
    let report = validate_content(&load("v0-flat.yaml"));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

#[test]
fn invalid_fixtures_are_rejected() {
    for name in [
        "invalid-syntax.yaml",
        "invalid-type.yaml",
        "invalid-enum.yaml",
        "invalid-required.yaml",
        "invalid-range.yaml",
        "invalid-launcher.yaml",
    ] {
        let report = validate_content(&load(name));
        assert!(!report.valid, "{name} was accepted");
        assert!(!report.errors.is_empty(), "{name} had no error");
    }
}
