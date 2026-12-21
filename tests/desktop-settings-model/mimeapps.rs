//! mimeapps.list parsing and lossless application.

use std::collections::BTreeMap;

use desktop_settings_model::mimeapps::{MimeappsConfig, MimeappsValues, apply};

const SAMPLE: &str = "# keep\n[Default Applications]\ntext/html=firefox.desktop\napplication/pdf=zathura.desktop;\n\n[Added Associations]\ntext/html=firefox.desktop;\n\n[Removed Associations]\nimage/png=bad.desktop;\n";

#[test]
fn reads_only_the_default_section() {
    let config = MimeappsConfig::parse(SAMPLE).expect("parse mimeapps");
    let defaults = &config.values().defaults;

    assert_eq!(defaults.get("text/html").unwrap(), &["firefox.desktop"]);
    assert_eq!(
        defaults.get("application/pdf").unwrap(),
        &["zathura.desktop"]
    );
    assert!(!defaults.contains_key("image/png"));
}

#[test]
fn set_replaces_one_value_and_preserves_everything_else() {
    let config = MimeappsConfig::parse(SAMPLE).expect("parse mimeapps");
    let mut values = config.values().clone();
    values
        .defaults
        .insert("text/html".to_owned(), vec!["chromium.desktop".to_owned()]);
    values
        .defaults
        .insert("image/png".to_owned(), vec!["loupe.desktop".to_owned()]);

    let rendered = apply(&config, &values).expect("apply mimeapps");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("text/html=chromium.desktop"));
    assert!(rendered.contains("image/png=loupe.desktop"));
    assert!(rendered.contains("[Added Associations]"));
    assert!(rendered.contains("[Removed Associations]"));
    let reparsed = MimeappsConfig::parse(rendered).expect("reparse mimeapps");
    assert_eq!(
        reparsed.values().defaults.get("image/png").unwrap(),
        &["loupe.desktop"]
    );
}

#[test]
fn reset_removes_only_that_key() {
    let config = MimeappsConfig::parse(SAMPLE).expect("parse mimeapps");
    let mut values = config.values().clone();
    values.defaults.remove("application/pdf");

    let rendered = apply(&config, &values).expect("apply mimeapps");

    assert!(!rendered.contains("application/pdf"));
    assert!(rendered.contains("text/html=firefox.desktop"));
    assert!(rendered.contains("[Added Associations]"));
}

#[test]
fn creates_the_section_for_a_missing_file() {
    let config = MimeappsConfig::parse("").expect("parse empty");
    let mut defaults = BTreeMap::new();
    defaults.insert(
        "application/pdf".to_owned(),
        vec!["zathura.desktop".to_owned()],
    );
    let values = MimeappsValues { defaults };

    let rendered = apply(&config, &values).expect("apply mimeapps");

    assert_eq!(
        rendered,
        "[Default Applications]\napplication/pdf=zathura.desktop"
    );
}

#[test]
fn apply_preserves_crlf_line_endings() {
    let source = "# keep\r\n[Default Applications]\r\ntext/html=firefox.desktop\r\napplication/pdf=zathura.desktop;\r\n\r\n[Added Associations]\r\ntext/html=firefox.desktop;\r\n";
    let config = MimeappsConfig::parse(source).expect("parse CRLF mimeapps");
    let mut values = config.values().clone();
    values.defaults.get_mut("text/html").unwrap()[0] = "chromium.desktop".to_owned();
    values
        .defaults
        .insert("image/png".to_owned(), vec!["loupe.desktop".to_owned()]);

    let rendered = apply(&config, &values).expect("apply CRLF mimeapps");

    let expected = "# keep\r\n[Default Applications]\r\ntext/html=chromium.desktop\r\napplication/pdf=zathura.desktop;\r\nimage/png=loupe.desktop\r\n\r\n[Added Associations]\r\ntext/html=firefox.desktop;\r\n";
    assert_eq!(rendered, expected);
}

#[test]
fn duplicate_keys_apply_updates_all_occurrences() {
    let source = "# keep\n[Default Applications]\ntext/html=firefox.desktop\ntext/html=chromium.desktop\n\n[Added Associations]\ntext/html=firefox.desktop;\n";
    let config = MimeappsConfig::parse(source).expect("parse duplicate keys");
    assert_eq!(
        config.values().defaults.get("text/html").unwrap(),
        &["chromium.desktop"]
    );
    let mut values = config.values().clone();
    values
        .defaults
        .insert("text/html".to_owned(), vec!["eww.desktop".to_owned()]);

    let rendered = apply(&config, &values).expect("update duplicate keys");

    assert_eq!(rendered.matches("text/html=eww.desktop").count(), 2);
    assert!(
        !rendered
            .lines()
            .any(|line| line.trim() == "text/html=firefox.desktop")
    );
    assert!(!rendered.contains("text/html=chromium.desktop"));
    assert!(
        rendered.contains("[Added Associations]\ntext/html=firefox.desktop;"),
        "{rendered}"
    );
    let reparsed = MimeappsConfig::parse(&rendered).expect("reparse updated duplicates");
    assert_eq!(
        reparsed.values().defaults.get("text/html").unwrap(),
        &["eww.desktop"]
    );
}

#[test]
fn duplicate_keys_apply_removes_all_occurrences() {
    let source = "# keep\n[Default Applications]\ntext/html=firefox.desktop\ntext/html=chromium.desktop\napplication/pdf=zathura.desktop\n";
    let config = MimeappsConfig::parse(source).expect("parse duplicate keys");
    let mut values = config.values().clone();
    values.defaults.remove("text/html");

    let rendered = apply(&config, &values).expect("remove duplicate keys");

    assert!(!rendered.contains("text/html=firefox.desktop"));
    assert!(!rendered.contains("text/html=chromium.desktop"));
    assert!(rendered.contains("application/pdf=zathura.desktop"));
    let reparsed = MimeappsConfig::parse(&rendered).expect("reparse removed duplicates");
    assert!(!reparsed.values().defaults.contains_key("text/html"));
}

#[test]
fn validates_desktop_ids() {
    use desktop_settings_model::mimeapps::validate_desktop_id;

    assert!(validate_desktop_id("firefox.desktop").is_ok());
    assert!(validate_desktop_id("firefox").is_err());
    assert!(validate_desktop_id("../firefox.desktop").is_err());
    assert!(validate_desktop_id("sub/firefox.desktop").is_err());
}
