//! Timestamped backup creation and rotation boundaries.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use desktop_settings_core::fs::backup::{self, BackupError, KEEP};
use desktop_settings_core::fs::guard::{GuardError, MAX_CONFIG_BYTES};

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

fn assert_backup(directory: &Path, path: &Path, stamp: &str, present: bool) {
    let backup = directory.join(backup_name(path, stamp));
    assert_eq!(backup.is_file(), present, "{}", backup.display());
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

    assert_backup(directory, &path, "20260103T000000", true);
    assert_backup(directory, &path, "20260104T000000", true);
    assert_backup(directory, &path, "20260101T000000", false);
    assert_backup(directory, &path, "20260102T000000", false);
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
fn prune_only_matches_exact_backup_names_on_regular_files() {
    let path = config("prune-pattern");
    let directory = path.parent().unwrap();
    for stamp in ["20260101T000000", "20260102T000000", "20260103T000000"] {
        fs::write(directory.join(backup_name(&path, stamp)), stamp).expect("write backup");
    }
    let collisions = [
        "config.toml.desktop-settings-backup-notes",
        "config.toml.desktop-settings-backup-20260101T00000",
        "config.toml.desktop-settings-backup-20260101T000000-extra",
        "config.toml.desktop-settings-backup-20260101T000000-1-extra",
        "config.toml.desktop-settings-backup-20260101T000000-",
        "config.toml.desktop-settings-backup-2026010XT000000",
    ];
    for name in collisions {
        fs::write(directory.join(name), "keep").expect("write collision");
    }
    let directory_collision = directory.join(backup_name(&path, "20200101T000000"));
    fs::create_dir(&directory_collision).expect("create backup-named directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let target = directory.join("keep-target");
        fs::write(&target, "keep").expect("write target");
        let symlink_collision = directory.join(backup_name(&path, "20200102T000000"));
        symlink(&target, &symlink_collision).expect("create backup-named symlink");
    }

    backup::prune(&path, 1).expect("prune backups");

    assert_backup(directory, &path, "20260103T000000", true);
    assert_backup(directory, &path, "20260101T000000", false);
    assert_backup(directory, &path, "20260102T000000", false);
    for name in collisions {
        assert!(directory.join(name).is_file(), "{name} must survive");
    }
    assert!(directory_collision.is_dir());
    #[cfg(unix)]
    assert!(
        fs::symlink_metadata(directory.join(backup_name(&path, "20200102T000000")))
            .expect("symlink metadata")
            .file_type()
            .is_symlink()
    );
    assert!(directory.join("keep-target").is_file());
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

fn no_backups(directory: &Path) -> bool {
    fs::read_dir(directory)
        .expect("read directory")
        .filter_map(Result::ok)
        .all(|entry| !entry.file_name().to_string_lossy().contains("backup"))
}

#[cfg(unix)]
#[test]
fn backup_rejects_fifo_input_without_blocking() {
    let directory = temp::case_dir("backup", "fifo");
    let fifo = directory.join("config.toml");
    let status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo must succeed");

    let error = backup::create(&fifo).expect_err("FIFO backup input must fail");

    assert!(
        matches!(error, BackupError::Guard(GuardError::NotRegular { .. })),
        "{error}"
    );
    assert!(no_backups(&directory));
}

#[cfg(unix)]
#[test]
fn backup_rejects_symlink_input() {
    use std::os::unix::fs::symlink;

    let directory = temp::case_dir("backup", "symlink-input");
    let real = directory.join("real.toml");
    fs::write(&real, "real\n").expect("write real");
    let link = directory.join("config.toml");
    symlink(&real, &link).expect("create symlink");

    let error = backup::create(&link).expect_err("symlink backup input must fail");

    assert!(
        matches!(error, BackupError::Guard(GuardError::NotRegular { .. })),
        "{error}"
    );
    assert!(no_backups(&directory));
}

#[test]
fn backup_rejects_oversized_input() {
    let directory = temp::case_dir("backup", "oversized-input");
    let path = directory.join("config.toml");
    fs::File::create(&path)
        .expect("create oversized")
        .set_len(MAX_CONFIG_BYTES + 1)
        .expect("extend oversized");

    let error = backup::create(&path).expect_err("oversized backup input must fail");

    assert!(
        matches!(error, BackupError::Guard(GuardError::TooLarge { .. })),
        "{error}"
    );
    assert!(no_backups(&directory));
}
