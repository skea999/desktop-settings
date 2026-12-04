//! Apply pipeline: backups, rotation, external-change guard, symlinks.

use std::fs;
use std::path::{Path, PathBuf};

use desktop_settings_core::fs::apply::{ApplyError, apply};
use desktop_settings_core::validate::{ValidationError, ValidationReport};

fn workdir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("apply")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create workdir");
    dir
}

fn accepted() -> ValidationReport {
    ValidationReport {
        exit_code: Some(0),
        stdout: String::new(),
        stderr: String::new(),
        truncated: false,
    }
}

fn rejected() -> ValidationReport {
    ValidationReport {
        exit_code: Some(1),
        stdout: "invalid".to_owned(),
        stderr: String::new(),
        truncated: false,
    }
}

fn accept(_: &[u8]) -> Result<ValidationReport, ValidationError> {
    Ok(accepted())
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[cfg(unix)]
fn backups(directory: &Path) -> Vec<PathBuf> {
    let mut entries = fs::read_dir(directory)
        .expect("read directory")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().contains(".desktop-settings-backup-"))
        })
        .collect::<Vec<_>>();
    entries.sort();
    entries
}

#[test]
fn apply_writes_content_and_keeps_a_backup() {
    let dir = workdir("round-trip");
    let path = dir.join("config.toml");
    fs::write(&path, "old = 1\n").expect("write original");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("set mode");
    }

    let outcome = apply(&path, b"old = 1\n", b"new = 2\n", false, accept).expect("apply");

    assert_eq!(fs::read(&path).expect("read new"), b"new = 2\n");
    let backup = outcome.backup.expect("backup");
    assert_eq!(fs::read(&backup).expect("read backup"), b"old = 1\n");
    #[cfg(unix)]
    {
        assert_eq!(mode(&path), 0o640);
        assert_eq!(mode(&backup), 0o600);
    }
}

#[test]
fn external_change_blocks_apply() {
    let dir = workdir("external");
    let path = dir.join("config.toml");
    fs::write(&path, "changed\n").expect("write changed");

    let error = apply(&path, b"loaded\n", b"proposed\n", false, accept).expect_err("blocked");

    assert!(matches!(error, ApplyError::ExternalChange));
    assert_eq!(fs::read(&path).expect("read"), b"changed\n");
}

#[test]
fn overwrite_replaces_an_external_change() {
    let dir = workdir("overwrite");
    let path = dir.join("config.toml");
    fs::write(&path, "changed\n").expect("write changed");

    let outcome = apply(&path, b"loaded\n", b"proposed\n", true, accept).expect("overwrite");

    assert_eq!(fs::read(&path).expect("read"), b"proposed\n");
    let backup = outcome.backup.expect("backup");
    assert_eq!(fs::read(&backup).expect("read backup"), b"changed\n");
}

#[test]
fn validation_rejection_leaves_the_original_untouched() {
    let dir = workdir("rejected");
    let path = dir.join("config.toml");
    fs::write(&path, "old\n").expect("write original");

    let error = apply(&path, b"old\n", b"bad\n", false, |_| Ok(rejected()))
        .expect_err("validation must fail");

    assert!(matches!(error, ApplyError::ValidationRejected(_)));
    assert_eq!(fs::read(&path).expect("read"), b"old\n");
    #[cfg(unix)]
    assert!(backups(&dir).is_empty());
}

#[test]
fn backup_rotation_keeps_the_last_five() {
    let dir = workdir("rotation");
    let path = dir.join("config.toml");
    fs::write(&path, b"value-initial\n").expect("write initial");
    let mut current = b"value-initial\n".to_vec();
    for index in 0..6 {
        let proposed = format!("value-{index}\n").into_bytes();
        apply(&path, &current, &proposed, false, accept).expect("apply");
        current = proposed;
    }

    #[cfg(unix)]
    {
        let backups = backups(&dir);
        assert_eq!(backups.len(), 5);
        let newest = fs::read(backups.last().expect("newest")).expect("read newest");
        assert_eq!(newest, b"value-4\n");
    }
}

#[cfg(unix)]
#[test]
fn symlink_stays_and_the_target_is_written() {
    use std::os::unix::fs::symlink;

    let dir = workdir("symlink");
    let real = dir.join("real.toml");
    let link = dir.join("link.toml");
    fs::write(&real, "old\n").expect("write real");
    symlink(&real, &link).expect("create symlink");

    let outcome = apply(&link, b"old\n", b"new\n", false, accept).expect("apply symlink");

    assert!(
        fs::symlink_metadata(&link)
            .expect("link metadata")
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&real).expect("read real"), b"new\n");
    assert_eq!(
        outcome.target,
        fs::canonicalize(&real).expect("canonical real")
    );
}

#[test]
fn directory_is_rejected() {
    let dir = workdir("directory");

    let error = apply(&dir, b"", b"", false, accept).expect_err("directory");

    assert!(matches!(error, ApplyError::Guard(_)));
}

#[test]
fn missing_file_is_created_private() {
    let dir = workdir("missing");
    let path = dir.join("config.toml");

    let outcome = apply(&path, b"", b"new\n", false, accept).expect("create");

    assert_eq!(outcome.backup, None);
    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    #[cfg(unix)]
    assert_eq!(mode(&path), 0o600);
}
