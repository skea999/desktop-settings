//! Black-box tests for the standalone validator CLI.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Command, Output};

#[path = "../support/validator.rs"]
mod support;

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

fn fixture(name: &str, contents: &[u8]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("artifacts/tests/ashell-validate")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create fixture dir");
    let path = dir.join(name);
    fs::write(&path, contents).expect("write fixture");
    path
}

fn run(args: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ashell-validate"))
        .args(args)
        .output()
        .expect("run ashell-validate")
}

#[test]
fn valid_config_exits_zero() {
    let path = fixture("valid.toml", b"");

    let output = run(&[path.as_os_str()]);

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("valid"));
}

#[test]
fn invalid_config_exits_one() {
    let path = fixture("invalid.toml", b"position = [\n");

    let output = run(&[path.as_os_str()]);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("error:"));
}

#[test]
fn missing_file_exits_two() {
    let path = fixture("missing.toml", b"");
    fs::remove_file(&path).expect("remove fixture");

    let output = run(&[path.as_os_str()]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot read"));
}

#[test]
fn directory_exits_two() {
    let path = fixture("directory.toml", b"");
    fs::remove_file(&path).expect("remove fixture");
    fs::create_dir(&path).expect("create directory");

    let output = run(&[path.as_os_str()]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not a regular file"));
}

#[test]
fn oversized_file_exits_two() {
    let path = fixture("oversized.toml", b"");
    let file = File::options()
        .write(true)
        .open(&path)
        .expect("open fixture");
    file.set_len(MAX_CONFIG_BYTES + 1).expect("extend fixture");

    let output = run(&[path.as_os_str()]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("1 MiB"));
}

#[test]
fn json_report_is_machine_readable() {
    let path = fixture("json.toml", b"unknown_limit = 3\n");

    let output = run(&[path.as_os_str(), OsStr::new("--json")]);

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse JSON report");
    assert_eq!(report["valid"], true);
    assert_eq!(report["warnings"][0]["path"], "unknown_limit");
}

#[test]
fn truncated_warning_list_still_emits_valid_json() {
    let mut source = String::new();
    for index in 0..300 {
        source.push_str(&format!("unknown_key_{index} = {index}\n"));
    }
    let path = fixture("truncated-json.toml", source.as_bytes());
    let output = run(&[path.as_os_str(), OsStr::new("--json")]);
    assert_eq!(output.status.code(), Some(0));
    let report = serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("report json");
    assert_eq!(report["valid"], true);
    let warnings = report["warnings"].as_array().expect("warnings array");
    assert_eq!(warnings.len(), 201);
    assert!(
        warnings[200]["message"]
            .as_str()
            .is_some_and(|m| m.contains("truncated"))
    );
}

#[test]
fn json_report_marks_invalid_config() {
    let path = fixture("json-invalid.toml", b"position = [\n");

    let output = run(&[path.as_os_str(), OsStr::new("--json")]);

    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse JSON report");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(report["valid"], false);
    assert!(report["errors"][0]["message"].is_string());
}

#[test]
fn no_arguments_exits_two() {
    let output = run(&[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));
}

#[test]
fn version_exits_zero() {
    let output = run(&[OsStr::new("--version")]);

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn help_exits_zero() {
    let output = run(&[OsStr::new("--help")]);

    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("usage:"));
}

#[test]
fn invalid_utf8_exits_one() {
    let path = fixture("invalid-utf8.toml", &[0xff, 0xfe]);

    let output = run(&[path.as_os_str()]);

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("UTF-8"));
}

#[cfg(unix)]
#[test]
fn symlink_to_regular_file_is_accepted() {
    use std::os::unix::fs::symlink;

    let target = fixture("symlink-target.toml", b"");
    let link = target.with_file_name("symlink.toml");
    symlink(&target, &link).expect("create symlink");

    let output = run(&[link.as_os_str()]);

    assert_eq!(output.status.code(), Some(0));
}

#[cfg(unix)]
#[test]
fn symlink_to_directory_is_rejected() {
    use std::os::unix::fs::symlink;

    let directory = fixture("symlink-dir", b"");
    fs::remove_file(&directory).expect("remove fixture");
    fs::create_dir(&directory).expect("create directory");
    let link = directory.with_file_name("symlink-dir-link");
    symlink(&directory, &link).expect("create symlink");

    let output = run(&[link.as_os_str()]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not a regular file"));
}

#[cfg(unix)]
#[test]
fn fifo_and_symlinked_fifo_fail_fast() {
    use std::os::unix::fs::symlink;
    use std::time::Duration;

    let fifo = fixture("input.fifo", b"");
    fs::remove_file(&fifo).expect("remove fixture");
    let status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed");

    let link = fifo.with_file_name("input-link.fifo");
    symlink(&fifo, &link).expect("create symlink to fifo");
    for input in [&fifo, &link] {
        let output = support::run_bounded(
            env!("CARGO_BIN_EXE_ashell-validate"),
            &[input.to_str().expect("utf8")],
            Duration::from_secs(5),
        );
        assert_eq!(
            output.status.code(),
            Some(2),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("not a regular file"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
