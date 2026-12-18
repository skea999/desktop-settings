//! Raffi web-search list parsing and replacement.

use desktop_settings_model::raffi::RaffiConfig;
use desktop_settings_model::raffi::WebSearch;
use desktop_settings_model::raffi::apply::apply;

const SAMPLE: &str = "general:\n  theme: dark\naddons:\n  clipboard:\n    enabled: true\n  web_searches:\n    - name: \"GitHub\"\n      keyword: \"gh\"\n      url: \"https://github.com/search?q={query}\"\n      icon: \"github\"\n";

#[test]
fn parses_and_replaces_web_searches() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse raffi");
    let searches = &config.values().web_searches;
    assert_eq!(searches.len(), 1);
    assert_eq!(searches[0].name, "GitHub");
    assert_eq!(searches[0].keyword, "gh");

    let mut values = config.values().clone();
    values.web_searches.push(WebSearch {
        name: "DuckDuckGo".to_owned(),
        keyword: "ddg".to_owned(),
        url: "https://duckduckgo.com/?q={query}".to_owned(),
        icon: None,
        close_on_action: Some(false),
    });
    let rendered = apply(&config, &values).expect("apply raffi");

    assert!(rendered.contains("clipboard:"), "{rendered}");
    assert!(rendered.contains("DuckDuckGo"), "{rendered}");
    assert!(rendered.contains("keyword: ddg"), "{rendered}");
    let reparsed = RaffiConfig::parse(rendered).expect("reparse");
    assert_eq!(reparsed.values().web_searches.len(), 2);
}

#[test]
fn web_search_scalars_quote_ambiguous_values_and_escape_controls() {
    let config = RaffiConfig::parse(SAMPLE).expect("parse raffi");
    let mut values = config.values().clone();
    values.web_searches.clear();
    values.web_searches.push(WebSearch {
        name: "true".to_owned(),
        keyword: "foo: bar".to_owned(),
        url: "https://duckduckgo.com/?q={query}\nline2".to_owned(),
        icon: Some("null".to_owned()),
        close_on_action: Some(false),
    });

    let rendered = apply(&config, &values).expect("apply web search");

    assert!(rendered.contains("name: \"true\""), "{rendered}");
    assert!(rendered.contains("keyword: \"foo: bar\""), "{rendered}");
    assert!(
        rendered.contains("url: \"https://duckduckgo.com/?q={query}\\nline2\""),
        "{rendered}"
    );
    assert!(rendered.contains("icon: \"null\""), "{rendered}");
    assert_eq!(
        rendered.lines().count(),
        11,
        "escaped newline introduced a line break: {rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse web search");
    assert_eq!(reparsed.values().web_searches, values.web_searches);
}

#[test]
fn web_search_replacement_preserves_crlf_line_endings() {
    let source = "general:\r\n  theme: dark\r\naddons:\r\n  web_searches:\r\n    - name: \"GitHub\"\r\n      keyword: \"gh\"\r\n      url: \"https://github.com\"\r\n      icon: \"github\"\r\n      close_on_action: false\r\n";
    let config = RaffiConfig::parse(source).expect("parse CRLF web search");
    let mut values = config.values().clone();
    values.web_searches[0].keyword = "code".to_owned();

    let rendered = apply(&config, &values).expect("apply CRLF web search");

    assert!(
        rendered.starts_with("general:\r\n  theme: dark\r\naddons:\r\n  web_searches:\r\n"),
        "{rendered:?}"
    );
    assert!(!rendered.replace("\r\n", "").contains('\n'), "{rendered:?}");
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse CRLF web search");
    assert_eq!(reparsed.values().web_searches[0].keyword, "code");
}

#[test]
fn web_search_edits_and_removals_preserve_trailing_comments() {
    let source = "general:\n  theme: dark\naddons:\n  web_searches:\n    - name: \"GitHub\"\n      keyword: \"gh\"\n      url: \"https://github.com\"\n\n  # keep trailing comment\n  clipboard:\n    enabled: true\n";
    let config = RaffiConfig::parse(source).expect("parse web search comments");
    let mut values = config.values().clone();
    values.web_searches[0].keyword = "code".to_owned();

    let rendered = apply(&config, &values).expect("edit web searches");
    assert!(rendered.contains("keyword: code"), "{rendered}");
    assert!(
        rendered.contains("  # keep trailing comment\n  clipboard:"),
        "{rendered}"
    );
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse edited web searches");
    assert_eq!(reparsed.values().web_searches[0].keyword, "code");

    values.web_searches.clear();
    let removed = apply(&config, &values).expect("remove web searches");
    assert!(!removed.contains("web_searches:"), "{removed}");
    assert!(
        removed.contains("\n\n  # keep trailing comment\n  clipboard:"),
        "{removed}"
    );
    let reparsed = RaffiConfig::parse(&removed).expect("reparse removed web searches");
    assert!(reparsed.values().web_searches.is_empty());
}

#[test]
fn web_search_replacement_preserves_inner_and_inline_comments() {
    let source = "general:\n  theme: dark\naddons:\n  web_searches: # header keep\n    # inner keep\n    - name: \"GitHub\" # inline keep\n      keyword: \"gh\"\n      url: \"https://github.com\"\n  clipboard:\n    enabled: true\n";
    let config = RaffiConfig::parse(source).expect("parse commented web searches");
    let mut values = config.values().clone();
    values.web_searches[0].keyword = "code".to_owned();

    let rendered = apply(&config, &values).expect("edit commented web searches");
    assert!(
        rendered.contains("web_searches: # header keep"),
        "{rendered}"
    );
    assert!(rendered.contains("# inner keep"), "{rendered}");
    assert!(rendered.contains("# inline keep"), "{rendered}");
    assert!(rendered.contains("keyword: code"), "{rendered}");
    let reparsed = RaffiConfig::parse(&rendered).expect("reparse commented web searches");
    assert_eq!(reparsed.values().web_searches[0].keyword, "code");

    values.web_searches.clear();
    let removed = apply(&config, &values).expect("remove commented web searches");
    assert!(!removed.contains("web_searches:"), "{removed}");
    for marker in ["# header keep", "# inner keep", "# inline keep"] {
        assert!(removed.contains(marker), "missing {marker}: {removed}");
    }
    let reparsed = RaffiConfig::parse(&removed).expect("reparse removed commented web searches");
    assert!(reparsed.values().web_searches.is_empty());
    assert_eq!(reparsed.values().general.theme.as_deref(), Some("dark"));
}
