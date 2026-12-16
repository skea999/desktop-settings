//! Atomic replace behavior and deterministic property-style loops.

use std::fs;
use std::path::PathBuf;

use desktop_settings_core::fs::atomic;

#[path = "../support/temp.rs"]
mod temp;

fn workdir(name: &str) -> PathBuf {
    temp::case_dir("atomic", name)
}

fn temp_entries(directory: &std::path::Path) -> Vec<String> {
    fs::read_dir(directory)
        .expect("read directory")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tmp"))
        .collect()
}

#[test]
fn repeated_replaces_keep_content_and_mode() {
    let directory = workdir("repeat");
    let path = directory.join("config.toml");
    fs::write(&path, "seed").expect("write seed");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("set mode");
    }

    for index in 0..25 {
        let contents = format!("value-{index}-{}\n", index * index);
        atomic::write(&path, contents.as_bytes(), 0o600).expect("atomic write");
        assert_eq!(fs::read_to_string(&path).expect("read"), contents);
    }

    #[cfg(unix)]
    assert_eq!(temp::file_mode(&path), 0o640);
    assert!(temp_entries(&directory).is_empty());
}

#[test]
fn new_file_uses_private_mode() {
    let directory = workdir("new");
    let path = directory.join("config.toml");

    atomic::write(&path, b"new\n", 0o600).expect("atomic write");

    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    #[cfg(unix)]
    assert_eq!(temp::file_mode(&path), 0o600);
    assert!(temp_entries(&directory).is_empty());
}

#[test]
fn failed_rename_leaves_the_target_and_cleans_the_temp() {
    let directory = workdir("failure");
    let target = directory.join("target");
    fs::create_dir(&target).expect("create directory target");

    let error = atomic::write(&target, b"contents", 0o600).expect_err("rename must fail");

    assert!(matches!(error, atomic::AtomicError::Rename { .. }));
    assert!(fs::metadata(&target).expect("target metadata").is_dir());
    assert!(temp_entries(&directory).is_empty());
}

#[test]
fn write_if_unchanged_checks_bytes_before_rename() {
    let directory = workdir("checked");
    let path = directory.join("config.toml");
    fs::write(&path, b"old\n").expect("write old");

    let error = atomic::write_if_unchanged(&path, b"new\n", 0o600, b"other\n")
        .expect_err("external change must fail");
    assert!(matches!(error, atomic::AtomicError::ExternalChange { .. }));
    assert_eq!(fs::read(&path).expect("read old"), b"old\n");
    assert!(temp_entries(&directory).is_empty());

    atomic::write_if_unchanged(&path, b"new\n", 0o600, b"old\n").expect("write checked");
    assert_eq!(fs::read(&path).expect("read new"), b"new\n");
    assert!(temp_entries(&directory).is_empty());
}
