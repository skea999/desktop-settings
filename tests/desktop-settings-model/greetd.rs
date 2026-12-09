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
