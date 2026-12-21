//! Path guard boundaries: size, regular files, symlinks, change detection.

use std::fs;
use std::path::PathBuf;

use desktop_settings_core::fs::guard::{self, GuardError, MAX_CONFIG_BYTES};

#[path = "../support/temp.rs"]
mod temp;

fn case(name: &str) -> PathBuf {
    temp::case_dir("guard", name)
}

#[test]
fn read_treats_a_missing_file_as_empty() {
    let path = case("missing").join("config.toml");

    assert_eq!(guard::read(&path).expect("read missing"), Vec::<u8>::new());
}

#[test]
fn read_rejects_a_directory() {
    let path = case("directory");

    let error = guard::read(&path).expect_err("directory must be rejected");

    assert!(matches!(error, GuardError::NotRegular { .. }));
}

#[test]
fn read_rejects_a_file_larger_than_one_mib() {
    let path = case("too-large").join("config.toml");
    let file = fs::File::create(&path).expect("create file");
    file.set_len(MAX_CONFIG_BYTES + 1).expect("extend file");

    let error = guard::read(&path).expect_err("large file must be rejected");

    assert!(matches!(error, GuardError::TooLarge { .. }));
}

#[cfg(unix)]
#[test]
fn read_rejects_a_socket_without_blocking() {
    use std::os::unix::net::UnixListener;

    let path = case("socket").join("config.sock");
    let _listener = UnixListener::bind(&path).expect("bind socket");

    let error = guard::read(&path).expect_err("socket must be rejected");

    assert!(matches!(error, GuardError::NotRegular { .. }));
}

#[cfg(unix)]
#[test]
fn resolve_target_follows_a_symlink_to_a_regular_file() {
    use std::os::unix::fs::symlink;

    let directory = case("symlink-file");
    let target = directory.join("real.toml");
    let link = directory.join("link.toml");
    fs::write(&target, "value = 1\n").expect("write target");
    symlink(&target, &link).expect("create symlink");

    let resolved = guard::resolve_target(&link).expect("resolve symlink");

    assert_eq!(
        resolved,
        fs::canonicalize(target).expect("canonical target")
    );
}

#[cfg(unix)]
#[test]
fn resolve_target_rejects_a_broken_symlink() {
    use std::os::unix::fs::symlink;

    let directory = case("broken-symlink");
    let link = directory.join("link.toml");
    symlink(directory.join("missing.toml"), &link).expect("create symlink");

    let error = guard::resolve_target(&link).expect_err("broken symlink must fail");

    assert!(matches!(error, GuardError::BrokenSymlink { .. }));
}

#[cfg(unix)]
#[test]
fn resolve_target_rejects_a_symlink_to_a_directory() {
    use std::os::unix::fs::symlink;

    let directory = case("symlink-directory");
    let target = directory.join("directory");
    let link = directory.join("link.toml");
    fs::create_dir(&target).expect("create directory");
    symlink(&target, &link).expect("create symlink");

    let error = guard::resolve_target(&link).expect_err("directory symlink must fail");

    assert!(matches!(error, GuardError::NotRegular { .. }));
}

#[test]
fn changed_detects_different_bytes() {
    let path = case("changed").join("config.toml");
    fs::write(&path, "value = 2\n").expect("write file");

    assert!(guard::changed(&path, b"value = 1\n").expect("check changed"));
    assert!(!guard::changed(&path, b"value = 2\n").expect("check unchanged"));
}

#[cfg(unix)]
#[test]
fn read_rejects_a_dangling_symlink() {
    use std::os::unix::fs::symlink;

    let directory = case("dangling-symlink");
    let link = directory.join("config.toml");
    symlink(directory.join("missing.toml"), &link).expect("create dangling symlink");

    let optional = guard::read_optional(&link).expect_err("dangling symlink must fail");
    assert!(matches!(optional, GuardError::BrokenSymlink { .. }));
    let error = guard::read(&link).expect_err("dangling symlink must fail");
    assert!(matches!(error, GuardError::BrokenSymlink { .. }));
}
#[test]
fn resolve_target_accepts_a_missing_nested_parent() {
    let directory = case("nested-parent");
    let path = directory.join("new/child/config.toml");

    let resolved = guard::resolve_target(&path).expect("resolve missing nested path");

    assert!(resolved.ends_with("new/child/config.toml"));
    assert!(resolved.is_absolute());
}

#[cfg(unix)]
#[test]
fn nested_dangling_symlink_ancestor_is_rejected() {
    use std::os::unix::fs::symlink;

    let directory = case("nested-dangling-symlink");
    let link = directory.join("link");
    symlink(directory.join("missing-dir"), &link).expect("create dangling ancestor symlink");
    let path = link.join("nested/config.toml");

    let error = guard::read_optional(&path).expect_err("nested dangling ancestor must fail");
    assert!(matches!(error, GuardError::BrokenSymlink { .. }), "{error}");
    let error = guard::read(&path).expect_err("nested dangling ancestor must fail");
    assert!(matches!(error, GuardError::BrokenSymlink { .. }), "{error}");
    let error = guard::resolve_target(&path).expect_err("nested dangling ancestor must fail");
    assert!(matches!(error, GuardError::BrokenSymlink { .. }), "{error}");
}
