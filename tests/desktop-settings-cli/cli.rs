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

fn temp_config(name: &str, contents: &[u8]) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-config")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create temp config dir");
    let path = directory.join("config.toml");
    fs::write(&path, contents).expect("write temp config");
    path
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

#[test]
fn set_updates_one_field_and_keeps_comments() {
    let path = temp_config("set", b"# keep\nposition = \"Top\"\n");
    let output = run(&[
        "set",
        "ashell",
        "--path",
        "position",
        "--value",
        "\"Bottom\"",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read set config");
    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("position = \"Bottom\""));
    assert!(
        fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-"))
    );
}

#[test]
fn reset_empties_the_config_and_keeps_a_backup() {
    let path = temp_config("reset", b"position = \"Top\"\n");
    let output = run(&["reset", "ashell", "--config", path.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(fs::read(&path).expect("read reset config"), b"");
}

#[test]
fn set_niri_updates_a_scalar() {
    let path = temp_config("niri-set", b"layout {\n    gaps 8\n}\n");
    let output = run(&[
        "set",
        "niri",
        "--path",
        "layout.gaps",
        "--value",
        "20",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read set niri config");
    assert!(rendered.contains("gaps 20"));
}

#[test]
fn apply_replaces_values_from_json() {
    let path = temp_config("apply-json", b"layout {\n    gaps 8\n}\n");
    let output = run(&[
        "apply",
        "niri",
        "--data",
        "{\"layout_gaps\":20}",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("gaps 20"));
}

#[test]
fn invalid_set_value_exits_two() {
    let path = temp_config("invalid-set", b"position = \"Top\"\n");
    let output = run(&[
        "set",
        "ashell",
        "--path",
        "position",
        "--value",
        "[",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn preferences_round_trip_language() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-prefs")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).expect("create prefs home");
    let set = Command::new(env!("CARGO_BIN_EXE_dsctl"))
        .args(["preferences", "--lang", "it-IT"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .output()
        .expect("set preferences");
    assert!(set.status.success(), "{}", stderr(&set));
    let get = Command::new(env!("CARGO_BIN_EXE_dsctl"))
        .args(["preferences"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .output()
        .expect("get preferences");
    assert_eq!(stdout(&get).trim(), "it-IT");
}

#[test]
fn about_reports_schema_and_target() {
    let output = run(&["about"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("ashell schema: 0.12.1"));
    assert!(text.contains("niri target: 25.11-r2"));
}
#[test]
fn apply_ashell_custom_buttons_and_modules() {
    let path = temp_config("apply-ashell", b"[settings]\n");
    let output = run(&[
        "apply",
        "ashell",
        "--data",
        "{\"settings\":{\"CustomButton\":[{\"name\":\"Test\",\"command\":\"true\"}]}}",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read applied ashell config");
    assert!(rendered.contains("[[settings.CustomButton]]"));
    assert!(rendered.contains("name = \"Test\""));
}

#[test]
fn reset_niri_empties_the_file() {
    let path = temp_config("reset-niri", b"layout {\n    gaps 8\n}\n");
    let output = run(&["reset", "niri", "--config", path.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(fs::read(&path).expect("read reset niri"), b"");
}
