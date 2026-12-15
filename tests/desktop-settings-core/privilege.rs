//! Privileged helper behavior with a temporary allowed root.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};
use std::path::{Path, PathBuf};

use desktop_settings_core::privilege::{
    INSTALLED_HELPER_PATH, PrivilegedComponent, apply_with_pkexec, helper_path,
    privileged_apply_in, validate_helper,
};

fn root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("privilege")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create root");
    root
}

fn helper_fixture(name: &str, mode: u32) -> PathBuf {
    let path = root(name).join("desktop-settings-privileged");
    fs::write(&path, b"#!/bin/sh\nexit 0\n").expect("write helper fixture");
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("set helper mode");
    path
}

fn is_root_owned(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .expect("helper fixture metadata")
        .uid()
        == 0
}

#[test]
fn privileged_apply_verifies_validates_and_writes() {
    let root = root("apply");
    let target = root.join("config.toml");
    let original_text =
        "[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n";
    let proposed_text =
        "[default_session]\ncommand = \"agreety --cmd /bin/zsh\"\nuser = \"greeter\"\n";
    fs::write(&target, original_text).expect("write target");
    let original = root.join("original.tmp");
    let proposed = root.join("proposed.tmp");
    fs::write(&original, original_text).expect("write original");
    fs::write(&proposed, proposed_text).expect("write proposed");

    privileged_apply_in(
        &root,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        false,
    )
    .expect("privileged apply");

    assert_eq!(fs::read_to_string(&target).unwrap(), proposed_text);
    let backups = fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("backup"))
        .count();
    assert!(backups >= 1, "backup missing");

    // External changes are refused.
    fs::write(&target, "changed\n").expect("change target");
    let error = privileged_apply_in(
        &root,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        false,
    )
    .expect_err("external change must fail");
    assert!(error.contains("changed on disk"), "{error}");

    // Targets outside the allowed root are refused.
    let outside = root.join("other.toml");
    fs::write(&outside, original_text).expect("write outside");
    let error = privileged_apply_in(
        &root,
        PrivilegedComponent::Greetd,
        &outside,
        &original,
        &proposed,
        false,
    )
    .expect_err("outside target must fail");
    assert!(error.contains("refusing"), "{error}");

    // An invalid draft is refused even with overwrite.
    fs::write(&proposed, "[terminal\n").expect("write invalid");
    let error = privileged_apply_in(
        &root,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        true,
    )
    .expect_err("invalid draft must fail");
    assert!(!error.is_empty());
}

#[test]
fn helper_path_is_fixed_install_location() {
    assert_eq!(
        INSTALLED_HELPER_PATH,
        "/usr/libexec/desktop-settings-privileged"
    );
    assert_eq!(
        helper_path(),
        Path::new("/usr/libexec/desktop-settings-privileged")
    );
}

#[test]
fn valid_root_owned_helper_passes() {
    let path = helper_fixture("valid", 0o755);
    if !is_root_owned(&path) {
        // The container gate runs as root; unprivileged sandboxes cannot
        // create a root-owned fixture.
        return;
    }
    validate_helper(&path).expect("valid root-owned executable helper");
}

#[test]
fn missing_helper_is_rejected() {
    let path = root("missing").join("desktop-settings-privileged");
    let error = validate_helper(&path).expect_err("missing helper must fail");
    assert!(error.contains("missing"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn symlink_helper_is_rejected() {
    let directory = root("symlink");
    let target = directory.join("dsctl");
    fs::write(&target, b"#!/bin/sh\nexit 0\n").expect("write target");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).expect("set target mode");
    let helper = directory.join("desktop-settings-privileged");
    symlink(&target, &helper).expect("create symlink");
    let error = validate_helper(&helper).expect_err("symlink helper must fail");
    assert!(error.contains("symlink"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn non_executable_helper_is_rejected() {
    let path = helper_fixture("not-executable", 0o644);
    let error = validate_helper(&path).expect_err("non-executable helper must fail");
    assert!(error.contains("executable"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn group_writable_helper_is_rejected() {
    let path = helper_fixture("group-writable", 0o775);
    let error = validate_helper(&path).expect_err("group-writable helper must fail");
    assert!(error.contains("group- or world-writable"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn world_writable_helper_is_rejected() {
    let path = helper_fixture("world-writable", 0o757);
    let error = validate_helper(&path).expect_err("world-writable helper must fail");
    assert!(error.contains("group- or world-writable"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn non_root_owned_helper_is_rejected() {
    let path = helper_fixture("non-root", 0o755);
    if is_root_owned(&path) {
        chown(&path, Some(65_534), Some(65_534)).expect("change helper owner");
    }
    let error = validate_helper(&path).expect_err("non-root-owned helper must fail");
    assert!(error.contains("owned by root"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn parent_refuses_missing_installed_helper_without_pkexec() {
    if helper_path().exists() {
        // Never invoke pkexec from tests; the container gate has no helper.
        return;
    }
    let error = apply_with_pkexec(
        PrivilegedComponent::Greetd,
        Path::new("/etc/greetd/config.toml"),
        b"[default_session]\ncommand = \"agreety\"\n",
        b"[default_session]\ncommand = \"agreety\"\n",
        false,
    )
    .expect_err("missing installed helper must fail");
    assert!(
        error.contains("/usr/libexec/desktop-settings-privileged"),
        "{error}"
    );
    assert!(error.contains("missing"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn polkit_policy_targets_installed_helper() {
    let policy_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/org.desktop-settings.policy");
    let policy = fs::read_to_string(&policy_path).expect("read polkit policy");
    assert!(policy.contains("org.desktop-settings.privileged-apply"));
    assert!(policy.contains(&format!(
        "<annotate key=\"org.freedesktop.policykit.exec.path\">{}</annotate>",
        helper_path().display()
    )));
    for decision in ["allow_any", "allow_inactive", "allow_active"] {
        assert!(
            policy.contains(&format!("<{decision}>auth_admin</{decision}>")),
            "{decision} must default to auth_admin"
        );
    }
}
