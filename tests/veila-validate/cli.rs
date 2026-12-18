//! Black-box tests for `veila-validate`.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, run as run_validator, run_bounded, stderr, stdout, temp_root};

const BIN: &str = env!("CARGO_BIN_EXE_veila-validate");

fn run(args: &[&str]) -> Output {
    run_validator(BIN, args)
}

fn temp_case(name: &str) -> PathBuf {
    temp_root("veila-validate", name)
}

#[test]
fn version_and_help_exit_zero() {
    let version = run(&["--version"]);
    assert!(version.status.success());
    assert!(stdout(&version).contains("veila-validate"));
    assert!(stdout(&version).contains("0.6.0"));

    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("usage: veila-validate"));
}

#[test]
fn valid_fixture_exits_zero_with_json_report() {
    let path = fixture("veila-validate", "valid-full.toml");
    let output = run(&[path.to_str().expect("utf8"), "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));
    assert!(stdout(&output).contains("\"errors\": []"));
    assert!(stdout(&output).contains("\"warnings\": []"));
}

#[test]
fn unknown_keys_are_warnings_in_json() {
    let path = fixture("veila-validate", "unknown-key.toml");
    let output = run(&[path.to_str().expect("utf8"), "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));
    assert!(stdout(&output).contains("unknown configuration key"));
}

#[test]
fn invalid_fixture_exits_one() {
    for name in [
        "invalid-color.toml",
        "invalid-enum.toml",
        "invalid-syntax.toml",
    ] {
        let path = fixture("veila-validate", name);
        let output = run(&[path.to_str().expect("utf8"), "--json"]);
        assert_eq!(output.status.code(), Some(1), "{name}");
        assert!(stdout(&output).contains("\"valid\": false"), "{name}");
        assert!(stdout(&output).contains("\"message\""), "{name}");
    }
}

#[test]
fn truncated_report_still_emits_valid_json() {
    let root = temp_case("truncated-json");
    let config = root.join("config.toml");
    let mut source = String::new();
    for index in 0..300 {
        source.push_str(&format!("unknown_key_{index} = {index}\n"));
    }
    fs::write(&config, source).expect("write truncated config");
    let output = run(&[config.to_str().expect("utf8"), "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse JSON");
    assert_eq!(
        report.get("valid").and_then(serde_json::Value::as_bool),
        Some(true)
    );
    let warnings = report
        .get("warnings")
        .and_then(|v| v.as_array())
        .expect("warnings");
    assert_eq!(warnings.len(), 201);
    let last = warnings
        .last()
        .and_then(|w| w.get("message"))
        .and_then(|m| m.as_str());
    assert!(last.is_some_and(|message| message.contains("truncated")));
}

#[test]
fn missing_file_and_usage_errors_exit_two() {
    let missing = run(&["/nonexistent/veila/config.toml"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stderr(&missing).contains("cannot read"));

    let usage = run(&[]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(stderr(&usage).contains("missing configuration path"));

    let extra = run(&["a", "b"]);
    assert_eq!(extra.status.code(), Some(2));

    let option = run(&["--bogus", "a"]);
    assert_eq!(option.status.code(), Some(2));
}

#[test]
fn oversized_and_non_utf8_inputs_are_rejected_without_panicking() {
    let root = temp_case("limits");
    let large = root.join("large.toml");
    let mut bytes = vec![b' '; 1024 * 1024 + 1];
    bytes.extend_from_slice(b"#");
    fs::write(&large, bytes).expect("write large fixture");
    let output = run(&[large.to_str().expect("utf8")]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("larger than 1 MiB"));

    let invalid_utf8 = root.join("invalid-utf8.toml");
    fs::write(&invalid_utf8, [0xff, 0xfe, 0xfd]).expect("write invalid utf8");
    let output = run(&[invalid_utf8.to_str().expect("utf8"), "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("not valid UTF-8"));
}

#[test]
fn config_relative_theme_and_include_validate_from_path_and_base_dir() {
    let layers = fixture("veila-validate", "layers");
    let config = layers.join("config.toml");
    let output = run(&[config.to_str().expect("utf8")]);
    assert!(output.status.success(), "{}", stderr(&output));

    let root = temp_case("base-dir");
    let draft = root.join("draft.toml");
    fs::write(
        &draft,
        "theme = \"custom\"\ninclude = \"colors.toml\"\n\n[background]\nmode = \"solid\"\ncolor = \"#000000\"\n",
    )
    .expect("write draft");
    let output = run(&[
        draft.to_str().expect("utf8"),
        "--json",
        "--base-dir",
        layers.to_str().expect("utf8"),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));

    let output = run(&[
        draft.to_str().expect("utf8"),
        "--base-dir",
        root.to_str().expect("utf8"),
    ]);
    assert_eq!(output.status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn fifo_main_and_include_inputs_fail_fast() {
    let root = temp_case("fifo");
    let fifo = root.join("config.fifo");
    let status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed");
    let output = run_bounded(BIN, &[fifo.to_str().expect("utf8")], Duration::from_secs(5));
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("not a regular file"),
        "{}",
        stderr(&output)
    );

    let include_fifo = root.join("include.fifo");
    let status = Command::new("mkfifo")
        .arg(&include_fifo)
        .status()
        .expect("run mkfifo include");
    assert!(status.success(), "mkfifo include failed");
    let config = root.join("config.toml");
    fs::write(&config, "include = \"include.fifo\"\n").expect("write config");
    let output = run_bounded(
        BIN,
        &[config.to_str().expect("utf8"), "--json"],
        Duration::from_secs(5),
    );
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("not a regular file"),
        "{}",
        stdout(&output)
    );
}
