//! Library-level Stasis RUNE parsing and schema validation tests.

use std::path::PathBuf;

use stasis_validate::{SCHEMA_VERSION, validate_content};

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text};

fn case_fixture(name: &str) -> PathBuf {
    fixture("stasis-validate", name)
}

fn load_case(name: &str) -> String {
    read_text(&case_fixture(name))
}

#[test]
fn schema_version_is_pinned_to_feralos_stasis() {
    assert_eq!(SCHEMA_VERSION, "1.6.3");
}

#[test]
fn feralos_fixture_validates() {
    let report = validate_content(&load_case("feralos-stasis.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn upstream_1_6_3_example_validates() {
    let report = validate_content(&load_case("upstream-1.6.3-stasis.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn current_upstream_lid_grace_example_validates() {
    let report = validate_content(&load_case("lid-grace-period.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn minimal_default_block_is_valid() {
    let report = validate_content(&load_case("valid-minimal.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn top_level_variables_resolve() {
    let report = validate_content(&load_case("valid-variables.rune"));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn unknown_keys_are_rejected() {
    let report = validate_content(&load_case("invalid-unknown-key.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unknown configuration key"))
    );
}

#[test]
fn types_are_checked() {
    let report = validate_content(&load_case("invalid-type.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unsigned integer"))
    );
}

#[test]
fn malformed_indentation_and_unclosed_blocks_are_rejected() {
    let report = validate_content(&load_case("invalid-indent.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("indentation"))
    );

    let report = validate_content(&load_case("invalid-unclosed.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unclosed block"))
    );
}

#[test]
fn missing_default_profile_mode_and_action_fields_are_rejected() {
    for (name, needle) in [
        ("invalid-missing-default.rune", "default"),
        ("invalid-mode.rune", "overlay"),
        ("invalid-action-field.rune", "unknown action field"),
    ] {
        let report = validate_content(&load_case(name));
        assert!(!report.valid, "{name} was accepted");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains(needle)),
            "{name}: {:?}",
            report.errors
        );
    }
}

#[test]
fn invalid_regex_and_syntax_are_rejected() {
    let report = validate_content(&load_case("invalid-regex.rune"));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("invalid regex"))
    );

    for (source, needle) in [
        ("default:\n  command \"unterminated\nend\n", "unterminated"),
        ("default:\n  inhibit_apps [\n    \"a\"\n", "unterminated"),
        (
            "default:\n  debounce_seconds 5\n\tmonitor_media true\nend\n",
            "tabs",
        ),
        (
            "default:\n  debounce_seconds 5\n  debounce_seconds 6\nend\n",
            "duplicate",
        ),
        ("default:\nend\n\nwork:\nend\n", "empty"),
    ] {
        let report = validate_content(source);
        assert!(!report.valid, "source accepted: {source}");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains(needle)),
            "{needle}: {:?}",
            report.errors
        );
    }
}

#[test]
fn legacy_aliases_and_use_loginctl_warn_but_validate() {
    let report = validate_content(
        "default:\n  enable_loginctl false\n  listen_browser_dbus_inhibit true\n  suspend:\n    timeout 10\n    use_loginctl true\n  end\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 3, "{:?}", report.warnings);
}

#[test]
fn pattern_lists_accept_strings_and_regexes() {
    let report = validate_content(
        "default:\n  inhibit_apps [ \"mpv\" r\"steam_app_.*\" ]\n  media_blacklist [ ]\nend\n",
    );
    assert!(report.valid, "errors: {:?}", report.errors);

    let report = validate_content("default:\n  inhibit_apps [ 42 ]\nend\n");
    assert!(!report.valid);
}

#[test]
fn deep_inputs_fail_with_depth_errors_instead_of_overflowing() {
    let mut nested_arrays = String::from("default:\n  inhibit_apps ");
    nested_arrays.push_str(&"[".repeat(200));
    nested_arrays.push_str("\"x\"");
    nested_arrays.push_str(&"]".repeat(200));
    nested_arrays.push_str("\nend\n");
    let report = validate_content(&nested_arrays);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("depth")),
        "{:?}",
        report.errors
    );

    let mut nested_blocks = String::from("default:\n");
    for index in 0..200 {
        nested_blocks.push_str(&"  ".repeat(index + 1));
        nested_blocks.push_str(&format!("child{index}:\n"));
    }
    let report = validate_content(&nested_blocks);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("depth")),
        "{:?}",
        report.errors
    );

    let mut chain = String::new();
    for index in 0..200 {
        chain.push_str(&format!("v{index} $v{}\n", index + 1));
    }
    chain.push_str("v200 \"ok\"\n\ndefault:\n  startup:\n    command $v0\n  end\nend\n");
    let report = validate_content(&chain);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("depth")),
        "{:?}",
        report.errors
    );
}

#[test]
fn many_unique_keys_parse_and_duplicate_detection_stays_linear() {
    let mut source = String::new();
    for index in 0..2000 {
        source.push_str(&format!("variable_{index} {index}\n"));
    }
    source.push_str("default:\n  monitor_media true\nend\n");
    let report = validate_content(&source);
    assert!(report.valid, "errors: {:?}", report.errors);

    let duplicate = format!("{source}variable_1999 1\n");
    let report = validate_content(&duplicate);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("duplicate top-level variable")),
        "{:?}",
        report.errors
    );

    let mut block = String::from("default:\n");
    for index in 0..1000 {
        block.push_str(&format!("  unknown_key_{index} \"value\"\n"));
    }
    block.push_str("  unknown_key_500 \"again\"\nend\n");
    let report = validate_content(&block);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("duplicate key")),
        "{:?}",
        report.errors
    );
}
