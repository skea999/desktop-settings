//! Preferences loading and atomic private writes.

use std::fs;
use std::path::PathBuf;

use desktop_settings_core::prefs::{Preferences, PrefsError};

fn fixture_path(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("prefs")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    root.join("config/desktop-settings/preferences.toml")
}

#[cfg(unix)]
fn mode(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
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
        assert_eq!(mode(path.parent().expect("parent")), 0o700);
        assert_eq!(mode(&path), 0o600);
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

    assert_eq!(mode(&path), 0o640);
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
fn invalid_toml_is_a_parse_error() {
    let path = fixture_path("invalid");
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::write(&path, "language = [\n").expect("write invalid");

    let error = Preferences::load(&path).expect_err("parse must fail");

    assert!(matches!(error, PrefsError::Parse { .. }));
}
