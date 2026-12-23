//! Schema and semantic tests for the greetd validator library.

use std::fs;
use std::path::PathBuf;

use greetd_validate::{Issue, Report, SCHEMA_VERSION, validate_content};

fn fixture(name: &str) -> String {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("../..");
    path.push("tests/greetd-validate/fixtures");
    path.push(name);
    fs::read_to_string(path).expect("read greetd fixture")
}

fn has_error(report: &Report, path: &str, needle: &str) -> bool {
    report
        .errors
        .iter()
        .any(|issue| issue.path.as_deref() == Some(path) && issue.message.contains(needle))
}

#[test]
fn greetd_validator_reports_schema_version() {
    assert_eq!(SCHEMA_VERSION, "0.10.3");
}

#[test]
fn complete_and_minimal_configs_validate_cleanly() {
    for name in ["valid-full.toml", "valid-minimal.toml"] {
        let report = validate_content(&fixture(name));
        assert!(report.valid, "{name}: {:?}", report.errors);
        assert!(report.errors.is_empty(), "{name}");
        assert!(report.warnings.is_empty(), "{name}: {:?}", report.warnings);
    }
}

#[test]
fn quoted_commands_are_unquoted_and_unescaped() {
    let config = greetd_validate::config::parse_config(
        "[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety --cmd \\\"sh\\\"\\n\"\n",
    )
    .expect("parse quoted command");
    assert_eq!(config.default_session.command, "agreety --cmd \"sh\"\n");

    let broken = greetd_validate::validate_content(
        "[terminal]\nvt = 1\n[default_session]\ncommand = \"unterminated\n",
    );
    assert!(!broken.valid);
}

#[test]
fn every_vt_keyword_and_boundary_is_accepted() {
    for vt in ["\"next\"", "\"current\"", "\"none\"", "1", "63"] {
        let text = format!("[terminal]\nvt = {vt}\n[default_session]\ncommand = \"agreety\"\n");
        let report = validate_content(&text);
        assert!(report.valid, "vt {vt}: {:?}", report.errors);
    }
    for vt in ["0", "64", "-1", "true", "\"other\""] {
        let text = format!("[terminal]\nvt = {vt}\n[default_session]\ncommand = \"agreety\"\n");
        let report = validate_content(&text);
        assert!(!report.valid, "vt {vt} should fail");
        assert!(
            has_error(&report, "terminal.vt", "expected")
                || has_error(&report, "terminal.vt", "1..=63")
        );
    }
}

#[test]
fn unknown_keys_are_warnings_not_errors() {
    let report = validate_content(&fixture("unknown-key.toml"));
    assert!(report.valid, "{:?}", report.errors);
    assert_eq!(report.warnings.len(), 3, "{:?}", report.warnings);
    for expected in [
        "terminal.custom_terminal",
        "general.custom_general",
        "default_session.custom_session",
    ] {
        assert!(
            report
                .warnings
                .iter()
                .any(|issue| issue.path.as_deref() == Some(expected)
                    && issue.message.contains("unknown configuration key")),
            "missing {expected}: {:?}",
            report.warnings
        );
    }
}

#[test]
fn missing_sections_and_fields_are_hard_errors() {
    let empty = validate_content("");
    assert!(!empty.valid);
    assert!(has_error(&empty, "default_session", "no default_session"));

    let no_terminal = validate_content(&fixture("invalid-no-terminal.toml"));
    assert!(!no_terminal.valid);
    assert!(has_error(&no_terminal, "terminal", "no terminal specified"));

    let no_session = validate_content(&fixture("invalid-no-session.toml"));
    assert!(!no_session.valid);
    assert!(has_error(
        &no_session,
        "default_session",
        "no default_session"
    ));

    let no_vt =
        validate_content("[terminal]\nswitch = true\n[default_session]\ncommand = \"agreety\"\n");
    assert!(has_error(&no_vt, "terminal.vt", "VT not specified"));
}

#[test]
fn invalid_fixtures_have_precise_error_paths() {
    let invalid_types = validate_content(&fixture("invalid-types.toml"));
    assert!(!invalid_types.valid);
    assert!(has_error(
        &invalid_types,
        "general.source_profile",
        "boolean"
    ));
    let bad_vt_type =
        validate_content("[terminal]\nvt = true\n[default_session]\ncommand = \"agreety\"\n");
    assert!(has_error(&bad_vt_type, "terminal.vt", "vt number"));

    let zones = validate_content(&fixture("invalid-vt-keyword.toml"));
    assert!(!zones.valid);
    assert!(has_error(&zones, "terminal.vt", "next"));

    let range = validate_content(&fixture("invalid-vt.toml"));
    assert!(!range.valid);
    assert!(has_error(&range, "terminal.vt", "1..=63"));

    let sessions = validate_content(&fixture("invalid-sessions.toml"));
    assert!(!sessions.valid);
    assert!(has_error(&sessions, "initial_session.user", "no user"));
    let empty_default = validate_content("[terminal]\nvt = 1\n[default_session]\ncommand = \"\"\n");
    assert!(!empty_default.valid);
    assert!(has_error(
        &empty_default,
        "default_session.command",
        "empty"
    ));

    let control = validate_content(&fixture("invalid-control.toml"));
    assert!(!control.valid);
    assert!(has_error(&control, "default_session.command", "control"));
}

#[test]
fn malformed_config_is_rejected() {
    let report = validate_content(&fixture("invalid-syntax.toml"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("invalid greetd config")),
        "{:?}",
        report.errors
    );
}

#[test]
fn text_validation_matches_model_for_controls_and_emptiness() {
    for command in ["", "   ", "a\\u0007b", "a\\u202eb", "a\\u2066b"] {
        let text = format!("[terminal]\nvt = 1\n[default_session]\ncommand = \"{command}\"\n");
        let report = validate_content(&text);
        assert!(!report.valid, "accepted command {command:?}");
    }
    for valid in ["agreety", "agreety --cmd /bin/sh"] {
        let text = format!("[terminal]\nvt = 1\n[default_session]\ncommand = \"{valid}\"\n");
        assert!(validate_content(&text).valid, "rejected {valid}");
    }
    let issue = Issue::field("terminal.vt", "test");
    assert_eq!(issue.path.as_deref(), Some("terminal.vt"));
}

#[test]
fn issue_lists_are_bounded_with_truncation_marker() {
    let mut text = String::from("[terminal]\nvt = 1\ndefault_session_command = \"x\"\n");
    for number in 0..260 {
        text.push_str(&format!("unknown_{number} = {number}\n"));
    }
    text.push_str("[default_session]\ncommand = \"agreety\"\n");
    let report = validate_content(&text);
    assert!(report.valid, "{:?}", report.errors);
    assert_eq!(report.warnings.len(), 201);
    assert!(
        report
            .warnings
            .last()
            .is_some_and(|issue| issue.message.contains("truncated"))
    );
}
