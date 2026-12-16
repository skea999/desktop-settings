//! ReGreet typed model round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::regreet::{RegreetConfig, apply::apply};

const SAMPLE: &str = "# keep\nskip_selection = false\n\n[background]\npath = \"/usr/share/backgrounds/greeter.jpg\"\nfit = \"Contain\"\n\n[env]\nMOZ_ENABLE_WAYLAND = \"1\"\n\n[GTK]\napplication_prefer_dark_theme = true\nfont_name = \"Cantarell 16\"\n\n[commands]\nreboot = [\"systemctl\", \"reboot\"]\n\n[appearance]\ngreeting_msg = \"Welcome back!\"\n\n[widget.clock]\nformat = \"%a %H:%M\"\nresolution = \"500ms\"\nlabel_width = 150\n";

#[test]
fn reads_all_groups() {
    let config = RegreetConfig::parse(SAMPLE).expect("parse ReGreet");
    let values = config.values();

    assert_eq!(values.skip_selection, Some(false));
    assert_eq!(
        values.background.as_ref().unwrap().fit.as_deref(),
        Some("Contain")
    );
    assert_eq!(
        values
            .env
            .as_ref()
            .unwrap()
            .get("MOZ_ENABLE_WAYLAND")
            .map(String::as_str),
        Some("1")
    );
    assert_eq!(
        values.gtk.as_ref().unwrap().font_name.as_deref(),
        Some("Cantarell 16")
    );
    assert_eq!(
        values.commands.as_ref().unwrap().reboot.as_deref(),
        Some(&["systemctl".to_owned(), "reboot".to_owned()][..])
    );
    assert_eq!(
        values
            .widget
            .as_ref()
            .unwrap()
            .clock
            .as_ref()
            .unwrap()
            .label_width,
        Some(150)
    );
}

#[test]
fn unchanged_apply_is_byte_identical() {
    let source = format!("{SAMPLE}\n[future]\nflag = true\n");
    let config = RegreetConfig::parse(source.clone()).expect("parse ReGreet");

    let rendered = apply(&config, config.values()).expect("apply unchanged");

    assert_eq!(rendered, source);
}

#[test]
fn apply_preserves_comments_and_unknown_keys() {
    let source = format!("{SAMPLE}\n[future]\nflag = true\n");
    let config = RegreetConfig::parse(source).expect("parse ReGreet");
    let mut values = config.values().clone();
    values.skip_selection = Some(true);
    values
        .env
        .as_mut()
        .unwrap()
        .insert("SHELL".to_owned(), "/bin/sh".to_owned());

    let rendered = apply(&config, &values).expect("apply ReGreet");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("[future]"));
    assert!(rendered.contains("flag = true"));
    let reparsed = RegreetConfig::parse(rendered).expect("reparse ReGreet");
    let reparsed = reparsed.values();
    assert_eq!(reparsed.skip_selection, Some(true));
    assert_eq!(
        reparsed
            .env
            .as_ref()
            .unwrap()
            .get("SHELL")
            .map(String::as_str),
        Some("/bin/sh")
    );
}

#[test]
fn removing_a_value_removes_the_key() {
    let config = RegreetConfig::parse(SAMPLE).expect("parse ReGreet");
    let mut values = config.values().clone();
    values.background.as_mut().unwrap().fit = None;

    let rendered = apply(&config, &values).expect("apply ReGreet");

    let reparsed = RegreetConfig::parse(rendered).expect("reparse ReGreet");
    assert!(reparsed.values().background.as_ref().unwrap().fit.is_none());
}

#[test]
fn invalid_toml_is_an_error() {
    let error = RegreetConfig::parse("[background\n").expect_err("invalid TOML");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn inline_table_edit_merges_managed_key_and_keeps_unknowns_and_comment() {
    let source = "# keep\nappearance = { greeting_msg = \"Welcome\", custom = 1 } # inline note\n";
    let config = RegreetConfig::parse(source).expect("parse inline appearance");
    let mut values = config.values().clone();
    values.appearance.as_mut().expect("appearance").greeting_msg = Some("Hello there".to_owned());

    let rendered = apply(&config, &values).expect("apply inline appearance");

    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(
        rendered.contains("greeting_msg = \"Hello there\""),
        "{rendered}"
    );
    assert!(rendered.contains("custom = 1"), "{rendered}");
    assert!(rendered.contains("# inline note"), "{rendered}");
    assert!(!rendered.contains("\"Welcome\""), "{rendered}");
    let reparsed = RegreetConfig::parse(&rendered).expect("reparse inline appearance");
    assert_eq!(
        reparsed
            .values()
            .appearance
            .as_ref()
            .unwrap()
            .greeting_msg
            .as_deref(),
        Some("Hello there")
    );
}

#[test]
fn strict_validation_rejects_empty_default_only_and_invalid_values() {
    for source in [
        "",
        "# comment only\n",
        "[future]\nflag = true\n",
        "[background]\n",
        "[background]\nfit = \"Stretch\"\n",
        "[background]\npath = \"\"\n",
        "[appearance]\ngreeting_msg = \"line\\u{2029}break\"\n",
        "[env]\n\"BAD=KEY\" = \"value\"\n",
        "[commands]\nreboot = []\n",
        "[widget.clock]\nresolution = \"soon\"\n",
        "[widget.clock]\nresolution = \"0ms\"\n",
        "[widget.clock]\nlabel_width = -1\n",
        "[widget.clock]\ntimezone = \"America/../Nowhere\"\n",
        "[widget.clock]\nlocale = \"en US\"\n",
        "[widget.clock]\njustification = \"sideways\"\n",
        "[widget.clock]\nvalign = \"middle\"\n",
        "[widget.clock]\nhalign = \"middle\"\n",
    ] {
        assert!(
            RegreetConfig::parse(source).is_err(),
            "expected invalid ReGreet: {source:?}"
        );
    }
    assert!(RegreetConfig::parse_unvalidated("").is_ok());
    assert!(RegreetConfig::parse("[widget.clock]\nlabel_width = 150\n").is_ok());
    assert!(RegreetConfig::parse("[background]\nfit = \"Cover\"\n").is_ok());

    let config = RegreetConfig::parse(SAMPLE).expect("parse valid ReGreet");
    let mut values = config.values().clone();
    values.background.as_mut().unwrap().fit = Some("Stretch".to_owned());
    assert!(apply(&config, &values).is_err());
}
