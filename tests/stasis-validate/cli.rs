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

fn invoke_env(path: &std::path::Path, key: &str, value: &str) -> Output {
    Command::new(VALIDATOR)
        .arg(path)
        .env(key, value)
        .output()
        .expect("run validator")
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
fn truncated_error_list_still_emits_valid_json() {
    let root = scratch("truncated-json");
    let config = root.join("many-errors.rune");
    let mut source = String::from("default:\n");
    for index in 0..300 {
        source.push_str(&format!("  unknown_key_{index} true\n"));
    }
    source.push_str("end\n");
    fs::write(&config, source).expect("write truncated config");
    let output = invoke(&[config.to_str().expect("utf8"), "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("parse JSON report");
    assert_eq!(report["valid"], false);
    let errors = report["errors"].as_array().expect("errors array");
    assert_eq!(errors.len(), 201);
    assert!(
        errors[200]["message"]
            .as_str()
            .is_some_and(|message| message.contains("truncated"))
    );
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
fn repeated_large_env_interpolation_stays_within_expansion_budget() {
    let root = scratch("env-budget");
    let fragment = "$env.STASIS_VALIDATOR_LARGE_ENV";
    let value = "x".repeat(64 * 1024);

    let accepted = root.join("accepted.rune");
    let mut accepted_source = String::from("default:\n  pre_suspend_command \"");
    for _ in 0..60 {
        accepted_source.push_str(fragment);
    }
    accepted_source.push_str("\"\nend\n");
    fs::write(&accepted, accepted_source).expect("write accepted env rune");
    let output = invoke_env(&accepted, "STASIS_VALIDATOR_LARGE_ENV", &value);
    assert!(output.status.success(), "{}", stderr(&output));

    let rejected = root.join("rejected.rune");
    let mut rejected_source = String::from("default:\n  pre_suspend_command \"");
    for _ in 0..70 {
        rejected_source.push_str(fragment);
    }
    rejected_source.push_str("\"\nend\n");
    fs::write(&rejected, rejected_source).expect("write rejected env rune");
    let output = invoke_env(&rejected, "STASIS_VALIDATOR_LARGE_ENV", &value);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let combined = format!("{}{}", stdout(&output), stderr(&output));
    assert!(
        combined.contains("resolved value expansion exceeds maximum of 4194304 bytes"),
        "{combined}"
    );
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
    let output = invoke_env(
        &config,
        "STASIS_VALIDATOR_SECRET_MODE",
        "top-secret-env-value",
    );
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
    let output = invoke_env(&valid, "STASIS_VALIDATOR_COMMAND", "true");
    assert!(output.status.success(), "{}", stderr(&output));
    let interpolated = root.join("interpolated-env.rune");
    fs::write(
        &interpolated,
        "default:\nend\n\nwork:\n  mode \"over$env.STASIS_VALIDATOR_MODE_SUFFIX\"\nend\n",
    )
    .expect("write interpolated env rune");
    let output = Command::new(VALIDATOR)
        .arg(&interpolated)
        .env("STASIS_VALIDATOR_MODE_SUFFIX", "lay")
        .output()
        .expect("run validator");
    assert!(output.status.success(), "{}", stderr(&output));
    let absolute_env = root.join("absolute-env.rune");
    fs::write(
        &absolute_env,
        "default:\n  pre_suspend_command \"$env.STASIS_VALIDATOR_UNSET_VALUE/hook\"\nend\n",
    )
    .expect("write unset env rune");
    let output = Command::new(VALIDATOR)
        .arg(&absolute_env)
        .output()
        .expect("run validator");
    assert!(output.status.success(), "{}", stderr(&output));
}
