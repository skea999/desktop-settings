//! Process-level tests for the greetd-validate binary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, run_bounded, temp_root};

const PROGRAM: &str = env!("CARGO_BIN_EXE_greetd-validate");

fn invoke(args: &[&str]) -> std::process::Output {
    Command::new(PROGRAM)
        .args(args)
        .output()
        .expect("run greetd-validate")
}

fn out(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn err(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn binaries_announce_version_and_usage() {
    let flag = invoke(&["--version"]);
    assert!(flag.status.success());
    assert!(out(&flag).contains("greetd-validate"));
    assert!(out(&flag).contains("0.10.3"));

    let short = invoke(&["-V"]);
    assert_eq!(short.status.code(), Some(0));

    let usage = invoke(&["--help"]);
    assert_eq!(usage.status.code(), Some(0));
    assert!(out(&usage).contains("usage: greetd-validate <path> [--json]"));
}

#[test]
fn json_report_for_valid_fixture_is_clean() {
    let path = fixture("greetd-validate", "valid-full.toml");
    let outcome = invoke(&[path.to_str().expect("utf8"), "--json"]);
    assert!(outcome.status.success(), "{}", err(&outcome));
    let json: serde_json::Value = serde_json::from_str(&out(&outcome)).expect("JSON");
    assert_eq!(json["valid"], true);
    assert_eq!(json["errors"].as_array().map(Vec::len), Some(0));
    assert_eq!(json["warnings"].as_array().map(Vec::len), Some(0));
}

#[test]
fn warnings_keep_exit_zero_and_are_serialized() {
    let path = fixture("greetd-validate", "unknown-key.toml");
    let outcome = invoke(&[path.to_str().expect("utf8"), "--json"]);
    assert_eq!(outcome.status.code(), Some(0), "{}", err(&outcome));
    let json: serde_json::Value = serde_json::from_str(&out(&outcome)).expect("JSON");
    assert_eq!(json["valid"], true);
    assert_eq!(json["warnings"].as_array().map(Vec::len), Some(3));
}

#[test]
fn rejected_fixtures_use_exit_status_one() {
    for name in [
        "invalid-vt.toml",
        "invalid-vt-keyword.toml",
        "invalid-types.toml",
        "invalid-no-terminal.toml",
        "invalid-no-session.toml",
        "invalid-sessions.toml",
        "invalid-control.toml",
        "invalid-syntax.toml",
    ] {
        let path = fixture("greetd-validate", name);
        let outcome = invoke(&[path.to_str().expect("utf8"), "--json"]);
        assert_eq!(outcome.status.code(), Some(1), "{name}");
        let json: serde_json::Value = serde_json::from_str(&out(&outcome)).expect("JSON");
        assert_eq!(json["valid"], false, "{name}");
    }
}

#[test]
fn text_output_reports_valid_or_errors() {
    let path = fixture("greetd-validate", "valid-minimal.toml");
    let valid = invoke(&[path.to_str().expect("utf8")]);
    assert_eq!(valid.status.code(), Some(0));
    assert_eq!(out(&valid).trim(), "valid");

    let bad = fixture("greetd-validate", "invalid-vt.toml");
    let rejected = invoke(&[bad.to_str().expect("utf8")]);
    assert_eq!(rejected.status.code(), Some(1));
    assert!(out(&rejected).is_empty());
    assert!(err(&rejected).contains("terminal.vt"), "{}", err(&rejected));
}

#[test]
fn usage_and_io_failures_use_exit_status_two() {
    let nowhere = invoke(&["/definitely/missing/greetd.toml"]);
    assert_eq!(nowhere.status.code(), Some(2));
    assert!(err(&nowhere).contains("cannot open"));

    assert_eq!(invoke(&[]).status.code(), Some(2));
    assert_eq!(invoke(&["one", "two"]).status.code(), Some(2));
    assert_eq!(invoke(&["--unknown", "one"]).status.code(), Some(2));
}

#[test]
fn oversized_and_bad_utf8_inputs_are_handled_as_reports() {
    let root = temp_root("greetd-validate", "limits");
    let huge = root.join("huge.toml");
    let mut bytes = vec![b'#'; 1024 * 1024 + 1];
    bytes.push(b'\n');
    fs::write(&huge, bytes).expect("write oversized file");
    let outcome = invoke(&[huge.to_str().expect("utf8")]);
    assert_eq!(outcome.status.code(), Some(2));
    assert!(err(&outcome).contains("exceeds 1 MiB"));

    let bad = root.join("bad-utf8.toml");
    fs::write(&bad, [0xf0, 0x28, 0x8c, 0xbc]).expect("write invalid UTF-8");
    let outcome = invoke(&[bad.to_str().expect("utf8"), "--json"]);
    assert_eq!(outcome.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_str(&out(&outcome)).expect("JSON");
    assert_eq!(json["valid"], false);
    assert!(out(&outcome).contains("UTF-8"));
}

#[test]
fn warning_overflow_json_is_capped() {
    let root = temp_root("greetd-validate", "overflow");
    let file = root.join("warnings.toml");
    let mut text = String::from("[terminal]\nvt = 1\n");
    for index in 0..300 {
        text.push_str(&format!("extra_{index} = {index}\n"));
    }
    text.push_str("[default_session]\ncommand = \"agreety\"\n");
    fs::write(&file, text).expect("write warning config");
    let outcome = invoke(&[file.to_str().expect("utf8"), "--json"]);
    assert_eq!(outcome.status.code(), Some(0), "{}", err(&outcome));
    let json: serde_json::Value = serde_json::from_str(&out(&outcome)).expect("JSON");
    let warnings = json["warnings"].as_array().expect("warnings array");
    assert_eq!(warnings.len(), 201);
    assert_eq!(
        warnings[200]["message"],
        "additional issues omitted; report truncated"
    );
}

#[cfg(unix)]
#[test]
fn fifo_input_rejects_immediately() {
    let root = temp_root("greetd-validate", "fifo");
    let fifo = root.join("input.toml");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .expect("mkfifo")
            .success()
    );
    let arg = fifo.to_str().expect("utf8");
    let outcome = run_bounded(PROGRAM, &[arg], Duration::from_secs(5));
    assert_eq!(outcome.status.code(), Some(2));
    assert!(
        err(&outcome).contains("not a regular file"),
        "{}",
        err(&outcome)
    );
}

#[test]
fn fixture_path_uses_workspace_tests_tree() {
    let path = fixture("greetd-validate", "valid-minimal.toml");
    assert!(path.is_file());
    assert!(path.starts_with(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")));
}
