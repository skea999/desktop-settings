//! Enable-only Raffi addon toggles.

use desktop_settings_model::raffi::addons::{addon_enabled, set_addon_enabled};

#[test]
fn toggles_only_enabled_and_preserves_settings() {
    let source = "version: 1\naddons:\n  clipboard:\n    enabled: true\n    max_items: 20\n";
    assert!(addon_enabled(source, "clipboard"));
    assert!(!addon_enabled(source, "pass"));

    let rendered = set_addon_enabled(source, "clipboard", false).expect("disable");
    assert!(rendered.contains("enabled: false"));
    assert!(rendered.contains("max_items: 20"));
    assert!(!addon_enabled(&rendered, "clipboard"));

    let rendered = set_addon_enabled(&rendered, "pass", true).expect("enable pass");
    assert!(rendered.contains("pass:\n    enabled: true"));
    assert!(addon_enabled(&rendered, "pass"));
}

#[test]
fn creates_the_addons_mapping_when_missing() {
    let rendered = set_addon_enabled("version: 1\n", "apps", true).expect("enable apps");
    assert!(rendered.contains("addons:\n  apps:\n    enabled: true"));
}

#[test]
fn addon_toggle_preserves_crlf_line_endings() {
    let source =
        "version: 1\r\naddons:\r\n  clipboard:\r\n    enabled: true\r\n    max_items: 20\r\n";
    let rendered = set_addon_enabled(source, "clipboard", false).expect("disable CRLF addon");
    let expected = source.replace("enabled: true", "enabled: false");
    assert_eq!(rendered, expected);
}

#[test]
fn normalizes_empty_inline_addon_mappings_and_preserves_comments() {
    let source = "version: 1\ngeneral: # General settings\n  theme: dark\naddons: {} # Addons comment\nwidgets:\n  keep: 1\n";
    let rendered = set_addon_enabled(source, "clipboard", true).expect("enable clipboard");
    assert!(
        rendered.contains("general: # General settings"),
        "{rendered}"
    );
    assert!(rendered.contains("addons: # Addons comment"), "{rendered}");
    assert!(
        rendered.contains("  clipboard:\n    enabled: true"),
        "{rendered}"
    );
    assert!(rendered.contains("widgets:\n  keep: 1"), "{rendered}");
    assert!(addon_enabled(&rendered, "clipboard"));
    let documents = yaml_rust2::YamlLoader::load_from_str(&rendered).expect("valid YAML");
    assert_eq!(documents.len(), 1);

    let whitespace = set_addon_enabled("version: 1\naddons: { }\n", "apps", true)
        .expect("enable apps in spaced empty mapping");
    assert!(
        whitespace.contains("addons:\n  apps:\n    enabled: true"),
        "{whitespace}"
    );

    let nested = set_addon_enabled(
        "version: 1\naddons:\n  clipboard: {} # keep clip\n",
        "clipboard",
        true,
    )
    .expect("enable existing empty addon mapping");
    assert!(nested.contains("clipboard: # keep clip"), "{nested}");
    assert!(nested.contains("enabled: true"), "{nested}");
    assert!(addon_enabled(&nested, "clipboard"));
}
