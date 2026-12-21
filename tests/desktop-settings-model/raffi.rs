//! Raffi YAML managed-subset round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::raffi::{
    Preview, RaffiConfig, ThemeColors, addons::set_addon_enabled, apply::apply,
};

#[path = "../support/controls.rs"]
mod controls;

const SAMPLE: &str = "# keep\nversion: 1\n\ngeneral:\n  theme: dark\n  font_size: 20\n  opacity: 0.95\n  show_preview: true\n  launch: auto\n  sort_mode: hybrid\n\naddons:\n  clipboard:\n    enabled: true\n";

#[test]
fn reads_the_managed_scalars() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse Raffi");
    let general = &config.values().general;

    assert_eq!(general.theme.as_deref(), Some("dark"));
    assert_eq!(general.font_size, Some(20));
    assert_eq!(general.opacity, Some(0.95));
    assert_eq!(general.show_preview, Some(true));
    assert_eq!(general.launch.as_deref(), Some("auto"));
    assert_eq!(general.sort_mode.as_deref(), Some("hybrid"));
    assert_eq!(general.padding, None);
}

#[test]
fn apply_changes_only_the_touched_keys() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse Raffi");
    let mut values = config.values().clone();
    values.general.font_size = Some(24);
    values.general.padding = Some(12);
    values.general.close_on_action = Some(false);

    let rendered = apply(&config, &values).expect("apply Raffi");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("addons:"));
    assert!(rendered.contains("font_size: 24"));
    assert!(rendered.contains("padding: 12"));
    assert!(rendered.contains("close_on_action: false"));
    let reparsed = RaffiConfig::parse(rendered).expect("reparse Raffi");
    let general = &reparsed.values().general;
    assert_eq!(general.font_size, Some(24));
    assert_eq!(general.padding, Some(12));
    assert_eq!(general.close_on_action, Some(false));
}

#[test]
fn clearing_a_value_removes_the_key() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse Raffi");
    let mut values = config.values().clone();
    values.general.theme = None;

    let rendered = apply(&config, &values).expect("apply Raffi");

    assert!(!rendered.contains("theme: dark"));
}

#[test]
fn a_missing_general_mapping_is_an_error() {
    let error = RaffiConfig::parse("version: 1\n").expect_err("missing general");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn reads_and_writes_new_general_scalars() {
    let source = "general:\n  ui_type: native\n  renderer: gpu\n  blur: false\n  vim_mode: true\n";
    let config = RaffiConfig::parse(source).expect("parse raffi");
    let general = &config.values().general;
    assert_eq!(general.ui_type.as_deref(), Some("native"));
    assert_eq!(general.renderer.as_deref(), Some("gpu"));
    assert_eq!(general.blur, Some(false));
    assert_eq!(general.vim_mode, Some(true));

    let mut values = config.values().clone();
    values.general.ui_type = Some("fuzzel".to_owned());
    values.general.blur = Some(true);
    let rendered = desktop_settings_model::raffi::apply::apply(&config, &values).unwrap();
    assert!(rendered.contains("ui_type: fuzzel"));
    assert!(rendered.contains("blur: true"));
}

#[test]
fn apply_preserves_crlf_line_endings() {
    let source = "# keep\r\ngeneral:\r\n  theme: dark\r\n  font_size: 20\r\naddons:\r\n  clipboard:\r\n    enabled: true\r\n";
    let config = RaffiConfig::parse(source).expect("parse CRLF Raffi");
    let mut values = config.values().clone();
    values.general.theme = Some("light".to_owned());
    values.general.font_size = Some(24);

    let rendered = apply(&config, &values).expect("apply CRLF Raffi");

    let expected = source
        .replace("theme: dark", "theme: light")
        .replace("font_size: 20", "font_size: 24");
    assert_eq!(rendered, expected);
}

#[test]
fn mixed_and_bare_carriage_return_line_endings_are_rejected() {
    let mixed = "general:\n  theme: dark\r\n  font_size: 20\n";
    let config = RaffiConfig::parse(mixed).expect("parse mixed line endings");
    let mut values = config.values().clone();
    values.general.font_size = Some(24);
    let error = apply(&config, &values).expect_err("mixed endings must fail");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("mixed line endings"), "{error}");

    let bare = "general:\n  theme: dark\r";
    let config = RaffiConfig::parse(bare).expect("parse bare CR");
    let mut values = config.values().clone();
    values.general.theme = Some("light".to_owned());
    let error = apply(&config, &values).expect_err("bare CR must fail");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("carriage return"), "{error}");
}

#[test]
fn yaml_ambiguous_scalars_are_quoted_and_round_trip() {
    let source = "general:\n  theme: dark\n  font_family: Inter\n";
    let config = RaffiConfig::parse(source).expect("parse affine Raffi");
    let tricky_values = [
        "foo: bar",
        "true",
        "False",
        "null",
        "~",
        "123",
        "1.5",
        "@at",
        "%percent",
        "&anchor",
        "*alias",
        "!tag",
        "|block",
        ">fold",
        "'quote",
        "\"double",
        "-dash",
        "?question",
        ":colon",
        "hash # comment",
        " padded ",
        "line\nbreak",
        "tab\there",
        "back\\slash",
        "quote\"x",
    ];
    for tricky in tricky_values {
        let mut values = config.values().clone();
        values.general.font_family = Some(tricky.to_owned());

        let rendered = apply(&config, &values).expect("apply ambiguous YAML scalar");

        let line = rendered
            .lines()
            .find(|line| line.trim_start().starts_with("font_family:"))
            .unwrap_or_else(|| panic!("missing font_family for {tricky:?}: {rendered}"));
        assert!(
            line.trim_start().starts_with("font_family: \""),
            "{tricky:?} was not quoted: {line}"
        );
        assert_eq!(
            rendered.lines().count(),
            source.lines().count(),
            "value injected a line for {tricky:?}: {rendered}"
        );
        let reparsed = RaffiConfig::parse(&rendered).expect("reparse ambiguous scalar");
        assert_eq!(
            reparsed.values().general.font_family.as_deref(),
            Some(tricky),
            "round-trip failed for {tricky:?}"
        );
    }
}

#[test]
fn yaml_flow_lists_keep_ambiguous_items_as_strings() {
    let source = "general:\n  fallbacks: []\n";
    let config = RaffiConfig::parse(source).expect("parse flow source");
    let items = vec![
        "addons.terminal".to_owned(),
        "foo: bar".to_owned(),
        "true".to_owned(),
        "null".to_owned(),
        "123".to_owned(),
        "@at".to_owned(),
        "a, b".to_owned(),
        "quote\"x".to_owned(),
        "back\\slash".to_owned(),
    ];
    let mut values = config.values().clone();
    values.general.fallbacks = items.clone();

    let rendered = apply(&config, &values).expect("apply ambiguous flow list");

    assert!(
        rendered.contains(
            "fallbacks: [addons.terminal, \"foo: bar\", \"true\", \"null\", \"123\", \"@at\", \"a, b\", \"quote\\\"x\", \"back\\\\slash\"]"
        ),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse flow list");
    assert_eq!(reparsed.values().general.fallbacks, items);
}

#[test]
fn real_yaml_parser_rejects_malformed_multi_document_and_non_mapping() {
    for source in [
        "general:\n  theme: [unclosed\n",
        "general:\n  theme: dark\n---\ngeneral:\n  theme: light\n",
        "- just\n- a list\n",
    ] {
        let error = RaffiConfig::parse(source).expect_err("invalid YAML must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
    }
}

#[test]
fn real_yaml_parser_rejects_invalid_managed_types() {
    for (source, field) in [
        ("general:\n  font_size: nope\n", "font_size"),
        ("general:\n  font_size: -1\n", "font_size"),
        ("general:\n  show_preview: \"true\"\n", "show_preview"),
        ("general:\n  opacity: dark\n", "opacity"),
        ("general:\n  fallbacks: nope\n", "fallbacks"),
        ("general:\n  theme_colors: nope\n", "theme_colors"),
        ("general:\n  preview:\n    colors: nope\n", "colors"),
        ("general:\n  main_view: nope\n", "main_view"),
        ("version: one\ngeneral:\n  theme: dark\n", "version"),
        (
            "general:\n  theme: dark\naddons:\n  web_searches: nope\n",
            "web_searches",
        ),
        (
            "general:\n  theme: dark\naddons:\n  clipboard:\n    enabled: nope\n",
            "enabled",
        ),
        ("general:\n  theme: dark\naddons: []\n", "addons"),
    ] {
        let error = RaffiConfig::parse(source).expect_err("invalid type must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
        assert!(
            error.to_string().contains(field),
            "error for {field} was {error}"
        );
    }
}

#[test]
fn accepts_upstream_top_level_mapping_and_preserves_unknown_keys() {
    let source = "# keep\nversion: 1\ngeneral:\n  theme: dark\n  unknown_general: 7\naddons:\n  clipboard:\n    enabled: true\n    max_items: 20\n  keyword_min_chars: 3\n  script_filters: []\n  text_snippets: []\nlaunchers:\n  firefox:\n    binary: firefox\n";
    let config = RaffiConfig::parse(source).expect("parse full Raffi config");
    assert_eq!(config.values().general.theme.as_deref(), Some("dark"));

    let mut values = config.values().clone();
    values.general.font_size = Some(22);
    let rendered = apply(&config, &values).expect("apply full Raffi config");

    for marker in [
        "# keep",
        "version: 1",
        "unknown_general: 7",
        "max_items: 20",
        "keyword_min_chars: 3",
        "script_filters: []",
        "text_snippets: []",
        "launchers:",
        "firefox:",
        "binary: firefox",
    ] {
        assert!(rendered.contains(marker), "lost {marker}: {rendered}");
    }
    let documents = yaml_rust2::YamlLoader::load_from_str(&rendered).expect("valid YAML");
    assert_eq!(documents.len(), 1);
    let reparsed = RaffiConfig::parse(rendered).expect("reparse full Raffi config");
    assert_eq!(reparsed.values().general.font_size, Some(22));
}

#[test]
fn section_header_comments_and_empty_flow_mappings_preserve_document_state() {
    let source = "version: 1\ngeneral: # General settings\n  theme: dark\n  unknown_general: 7\n  theme_colors: {} # palette\n  preview: {} # preview\naddons: {} # Addons\nwidgets:\n  keep: 1\n";
    let config = RaffiConfig::parse(source).expect("parse commented headers");
    assert_eq!(config.values().general.theme.as_deref(), Some("dark"));

    let mut values = config.values().clone();
    values.general.font_size = Some(24);
    values.general.theme_colors = Some(ThemeColors {
        accent: Some("#ff0000".to_owned()),
        ..ThemeColors::default()
    });
    values.general.preview = Some(Preview {
        font_size: Some(16),
        ..Preview::default()
    });
    let rendered = apply(&config, &values).expect("apply commented headers");

    for marker in [
        "version: 1",
        "general: # General settings",
        "unknown_general: 7",
        "font_size: 24",
        "theme_colors: # palette",
        "accent: \"#ff0000\"",
        "preview: # preview",
        "addons: {} # Addons",
        "widgets:",
        "keep: 1",
    ] {
        assert!(rendered.contains(marker), "missing {marker:?}: {rendered}");
    }
    let reparsed = RaffiConfig::parse(rendered).expect("reparse commented headers");
    assert_eq!(
        reparsed
            .values()
            .general
            .theme_colors
            .as_ref()
            .and_then(|colors| colors.accent.as_deref()),
        Some("#ff0000")
    );
    assert_eq!(
        reparsed
            .values()
            .general
            .preview
            .as_ref()
            .and_then(|preview| preview.font_size),
        Some(16)
    );

    let toggled = set_addon_enabled(reparsed.source(), "clipboard", true)
        .expect("toggle addon over empty inline mapping");
    assert!(toggled.contains("addons: # Addons"), "{toggled}");
    assert!(toggled.contains("clipboard:"), "{toggled}");
    assert!(toggled.contains("enabled: true"), "{toggled}");
    assert!(toggled.contains("unknown_general: 7"), "{toggled}");
    let reparsed = RaffiConfig::parse(toggled).expect("reparse toggled addon");
    assert_eq!(reparsed.values().general.font_size, Some(24));
}

#[test]
fn non_empty_flow_mappings_are_rejected_clearly() {
    for source in [
        "general: { theme: dark }\n",
        "general:\n  theme: dark\n  theme_colors: { accent: \"#fff\" }\n",
        "general:\n  theme: dark\naddons: { clipboard: { enabled: true } }\n",
    ] {
        let error = RaffiConfig::parse(source).expect_err("flow mapping must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
        assert!(
            error.to_string().contains("flow mapping"),
            "{source:?}: {error}"
        );
    }
    let error = set_addon_enabled(
        "version: 1\naddons: { clipboard: { enabled: true } }\n",
        "pass",
        true,
    )
    .expect_err("addon edit over flow mapping must fail");
    assert!(matches!(error, Error::Invalid(_)));
    assert!(error.to_string().contains("flow mapping"), "{error}");
}

#[test]
fn yaml_disallowed_controls_and_line_separators_are_rejected() {
    let source = "general:\n  theme: dark\n  fallbacks: []\n";
    let config = RaffiConfig::parse(source).expect("parse control source");
    let base = config.values().clone();
    for bad in controls::DISALLOWED {
        let mut scalar = base.clone();
        scalar.general.font_family = Some(bad.to_owned());
        let error = apply(&config, &scalar).expect_err("control scalar must fail");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");

        let mut list = base.clone();
        list.general.fallbacks = vec![bad.to_owned()];
        let error = apply(&config, &list).expect_err("control list item must fail");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");

        let mut web = base.clone();
        web.web_searches
            .push(desktop_settings_model::raffi::WebSearch {
                name: "search".to_owned(),
                keyword: "k".to_owned(),
                url: "https://example.test".to_owned(),
                icon: Some(bad.to_owned()),
                close_on_action: None,
            });
        let error = apply(&config, &web).expect_err("control web-search field must fail");
        assert!(matches!(error, Error::Invalid(_)), "{bad:?}: {error}");
    }
}

#[test]
fn yaml_apostrophes_and_embedded_hashes_follow_scalar_rules() {
    let source =
        "general:\n  theme: dark\n  font_family: O'Reilly # keep apostrophe\n  launch: a#b\n";
    let config = RaffiConfig::parse(source).expect("parse YAML scalar rules");
    assert_eq!(
        config.values().general.font_family.as_deref(),
        Some("O'Reilly")
    );
    assert_eq!(config.values().general.launch.as_deref(), Some("a#b"));
    assert_eq!(
        desktop_settings_model::raffi::yaml::get(source, &["general", "font_family"]).as_deref(),
        Some("O'Reilly")
    );
    assert_eq!(
        desktop_settings_model::raffi::yaml::get(source, &["general", "launch"]).as_deref(),
        Some("a#b")
    );

    let mut values = config.values().clone();
    values.general.font_family = Some("Inter".to_owned());
    values.general.launch = Some("auto".to_owned());
    let rendered = apply(&config, &values).expect("edit YAML scalar rules");
    assert!(
        rendered.contains("font_family: Inter # keep apostrophe"),
        "{rendered}"
    );
    assert!(rendered.contains("launch: auto\n"), "{rendered}");
    assert!(!rendered.contains("#b"), "{rendered}");
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse YAML scalar rules");
    assert_eq!(
        reparsed.values().general.font_family.as_deref(),
        Some("Inter")
    );
    assert_eq!(reparsed.values().general.launch.as_deref(), Some("auto"));
}

#[test]
fn managed_yaml_block_scalars_are_rejected_and_unknown_ones_survive() {
    for source in [
        "general:\n  theme: |-\n    nord\n",
        "general:\n  font_family: >\n    Inter\n",
        "general:\n  theme_colors:\n    accent: |\n      #fff\n",
        "general:\n  preview:\n    colors:\n      bg: |-\n        #000\n",
        "general:\n  fallbacks:\n    - |-\n      addons.terminal\n",
        "general:\n  theme: dark\naddons:\n  web_searches:\n    - name: |-\n        GitHub\n      keyword: gh\n      url: https://example.test\n      close_on_action: false\n",
    ] {
        let error = RaffiConfig::parse(source).expect_err("managed block scalar must fail");
        assert!(matches!(error, Error::Invalid(_)), "{source:?}: {error}");
        assert!(
            error.to_string().contains("block scalar"),
            "{source:?}: {error}"
        );
    }

    let error = desktop_settings_model::raffi::yaml::set(
        "general:\n  theme: |-\n    nord\n",
        &["general", "theme"],
        Some("dark"),
    )
    .expect_err("editing a block scalar must fail instead of leaving its body");
    assert!(error.to_string().contains("block scalar"), "{error}");

    let error = desktop_settings_model::raffi::yaml::set(
        "general:\n  theme: |-\n    nord\n",
        &["general", "theme"],
        None,
    )
    .expect_err("removing a block scalar must fail instead of leaving its body");
    assert!(error.to_string().contains("block scalar"), "{error}");

    let source = "general:\n  theme: dark\n  custom_note: |-\n    keep\n    lines\naddons:\n  clipboard:\n    enabled: true\n";
    let config = RaffiConfig::parse(source).expect("unknown block scalar is preserved");
    let mut values = config.values().clone();
    values.general.theme = Some("light".to_owned());
    let rendered = apply(&config, &values).expect("edit around unknown block scalar");
    assert!(rendered.contains("theme: light"), "{rendered}");
    assert!(
        rendered.contains("custom_note: |-\n    keep\n    lines"),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse with unknown block scalar");
    assert_eq!(reparsed.values().general.theme.as_deref(), Some("light"));
}

#[test]
fn yaml_comment_scanning_handles_quoted_flow_lists() {
    let source = "general:\n  theme: dark\n  fallbacks: [\"a # b\"] # keep flow\n";
    assert_eq!(
        desktop_settings_model::raffi::yaml::get(source, &["general", "fallbacks"]).as_deref(),
        Some("[\"a # b\"]")
    );
    let config = RaffiConfig::parse(source).expect("parse quoted flow list");
    assert_eq!(config.values().general.fallbacks, ["a # b"]);

    let mut values = config.values().clone();
    values.general.fallbacks = vec!["x".to_owned()];
    let rendered = apply(&config, &values).expect("edit quoted flow list");
    assert!(
        rendered.contains("fallbacks: [x] # keep flow"),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse edited flow list");
    assert_eq!(reparsed.values().general.fallbacks, ["x"]);
}
