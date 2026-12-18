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

#[test]
fn block_list_edits_and_removals_preserve_trailing_comments() {
    let source = "general:\n  fallbacks:\n    - addons.terminal\n\n  # keep trailing comment\n  terminal_classes:\n    - Alacritty\n";
    let config = RaffiConfig::parse(source).expect("parse list comments");
    let mut values = config.values().clone();
    values.general.fallbacks = vec!["addons.web_searches".to_owned()];

    let rendered = apply(&config, &values).expect("edit block list");
    assert!(
        rendered.contains("  # keep trailing comment\n  terminal_classes:\n    - Alacritty"),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse edited list");
    assert_eq!(reparsed.values().general.fallbacks, ["addons.web_searches"]);
    assert_eq!(reparsed.values().general.terminal_classes, ["Alacritty"]);

    let removed = desktop_settings_model::raffi::yaml::set(source, &["general", "fallbacks"], None)
        .expect("remove block list");
    assert!(!removed.contains("fallbacks:"), "{removed}");
    assert!(
        removed.contains("\n\n  # keep trailing comment\n  terminal_classes:\n    - Alacritty"),
        "{removed}"
    );
    let reparsed = RaffiConfig::parse(&removed).expect("reparse removed list");
    assert_eq!(reparsed.values().general.terminal_classes, ["Alacritty"]);
}

#[test]
fn single_quoted_yaml_strings_do_not_truncate_inline_comments() {
    for source in [
        "general:\n  font_family: 'JetBrains # Mono' # keep comment\n",
        "general:\n  font_family: 'It''s # Mono' # keep comment\n",
    ] {
        let config = RaffiConfig::parse(source).expect("parse single-quoted scalar");
        assert!(config.values().general.font_family.is_some());
        let mut values = config.values().clone();
        values.general.font_family = Some("New Mono".to_owned());

        let rendered = apply(&config, &values).expect("edit single-quoted scalar");

        assert!(
            rendered.contains("font_family: \"New Mono\" # keep comment"),
            "{rendered}"
        );
        let reparsed = RaffiConfig::parse(&rendered).expect("reparse edited scalar");
        assert_eq!(
            reparsed.values().general.font_family.as_deref(),
            Some("New Mono")
        );
    }
}

#[test]
fn block_list_comments_survive_edits_and_removals() {
    let source = "general:\n  fallbacks:\n    # inner keep\n    - firefox # keep inline\n    - terminal\n  terminal_classes:\n    - Alacritty\n";
    let config = RaffiConfig::parse(source).expect("parse commented block list");
    assert_eq!(config.values().general.fallbacks, ["firefox", "terminal"]);
    let mut values = config.values().clone();
    values.general.fallbacks = vec!["addons.terminal".to_owned()];

    let rendered = apply(&config, &values).expect("edit commented block list");
    assert!(
        rendered.contains("fallbacks: [addons.terminal]"),
        "{rendered}"
    );
    assert!(rendered.contains("# inner keep"), "{rendered}");
    assert!(rendered.contains("# keep inline"), "{rendered}");
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse edited block list");
    assert_eq!(reparsed.values().general.fallbacks, ["addons.terminal"]);
    assert_eq!(reparsed.values().general.terminal_classes, ["Alacritty"]);

    let removed = desktop_settings_model::raffi::yaml::set(source, &["general", "fallbacks"], None)
        .expect("remove commented block list");
    assert!(!removed.contains("fallbacks:"), "{removed}");
    assert!(removed.contains("# inner keep"), "{removed}");
    assert!(removed.contains("# keep inline"), "{removed}");
    let reparsed = RaffiConfig::parse(&removed).expect("reparse removed block list");
    assert!(reparsed.values().general.fallbacks.is_empty());
    assert_eq!(reparsed.values().general.terminal_classes, ["Alacritty"]);
}
