//! Detection matrix with fake executable directories.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use desktop_settings_core::detect::{Component, Detection, find_executable};

fn fixture_dir(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("artifacts/tests/detect")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture dir");
    root
}

fn write_executable(path: &Path) {
    let mut file = fs::File::create(path).expect("create fixture binary");
    file.write_all(b"#!/bin/sh\nexit 0\n")
        .expect("write fixture binary");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .expect("mark fixture executable");
    }
}

#[test]
fn missing_binaries_are_not_detected() {
    let dir = fixture_dir("missing");
    let detection = Detection::from_path_var(dir.as_os_str());

    assert!(!detection.is_available(Component::Ashell));
    assert!(!detection.is_available(Component::Niri));
    assert!(!detection.is_available(Component::Greetd));
    assert!(!detection.is_available(Component::Regreet));
    assert!(!detection.is_available(Component::Veila));
    assert!(!detection.is_available(Component::Stasis));
    assert!(!detection.is_available(Component::Raffi));
    assert!(!detection.is_available(Component::Awww));

    fs::remove_dir_all(dir).expect("clean fixture");
}

#[test]
fn executable_binaries_are_detected() {
    let dir = fixture_dir("present");
    write_executable(&dir.join("ashell"));
    write_executable(&dir.join("ashell-validate"));
    write_executable(&dir.join("niri"));
    write_executable(&dir.join("greetd"));
    write_executable(&dir.join("regreet"));
    write_executable(&dir.join("veila"));
    write_executable(&dir.join("stasis"));
    write_executable(&dir.join("raffi"));
    write_executable(&dir.join("awww"));

    let detection = Detection::from_path_var(dir.as_os_str());

    assert_eq!(
        detection.binary(Component::Ashell),
        Some(dir.join("ashell").as_path())
    );
    assert_eq!(
        detection.validator(Component::Ashell),
        Some(dir.join("ashell-validate").as_path())
    );
    assert_eq!(
        detection.binary(Component::Niri),
        Some(dir.join("niri").as_path())
    );
    assert!(detection.is_available(Component::Ashell));
    assert!(detection.is_available(Component::Niri));
    assert_eq!(
        detection.binary(Component::Greetd),
        Some(dir.join("greetd").as_path())
    );
    assert!(detection.is_available(Component::Greetd));
    assert_eq!(
        detection.binary(Component::Regreet),
        Some(dir.join("regreet").as_path())
    );
    assert!(detection.is_available(Component::Regreet));
    assert_eq!(
        detection.binary(Component::Veila),
        Some(dir.join("veila").as_path())
    );
    assert!(detection.is_available(Component::Veila));
    assert_eq!(
        detection.binary(Component::Stasis),
        Some(dir.join("stasis").as_path())
    );
    assert!(detection.is_available(Component::Stasis));
    assert_eq!(
        detection.binary(Component::Raffi),
        Some(dir.join("raffi").as_path())
    );
    assert!(detection.is_available(Component::Raffi));
    assert_eq!(
        detection.binary(Component::Awww),
        Some(dir.join("awww").as_path())
    );
    assert!(detection.is_available(Component::Awww));

    fs::remove_dir_all(dir).expect("clean fixture");
}

#[test]
fn ashell_requires_both_binaries() {
    let dir = fixture_dir("ashell-only");
    write_executable(&dir.join("ashell"));

    let detection = Detection::from_path_var(dir.as_os_str());

    assert!(!detection.is_available(Component::Ashell));
    assert!(detection.binary(Component::Ashell).is_some());
    assert!(detection.validator(Component::Ashell).is_none());

    fs::remove_dir_all(dir).expect("clean fixture");
}

#[test]
fn path_resolution_preserves_precedence_and_per_binary_matches() {
    let dir = fixture_dir("mixed-path");
    let first = dir.join("first");
    let second = dir.join("second");
    fs::create_dir_all(&first).expect("create first PATH dir");
    fs::create_dir_all(&second).expect("create second PATH dir");
    write_executable(&first.join("ashell"));
    write_executable(&first.join("niri"));
    fs::write(first.join("veila"), b"not executable").expect("write non-executable shadow");
    write_executable(&second.join("ashell"));
    write_executable(&second.join("ashell-validate"));
    write_executable(&second.join("veila"));
    write_executable(&second.join("awww"));
    fs::create_dir(second.join("raffi")).expect("create directory named like binary");

    let path = env::join_paths([&first, &second]).expect("join PATH");
    let detection = Detection::from_path_var(path.as_os_str());

    assert_eq!(
        detection.binary(Component::Ashell),
        Some(first.join("ashell").as_path())
    );
    assert_eq!(
        detection.binary(Component::Niri),
        Some(first.join("niri").as_path())
    );
    assert_eq!(
        detection.validator(Component::Ashell),
        Some(second.join("ashell-validate").as_path())
    );
    assert_eq!(
        detection.binary(Component::Veila),
        Some(second.join("veila").as_path())
    );
    assert_eq!(
        detection.binary(Component::Awww),
        Some(second.join("awww").as_path())
    );
    assert_eq!(detection.binary(Component::Raffi), None);
    assert!(detection.is_available(Component::Ashell));
    assert!(detection.is_available(Component::Niri));
    assert!(detection.is_available(Component::Veila));
    assert!(detection.is_available(Component::Awww));
    assert!(!detection.is_available(Component::Greetd));
    assert!(!detection.is_available(Component::Regreet));
    assert!(!detection.is_available(Component::Stasis));

    assert_eq!(detection.ashell, find_executable("ashell", &path));
    assert_eq!(
        detection.ashell_validate,
        find_executable("ashell-validate", &path)
    );
    assert_eq!(detection.niri, find_executable("niri", &path));
    assert_eq!(detection.greetd, find_executable("greetd", &path));
    assert_eq!(detection.regreet, find_executable("regreet", &path));
    assert_eq!(detection.veila, find_executable("veila", &path));
    assert_eq!(detection.stasis, find_executable("stasis", &path));
    assert_eq!(detection.raffi, find_executable("raffi", &path));
    assert_eq!(detection.awww, find_executable("awww", &path));

    fs::remove_dir_all(dir).expect("clean fixture");
}

#[test]
fn non_executable_file_is_ignored() {
    let dir = fixture_dir("mode");
    fs::write(dir.join("ashell"), b"not executable").expect("write file");

    assert!(!Detection::from_path_var(dir.as_os_str()).is_available(Component::Ashell));

    fs::remove_dir_all(dir).expect("clean fixture");
}
