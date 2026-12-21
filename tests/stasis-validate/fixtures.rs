//! Fixture checks copied from FeralOS and upstream Stasis examples.

use stasis_validate::validate_content;

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text};

#[test]
fn shipped_and_upstream_examples_validate() {
    for name in [
        "feralos-stasis.rune",
        "upstream-1.6.3-stasis.rune",
        "lid-grace-period.rune",
        "valid-minimal.rune",
        "valid-variables.rune",
    ] {
        let path = fixture("stasis-validate", name);
        let report = validate_content(&read_text(&path));
        assert!(report.valid, "{name}: {:?}", report.errors);
    }
}

#[test]
fn invalid_fixtures_are_rejected() {
    for name in [
        "invalid-unknown-key.rune",
        "invalid-type.rune",
        "invalid-indent.rune",
        "invalid-unclosed.rune",
        "invalid-missing-default.rune",
        "invalid-regex.rune",
        "invalid-mode.rune",
        "invalid-action-field.rune",
        "invalid-reserved-action-name.rune",
    ] {
        let path = fixture("stasis-validate", name);
        let report = validate_content(&read_text(&path));
        assert!(!report.valid, "{name} was accepted");
        assert!(!report.errors.is_empty(), "{name} had no errors");
    }
}

#[test]
fn legacy_lock_command_fixture_warns_but_validates() {
    let name = "legacy-lock-command.rune";
    let path = fixture("stasis-validate", name);
    let report = validate_content(&read_text(&path));
    assert!(report.valid, "{name}: {:?}", report.errors);
    let lock_warnings = report
        .warnings
        .iter()
        .filter(|warning| warning.message.contains("lock_command"))
        .count();
    assert_eq!(lock_warnings, 4, "{:?}", report.warnings);
}
