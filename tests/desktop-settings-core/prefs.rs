//! Preferences loading and atomic private writes.

use std::fs;
use std::path::PathBuf;

use desktop_settings_core::fs::guard::{GuardError, MAX_CONFIG_BYTES};
use desktop_settings_core::prefs::{Preferences, PrefsError};

#[path = "../support/temp.rs"]
mod temp;

fn fixture_path(name: &str) -> PathBuf {
    temp::case_dir("prefs", name).join("config/desktop-settings/preferences.toml")
}

#[test]
fn missing_file_loads_defaults() {
    let path = fixture_path("missing");

    let preferences = Preferences::load(&path).expect("load defaults");

    assert_eq!(preferences, Preferences::default());
}

#[test]
fn save_and_load_round_trip() {
    let path = fixture_path("round-trip");
    let preferences = Preferences {
        language: Some("it-IT".to_owned()),
    };

    preferences.save(&path).expect("save preferences");
    let loaded = Preferences::load(&path).expect("load preferences");

    assert_eq!(loaded, preferences);
    let contents = fs::read_to_string(&path).expect("read preferences");
    assert!(contents.contains("language = \"it-IT\""));
}

#[test]
fn save_creates_private_directories_and_file() {
    let path = fixture_path("permissions");

    Preferences::default()
        .save(&path)
        .expect("save preferences");

    #[cfg(unix)]
    {
        assert_eq!(temp::file_mode(path.parent().expect("parent")), 0o700);
        assert_eq!(temp::file_mode(&path), 0o600);
    }
}

#[cfg(unix)]
#[test]
fn save_preserves_an_existing_file_mode() {
    let path = fixture_path("existing-mode");
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::write(&path, "").expect("create file");
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("set mode");
    }

    Preferences::default()
        .save(&path)
        .expect("save preferences");

    assert_eq!(temp::file_mode(&path), 0o640);
}

#[test]
fn save_replaces_content_and_leaves_no_temporary_file() {
    let path = fixture_path("replace");
    Preferences {
        language: Some("en-US".to_owned()),
    }
    .save(&path)
    .expect("first save");
    Preferences {
        language: Some("it-IT".to_owned()),
    }
    .save(&path)
    .expect("second save");

    let loaded = Preferences::load(&path).expect("load preferences");
    assert_eq!(loaded.language.as_deref(), Some("it-IT"));
    let entries: Vec<_> = fs::read_dir(path.parent().expect("parent"))
        .expect("read parent")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].to_string_lossy(),
        path.file_name().expect("file name").to_string_lossy()
    );
}

#[test]
fn load_rejects_a_file_larger_than_one_mib() {
    let path = fixture_path("too-large");
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::File::create(&path)
        .expect("create file")
        .set_len(MAX_CONFIG_BYTES + 1)
        .expect("extend file");

    let error = Preferences::load(&path).expect_err("large preferences must fail");

    assert!(matches!(
        error,
        PrefsError::Guard(GuardError::TooLarge { .. })
    ));
}

#[test]
fn load_rejects_a_directory() {
    let path = fixture_path("directory");
    fs::create_dir_all(&path).expect("create directory");

    let error = Preferences::load(&path).expect_err("directory must fail");

    assert!(matches!(
        error,
        PrefsError::Guard(GuardError::NotRegular { .. })
    ));
}

#[test]
fn invalid_toml_is_a_parse_error() {
    let path = fixture_path("invalid");
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::write(&path, "language = [\n").expect("write invalid");

    let error = Preferences::load(&path).expect_err("parse must fail");

    assert!(matches!(error, PrefsError::Parse { .. }));
}
