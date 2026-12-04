//! Black-box tests for `dsctl`.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(path: &str) -> PathBuf {
    workspace().join("tests").join(path)
}

fn fake_bin() -> PathBuf {
    workspace().join("tests/desktop-settings-cli/fixtures/fake-bin")
}

fn empty_bin() -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-empty-bin");
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create empty bin");
    path
}

fn run(args: &[&str]) -> Output {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    Command::new(env!("CARGO_BIN_EXE_dsctl"))
        .args(args)
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn version_exits_zero() {
    let output = run(&["--version"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn detect_reports_available_binaries() {
    let output = run(&["detect"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("ashell-validate:"));
    assert!(text.contains("ashell available: available"));
    assert!(text.contains("niri available: available"));
}

#[test]
fn detect_honors_language() {
    let output = run(&["--lang", "it-IT", "detect"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("disponibile"));
}

#[test]
fn show_ashell_prints_typed_values() {
    let config = fixture("ashell-validate/fixtures/ashell-full.toml");
    let output = run(&["show", "ashell", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("language = \"en-US\""));
    assert!(text.contains("max_volume = 150"));
}

#[test]
fn show_niri_prints_json_values() {
    let config = fixture("desktop-settings-model/fixtures/niri-full.kdl");
    let output = run(&["show", "niri", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"layout_gaps\": 8.0"));
}

#[test]
fn validate_ashell_exits_zero_for_a_valid_config() {
    let config = fixture("ashell-validate/fixtures/ashell-full.toml");
    let output = run(&["validate", "ashell", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\":true"));
}

#[test]
fn validate_ashell_exits_one_for_rejection() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-invalid.toml");
    fs::write(&path, "INVALID\n").expect("write invalid config");
    let output = run(&["validate", "ashell", "--config", path.to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\":false"));
}

#[test]
fn validate_ashell_without_a_validator_exits_two() {
    let config = fixture("ashell-validate/fixtures/ashell-full.toml");
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    let output = Command::new(env!("CARGO_BIN_EXE_dsctl"))
        .args(["validate", "ashell", "--config", config.to_str().unwrap()])
        .env("PATH", empty_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .output()
        .expect("run dsctl");

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("not found"));
}

#[test]
fn validate_niri_uses_the_detected_binary() {
    let config = fixture("desktop-settings-model/fixtures/niri-full.kdl");
    let output = run(&["validate", "niri", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
}
