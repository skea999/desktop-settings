//! Golden fixtures for the pinned ashell `0.12.1-171-g650887e` schema.

use ashell_validate::parse_and_validate;

const FULL: &str = include_str!("fixtures/ashell-full.toml");
const INVALID_SYNTAX: &str = include_str!("fixtures/invalid-syntax.toml");
const INVALID_ENUM: &str = include_str!("fixtures/invalid-enum.toml");
const UNKNOWN_FIELD: &str = include_str!("fixtures/unknown-field.toml");
const NORMALIZATION: &str = include_str!("fixtures/normalization.toml");

#[test]
fn full_config_parses_without_warnings() {
    let report = parse_and_validate(FULL);

    assert!(report.valid);
    assert!(report.errors.is_empty());
    assert!(
        report.warnings.is_empty(),
        "full fixture should not warn: {:?}",
        report.warnings
    );
}

#[test]
fn syntax_fixture_is_a_hard_error() {
    let report = parse_and_validate(INVALID_SYNTAX);

    assert!(!report.valid);
    assert_eq!(report.errors.len(), 1);
}

#[test]
fn enum_fixture_is_a_hard_error() {
    let report = parse_and_validate(INVALID_ENUM);

    assert!(!report.valid);
    assert_eq!(report.errors.len(), 1);
}

#[test]
fn unknown_field_fixture_only_warns() {
    let report = parse_and_validate(UNKNOWN_FIELD);

    assert!(report.valid, "unknown fields never block Apply");
    assert_eq!(report.warnings.len(), 1);
    assert!(
        report.warnings[0]
            .message
            .contains("unknown configuration field")
    );
    assert_eq!(report.warnings[0].path.as_deref(), Some("unknown_limit"));
}

#[test]
fn normalization_fixture_warns_without_blocking() {
    let report = parse_and_validate(NORMALIZATION);

    assert!(report.valid);
    assert!(report.errors.is_empty());
    assert!(
        report.warnings.len() >= 5,
        "expected normalization warnings: {:?}",
        report.warnings
    );
    let messages: String = report
        .warnings
        .iter()
        .map(|warning| warning.message.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for expected in [
        "SystemInfoModuleConfig.interval",
        "CPU",
        "settings.max_volume",
        "settings.volume_step",
        "notifications.history_limit",
        "appearance.bar.margin",
    ] {
        assert!(
            messages.contains(expected),
            "missing warning for {expected}"
        );
    }
}
