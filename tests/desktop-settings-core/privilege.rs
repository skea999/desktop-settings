//! Privileged helper behavior with a temporary allowed root.

use std::fs;
use std::path::PathBuf;

use desktop_settings_core::privilege::{PrivilegedComponent, privileged_apply_in};

fn root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("privilege")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create root");
    root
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
