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
fn non_regular_target_is_rejected_without_replacement() {
    let directory = workdir("failure");
    let target = directory.join("target");
    fs::create_dir(&target).expect("create directory target");

    let error = atomic::write(&target, b"contents", 0o600).expect_err("target must be rejected");

    assert!(matches!(error, atomic::AtomicError::NotRegular { .. }));
    assert!(fs::metadata(&target).expect("target metadata").is_dir());
    assert!(temp_entries(&directory).is_empty());
}

#[cfg(unix)]
#[test]
fn parent_mode_override_creates_traversable_directory() {
    let directory = workdir("parent-mode");
    let nested = directory.join("desktop-settings");
    let path = nested.join("config.toml");

    atomic::write_with_parent_mode(&path, b"new\n", 0o640, 0o755).expect("atomic write");

    assert_eq!(temp::file_mode(&nested), 0o755);
    assert_eq!(temp::file_mode(&path), 0o640);
    assert_eq!(fs::read(&path).expect("read"), b"new\n");
}

#[cfg(unix)]
#[test]
fn preserves_existing_owner_group_and_mode() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};

    let directory = workdir("preserve-owner");
    let path = directory.join("config.toml");
    fs::write(&path, b"old\n").expect("write old");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("set mode");
    let before = fs::metadata(&path).expect("metadata");
    let mut expected_uid = before.uid();
    let mut expected_gid = before.gid();
    // Restricted containers may not allow assigning another uid/gid. When a
    // distinct owner/group is possible, this asserts that atomic replace keeps
    // it; otherwise the same-owner/group invariant and mode are still checked.
    if rustix::process::geteuid().is_root() {
        if chown(&path, Some(65_534), Some(65_534)).is_ok() {
            expected_uid = 65_534;
            expected_gid = 65_534;
        }
    } else if let Some(group) = supplementary_group(before.gid())
        && chown(&path, None, Some(group)).is_ok()
    {
        expected_gid = group;
    }

    atomic::write(&path, b"new\n", 0o600).expect("atomic write");

    assert_eq!(fs::read(&path).expect("read"), b"new\n");
    let after = fs::metadata(&path).expect("metadata");
    assert_eq!(after.uid(), expected_uid);
    assert_eq!(after.gid(), expected_gid);
    assert_eq!(after.permissions().mode() & 0o777, 0o640);
}

#[cfg(unix)]
fn supplementary_group(current_gid: u32) -> Option<u32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let groups = status
        .lines()
        .find(|line| line.starts_with("Groups:"))?
        .strip_prefix("Groups:")?;
    groups
        .split_whitespace()
        .filter_map(|value| value.parse::<u32>().ok())
        .find(|gid| *gid != current_gid)
}

#[cfg(unix)]
#[test]
fn preserves_extended_attributes_when_supported() {
    let directory = workdir("preserve-xattr");
    let path = directory.join("config.toml");
    fs::write(&path, b"old\n").expect("write old");
    let name = "user.desktop-settings-test";
    if rustix::fs::setxattr(&path, name, b"kept", rustix::fs::XattrFlags::empty()).is_err() {
        return;
    }

    atomic::write(&path, b"new\n", 0o600).expect("atomic write");

    let mut value = [0_u8; 32];
    let len = rustix::fs::getxattr(&path, name, &mut value[..]).expect("read xattr");
    assert_eq!(&value[..len], b"kept");
}

#[cfg(unix)]
#[test]
fn preserves_empty_extended_attributes_when_supported() {
    let directory = workdir("preserve-empty-xattr");
    let path = directory.join("config.toml");
    fs::write(&path, b"old\n").expect("write old");
    let name = "user.empty";
    if rustix::fs::setxattr(&path, name, b"", rustix::fs::XattrFlags::empty()).is_err() {
        return;
    }

    atomic::write(&path, b"new\n", 0o600).expect("atomic write");

    let size = rustix::fs::getxattr_query(&path, name).expect("empty xattr preserved");
    assert_eq!(size, 0);
}

#[cfg(unix)]
#[test]
fn fifo_target_is_rejected_without_blocking() {
    use std::os::unix::fs::FileTypeExt;

    let directory = workdir("fifo-target");
    let target = directory.join("config.toml");
    let status = std::process::Command::new("mkfifo")
        .arg(&target)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo must succeed");

    let error = atomic::write(&target, b"new\n", 0o600).expect_err("FIFO target must fail");

    assert!(
        matches!(error, atomic::AtomicError::NotRegular { .. }),
        "{error}"
    );
    assert!(
        fs::symlink_metadata(&target)
            .expect("fifo metadata")
            .file_type()
            .is_fifo()
    );
    assert!(temp_entries(&directory).is_empty());
}

#[cfg(unix)]
#[test]
fn symlink_targets_are_rejected_preserving_links_and_targets() {
    use std::os::unix::fs::symlink;

    let directory = workdir("symlink-target");
    let target = directory.join("real.toml");
    let link = directory.join("link.toml");
    fs::write(&target, b"old\n").expect("write target");
    symlink(&target, &link).expect("create symlink");

    for write in [
        atomic::write(&link, b"new\n", 0o600),
        atomic::write_if_unchanged(&link, b"new\n", 0o600, b"old\n"),
    ] {
        let error = write.expect_err("symlink target must be rejected");
        assert!(
            matches!(error, atomic::AtomicError::Symlink { .. }),
            "{error}"
        );
    }
    assert_eq!(fs::read(&target).expect("read target"), b"old\n");
    assert!(
        fs::symlink_metadata(&link)
            .expect("link metadata")
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_link(&link).expect("read link"), target);
    assert!(temp_entries(&directory).is_empty());

    let dangling = directory.join("dangling.toml");
    let missing = directory.join("missing.toml");
    symlink(&missing, &dangling).expect("create dangling symlink");
    let error = atomic::write(&dangling, b"new\n", 0o600)
        .expect_err("dangling symlink target must be rejected");
    assert!(
        matches!(error, atomic::AtomicError::Symlink { .. }),
        "{error}"
    );
    assert!(
        fs::symlink_metadata(&dangling)
            .expect("dangling metadata")
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_link(&dangling).expect("read dangling"), missing);
    assert!(!missing.exists(), "dangling target must not be created");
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
