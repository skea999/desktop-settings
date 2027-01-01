//! log-notify model parse, validation, and lossless TOML tests.

use desktop_settings_model::log_notify::{self, LogNotifyConfig, LogNotifyValues, Urgency};

const CONFIG: &str = r#"# keep comment
[general]
line_cap_bytes = 4096
dropped_log = "/var/log/dropped.log"
dropped_log_max_bytes = 1048576
dropped_log_backups = 3

[[source]]
path = "/var/log/a.log"
pattern = "ERROR (?P<code>[0-9]+)"
summary = "error {code}"
body = "{line}"
urgency = "critical"
cooldown_secs = 30
queue_capacity = 20
enabled = false
"#;

#[test]
fn parses_and_validates_defaults() {
    let config = LogNotifyConfig::parse(CONFIG).expect("valid");
    let values = config.values();
    assert_eq!(values.sources.len(), 1);
    let source = &values.sources[0];
    assert_eq!(source.urgency, Some(Urgency::Critical));
    assert_eq!(source.cooldown_secs, Some(30));
    assert_eq!(source.queue_capacity, Some(20));
    assert_eq!(source.enabled, Some(false));
    assert_eq!(source.path.as_deref(), Some("/var/log/a.log"));
    assert_eq!(
        values
            .general
            .as_ref()
            .and_then(|g| g.dropped_log_max_bytes),
        Some(1_048_576)
    );
    assert_eq!(
        values.general.as_ref().and_then(|g| g.dropped_log_backups),
        Some(3)
    );
}

#[test]
fn rejects_bad_paths_regexes_templates_and_bounds() {
    for (needle, text) in [
        ("at least one", "[general]\nline_cap_bytes = 4096\n"),
        (
            "absolute",
            "[[source]]\npath = \"rel.log\"\npattern = \"x\"\nsummary = \"s\"\n",
        ),
        (
            "regex",
            "[[source]]\npath = \"/var/log/a.log\"\npattern = \"(\"\nsummary = \"s\"\n",
        ),
        (
            "reserved",
            "[[source]]\npath = \"/var/log/a.log\"\npattern = \"(?P<line>x)\"\nsummary = \"s\"\n",
        ),
        (
            "unknown placeholder",
            "[[source]]\npath = \"/var/log/a.log\"\npattern = \"x\"\nsummary = \"{missing}\"\n",
        ),
        (
            "queue_capacity",
            "[[source]]\npath = \"/var/log/a.log\"\npattern = \"x\"\nsummary = \"s\"\nqueue_capacity = 101\n",
        ),
        (
            "dropped_log_max_bytes",
            "[general]\ndropped_log_max_bytes = 67108865\n[[source]]\npath = \"/var/log/a.log\"\npattern = \"x\"\nsummary = \"s\"\n",
        ),
        (
            "dropped_log_backups",
            "[general]\ndropped_log_backups = 11\n[[source]]\npath = \"/var/log/a.log\"\npattern = \"x\"\nsummary = \"s\"\n",
        ),
    ] {
        let err = LogNotifyConfig::parse(text).expect_err(needle);
        assert!(err.to_string().contains(needle), "{err}");
    }
}

#[test]
fn losslessly_updates_general_and_source_list() {
    let config = LogNotifyConfig::parse(CONFIG).expect("parse");
    let mut values = config.values().clone();
    let general = values.general.as_mut().expect("general");
    general.line_cap_bytes = Some(8192);
    general.dropped_log_max_bytes = Some(0);
    general.dropped_log_backups = Some(0);
    values.sources[0].enabled = Some(true);
    values.sources.push(log_notify::Source {
        path: Some("/var/log/b.log".to_owned()),
        pattern: Some("WARN".to_owned()),
        summary: Some("warn".to_owned()),
        ..Default::default()
    });
    let rendered = log_notify::apply::apply(&config, &values).expect("apply");
    assert!(rendered.contains("# keep comment"));
    assert!(rendered.contains("line_cap_bytes = 8192"));
    assert!(rendered.contains("dropped_log_max_bytes = 0"));
    assert!(rendered.contains("dropped_log_backups = 0"));
    assert!(rendered.contains("enabled = true"));
    assert!(rendered.contains("/var/log/b.log"));
    LogNotifyConfig::parse(rendered).expect("reparse");
}

#[test]
fn deserializes_defaults_for_optional_source_fields() {
    let values: LogNotifyValues =
        toml::from_str("[[source]]\npath = \"/var/log/a.log\"\npattern = \"x\"\nsummary = \"s\"\n")
            .expect("parse values");
    assert_eq!(values.sources.len(), 1);
    assert_eq!(values.sources[0].urgency, None);
    assert_eq!(values.sources[0].queue_capacity, None);
}
