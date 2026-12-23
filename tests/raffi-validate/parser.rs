//! Library-level Raffi schema and semantic validation tests.

use raffi_validate::{SCHEMA_VERSION, validate_content};

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text as read, temp_root};

fn fixture_path(name: &str) -> std::path::PathBuf {
    fixture("raffi-validate", name)
}

#[test]
fn schema_version_is_pinned() {
    assert_eq!(SCHEMA_VERSION, "0.27.0");
}

#[test]
fn full_fixture_covers_schema_without_errors() {
    let report = validate_content(&read(&fixture_path("valid-full.yaml")));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(report.errors.is_empty());
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );
}

#[test]
fn minimal_and_v0_flat_fixtures_are_valid() {
    for name in ["valid-minimal.yaml", "v0-flat.yaml"] {
        let report = validate_content(&read(&fixture_path(name)));
        assert!(report.valid, "{name}: errors: {:?}", report.errors);
        assert!(report.warnings.is_empty(), "{name}: {:?}", report.warnings);
    }
}

#[test]
fn versionless_general_only_config_is_accepted() {
    let report = validate_content("general:\n  theme: dark\n");
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn unknown_keys_are_warnings_and_keep_document_valid() {
    let report = validate_content(&read(&fixture_path("unknown-key.yaml")));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    assert!(report.warnings.iter().any(|issue| {
        issue.path.as_deref() == Some("general.unknown_general")
            && issue.message.contains("unknown configuration key")
    }));
    assert!(report.warnings.iter().any(|issue| {
        issue.path.as_deref() == Some("widgets")
            && issue.message.contains("unknown configuration key")
    }));
}

#[test]
fn invalid_fixtures_are_rejected_with_paths() {
    let cases = [
        ("invalid-syntax.yaml", "invalid YAML"),
        ("invalid-type.yaml", "expected number"),
        ("invalid-enum.yaml", "expected one of"),
        ("invalid-required.yaml", "missing required key"),
        ("invalid-range.yaml", "exceeds maximum"),
        ("invalid-launcher.yaml", "expected string"),
    ];
    for (name, expected) in cases {
        let report = validate_content(&read(&fixture_path(name)));
        assert!(!report.valid, "{name} was accepted");
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains(expected)),
            "{name}: expected {expected:?}, got {:?}",
            report.errors
        );
    }
}

#[test]
fn invalid_range_reports_clipboard_semantics() {
    let report = validate_content(&read(&fixture_path("invalid-range.yaml")));
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("addons.clipboard.exclude_patterns[0]")
            && issue.message.contains("invalid regex")
    }));
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("addons.clipboard.temporary_timeout")
            && issue.message.contains("greater than zero")
    }));
}

#[test]
fn invalid_general_and_launcher_values_report_specific_paths() {
    let report = validate_content(
        "version: 1\ngeneral:\n  opacity: 2.0\n  sort_mode: random\nlaunchers:\n  bad:\n    ifexist: 1\n",
    );
    assert!(!report.valid);
    for path in [
        "general.opacity",
        "general.sort_mode",
        "launchers.bad.ifexist",
    ] {
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.path.as_deref() == Some(path)),
            "missing {path}: {:?}",
            report.errors
        );
    }
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("general.sort_mode")
            && issue.message.contains("frequency")
            && issue.message.contains("hybrid")
    }));
}

#[test]
fn required_nested_fields_and_union_types_are_checked() {
    let report = validate_content("version: 1\naddons:\n  script_filters:\n    - just-a-string\n");
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("addons.script_filters[0]")
            && issue.message.contains("expected object")
    }));

    let report = validate_content(
        "version: 1\naddons:\n  script_filters:\n    - name: x\n      keyword: y\n",
    );
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("addons.script_filters[0].command")
            && issue.message.contains("missing required key")
    }));

    let report = validate_content("version: 1\ngeneral:\n  main_view:\n    entries: launchers\n");
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| { issue.path.as_deref() == Some("general.main_view.entries") })
    );
}

#[test]
fn malformed_documents_and_deep_nesting_are_rejected_without_panicking() {
    for source in [
        "version: [unclosed\n",
        "version: 1\n---\nversion: 1\n",
        "- item\n",
        "version: 1\n: value\n",
        "version: 1\ngeneral: .nan\n",
    ] {
        let report = validate_content(source);
        assert!(!report.valid, "accepted: {source:?}");
    }
    let mut deep = String::from("version: 1\ngeneral:\n  fallbacks:\n");
    for index in 0..80 {
        deep.push_str(&format!("{}[\n", " ".repeat(4 + index * 2)));
    }
    deep.push('x');
    for index in (0..80).rev() {
        deep.push_str(&format!("{}]\n", " ".repeat(4 + index * 2)));
    }
    let report = validate_content(&deep);
    assert!(!report.valid);
}

#[test]
fn warning_lists_are_capped_with_marker() {
    let mut source = String::from("version: 1\ngeneral:\n");
    for index in 0..300 {
        source.push_str(&format!("  unknown_{index}: {index}\n"));
    }
    let report = validate_content(&source);
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 201);
    assert!(
        report
            .warnings
            .last()
            .is_some_and(|issue| issue.message.contains("truncated"))
    );
}

#[test]
fn valid_clipboard_patterns_and_timeout_pass() {
    let root = temp_root("raffi-validator", "clipboard");
    let path = root.join("valid.yaml");
    let source = "version: 1\naddons:\n  clipboard:\n    exclude_patterns: [\"^secret\", \"(?i)token\"]\n    temporary_patterns: [\"^OTP:\"]\n    temporary_timeout: 60\n";
    std::fs::write(&path, source).expect("write fixture");
    let report = validate_content(source);
    assert!(report.valid, "errors: {:?}", report.errors);
}
