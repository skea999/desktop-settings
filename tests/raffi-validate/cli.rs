//! End-to-end checks for the raffi-validate command-line binary.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, run_bounded, temp_root};

const EXE: &str = env!("CARGO_BIN_EXE_raffi-validate");

struct Cli {
    args: Vec<String>,
}

impl Cli {
    fn new(args: &[&str]) -> Self {
        Self {
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    fn execute(&self) -> Output {
        Command::new(EXE)
            .args(&self.args)
            .output()
            .expect("execute raffi-validate")
    }
}

fn out_bytes(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn err_bytes(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fixture_string(name: &str) -> String {
    let path: PathBuf = fixture("raffi-validate", name);
    path.to_string_lossy().into_owned()
}

fn json_fixture(name: &str) -> (i32, serde_json::Value) {
    let document = fixture_string(name);
    let output = Cli::new(&[document.as_str(), "--json"]).execute();
    let code = output.status.code().unwrap_or(-1);
    let parsed = serde_json::from_str(&out_bytes(&output)).expect("parse JSON report");
    (code, parsed)
}

fn scratch(name: &str) -> PathBuf {
    temp_root("raffi-validate", name)
}

#[test]
fn help_and_version_are_successful() {
    let version = Cli::new(&["--version"]).execute();
    assert!(version.status.success());
    let banner = out_bytes(&version);
    assert!(banner.starts_with("raffi-validate "), "{banner}");
    assert!(banner.contains("raffi schema 0.27.0"), "{banner}");

    let short_version = Cli::new(&["-V"]).execute();
    assert_eq!(short_version.status.code(), Some(0));

    let help = Cli::new(&["--help"]).execute();
    assert_eq!(help.status.code(), Some(0));
    assert!(out_bytes(&help).contains("raffi-validate <path>"));
}

#[test]
fn valid_full_document_reports_clean_json() {
    let (code, parsed) = json_fixture("valid-full.yaml");
    assert_eq!(code, 0);
    assert_eq!(parsed["valid"], true);
    assert_eq!(parsed["errors"].as_array().map(Vec::len), Some(0));
    assert_eq!(parsed["warnings"].as_array().map(Vec::len), Some(0));
}

#[test]
fn unknown_fields_succeed_with_warning_entries() {
    let (code, parsed) = json_fixture("unknown-key.yaml");
    assert_eq!(code, 0);
    assert_eq!(parsed["valid"], true);
    let warnings = parsed["warnings"].as_array().expect("warning list");
    assert_eq!(warnings.len(), 2);
    assert!(
        warnings
            .iter()
            .any(|warning| warning["path"] == "general.unknown_general")
    );
}

#[test]
fn every_invalid_fixture_exits_one() {
    for name in [
        "invalid-syntax.yaml",
        "invalid-type.yaml",
        "invalid-enum.yaml",
        "invalid-required.yaml",
        "invalid-range.yaml",
        "invalid-launcher.yaml",
    ] {
        let (code, parsed) = json_fixture(name);
        assert_eq!(code, 1, "{name}");
        assert_eq!(parsed["valid"], false, "{name}");
        assert!(
            parsed["errors"]
                .as_array()
                .is_some_and(|errors| !errors.is_empty()),
            "{name}"
        );
    }
}

#[test]
fn text_mode_prints_valid_or_diagnostics() {
    let valid = fixture_string("v0-flat.yaml");
    let result = Cli::new(&[valid.as_str()]).execute();
    assert_eq!(result.status.code(), Some(0), "{}", err_bytes(&result));
    assert_eq!(out_bytes(&result).trim(), "valid");

    let invalid = fixture_string("invalid-enum.yaml");
    let result = Cli::new(&[invalid.as_str()]).execute();
    assert_eq!(result.status.code(), Some(1));
    assert!(out_bytes(&result).is_empty());
    let diagnostics = err_bytes(&result);
    assert!(diagnostics.contains("error:"), "{diagnostics}");
    assert!(diagnostics.contains("general.launch"), "{diagnostics}");
}

#[test]
fn invalid_argv_paths_and_missing_files_use_exit_two() {
    let absent = scratch("absent").join("nope.yaml");
    let missing = Cli::new(&[absent.to_str().expect("utf8")]).execute();
    assert_eq!(missing.status.code(), Some(2));
    assert!(err_bytes(&missing).contains("cannot read"));

    assert_eq!(Cli::new(&[]).execute().status.code(), Some(2));
    assert_eq!(Cli::new(&["a", "b"]).execute().status.code(), Some(2));
    assert_eq!(Cli::new(&["--wat", "a"]).execute().status.code(), Some(2));
    let extra_help = Cli::new(&["--help", "a"]).execute();
    assert_eq!(extra_help.status.code(), Some(0));
}

#[test]
fn size_and_utf8_boundaries_return_reports_not_panics() {
    let root = scratch("boundaries");
    let oversized = root.join("big.yaml");
    let mut payload = vec![b'#'; 1024 * 1024 + 1];
    payload.push(b'\n');
    fs::write(&oversized, payload).expect("write oversized file");
    let result = Cli::new(&[oversized.to_str().expect("utf8")]).execute();
    assert_eq!(result.status.code(), Some(2));
    assert!(err_bytes(&result).contains("larger than 1 MiB"));

    let non_utf8 = root.join("bytes.yaml");
    fs::write(&non_utf8, [0xc3, 0x28, 0xff]).expect("write invalid utf8");
    let result = Cli::new(&[non_utf8.to_str().expect("utf8"), "--json"]).execute();
    assert_eq!(result.status.code(), Some(1));
    let parsed: serde_json::Value = serde_json::from_str(&out_bytes(&result)).expect("JSON report");
    assert_eq!(parsed["valid"], serde_json::json!(false));
    assert!(
        parsed["errors"][0]["message"]
            .as_str()
            .is_some_and(|message| message.contains("UTF-8"))
    );
}

#[test]
fn warning_output_stays_json_when_truncated() {
    let root = scratch("many-warnings");
    let target = root.join("many.yaml");
    let mut yaml = String::from("version: 1\ngeneral:\n");
    for number in 0..300 {
        yaml.push_str(&format!("  extra_setting_{number}: {number}\n"));
    }
    fs::write(&target, yaml).expect("write warning-heavy YAML");
    let result = Cli::new(&[target.to_str().expect("utf8"), "--json"]).execute();
    assert_eq!(result.status.code(), Some(0), "{}", err_bytes(&result));
    let parsed: serde_json::Value = serde_json::from_str(&out_bytes(&result)).expect("JSON report");
    assert_eq!(parsed["valid"], serde_json::json!(true));
    let warnings = parsed["warnings"].as_array().expect("warnings");
    assert_eq!(warnings.len(), 201);
    assert_eq!(
        warnings[200]["message"],
        "additional issues omitted; report truncated"
    );
}

#[cfg(unix)]
#[test]
fn named_pipe_is_rejected_without_blocking() {
    let root = scratch("pipe");
    let pipe = root.join("input.yaml");
    let made = Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .expect("create FIFO");
    assert!(made.success());
    let arg = pipe.to_str().expect("utf8");
    let observable = Command::new(EXE)
        .arg(arg)
        .output()
        .expect("run validator on FIFO");
    // `output` would hang if opens blocked; second bounded run guards timing.
    assert_eq!(observable.status.code(), Some(2));
    assert!(err_bytes(&observable).contains("not a regular file"));
    let timed = run_bounded(EXE, &[arg], Duration::from_secs(5));
    assert_eq!(timed.status.code(), Some(2));
    assert!(err_bytes(&timed).contains("not a regular file"));
}
