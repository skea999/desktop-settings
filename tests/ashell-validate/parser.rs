//! Parser and validation behavior for the standalone ashell validator.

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
