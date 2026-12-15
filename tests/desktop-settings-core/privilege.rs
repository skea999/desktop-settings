//! Privileged helper behavior with a temporary allowed root.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use desktop_settings_core::fs::guard::MAX_CONFIG_BYTES;
use desktop_settings_core::privilege::{
    INSTALLED_HELPER_PATH, PrivilegedComponent, apply_with_pkexec, create_private_upload,
    helper_path, privileged_apply_in, validate_helper, validate_helper_owner,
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

fn owner(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").uid()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

fn greetd_document(command: &str) -> String {
    format!("[default_session]\ncommand = \"{command}\"\nuser = \"greeter\"\n")
}

struct ApplyFixture {
    root: PathBuf,
    target: PathBuf,
    original: PathBuf,
    proposed: PathBuf,
}

fn fixture(name: &str, original_text: &str, proposed_text: &str) -> ApplyFixture {
    let root = root(name);
    let target = root.join("config.toml");
    let original = root.join("original.tmp");
    let proposed = root.join("proposed.tmp");
    fs::write(&target, original_text).expect("write target");
    fs::write(&original, original_text).expect("write original");
    fs::write(&proposed, proposed_text).expect("write proposed");
    ApplyFixture {
        root,
        target,
        original,
        proposed,
    }
}

#[test]
fn privileged_apply_verifies_validates_and_writes() {
    let original_text = greetd_document("agreety --cmd /bin/sh");
    let proposed_text = greetd_document("agreety --cmd /bin/zsh");
    let fixture = fixture("apply", &original_text, &proposed_text);
    let uid = owner(&fixture.original);

    privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        uid,
    )
    .expect("privileged apply");

    assert_eq!(fs::read_to_string(&fixture.target).unwrap(), proposed_text);
    let backups = fs::read_dir(&fixture.root)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("backup"))
        .count();
    assert!(backups >= 1, "backup missing");

    // External changes are refused.
    fs::write(&fixture.target, "changed\n").expect("change target");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        uid,
    )
    .expect_err("external change must fail");
    assert!(error.contains("changed on disk"), "{error}");

    // Targets outside the allowed root are refused.
    let outside = fixture.root.join("other.toml");
    fs::write(&outside, &original_text).expect("write outside");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &outside,
        &fixture.original,
        &fixture.proposed,
        false,
        uid,
    )
    .expect_err("outside target must fail");
    assert!(error.contains("refusing"), "{error}");

    // An invalid draft is refused even with overwrite.
    fs::write(&fixture.proposed, "[terminal\n").expect("write invalid");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        true,
        uid,
    )
    .expect_err("invalid draft must fail");
    assert_eq!(error, "invalid configuration: parse error");
}

#[test]
fn new_privileged_files_use_0600() {
    for (component, file_name, proposed) in [
        (
            PrivilegedComponent::Greetd,
            "config.toml",
            greetd_document("agreety --cmd /bin/sh"),
        ),
        (
            PrivilegedComponent::Regreet,
            "regreet.toml",
            "[background]\npath = \"/tmp/bg.png\"\n".to_owned(),
        ),
    ] {
        let root = root(component.name());
        let target = root.join(file_name);
        let original = root.join("original.tmp");
        let proposed_path = root.join("proposed.tmp");
        fs::write(&original, b"").expect("write original");
        fs::write(&proposed_path, proposed.as_bytes()).expect("write proposed");
        let uid = owner(&original);

        privileged_apply_in(
            &root,
            component,
            &target,
            &original,
            &proposed_path,
            false,
            uid,
        )
        .expect("privileged apply");

        assert_eq!(mode(&target), 0o600, "{} new file mode", component.name());
    }
}

#[test]
fn existing_privileged_mode_is_preserved() {
    let original_text = greetd_document("agreety --cmd /bin/sh");
    let proposed_text = greetd_document("agreety --cmd /bin/zsh");
    let fixture = fixture("preserve-mode", &original_text, &proposed_text);
    fs::set_permissions(&fixture.target, fs::Permissions::from_mode(0o640))
        .expect("set target mode");

    privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        owner(&fixture.original),
    )
    .expect("privileged apply");

    assert_eq!(mode(&fixture.target), 0o640);
    assert_eq!(fs::read_to_string(&fixture.target).unwrap(), proposed_text);
}

#[test]
fn symlinked_uploads_are_rejected() {
    let root = root("symlink-upload");
    let target = root.join("config.toml");
    let original_text = greetd_document("agreety --cmd /bin/sh");
    fs::write(&target, &original_text).expect("write target");
    let real = root.join("real.tmp");
    let original = root.join("original.tmp");
    let proposed = root.join("proposed.tmp");
    fs::write(&real, &original_text).expect("write real");
    fs::write(&proposed, &original_text).expect("write proposed");
    symlink(&real, &original).expect("create symlink");

    let error = privileged_apply_in(
        &root,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        false,
        owner(&real),
    )
    .expect_err("symlink upload must fail");
    assert!(error.contains("not a regular file"), "{error}");
}

#[test]
fn wrong_owner_is_rejected() {
    let text = greetd_document("agreety --cmd /bin/sh");
    let fixture = fixture("wrong-owner", &text, &text);
    let wrong_uid = owner(&fixture.original).wrapping_add(1);

    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        wrong_uid,
    )
    .expect_err("foreign-owned upload must fail");
    assert!(error.contains("not owned by the caller"), "{error}");
}

#[test]
fn oversized_upload_is_rejected() {
    let root = root("oversized-upload");
    let target = root.join("config.toml");
    let original = root.join("original.tmp");
    let proposed = root.join("proposed.tmp");
    fs::File::create(&original)
        .expect("create original")
        .set_len(MAX_CONFIG_BYTES + 1)
        .expect("extend original");
    let proposed_text = greetd_document("agreety --cmd /bin/sh");
    fs::write(&proposed, &proposed_text).expect("write proposed");

    let error = privileged_apply_in(
        &root,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        false,
        owner(&original),
    )
    .expect_err("oversized upload must fail");
    assert!(error.contains("larger than 1 MiB"), "{error}");
}

#[test]
fn parse_errors_do_not_echo_config_contents() {
    let original_text = greetd_document("agreety --cmd /bin/sh");
    let secret = ["TOP", "SECRET", "TOKEN_123"].concat();
    let proposed_text = format!("[default_session]\ncommand = \"{secret}\n");
    let fixture = fixture("redacted-error", &original_text, &proposed_text);

    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        true,
        owner(&fixture.original),
    )
    .expect_err("invalid config must fail");
    assert_eq!(error, "invalid configuration: parse error");
    assert!(!error.contains(&secret), "{error}");
}

#[test]
fn private_upload_staging_is_private_and_cleaned_up() {
    let upload = create_private_upload(b"original", b"proposed").expect("create upload");
    let directory = upload.directory().to_path_buf();
    assert_eq!(mode(&directory), 0o700);
    assert_eq!(mode(upload.original_path()), 0o600);
    assert_eq!(mode(upload.proposed_path()), 0o600);
    assert_eq!(fs::read(upload.original_path()).unwrap(), b"original");
    assert_eq!(fs::read(upload.proposed_path()).unwrap(), b"proposed");
    assert!(directory.starts_with(std::env::temp_dir()));

    drop(upload);
    assert!(!directory.exists(), "staging directory must be removed");
}

#[test]
fn private_upload_staging_is_cleaned_up_on_panic() {
    let captured = Arc::new(Mutex::new(None::<PathBuf>));
    let captured_in = Arc::clone(&captured);
    let result = catch_unwind(AssertUnwindSafe(move || {
        let upload = create_private_upload(b"original", b"proposed").expect("create upload");
        *captured_in.lock().expect("lock") = Some(upload.directory().to_path_buf());
        panic!("simulated panic after staging");
    }));
    assert!(result.is_err());
    let directory = captured.lock().expect("lock").clone().expect("path");
    assert!(
        !directory.exists(),
        "staging directory must be removed on panic"
    );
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
    if is_root_owned(&path) && chown(&path, Some(65_534), Some(65_534)).is_err() {
        // Containers with dropped capabilities cannot create another owner.
        // The ownership rule is covered directly below.
        return;
    }
    let error = validate_helper(&path).expect_err("non-root-owned helper must fail");
    assert!(error.contains("owned by root"), "{error}");
    assert!(error.contains("install"), "{error}");
}

#[test]
fn helper_owner_must_be_root() {
    let path = Path::new("/usr/libexec/desktop-settings-privileged");
    validate_helper_owner(path, 0).expect("root owner accepted");
    let error = validate_helper_owner(path, 65_534).expect_err("non-root owner must fail");
    assert!(error.contains("owned by root"), "{error}");
    assert!(error.contains("uid 65534"), "{error}");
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
