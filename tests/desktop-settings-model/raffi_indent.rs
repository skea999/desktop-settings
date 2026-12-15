//! Four-space Raffi YAML reading and editing.

use desktop_settings_model::raffi::RaffiConfig;
use desktop_settings_model::raffi::WebSearch;
use desktop_settings_model::raffi::addons::{addon_enabled, set_addon_enabled};
use desktop_settings_model::raffi::apply::apply;

const SAMPLE: &str = "# keep\nversion: 1\ngeneral:\n    theme: dark\n    font_size: 20\n    theme_colors:\n        # keep nested\n        accent: \"#cba6f7\"\n    preview:\n        font_size: 16\n        colors:\n            bg: \"#111111\"\n    fallbacks:\n        - addons.terminal\n        - addons.web_searches\n    terminal_classes:\n        - Alacritty\n    main_view:\n        entries:\n            - launchers\n            - windows\n        exclude:\n            - clipboard\nwidgets:\n    unknown:\n        keep: 1\naddons:\n    clipboard:\n        enabled: true\n        max_items: 20\n    web_searches:\n        - name: \"GitHub\"\n          keyword: \"gh\"\n          url: \"https://github.com/search?q={query}\"\n";

fn key_count(source: &str, key: &str) -> usize {
    source
        .lines()
        .filter(|line| line.trim_start().starts_with(&format!("{key}:")))
        .count()
}

#[test]
fn four_space_general_nested_lists_and_web_searches_round_trip() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse four-space Raffi");
    let general = &config.values().general;
    assert_eq!(general.theme.as_deref(), Some("dark"));
    assert_eq!(general.font_size, Some(20));
    assert_eq!(
        general.theme_colors.as_ref().unwrap().accent.as_deref(),
        Some("#cba6f7")
    );
    let preview = general.preview.as_ref().unwrap();
    assert_eq!(preview.font_size, Some(16));
    assert_eq!(
        preview.colors.as_ref().unwrap().bg.as_deref(),
        Some("#111111")
    );
    assert_eq!(
        general.fallbacks,
        ["addons.terminal", "addons.web_searches"]
    );
    assert_eq!(general.terminal_classes, ["Alacritty"]);
    assert_eq!(
        general.main_view.as_ref().unwrap().entries,
        ["launchers", "windows"]
    );
    assert_eq!(config.values().web_searches[0].keyword, "gh");

    let mut values = config.values().clone();
    values.general.theme = Some("light".to_owned());
    values.general.font_size = Some(22);
    values.general.padding = Some(12);
    values.general.theme_colors.as_mut().unwrap().accent = Some("#ff0000".to_owned());
    let preview = values.general.preview.as_mut().unwrap();
    preview.font_size = Some(18);
    preview.font_family = Some("JetBrains Mono".to_owned());
    preview.colors.as_mut().unwrap().bg = Some("#222222".to_owned());
    values.general.fallbacks = vec!["addons.web_searches".to_owned()];
    values.general.terminal_classes = vec!["kitty".to_owned()];
    values.general.main_view.as_mut().unwrap().entries = vec!["clipboard".to_owned()];
    values.general.main_view.as_mut().unwrap().exclude.clear();
    values.web_searches[0].keyword = "code".to_owned();
    values.web_searches.push(WebSearch {
        name: "DuckDuckGo".to_owned(),
        keyword: "ddg".to_owned(),
        url: "https://duckduckgo.com/?q={query}".to_owned(),
        icon: None,
        close_on_action: None,
    });

    let rendered = apply(&config, &values).expect("apply four-space Raffi");

    for key in [
        "theme",
        "padding",
        "accent",
        "preview",
        "theme_colors",
        "font_family",
        "fallbacks",
        "terminal_classes",
        "entries",
        "web_searches",
        "name",
        "clipboard",
        "pass",
    ] {
        let count = key_count(&rendered, key);
        assert!(count <= 1, "duplicate key {key}: {rendered}");
    }
    assert_eq!(key_count(&rendered, "exclude"), 0, "{rendered}");
    for stale in [
        "- addons.terminal",
        "- launchers",
        "- windows",
        "- clipboard",
    ] {
        assert!(!rendered.contains(stale), "stale {stale}: {rendered}");
    }
    for marker in [
        "# keep",
        "# keep nested",
        "    padding: 12",
        "    theme: light",
        "    font_size: 22",
        "        accent: \"#ff0000\"",
        "        font_size: 18",
        "        font_family: \"JetBrains Mono\"",
        "            bg: \"#222222\"",
        "    fallbacks: [addons.web_searches]",
        "    terminal_classes: [kitty]",
        "        entries: [clipboard]",
        "    web_searches:",
        "        - name: GitHub",
        "          keyword: code",
        "        - name: DuckDuckGo",
        "widgets:",
        "        keep: 1",
        "        max_items: 20",
    ] {
        assert!(rendered.contains(marker), "missing {marker:?}: {rendered}");
    }
    let documents = yaml_rust2::YamlLoader::load_from_str(&rendered).expect("real YAML parser");
    assert_eq!(documents.len(), 1);
    let reparsed = RaffiConfig::parse(rendered).expect("reparse four-space Raffi");
    assert_eq!(reparsed.values(), &values);
}

#[test]
fn inserting_general_scalars_keeps_nested_same_name_fields() {
    let source = "general:\n    preview:\n        font_size: 16\n        font_family: Preview\n";
    let config = RaffiConfig::parse(source).expect("parse nested preview");
    let mut values = config.values().clone();
    values.general.font_size = Some(22);
    values.general.font_family = Some("Inter".to_owned());

    let rendered = apply(&config, &values).expect("insert general scalars");

    assert!(rendered.contains("    font_size: 22"), "{rendered}");
    assert!(rendered.contains("    font_family: Inter"), "{rendered}");
    assert!(rendered.contains("        font_size: 16"), "{rendered}");
    assert!(
        rendered.contains("        font_family: Preview"),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse inserted scalars");
    assert_eq!(reparsed.values().general.font_size, Some(22));
    assert_eq!(
        reparsed.values().general.font_family.as_deref(),
        Some("Inter")
    );
    let preview = reparsed.values().general.preview.as_ref().unwrap();
    assert_eq!(preview.font_size, Some(16));
    assert_eq!(preview.font_family.as_deref(), Some("Preview"));
}

#[test]
fn empty_general_block_uses_document_indentation_step() {
    let source = "general:\naddons:\n    clipboard:\n        enabled: true\n";
    let config = RaffiConfig::parse(source).expect("parse empty general");
    let mut values = config.values().clone();
    values.general.theme = Some("dark".to_owned());
    values.general.font_size = Some(20);

    let rendered = apply(&config, &values).expect("insert into empty general");

    assert!(
        rendered.contains("general:\n    theme: dark\n    font_size: 20\naddons:"),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse empty general");
    assert_eq!(reparsed.values().general.theme.as_deref(), Some("dark"));
    assert_eq!(reparsed.values().general.font_size, Some(20));
}

#[test]
fn four_space_addon_toggles_do_not_duplicate_keys() {
    let source = "version: 1\ngeneral:\n    theme: dark\naddons:\n    clipboard:\n        enabled: true\n        max_items: 20\n";
    let rendered = set_addon_enabled(source, "clipboard", false).expect("disable clipboard");
    assert!(rendered.contains("        enabled: false"), "{rendered}");
    assert!(rendered.contains("        max_items: 20"), "{rendered}");
    assert_eq!(key_count(&rendered, "clipboard"), 1, "{rendered}");
    assert!(!addon_enabled(&rendered, "clipboard"));

    let rendered = set_addon_enabled(&rendered, "pass", true).expect("enable pass");
    assert!(
        rendered.contains("    pass:\n        enabled: true"),
        "{rendered}"
    );
    assert_eq!(key_count(&rendered, "pass"), 1, "{rendered}");
    assert!(addon_enabled(&rendered, "pass"));
    assert_eq!(key_count(&rendered, "addons"), 1, "{rendered}");
    let documents = yaml_rust2::YamlLoader::load_from_str(&rendered).expect("real YAML parser");
    assert_eq!(documents.len(), 1);
}
