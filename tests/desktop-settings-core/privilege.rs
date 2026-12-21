//! Privileged helper behavior with a temporary allowed root.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use desktop_settings_core::fs::guard::MAX_CONFIG_BYTES;
use desktop_settings_core::privilege::{
    INSTALLED_HELPER_PATH, PKEXEC_TIMEOUT, PrivilegedComponent, apply_with_pkexec,
    apply_with_pkexec_with_timeout, create_private_upload, format_privileged_apply_error,
    helper_args_allowed, helper_path, is_helper_invocation, is_privileged_root, privileged_apply,
    privileged_apply_in, validate_helper, validate_helper_owner, validate_noop_target,
    validate_private_parent, validate_privileged_uids, validate_upload_sizes,
};

fn root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("privilege")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create root");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).expect("chmod root");
    root
}

fn helper_fixture(name: &str, mode: u32) -> PathBuf {
    let path = root(name).join("desktop-settings-privileged");
    fs::write(&path, b"#!/bin/sh\nexit 0\n").expect("write helper fixture");
    // Some sandboxes reject setuid/setgid bits with EPERM; callers that need
    // those bits check the resulting mode and skip when unavailable.
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(mode));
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

fn backup_count(directory: &Path) -> usize {
    fs::read_dir(directory)
        .expect("read backup directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("backup"))
        .count()
}

fn greetd_document(command: &str) -> String {
    format!(
        "[terminal]\nvt = 1\n\n[default_session]\ncommand = \"{command}\"\nuser = \"greeter\"\n"
    )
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
    let backups = backup_count(&fixture.root);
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
fn writable_uploads_are_rejected() {
    let text = greetd_document("agreety --cmd /bin/sh");
    let fixture = fixture("writable-upload", &text, &text);
    fs::set_permissions(&fixture.original, fs::Permissions::from_mode(0o620))
        .expect("set group-writable mode");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        owner(&fixture.original),
    )
    .expect_err("writable upload must fail");
    assert!(error.contains("writable by group or others"), "{error}");

    fs::set_permissions(&fixture.original, fs::Permissions::from_mode(0o644))
        .expect("restore read/write mode");
    privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        owner(&fixture.original),
    )
    .expect("owner-readable upload is accepted");
    fs::set_permissions(&fixture.proposed, fs::Permissions::from_mode(0o664))
        .expect("set world-writable mode");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        true,
        owner(&fixture.original),
    )
    .expect_err("world-writable proposed upload must fail");
    assert!(error.contains("writable by group or others"), "{error}");
}

#[test]
fn hard_linked_uploads_are_rejected() {
    let text = greetd_document("agreety --cmd /bin/sh");
    let fixture = fixture("hardlink-upload", &text, &text);
    fs::hard_link(&fixture.original, fixture.root.join("hardlink.tmp")).expect("create hard link");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        owner(&fixture.original),
    )
    .expect_err("hard-linked upload must fail");
    assert!(error.contains("hard links"), "{error}");
}

#[test]
fn writable_or_foreign_upload_parent_is_rejected() {
    let text = greetd_document("agreety --cmd /bin/sh");
    let fixture = fixture("upload-parent", &text, &text);
    let uid = owner(&fixture.original);
    assert!(validate_private_parent(&fixture.original, uid).is_ok());
    let error = validate_private_parent(&fixture.original, uid.wrapping_add(1))
        .expect_err("foreign owner must fail");
    assert!(
        error.contains("parent directory") && error.contains("not owned by the caller"),
        "{error}"
    );

    fs::set_permissions(&fixture.root, fs::Permissions::from_mode(0o775))
        .expect("make parent group-writable");
    let error = privileged_apply_in(
        &fixture.root,
        PrivilegedComponent::Greetd,
        &fixture.target,
        &fixture.original,
        &fixture.proposed,
        false,
        uid,
    )
    .expect_err("group-writable parent must fail");
    assert!(
        error.contains("parent directory") && error.contains("writable by group or others"),
        "{error}"
    );
    fs::set_permissions(&fixture.root, fs::Permissions::from_mode(0o755))
        .expect("restore parent mode");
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
        // Root-owned fixtures require root; the gate's container runs as
        // non-root builder, so skip when root ownership cannot be set.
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
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety\"\n",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety\"\n",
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
fn polkit_timeout_is_generous_and_helper_validation_precedes_spawn() {
    assert!(PKEXEC_TIMEOUT >= Duration::from_secs(60));
    if helper_path().exists() {
        return;
    }
    let start = Instant::now();
    let error = apply_with_pkexec_with_timeout(
        PrivilegedComponent::Greetd,
        Path::new("/etc/greetd/config.toml"),
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety\"\n",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety\"\n",
        false,
        Duration::from_millis(10),
    )
    .expect_err("missing installed helper must fail before pkexec runs");
    assert!(error.contains("missing"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn polkit_policy_targets_installed_helper() {
    let policy_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/org.desktop-settings.policy");
    let policy = fs::read_to_string(&policy_path).expect("read polkit policy");
    assert!(policy.contains("org.desktop-settings.privileged-apply"));
    assert!(
        policy.contains("system configuration"),
        "policy describes system feature configuration"
    );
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

#[test]
fn helper_invocation_detection_uses_path_and_filename() {
    assert!(is_helper_invocation(Path::new(INSTALLED_HELPER_PATH)));
    assert!(is_helper_invocation(Path::new(
        "/tmp/somewhere/desktop-settings-privileged"
    )));
    assert!(!is_helper_invocation(Path::new("/usr/bin/dsctl")));
    assert!(!is_helper_invocation(Path::new(
        "/usr/bin/desktop-settings"
    )));
}

#[test]
fn helper_argument_allowlist_accepts_only_exact_privileged_apply() {
    let valid = [
        "privileged-apply",
        "--component",
        "greetd",
        "--target",
        "/etc/greetd/config.toml",
        "--original",
        "/tmp/original",
        "--proposed",
        "/tmp/proposed",
    ];
    helper_args_allowed(valid).expect("valid helper args");
    let mut overwrite = valid.to_vec();
    overwrite.push("--overwrite");
    helper_args_allowed(&overwrite).expect("valid overwrite helper args");

    for bad in [
        vec!["set", "greetd"],
        vec!["apply", "stasis"],
        vec!["reset", "ashell"],
        vec!["validate", "greetd"],
        vec!["awww", "--image", "/tmp/image"],
        vec!["--help"],
        vec!["--version"],
        vec![
            "privileged-apply",
            "--component",
            "greetd",
            "--target",
            "/etc/greetd/config.toml",
            "--original",
            "/tmp/original",
            "--proposed",
            "/tmp/proposed",
            "--help",
        ],
        vec![
            "privileged-apply",
            "--component",
            "other",
            "--target",
            "/etc/greetd/config.toml",
            "--original",
            "/tmp/original",
            "--proposed",
            "/tmp/proposed",
        ],
        vec!["privileged-apply", "--component", "greetd"],
        vec![
            "privileged-apply",
            "--component",
            "greetd",
            "--target",
            "--help",
            "--original",
            "/tmp/original",
            "--proposed",
            "/tmp/proposed",
        ],
        vec![
            "privileged-apply",
            "--component",
            "greetd",
            "--target",
            "/etc/greetd/config.toml",
            "--original",
            "/tmp/original",
            "--proposed",
            "--overwrite",
        ],
    ] {
        let error = helper_args_allowed(&bad).expect_err("bad helper args must fail");
        assert!(
            error.contains("only accepts the exact privileged-apply command"),
            "{bad:?}: {error}"
        );
    }
}

#[test]
fn setuid_helper_is_rejected() {
    let path = helper_fixture("setuid", 0o4755);
    if fs::metadata(&path).unwrap().permissions().mode() & 0o4000 == 0 {
        return;
    }
    let error = validate_helper(&path).expect_err("setuid helper must fail");
    assert!(error.contains("setuid or setgid"), "{error}");
}

#[test]
fn setgid_helper_is_rejected() {
    let path = helper_fixture("setgid", 0o2755);
    if fs::metadata(&path).unwrap().permissions().mode() & 0o2000 == 0 {
        return;
    }
    let error = validate_helper(&path).expect_err("setgid helper must fail");
    assert!(error.contains("setuid or setgid"), "{error}");
}

#[test]
fn helper_with_file_capabilities_is_rejected() {
    let path = helper_fixture("capabilities", 0o755);
    let Ok(status) = Command::new("setcap")
        .arg("cap_net_bind_service=+ep")
        .arg(&path)
        .status()
    else {
        return;
    };
    if !status.success() {
        return;
    }
    let error = validate_helper(&path).expect_err("capability helper must fail");
    assert!(error.contains("file capabilities"), "{error}");
}

#[test]
fn privileged_uid_validation_requires_both_real_and_effective_root() {
    validate_privileged_uids(0, 0).expect("root ids accepted");
    for (real, effective) in [(1, 0), (0, 1), (1000, 1000)] {
        let error = validate_privileged_uids(real, effective).expect_err("non-root ids must fail");
        assert!(error.contains("real and effective uid 0"), "{error}");
    }
    let _ = is_privileged_root();
}

#[test]
fn production_helper_checks_root_before_pkexec_uid() {
    if is_privileged_root() {
        return;
    }
    let directory = root("production-root");
    let error = privileged_apply(
        PrivilegedComponent::Greetd,
        &directory.join("config.toml"),
        &directory.join("original"),
        &directory.join("proposed"),
        false,
    )
    .expect_err("non-root helper invocation must fail");
    assert!(error.contains("real and effective uid 0"), "{error}");
    assert!(!error.contains("PKEXEC_UID"), "{error}");
}

#[test]
fn helper_rejects_semantically_invalid_greetd_and_regreet_drafts() {
    for (name, component, text) in [
        ("empty-greetd", PrivilegedComponent::Greetd, ""),
        (
            "vt-bogus",
            PrivilegedComponent::Greetd,
            "[terminal]\nvt = \"bogus\"\n[default_session]\ncommand = \"true\"\n",
        ),
        (
            "missing-session",
            PrivilegedComponent::Greetd,
            "[terminal]\nvt = 1\n",
        ),
        ("empty-regreet", PrivilegedComponent::Regreet, ""),
    ] {
        let directory = root(name);
        let target = directory.join(match component {
            PrivilegedComponent::Greetd => "config.toml",
            PrivilegedComponent::Regreet => "regreet.toml",
            PrivilegedComponent::Settings => "config.yaml",
        });
        let original = directory.join("original.tmp");
        let proposed = directory.join("proposed.tmp");
        fs::write(&target, text).expect("write target");
        fs::write(&original, text).expect("write original");
        fs::write(&proposed, text).expect("write proposed");
        let error = privileged_apply_in(
            &directory,
            component,
            &target,
            &original,
            &proposed,
            false,
            owner(&original),
        )
        .expect_err("invalid semantic draft must fail");
        assert_eq!(error, "invalid configuration: parse error", "{name}");
    }
}

#[test]
fn helper_settings_component_name_and_args_are_allowed() {
    assert_eq!(
        PrivilegedComponent::parse("settings"),
        Some(PrivilegedComponent::Settings)
    );
    assert_eq!(PrivilegedComponent::Settings.name(), "settings");
    let valid = [
        "privileged-apply",
        "--component",
        "settings",
        "--target",
        "/etc/desktop-settings/config.yaml",
        "--original",
        "/tmp/original",
        "--proposed",
        "/tmp/proposed",
    ];
    helper_args_allowed(valid).expect("settings helper args are allowed");
}

#[test]
fn settings_privileged_apply_creates_0644_preserves_mode_and_validates() {
    let directory = root("settings-apply");
    let target = directory.join("config.yaml");
    let original = directory.join("original.tmp");
    let proposed = directory.join("proposed.tmp");
    fs::write(&original, b"").expect("write empty original");
    let first = b"features:\n  legacy_awww: true\n";
    fs::write(&proposed, first).expect("write first proposal");
    let uid = owner(&original);

    privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        false,
        uid,
    )
    .expect("create system config");
    assert_eq!(mode(&target), 0o644);
    assert_eq!(fs::read(&target).unwrap(), first);

    fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).expect("set existing mode");
    let second = b"features:\n  legacy_awww: true\n  niri: false\n";
    fs::write(&original, first).expect("write previous original");
    fs::write(&proposed, second).expect("write second proposal");
    privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        false,
        uid,
    )
    .expect("update system config");
    assert_eq!(mode(&target), 0o600, "existing mode preserved");
    assert_eq!(fs::read(&target).unwrap(), second);
    let backups = backup_count(&directory);
    assert!(backups >= 1, "backup missing");

    // External changes are refused.
    fs::write(&target, b"features:\n  legacy_awww: false\n").expect("external change");
    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        false,
        uid,
    )
    .expect_err("external change rejected");
    assert!(error.contains("changed on disk"), "{error}");

    // Invalid YAML is refused even with overwrite.
    fs::write(&target, second).expect("restore target");
    let invalid = directory.join("invalid.tmp");
    fs::write(&invalid, b"features:\n  ashell: nope\n").expect("write invalid");
    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &invalid,
        true,
        uid,
    )
    .expect_err("invalid YAML rejected");
    assert_eq!(error, "invalid configuration: parse error");
    assert_eq!(fs::read(&target).unwrap(), second);

    // Targets outside /etc/desktop-settings (or the test root) are refused.
    let outside = directory.join("other.yaml");
    fs::write(&outside, first).expect("write outside target");
    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &outside,
        &original,
        &proposed,
        true,
        uid,
    )
    .expect_err("outside target rejected");
    assert!(error.contains("refusing"), "{error}");
}

#[test]
fn settings_privileged_apply_creates_and_fixes_traversable_parent() {
    let base = root("settings-parent");
    let directory = base.join("desktop-settings");
    let target = directory.join("config.yaml");
    let original = base.join("original.tmp");
    let proposed = base.join("proposed.tmp");
    let first = b"features:\n  legacy_awww: true\n";
    let second = b"features:\n  legacy_awww: false\n";
    fs::write(&original, b"").expect("write empty original");
    fs::write(&proposed, first).expect("write first proposal");
    let uid = owner(&original);

    privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        false,
        uid,
    )
    .expect("create system config with missing parent");
    assert_eq!(mode(&directory), 0o755);
    assert_eq!(mode(&target), 0o644);
    assert_eq!(fs::read(&target).unwrap(), first);

    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
        .expect("make parent private");
    fs::write(&original, first).expect("write previous original");
    fs::write(&proposed, second).expect("write second proposal");
    privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        false,
        uid,
    )
    .expect("fix private parent mode");
    assert_eq!(mode(&directory), 0o755);
    assert_eq!(fs::read(&target).unwrap(), second);

    fs::set_permissions(&directory, fs::Permissions::from_mode(0o775))
        .expect("make parent group-writable");
    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        true,
        uid,
    )
    .expect_err("writable system config directory must be rejected");
    assert!(error.contains("group- or world-writable"), "{error}");
    assert_eq!(fs::read(&target).unwrap(), second);
}

#[test]
fn settings_privileged_overwrite_replaces_external_change_with_backup_and_mode() {
    let directory = root("settings-overwrite");
    let target = directory.join("config.yaml");
    let original = directory.join("original.tmp");
    let proposed = directory.join("proposed.tmp");
    let staged = b"features:\n  legacy_awww: false\n";
    let external = b"features:\n  legacy_awww: true\n";
    let next = b"features:\n  niri: false\n";
    fs::write(&target, external).expect("write external change");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).expect("chmod target");
    fs::write(&original, staged).expect("write staged original");
    fs::write(&proposed, next).expect("write proposal");
    let uid = owner(&original);

    privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        true,
        uid,
    )
    .expect("privileged overwrite");

    assert_eq!(fs::read(&target).unwrap(), next);
    assert_eq!(mode(&target), 0o644);
    let backups: Vec<Vec<u8>> = fs::read_dir(&directory)
        .expect("read backup directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("backup"))
        .map(|entry| fs::read(entry.path()).expect("read backup"))
        .collect();
    assert!(
        backups.iter().any(|contents| contents == external),
        "backup missing external contents"
    );
}

#[test]
fn privileged_apply_with_unchanged_proposed_does_not_backup_or_rotate() {
    let directory = root("noop-backups");
    let target = directory.join("config.toml");
    let original = directory.join("original.tmp");
    let proposed = directory.join("proposed.tmp");
    let text = greetd_document("agreety --cmd /bin/sh");
    fs::write(&target, &text).expect("write target");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).expect("chmod target");
    fs::write(&original, &text).expect("write original");
    fs::write(&proposed, &text).expect("write proposed");
    for stamp in [
        "20260101T000000",
        "20260102T000000",
        "20260103T000000",
        "20260104T000000",
        "20260105T000000",
    ] {
        fs::write(
            directory.join(format!("config.toml.desktop-settings-backup-{stamp}")),
            b"old backup",
        )
        .expect("write backup");
    }
    let before: Vec<_> = fs::read_dir(&directory)
        .expect("read directory")
        .map(|entry| entry.expect("entry").file_name())
        .collect();

    privileged_apply_in(
        &directory,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        false,
        owner(&original),
    )
    .expect("noop apply");

    assert_eq!(fs::read(&target).unwrap(), text.as_bytes());
    assert_eq!(mode(&target), 0o640);
    let after: Vec<_> = fs::read_dir(&directory)
        .expect("read directory")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(before.len(), after.len());
    for name in before {
        assert!(after.contains(&name), "backup entry changed: {name:?}");
    }
}

#[test]
fn upload_size_validation_enforces_exact_limit() {
    let max = usize::try_from(MAX_CONFIG_BYTES).expect("limit fits");
    let at_limit = vec![b'a'; max];
    validate_upload_sizes(&at_limit, &at_limit).expect("exact limit accepted");
    let over = vec![b'a'; max + 1];
    let error = validate_upload_sizes(&over, b"").expect_err("oversized original rejected");
    assert!(
        error.contains("original") && error.contains("larger than 1 MiB"),
        "{error}"
    );
    let error = validate_upload_sizes(b"", &over).expect_err("oversized proposed rejected");
    assert!(
        error.contains("proposed") && error.contains("larger than 1 MiB"),
        "{error}"
    );
}

#[test]
fn parent_rejects_oversized_upload_before_helper_or_pkexec() {
    let max = usize::try_from(MAX_CONFIG_BYTES).expect("limit fits");
    let over = vec![b'a'; max + 1];

    let error = apply_with_pkexec_with_timeout(
        PrivilegedComponent::Settings,
        Path::new("/etc/desktop-settings/config.yaml"),
        &over,
        b"",
        false,
        Duration::from_millis(10),
    )
    .expect_err("oversized upload must fail before helper validation");

    assert!(
        error.contains("original") && error.contains("larger than 1 MiB"),
        "{error}"
    );
}

#[test]
fn privileged_parent_rejects_symlink_and_regular_file() {
    for component in [
        PrivilegedComponent::Greetd,
        PrivilegedComponent::Regreet,
        PrivilegedComponent::Settings,
    ] {
        let base = root(&format!("parent-shape-{}", component.name()));
        let real = base.join("real");
        fs::create_dir(&real).expect("create real parent");
        let linked = base.join("linked");
        symlink(&real, &linked).expect("create parent symlink");
        let original = base.join("original.tmp");
        let proposed = base.join("proposed.tmp");
        fs::write(&original, b"").expect("write original");
        fs::write(&proposed, b"features:\n  legacy_awww: true\n").expect("write proposed");
        let uid = owner(&original);
        let file_name = match component {
            PrivilegedComponent::Greetd => "config.toml",
            PrivilegedComponent::Regreet => "regreet.toml",
            PrivilegedComponent::Settings => "config.yaml",
        };
        let linked_target = linked.join(file_name);

        let error = privileged_apply_in(
            &linked,
            component,
            &linked_target,
            &original,
            &proposed,
            false,
            uid,
        )
        .expect_err("symlinked parent rejected");
        assert!(error.contains("symlink"), "{}: {error}", component.name());
        assert!(!real.join(file_name).exists());

        let file_parent = base.join("not-a-dir");
        fs::write(&file_parent, b"keep").expect("write regular file parent");
        let file_target = file_parent.join(file_name);
        let error = privileged_apply_in(
            &file_parent,
            component,
            &file_target,
            &original,
            &proposed,
            false,
            uid,
        )
        .expect_err("regular file parent rejected");
        assert!(
            error.contains("not a directory"),
            "{}: {error}",
            component.name()
        );
        assert_eq!(fs::read(&file_parent).unwrap(), b"keep");
    }
}

#[test]
fn privileged_apply_rejects_writable_existing_target_without_backup() {
    for (component, file_name, text) in [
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
        (
            PrivilegedComponent::Settings,
            "config.yaml",
            "features:\n  legacy_awww: true\n".to_owned(),
        ),
    ] {
        let directory = root(&format!("writable-target-{}", component.name()));
        let target = directory.join(file_name);
        let original = directory.join("original.tmp");
        let proposed = directory.join("proposed.tmp");
        fs::write(&target, &text).expect("write target");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o666)).expect("chmod target");
        fs::write(&original, &text).expect("write original");
        fs::write(&proposed, &text).expect("write proposed");

        let error = privileged_apply_in(
            &directory,
            component,
            &target,
            &original,
            &proposed,
            false,
            owner(&original),
        )
        .expect_err("writable target rejected");

        assert!(
            error.contains("group- or world-writable"),
            "{}: {error}",
            component.name()
        );
        assert_eq!(fs::read(&target).unwrap(), text.as_bytes());
        assert_eq!(backup_count(&directory), 0);
    }
}

#[test]
fn settings_privileged_apply_rejects_foreign_owned_parent_when_possible() {
    if !is_privileged_root() {
        return;
    }
    let base = root("settings-foreign-parent");
    let directory = base.join("desktop-settings");
    fs::create_dir(&directory).expect("create parent");
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).expect("chmod parent");
    if chown(&directory, Some(65_534), Some(65_534)).is_err() {
        return;
    }
    let original = base.join("original.tmp");
    let proposed = base.join("proposed.tmp");
    fs::write(&original, b"").expect("write original");
    fs::write(&proposed, b"features:\n  legacy_awww: true\n").expect("write proposed");

    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &directory.join("config.yaml"),
        &original,
        &proposed,
        false,
        owner(&original),
    )
    .expect_err("foreign-owned parent rejected");

    assert!(error.contains("owned by root (uid 0)"), "{error}");
}

#[test]
fn privileged_apply_rejects_foreign_owned_target_when_possible() {
    if !is_privileged_root() {
        return;
    }
    let directory = root("foreign-target");
    let target = directory.join("config.toml");
    let original = directory.join("original.tmp");
    let proposed = directory.join("proposed.tmp");
    let text = greetd_document("agreety --cmd /bin/sh");
    fs::write(&target, &text).expect("write target");
    fs::write(&original, &text).expect("write original");
    fs::write(&proposed, &text).expect("write proposed");
    if chown(&target, Some(65_534), Some(65_534)).is_err() {
        return;
    }

    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Greetd,
        &target,
        &original,
        &proposed,
        false,
        owner(&original),
    )
    .expect_err("foreign-owned target rejected");

    assert!(error.contains("owned by root (uid 0)"), "{error}");
    assert_eq!(fs::read(&target).unwrap(), text.as_bytes());
    assert_eq!(backup_count(&directory), 0);
}

#[test]
fn settings_privileged_apply_rejects_symlink_target() {
    let directory = root("settings-symlink");
    let target = directory.join("config.yaml");
    let real = directory.join("real.yaml");
    let original = directory.join("original.tmp");
    let proposed = directory.join("proposed.tmp");
    fs::write(&real, b"features:\n  niri: true\n").expect("write real target");
    fs::write(&original, b"").expect("write original");
    fs::write(&proposed, b"features:\n  niri: false\n").expect("write proposal");
    symlink(&real, &target).expect("create target symlink");

    let error = privileged_apply_in(
        &directory,
        PrivilegedComponent::Settings,
        &target,
        &original,
        &proposed,
        true,
        owner(&original),
    )
    .expect_err("symlink target rejected");
    assert!(error.contains("must not be a symlink"), "{error}");
    assert_eq!(
        fs::read(&real).unwrap(),
        b"features:\n  niri: true\n",
        "symlink target stays untouched"
    );
}

#[test]
fn parent_noop_validation_rejects_unsafe_metadata() {
    let base = root("noop-validation");
    let parent = base.join("desktop-settings");
    let target = parent.join("config.yaml");
    fs::create_dir(&parent).expect("create settings parent");
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).expect("chmod parent");
    let original = b"features:\n  legacy_awww: false\n";
    fs::write(&target, original).expect("write target");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).expect("chmod target");
    let uid = owner(&parent);

    assert!(
        validate_noop_target(
            &parent,
            PrivilegedComponent::Settings,
            &target,
            original,
            uid
        )
        .expect("valid settings noop")
    );

    fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).expect("chmod private parent");
    assert!(
        !validate_noop_target(
            &parent,
            PrivilegedComponent::Settings,
            &target,
            original,
            uid
        )
        .expect("private settings parent must defer to helper")
    );
    fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).expect("restore parent");

    let error = validate_noop_target(
        &parent,
        PrivilegedComponent::Settings,
        &target,
        original,
        uid.wrapping_add(1),
    )
    .expect_err("foreign-owned parent must be rejected");
    assert!(
        error.contains("parent directory") && error.contains("owned by uid"),
        "{error}"
    );

    let link_base = root("noop-symlink-parent");
    let link_parent = link_base.join("desktop-settings");
    let real_parent = link_base.join("real");
    fs::create_dir(&real_parent).expect("create real parent");
    fs::set_permissions(&real_parent, fs::Permissions::from_mode(0o755))
        .expect("chmod real parent");
    let link_target = link_parent.join("config.yaml");
    fs::write(real_parent.join("config.yaml"), original).expect("write real target");
    symlink(&real_parent, &link_parent).expect("create parent symlink");
    let error = validate_noop_target(
        &link_parent,
        PrivilegedComponent::Settings,
        &link_target,
        original,
        owner(&real_parent),
    )
    .expect_err("symlinked parent must be rejected");
    assert!(error.contains("symlink"), "{error}");

    let target_base = root("noop-target-case");
    let target_parent = target_base.join("desktop-settings");
    fs::create_dir(&target_parent).expect("create target parent");
    fs::set_permissions(&target_parent, fs::Permissions::from_mode(0o755))
        .expect("chmod target parent");
    let real_target = target_parent.join("real.yaml");
    let linked_target = target_parent.join("config.yaml");
    fs::write(&real_target, original).expect("write target");
    symlink(&real_target, &linked_target).expect("create target symlink");
    let error = validate_noop_target(
        &target_parent,
        PrivilegedComponent::Settings,
        &linked_target,
        original,
        owner(&target_parent),
    )
    .expect_err("symlink target must be rejected before no-op");
    assert!(error.contains("must not be a symlink"), "{error}");

    let writable_base = root("noop-writable-target");
    let writable_parent = writable_base.join("desktop-settings");
    fs::create_dir(&writable_parent).expect("create writable parent");
    fs::set_permissions(&writable_parent, fs::Permissions::from_mode(0o755))
        .expect("chmod writable parent");
    let writable_target = writable_parent.join("config.yaml");
    fs::write(&writable_target, original).expect("write writable target");
    fs::set_permissions(&writable_target, fs::Permissions::from_mode(0o666))
        .expect("chmod writable target");
    let error = validate_noop_target(
        &writable_parent,
        PrivilegedComponent::Settings,
        &writable_target,
        original,
        owner(&writable_parent),
    )
    .expect_err("writable target must be rejected before no-op");
    assert!(error.contains("group- or world-writable"), "{error}");

    let foreign_base = root("noop-foreign-target");
    let foreign_parent = foreign_base.join("desktop-settings");
    fs::create_dir(&foreign_parent).expect("create foreign parent");
    fs::set_permissions(&foreign_parent, fs::Permissions::from_mode(0o755))
        .expect("chmod foreign parent");
    let foreign_target = foreign_parent.join("config.yaml");
    fs::write(&foreign_target, original).expect("write foreign target");
    fs::set_permissions(&foreign_target, fs::Permissions::from_mode(0o644))
        .expect("chmod foreign target");
    let uid = owner(&foreign_parent);
    let foreign_uid = uid.wrapping_add(1);
    if chown(&foreign_target, Some(foreign_uid), Some(foreign_uid)).is_ok() {
        let error = validate_noop_target(
            &foreign_parent,
            PrivilegedComponent::Settings,
            &foreign_target,
            original,
            uid,
        )
        .expect_err("foreign-owned target must be rejected before no-op");
        assert!(
            error.contains("system config") && error.contains("owned by uid"),
            "{error}"
        );
    }
}

#[test]
fn helper_failure_message_includes_trimmed_bounded_stderr() {
    use std::os::unix::process::ExitStatusExt;

    let status = std::process::ExitStatus::from_raw(1 << 8);
    let message = format_privileged_apply_error(&status, b"  \npermission denied\n  ");
    assert!(
        message.contains("privileged apply failed with"),
        "{message}"
    );
    assert!(message.contains(&status.to_string()), "{message}");
    assert!(message.ends_with(": permission denied"), "{message:?}");
    assert!(!message.contains("\npermission denied"), "{message:?}");

    let fallback = format_privileged_apply_error(&status, b" \n\t ");
    assert_eq!(fallback, format!("privileged apply failed with {status}"));

    let long = vec![b'x'; 32_000];
    let bounded = format_privileged_apply_error(&status, &long);
    assert!(bounded.len() < 8_000, "message length {}", bounded.len());
    assert!(bounded.contains("xxxx"), "{bounded}");

    let multibyte = "é".repeat(8_000).into_bytes();
    let bounded = format_privileged_apply_error(&status, &multibyte);
    assert!(bounded.len() < 8_000, "message length {}", bounded.len());
}
