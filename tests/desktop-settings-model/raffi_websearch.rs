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
