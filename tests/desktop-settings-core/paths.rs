//! XDG config path resolution with explicit overrides.

use std::path::{Path, PathBuf};

use desktop_settings_core::paths::{
    ASHELL_CONFIG, ConfigPaths, NIRI_CONFIG, PREFERENCES_FILE, PathError, PathOverrides,
    SETTINGS_CONFIG, config_home,
};

#[test]
fn absolute_xdg_config_home_wins() {
    let resolved = config_home(Some(Path::new("/xdg")), Some(Path::new("/home/u")));

    assert_eq!(resolved, Some(PathBuf::from("/xdg")));
}

#[test]
fn relative_xdg_config_home_is_ignored() {
    let resolved = config_home(Some(Path::new("relative")), Some(Path::new("/home/u")));

    assert_eq!(resolved, Some(PathBuf::from("/home/u/.config")));
}

#[test]
fn relative_or_empty_home_is_rejected_for_fallback() {
    for home in [Path::new("relative"), Path::new(""), Path::new(".")] {
        assert_eq!(config_home(None, Some(home)), None);
        assert_eq!(
            config_home(Some(Path::new("relative-xdg")), Some(home)),
            None
        );
        assert_eq!(
            ConfigPaths::from_dirs(None, Some(home), &PathOverrides::default()),
            Err(PathError::NoConfigHome)
        );
    }
}

#[test]
fn missing_home_and_xdg_is_an_error() {
    let result = ConfigPaths::from_dirs(None, None, &PathOverrides::default());

    assert_eq!(result, Err(PathError::NoConfigHome));
}

#[test]
fn defaults_follow_the_config_home() {
    let paths = ConfigPaths::from_dirs(
        Some(Path::new("/xdg")),
        Some(Path::new("/home/u")),
        &PathOverrides::default(),
    )
    .expect("resolve defaults");

    assert_eq!(paths.ashell, Path::new("/xdg").join(ASHELL_CONFIG));
    assert_eq!(paths.niri, Path::new("/xdg").join(NIRI_CONFIG));
    assert_eq!(paths.preferences, Path::new("/xdg").join(PREFERENCES_FILE));
    assert_eq!(paths.greetd, Path::new("/etc/greetd/config.toml"));
    assert_eq!(paths.regreet, Path::new("/etc/greetd/regreet.toml"));
    assert_eq!(paths.veila, Path::new("/xdg/veila/config.toml"));
    assert_eq!(paths.stasis, Path::new("/xdg/stasis/stasis.rune"));
    assert_eq!(paths.raffi, Path::new("/xdg/raffi/raffi.yaml"));
    assert_eq!(
        paths.settings_config,
        Path::new("/xdg").join(SETTINGS_CONFIG)
    );
}

#[test]
fn settings_config_falls_back_to_home_config() {
    let paths = ConfigPaths::from_dirs(None, Some(Path::new("/home/u")), &PathOverrides::default())
        .expect("resolve home defaults");

    assert_eq!(
        paths.settings_config,
        PathBuf::from("/home/u/.config/desktop-settings/config.yaml")
    );
}

#[test]
fn settings_config_override_replaces_only_feature_path() {
    let overrides = PathOverrides {
        settings_config: Some(PathBuf::from("/custom/config.yaml")),
        ..PathOverrides::default()
    };
    let paths = ConfigPaths::from_dirs(
        Some(Path::new("/xdg")),
        Some(Path::new("/home/u")),
        &overrides,
    )
    .expect("resolve settings override");

    assert_eq!(paths.settings_config, PathBuf::from("/custom/config.yaml"));
    assert_eq!(paths.ashell, Path::new("/xdg").join(ASHELL_CONFIG));
}

#[test]
fn overrides_replace_only_their_component() {
    let overrides = PathOverrides {
        ashell: Some(PathBuf::from("/custom/ashell.toml")),
        niri: None,
        greetd: None,
        regreet: None,
        veila: None,
        stasis: None,
        raffi: None,
        log_notify: None,
        settings_config: None,
    };
    let paths = ConfigPaths::from_dirs(
        Some(Path::new("/xdg")),
        Some(Path::new("/home/u")),
        &overrides,
    )
    .expect("resolve overrides");

    assert_eq!(paths.ashell, PathBuf::from("/custom/ashell.toml"));
    assert_eq!(paths.niri, Path::new("/xdg").join(NIRI_CONFIG));
    assert_eq!(paths.preferences, Path::new("/xdg").join(PREFERENCES_FILE));
}
