//! Nested Raffi general tables.

use desktop_settings_model::raffi::RaffiConfig;
use desktop_settings_model::raffi::apply::apply;

const SAMPLE: &str = "general:\n  theme: dark\n  theme_colors:\n    # keep\n    accent: \"#cba6f7\"\n  preview:\n    width_percent: 50\n    colors:\n      bg: \"#111111\"\n";

#[test]
fn reads_nested_theme_colors_and_preview() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse raffi");
    let general = &config.values().general;
    assert_eq!(
        general.theme_colors.as_ref().unwrap().accent.as_deref(),
        Some("#cba6f7")
    );
    let preview = general.preview.as_ref().unwrap();
    assert_eq!(preview.width_percent, Some(50.0));
    assert_eq!(
        preview.colors.as_ref().unwrap().bg.as_deref(),
        Some("#111111")
    );
}

#[test]
fn apply_updates_nested_values_and_comments() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse raffi");
    let mut values = config.values().clone();
    values.general.theme_colors.as_mut().unwrap().accent = Some("#ff0000".to_owned());
    values.general.preview.as_mut().unwrap().font_size = Some(16);
    values
        .general
        .preview
        .as_mut()
        .unwrap()
        .colors
        .as_mut()
        .unwrap()
        .bg = Some("#222222".to_owned());

    let rendered = apply(&config, &values).expect("apply raffi");

    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(rendered.contains("accent: \"#ff0000\""), "{rendered}");
    assert!(rendered.contains("font_size: 16"), "{rendered}");
    assert!(rendered.contains("bg: \"#222222\""), "{rendered}");
}

#[test]
fn reads_and_writes_lists() {
    let source = "general:\n  fallbacks: []\n  terminal_classes:\n    - Alacritty\n  main_view:\n    entries:\n      - launchers\n      - windows\n    exclude: []\n";
    let config = RaffiConfig::parse(source).expect("parse raffi");
    let general = &config.values().general;
    assert_eq!(general.fallbacks, Vec::<String>::new());
    assert_eq!(general.terminal_classes, vec!["Alacritty"]);
    assert_eq!(
        general.main_view.as_ref().unwrap().entries,
        vec!["launchers", "windows"]
    );

    let mut values = config.values().clone();
    values.general.fallbacks = vec!["addons.terminal".to_owned()];
    values.general.main_view.as_mut().unwrap().exclude = vec!["clipboard".to_owned()];
    let rendered = apply(&config, &values).unwrap();
    assert!(
        rendered.contains("fallbacks: [addons.terminal]"),
        "{rendered}"
    );
    assert!(rendered.contains("exclude: [clipboard]"), "{rendered}");
    assert!(rendered.contains("entries:"), "{rendered}");
}

#[test]
fn nested_and_list_edits_preserve_crlf_line_endings() {
    let source = "general:\r\n  theme: dark\r\n  theme_colors:\r\n    # keep\r\n    accent: \"#cba6f7\"\r\n  fallbacks:\r\n    - addons.terminal\r\n";
    let config = RaffiConfig::parse(source).expect("parse CRLF nested Raffi");
    let mut values = config.values().clone();
    values.general.theme_colors.as_mut().unwrap().accent = Some("#ff0000".to_owned());
    values.general.fallbacks = vec![
        "addons.terminal".to_owned(),
        "addons.web_searches".to_owned(),
    ];

    let rendered = apply(&config, &values).expect("apply CRLF nested Raffi");

    let expected = "general:\r\n  theme: dark\r\n  theme_colors:\r\n    # keep\r\n    accent: \"#ff0000\"\r\n  fallbacks: [addons.terminal, addons.web_searches]\r\n";
    assert_eq!(rendered, expected);
}
