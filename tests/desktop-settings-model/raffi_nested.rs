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
