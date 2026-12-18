//! Parser and validation behavior for the standalone ashell validator.

use ashell_validate::config::parse;
use ashell_validate::parse_and_validate;

#[test]
fn empty_config_is_valid_without_warnings() {
    let report = parse_and_validate("");

    assert!(report.valid);
    assert!(report.errors.is_empty());
    assert!(report.warnings.is_empty());
}

#[test]
fn unknown_field_is_a_warning() {
    let report = parse_and_validate("unknown_limit = 3\n");

    assert!(report.valid);
    assert!(report.errors.is_empty());
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].path.as_deref(), Some("unknown_limit"));
}

#[test]
fn syntax_error_is_hard_error() {
    let report = parse_and_validate("position = [\n");

    assert!(!report.valid);
    assert_eq!(report.errors.len(), 1);
    assert!(report.warnings.is_empty());
}

#[test]
fn invalid_enum_value_is_hard_error() {
    let report = parse_and_validate("position = \"sideways\"\n");

    assert!(!report.valid);
    assert_eq!(report.errors.len(), 1);
}

#[test]
fn post_tag_only_media_formats_are_hard_errors() {
    for format in ["Cover", "CoverAndText"] {
        let report = parse_and_validate(&format!(
            "[media_player]\nindicator_format = \"{format}\"\n"
        ));
        assert!(!report.valid, "{format} must be rejected");
        assert_eq!(report.errors.len(), 1);
    }
}

#[test]
fn post_tag_only_builtin_module_styles_are_hard_errors() {
    for module in ["minimap", "keyboard_locks"] {
        let report = parse_and_validate(&format!("[appearance.modules.{module}]\n"));
        assert!(!report.valid, "{module} must be rejected");
        assert_eq!(report.errors.len(), 1);
    }
}

#[test]
fn notifications_history_limit_is_not_raised_to_toast_limit() {
    let (config, unknown, warnings) =
        parse("[notifications]\nhistory_limit = 2\ntoast_limit = 5\n").expect("parse config");

    assert_eq!(config.notifications.history_limit, 2);
    assert!(unknown.is_empty());
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn syntax_errors_do_not_echo_sensitive_source_lines() {
    let sensitive = "SENSITIVE_PLACEHOLDER_8f3a2c";
    let source = format!("position = [\"{sensitive}\" \"{sensitive}\"]\n");
    let report = parse_and_validate(&source);
    assert!(!report.valid);
    let message = report
        .errors
        .iter()
        .map(|issue| issue.message.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let json = serde_json::to_string(&report).expect("serialize report");
    assert!(!message.contains(sensitive), "{message}");
    assert!(!json.contains(sensitive), "{json}");
    assert!(message.contains("line 1, column"), "{message}");
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("parse JSON report");
    assert_eq!(parsed["valid"], false);
}

#[test]
fn warning_lists_are_capped_with_truncation_marker() {
    let mut source = String::new();
    for index in 0..300 {
        source.push_str(&format!("unknown_key_{index} = {index}\n"));
    }
    let report = parse_and_validate(&source);
    assert!(report.valid);
    assert_eq!(report.warnings.len(), 201);
    assert!(
        report
            .warnings
            .iter()
            .any(|issue| issue.message.contains("truncated"))
    );
    let encoded = serde_json::to_value(&report).expect("encode report");
    assert_eq!(
        encoded
            .get("warnings")
            .and_then(|list| list.as_array())
            .map(Vec::len),
        Some(201)
    );
}
