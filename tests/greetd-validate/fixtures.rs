//! Fixture-path compatibility checks for greetd-validate.

use std::path::PathBuf;

use greetd_validate::validate_content;

fn fixture_text(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/greetd-validate/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("read fixture")
}

#[test]
fn valid_fixtures_pass_without_warnings() {
    for name in ["valid-minimal.toml", "valid-full.toml"] {
        let report = validate_content(&fixture_text(name));
        assert!(report.valid, "{name}: {:?}", report.errors);
        assert!(report.warnings.is_empty(), "{name}: {:?}", report.warnings);
    }
}

#[test]
fn unknown_fixture_warns_for_each_key() {
    let report = validate_content(&fixture_text("unknown-key.toml"));
    assert!(report.valid, "{:?}", report.errors);
    assert_eq!(report.warnings.len(), 3);
}

#[test]
fn invalid_fixtures_all_fail() {
    for name in [
        "invalid-vt.toml",
        "invalid-vt-keyword.toml",
        "invalid-types.toml",
        "invalid-no-terminal.toml",
        "invalid-no-session.toml",
        "invalid-sessions.toml",
        "invalid-control.toml",
        "invalid-syntax.toml",
    ] {
        let report = validate_content(&fixture_text(name));
        assert!(!report.valid, "{name} unexpectedly valid");
        assert!(!report.errors.is_empty(), "{name} has no errors");
    }
}
