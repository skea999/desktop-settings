//! Timestamped backup creation and rotation boundaries.

use std::fs;
use std::path::{Path, PathBuf};

use desktop_settings_core::fs::backup::{self, KEEP};

#[path = "../support/temp.rs"]
mod temp;

fn config(name: &str) -> PathBuf {
    let directory = temp::case_dir("backup", name);
    let path = directory.join("config.toml");
    fs::write(&path, "original\n").expect("write config");
    path
}

fn backup_name(path: &Path, stamp: &str) -> String {
    format!(
        "{}.desktop-settings-backup-{stamp}",
        path.file_name().unwrap().to_string_lossy()
    )
}

#[test]
fn missing_config_has_no_backup() {
    let path = temp::case_dir("backup", "missing").join("config.toml");

    assert_eq!(backup::create(&path).expect("create backup"), None);
}

#[test]
fn create_copies_content_with_a_timestamped_private_name() {
    let path = config("create");

    let backup_path = backup::create(&path)
        .expect("create backup")
        .expect("backup path");

    assert_eq!(fs::read(&backup_path).expect("read backup"), b"original\n");
    let name = backup_path.file_name().unwrap().to_string_lossy();
    assert!(name.starts_with("config.toml.desktop-settings-backup-"));
    #[cfg(unix)]
    assert_eq!(temp::file_mode(&backup_path), 0o600);
}

#[test]
fn prune_keeps_only_the_newest_backups_and_spares_other_files() {
    let path = config("prune");
    let directory = path.parent().unwrap();
    for stamp in [
        "20260101T000000",
        "20260102T000000",
        "20260103T000000",
        "20260104T000000",
    ] {
        fs::write(directory.join(backup_name(&path, stamp)), stamp).expect("write backup");
    }
    fs::write(directory.join("unrelated.toml"), "keep me").expect("write unrelated");
    fs::write(directory.join("config.toml.other"), "keep me too").expect("write other");

    backup::prune(&path, 2).expect("prune backups");

    assert!(
        directory
            .join(backup_name(&path, "20260103T000000"))
            .is_file()
    );
    assert!(
        directory
            .join(backup_name(&path, "20260104T000000"))
            .is_file()
    );
    assert!(
        !directory
            .join(backup_name(&path, "20260101T000000"))
            .exists()
    );
    assert!(
        !directory
            .join(backup_name(&path, "20260102T000000"))
            .exists()
    );
    assert!(directory.join("unrelated.toml").is_file());
    assert!(directory.join("config.toml.other").is_file());
}

#[test]
fn prune_with_zero_keep_removes_all_backups() {
    let path = config("prune-zero");
    let directory = path.parent().unwrap();
    fs::write(directory.join(backup_name(&path, "20260101T000000")), "old").expect("write backup");

    backup::prune(&path, 0).expect("prune backups");

    assert!(
        !directory
            .join(backup_name(&path, "20260101T000000"))
            .exists()
    );
}

#[test]
fn default_retention_matches_the_documented_five() {
    assert_eq!(KEEP, 5);
}
#[test]
fn prune_orders_same_second_counters_numerically() {
    let path = config("prune-counters");
    let directory = path.parent().unwrap();
    for counter in 0..=11 {
        let stamp = if counter == 0 {
            "20260101T000000".to_owned()
        } else {
            format!("20260101T000000-{counter}")
        };
        fs::write(directory.join(backup_name(&path, &stamp)), stamp).expect("write backup");
    }

    backup::prune(&path, 5).expect("prune counters");

    for counter in 7..=11 {
        let stamp = format!("20260101T000000-{counter}");
        assert!(
            directory.join(backup_name(&path, &stamp)).is_file(),
            "{stamp} should survive"
        );
    }
    assert!(
        !directory
            .join(backup_name(&path, "20260101T000000-2"))
            .exists()
    );
}
