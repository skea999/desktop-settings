//! greetd typed model round-trips.

use desktop_settings_model::Error;
use desktop_settings_model::greetd::{GreetdConfig, apply::apply};

const SAMPLE: &str = "# keep\n[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n\n[initial_session]\ncommand = \"sway\"\nuser = \"alice\"\n";

#[test]
fn reads_terminal_general_and_sessions() {
    let config = GreetdConfig::parse(SAMPLE).expect("parse greetd");
    let values = config.values();

    assert_eq!(
        values.terminal.as_ref().unwrap().vt.as_ref().unwrap(),
        &toml::Value::Integer(1)
    );
    assert_eq!(
        values.default_session.as_ref().unwrap().command.as_deref(),
        Some("agreety --cmd /bin/sh")
    );
    assert_eq!(
        values.initial_session.as_ref().unwrap().user.as_deref(),
        Some("alice")
    );
}

#[test]
fn unchanged_apply_is_byte_identical() {
    let source = format!("{SAMPLE}\n[future]\nflag = true\n");
    let config = GreetdConfig::parse(source.clone()).expect("parse greetd");

    let rendered = apply(&config, config.values()).expect("apply unchanged");

    assert_eq!(rendered, source);
}

#[test]
fn apply_preserves_comments_and_changes_one_field() {
    let config = GreetdConfig::parse(SAMPLE).expect("parse greetd");
    let mut values = config.values().clone();
    values.default_session.as_mut().unwrap().user = Some("nobody".to_owned());

    let rendered = apply(&config, &values).expect("apply greetd");

    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("user = \"nobody\""));
    let reparsed = GreetdConfig::parse(rendered).expect("reparse greetd");
    assert_eq!(
        reparsed
            .values()
            .default_session
            .as_ref()
            .unwrap()
            .user
            .as_deref(),
        Some("nobody")
    );
}

#[test]
fn invalid_toml_is_an_error() {
    let error = GreetdConfig::parse("[terminal\n").expect_err("invalid TOML");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn strict_validation_rejects_empty_bogus_vt_and_missing_sections() {
    for source in [
        "",
        "# comment only\n",
        "[terminal]\nvt = \"bogus\"\n[default_session]\ncommand = \"true\"\n",
        "[terminal]\nvt = 0\n[default_session]\ncommand = \"true\"\n",
        "[terminal]\nvt = 64\n[default_session]\ncommand = \"true\"\n",
        "[terminal]\nvt = true\n[default_session]\ncommand = \"true\"\n",
        "[terminal]\nvt = 1\n",
        "[terminal]\nvt = 1\n[default_session]\n",
        "[terminal]\nvt = 1\n[default_session]\ncommand = \"\"\n",
        "[terminal]\nvt = 1\n[default_session]\ncommand = \"true\"\nuser = \"\"\n",
        "[terminal]\nvt = 1\n[default_session]\ncommand = \"true\"\n[initial_session]\ncommand = \"sway\"\n",
        "[terminal]\nvt = 1\n[default_session]\ncommand = \"true\\u{2028}next\"\n",
    ] {
        assert!(
            GreetdConfig::parse(source).is_err(),
            "expected invalid greetd: {source:?}"
        );
    }
    assert!(GreetdConfig::parse_unvalidated("").is_ok());
    assert!(
        GreetdConfig::parse(
            "[terminal]\nvt = \"next\"\n[default_session]\ncommand = \"agreety\"\n"
        )
        .is_ok()
    );

    let config = GreetdConfig::parse(SAMPLE).expect("parse valid greetd");
    let mut values = config.values().clone();
    values.terminal.as_mut().unwrap().vt = Some(toml::Value::String("bogus".to_owned()));
    assert!(apply(&config, &values).is_err());
}
