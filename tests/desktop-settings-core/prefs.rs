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
        awww_resize: None,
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
fn save_follows_preferences_symlink_and_keeps_the_link() {
    use std::os::unix::fs::symlink;

    let path = fixture_path("symlink");
    let parent = path.parent().expect("parent");
    fs::create_dir_all(parent).expect("create parent");
    let real = parent.join("real-preferences.toml");
    fs::write(&real, "").expect("create real preferences");
    symlink(&real, &path).expect("create symlink");
    let preferences = Preferences {
        language: Some("it-IT".to_owned()),
        awww_resize: None,
    };

    preferences.save(&path).expect("save through symlink");

    assert!(
        fs::symlink_metadata(&path)
            .expect("link metadata")
            .file_type()
            .is_symlink()
    );
    assert_eq!(Preferences::load(&path).expect("load"), preferences);
    assert!(
        fs::read_to_string(&real)
            .expect("read real")
            .contains("language = \"it-IT\"")
    );
}

#[cfg(unix)]
#[test]
fn load_rejects_a_dangling_symlink() {
    use std::os::unix::fs::symlink;

    let path = fixture_path("dangling-symlink");
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    symlink(path.parent().expect("parent").join("missing.toml"), &path)
        .expect("create dangling symlink");

    let error = Preferences::load(&path).expect_err("dangling symlink must fail");

    assert!(matches!(
        error,
        PrefsError::Guard(GuardError::BrokenSymlink { .. })
    ));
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
        awww_resize: None,
    }
    .save(&path)
    .expect("first save");
    Preferences {
        language: Some("it-IT".to_owned()),
        awww_resize: None,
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
fn save_rejects_oversized_preferences_before_writing() {
    let path = fixture_path("save-too-large");
    let max = usize::try_from(MAX_CONFIG_BYTES).expect("limit fits");
    let preferences = Preferences {
        language: Some("a".repeat(max + 1)),
        awww_resize: None,
    };

    let error = preferences
        .save(&path)
        .expect_err("oversized preferences must fail");

    assert!(
        matches!(error, PrefsError::Guard(GuardError::TooLarge { .. })),
        "{error}"
    );
    assert!(!path.exists());
}

#[test]
fn save_accepts_exactly_max_config_size_and_rejects_one_byte_more() {
    let max = usize::try_from(MAX_CONFIG_BYTES).expect("limit fits");
    let base = toml::to_string_pretty(&Preferences {
        language: Some(String::new()),
        awww_resize: None,
    })
    .expect("serialize empty language")
    .len();
    let exact = Preferences {
        language: Some("a".repeat(max - base)),
        awww_resize: None,
    };
    let serialized = toml::to_string_pretty(&exact).expect("serialize exact");
    assert_eq!(serialized.len(), max);

    let path = fixture_path("save-exact-max");
    exact.save(&path).expect("exactly 1 MiB accepted");
    assert_eq!(
        fs::metadata(&path).expect("metadata").len(),
        MAX_CONFIG_BYTES
    );

    let over = fixture_path("save-over-max");
    let too_large = Preferences {
        language: Some("a".repeat(max - base + 1)),
        awww_resize: None,
    };
    let error = too_large
        .save(&over)
        .expect_err("one byte over limit rejected");
    assert!(
        matches!(error, PrefsError::Guard(GuardError::TooLarge { .. })),
        "{error}"
    );
    assert!(!over.exists());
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

#[test]
fn awww_resize_round_trips_and_legacy_preferences_default_to_crop() {
    use desktop_settings_core::wallpaper::ResizeMode;

    let path = fixture_path("awww-resize");
    let preferences = Preferences {
        language: Some("en-US".to_owned()),
        awww_resize: Some(ResizeMode::Fit),
    };
    preferences.save(&path).expect("save resize preference");
    let contents = fs::read_to_string(&path).expect("read preferences");
    assert!(contents.contains("awww_resize = \"fit\""), "{contents}");
    assert_eq!(Preferences::load(&path).expect("load"), preferences);
    assert_eq!(preferences.resize(), ResizeMode::Fit);

    let legacy = fixture_path("legacy-preferences");
    fs::create_dir_all(legacy.parent().expect("parent")).expect("create parent");
    fs::write(&legacy, "language = \"it-IT\"\n").expect("write legacy prefs");
    let loaded = Preferences::load(&legacy).expect("load legacy");
    assert_eq!(loaded.language.as_deref(), Some("it-IT"));
    assert_eq!(loaded.awww_resize, None);
    assert_eq!(loaded.resize(), ResizeMode::Crop);
}

#[test]
fn invalid_awww_resize_preference_is_a_parse_error() {
    let path = fixture_path("invalid-resize");
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::write(&path, "awww_resize = \"shrink\"\n").expect("write invalid resize");
    let error = Preferences::load(&path).expect_err("invalid resize must fail");
    assert!(matches!(error, PrefsError::Parse { .. }), "{error}");
}
