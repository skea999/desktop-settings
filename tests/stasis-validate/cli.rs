//! Black-box tests for `stasis-validate`.

use std::process::{Command, Output};
use std::time::Duration;
use std::{fs, path::PathBuf};

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, run as launch, run_bounded, stderr, stdout, temp_root};

const VALIDATOR: &str = env!("CARGO_BIN_EXE_stasis-validate");

fn invoke(args: &[&str]) -> Output {
    launch(VALIDATOR, args)
}

fn fixture_path(name: &str) -> PathBuf {
    fixture("stasis-validate", name)
}

fn scratch(name: &str) -> PathBuf {
    temp_root("stasis-validate", name)
}

#[test]
fn version_and_help_work() {
    let version = invoke(&["--version"]);
    assert!(version.status.success());
    assert!(stdout(&version).contains("stasis-validate"));
    assert!(stdout(&version).contains("1.6.3"));

    let help = invoke(&["-h"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("usage: stasis-validate"));
}

#[test]
fn feralos_fixture_validates_with_json() {
    let path = fixture_path("feralos-stasis.rune");
    let output = invoke(&[path.to_str().expect("utf8"), "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));
    assert!(stdout(&output).contains("\"errors\": []"));
}

#[test]
fn invalid_fixture_exits_one() {
    let path = fixture_path("invalid-unknown-key.rune");
    let output = invoke(&[path.to_str().expect("utf8"), "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\": false"));
    assert!(stdout(&output).contains("unknown configuration key"));
}

#[test]
fn usage_and_io_errors_exit_two() {
    let empty = invoke(&[]);
    assert_eq!(empty.status.code(), Some(2));
    let missing = invoke(&["/nonexistent/stasis.rune"]);
    assert_eq!(missing.status.code(), Some(2));
    assert!(stderr(&missing).contains("cannot read"));
    let option = invoke(&["--bogus", "x"]);
    assert_eq!(option.status.code(), Some(2));
    let extra = invoke(&["a", "b"]);
    assert_eq!(extra.status.code(), Some(2));
}

#[test]
fn oversized_and_non_utf8_inputs_are_handled() {
    let root = scratch("limits");
    let large = root.join("large.rune");
    fs::write(&large, vec![b'#'; 1024 * 1024 + 1]).expect("write large");
    let output = invoke(&[large.to_str().expect("utf8")]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("larger than 1 MiB"));

    let invalid = root.join("invalid.rune");
    fs::write(&invalid, [0xff, 0x00]).expect("write invalid utf8");
    let output = invoke(&[invalid.to_str().expect("utf8"), "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("not valid UTF-8"));
}

#[cfg(unix)]
#[test]
fn fifo_and_directory_inputs_fail_fast() {
    let root = scratch("fifo");
    let fifo = root.join("stasis.fifo");
    let status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed");
    let output = run_bounded(
        VALIDATOR,
        &[fifo.to_str().expect("utf8")],
        Duration::from_secs(5),
    );
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("not a regular file"),
        "{}",
        stderr(&output)
    );

    let directory = root.join("dir");
    fs::create_dir(&directory).expect("create directory");
    let output = invoke(&[directory.to_str().expect("utf8")]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("not a regular file"));
}

#[test]
fn resolved_env_values_are_not_echoed_in_diagnostics() {
    let root = scratch("env-leak");
    let config = root.join("env.rune");
    fs::write(
        &config,
        "default:\n  debounce_seconds 5\nend\n\nwork:\n  mode $env.STASIS_VALIDATOR_SECRET_MODE\nend\n",
    )
    .expect("write env rune");
    let output = Command::new(VALIDATOR)
        .arg(&config)
        .env("STASIS_VALIDATOR_SECRET_MODE", "top-secret-env-value")
        .output()
        .expect("run validator");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let combined = format!("{}{}", stdout(&output), stderr(&output));
    assert!(
        !combined.contains("top-secret-env-value"),
        "resolved env value leaked: {combined}"
    );
    assert!(combined.contains("overlay"), "{combined}");

    let valid = root.join("valid-env.rune");
    fs::write(
        &valid,
        "default:\n  startup:\n    timeout 0\n    command $env.STASIS_VALIDATOR_COMMAND\n  end\nend\n",
    )
    .expect("write valid env rune");
    let output = Command::new(VALIDATOR)
        .arg(&valid)
        .env("STASIS_VALIDATOR_COMMAND", "true")
        .output()
        .expect("run validator");
    assert!(output.status.success(), "{}", stderr(&output));
}
