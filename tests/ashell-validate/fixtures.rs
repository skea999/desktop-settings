//! Golden fixtures for the pinned ashell tag `0.12.1` schema.

use ashell_validate::parse_and_validate;

const FULL: &str = include_str!("fixtures/ashell-full.toml");
const FERALOS: &str = include_str!("fixtures/feralos-config.toml");
const POST_TAG_ONLY: &str = include_str!("fixtures/post-tag-only.toml");
const INVALID_POST_TAG: &str = include_str!("fixtures/invalid-post-tag.toml");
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
fn feralos_shipped_config_parses_without_warnings() {
    let report = parse_and_validate(FERALOS);

    assert!(report.valid);
    assert!(report.errors.is_empty());
    assert!(
        report.warnings.is_empty(),
        "FeralOS config should not warn: {:?}",
        report.warnings
    );
}

#[test]
fn post_tag_only_fields_only_warn_as_unknown() {
    let report = parse_and_validate(POST_TAG_ONLY);

    assert!(report.valid, "unknown fields never block Apply");
    assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.path.as_deref() == Some("keyboard_locks"))
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.path.as_deref() == Some("settings.wifi_password_agent"))
    );
}

#[test]
fn post_tag_only_media_format_is_a_hard_error() {
    let report = parse_and_validate(INVALID_POST_TAG);

    assert!(!report.valid);
    assert_eq!(report.errors.len(), 1);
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
