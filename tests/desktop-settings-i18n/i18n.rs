//! Locale resolution, catalog loading, and key parity.

use std::collections::BTreeSet;

use desktop_settings_i18n::{EN_US, IT_IT, Locale, Translator};

fn assert_keys_in_both_locales(keys: &[&str]) {
    for locale in [Locale::EnUs, Locale::ItIt] {
        let translator = Translator::new(locale).expect("load catalog");
        for key in keys {
            assert!(
                translator.try_text(key).is_some(),
                "missing {key} in {}",
                locale.tag()
            );
        }
    }
}

fn message_ids(catalog: &str) -> BTreeSet<&str> {
    catalog
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            line.split_once('=').map(|(id, _)| id.trim())
        })
        .collect()
}

#[test]
fn explicit_locale_wins() {
    assert_eq!(
        Locale::resolve(
            Some("it-IT"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8"),
        ),
        Locale::ItIt
    );
    assert_eq!(
        Locale::resolve(
            Some("en-US"),
            Some("it_IT.UTF-8"),
            Some("it_IT.UTF-8"),
            Some("it_IT.UTF-8"),
        ),
        Locale::EnUs
    );
}

#[test]
fn lc_all_wins_over_lc_messages_and_lang() {
    assert_eq!(
        Locale::resolve(
            None,
            Some("it_IT.UTF-8"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8"),
        ),
        Locale::ItIt
    );
    assert_eq!(
        Locale::resolve(
            None,
            Some("en_US.UTF-8"),
            Some("it_IT.UTF-8"),
            Some("it_IT.UTF-8"),
        ),
        Locale::EnUs
    );
}

#[test]
fn lc_messages_wins_over_lang() {
    assert_eq!(
        Locale::resolve(None, None, Some("it_IT.UTF-8"), Some("en_US.UTF-8")),
        Locale::ItIt
    );
}

#[test]
fn unknown_and_missing_tags_fall_back_to_english() {
    assert_eq!(
        Locale::resolve(Some("fr-FR"), None, None, None),
        Locale::EnUs
    );
    assert_eq!(Locale::resolve(None, None, None, None), Locale::EnUs);
    assert_eq!(
        Locale::resolve(Some("fr-FR"), Some("it_IT.UTF-8"), None, None),
        Locale::ItIt
    );
}

#[test]
fn catalogs_translate_the_title() {
    let english = Translator::new(Locale::EnUs).expect("load en-US");
    let italian = Translator::new(Locale::ItIt).expect("load it-IT");

    assert_eq!(english.text("app-title"), "Desktop Settings");
    assert_eq!(italian.text("app-title"), "Impostazioni Desktop");
    assert_eq!(italian.text("missing-key"), "missing-key");
}

#[test]
fn format_args_handles_empty_and_present_arguments() {
    let english = Translator::new(Locale::EnUs).expect("load en-US");
    let italian = Translator::new(Locale::ItIt).expect("load it-IT");

    assert_eq!(
        english.format_args("app-title", &[]).as_deref(),
        Some("Desktop Settings")
    );
    assert_eq!(
        italian.format_args("app-title", &[]).as_deref(),
        Some("Impostazioni Desktop")
    );
    let english_version = english
        .format_args("about-version", &[("version", "1.2.3")])
        .expect("format English version");
    assert!(english_version.starts_with("Version: "));
    assert!(english_version.contains("1.2.3"));
    let italian_version = italian
        .format_args("about-version", &[("version", "1.2.3")])
        .expect("format Italian version");
    assert!(italian_version.starts_with("Versione: "));
    assert!(italian_version.contains("1.2.3"));
    assert_eq!(english.format_args("missing-key", &[]), None);
    assert_eq!(
        english.format_args("missing-key", &[("name", "value")]),
        None
    );
}

#[test]
fn translators_share_cached_catalogs_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Translator>();

    let handles: Vec<_> = (0..8_u8)
        .map(|worker| {
            std::thread::spawn(move || {
                for round in 0..16_u8 {
                    let locale = if (worker + round) % 2 == 0 {
                        Locale::EnUs
                    } else {
                        Locale::ItIt
                    };
                    let translator = Translator::new(locale).expect("load catalog");
                    let expected_title = match locale {
                        Locale::EnUs => "Desktop Settings",
                        Locale::ItIt => "Impostazioni Desktop",
                    };
                    assert_eq!(translator.text("app-title"), expected_title);
                    let version = translator
                        .format_args("about-version", &[("version", "1.2.3")])
                        .expect("format version");
                    assert!(version.contains("1.2.3"));
                    assert_eq!(translator.text("missing-key"), "missing-key");
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().expect("translator worker");
    }
}

#[test]
fn catalogs_have_identical_keys() {
    let english = message_ids(EN_US);
    let italian = message_ids(IT_IT);

    assert_eq!(english, italian);
    for locale in [Locale::EnUs, Locale::ItIt] {
        let translator = Translator::new(locale).expect("load catalog");
        for key in &english {
            assert!(
                translator.try_text(key).is_some(),
                "missing {key} in {}",
                locale.tag()
            );
        }
    }
}

#[test]
fn veila_background_and_visuals_keys_exist_in_both_locales() {
    let keys = [
        "veila-background",
        "veila-background-layered-base-mode",
        "veila-background-slideshow-files-add",
        "veila-now-playing-include-add",
        "veila-visuals",
        "veila-visuals-backdrop-add",
        "veila-visuals-layer-add",
        "veila-field-halign",
        "veila-field-relative-to",
        "veila-field-opacity",
        "veila-field-letter-spacing",
        "veila-visuals-weather-temperature",
    ];
    assert_keys_in_both_locales(&keys);
}

#[test]
fn stasis_list_and_action_keys_exist_in_both_locales() {
    let keys = [
        "stasis-prepare-sleep",
        "stasis-notification-icon",
        "stasis-lists",
        "stasis-game-blacklist",
        "stasis-extra-games",
        "stasis-media-blacklist",
        "stasis-inhibit-apps",
        "stasis-suspend-inhibit-apps",
        "stasis-suspend-inhibit-media",
        "stasis-list-add",
        "stasis-actions",
        "stasis-actions-default",
        "stasis-actions-ac",
        "stasis-actions-battery",
        "stasis-action-add",
        "stasis-action-name",
        "stasis-action-timeout",
        "stasis-action-command",
        "stasis-action-resume",
        "stasis-action-notification",
        "stasis-action-notification-icon",
        "stasis-action-notify-before",
    ];
    assert_keys_in_both_locales(&keys);
}

#[test]
fn stasis_profile_keys_exist_in_both_locales() {
    let keys = [
        "stasis-profiles",
        "stasis-profiles-empty",
        "stasis-profile-add",
        "stasis-profile-name",
        "stasis-profile-rename",
        "stasis-profile-mode",
        "stasis-profile-select",
        "stasis-profile-selected",
        "stasis-profile-editor",
    ];
    assert_keys_in_both_locales(&keys);
}

#[test]
fn every_gui_catalog_key_exists_in_both_locales() {
    let source = include_str!("../../src/desktop-settings-gui/app.rs");
    let mut keys = BTreeSet::new();
    for marker in ["self.tr(\"", "translator.text(\""] {
        for rest in source.split(marker).skip(1) {
            if let Some(end) = rest.find('"') {
                let key = &rest[..end];
                if !key.is_empty() && !key.contains('{') {
                    keys.insert(key);
                }
            }
        }
    }
    assert!(!keys.is_empty());
    for locale in [Locale::EnUs, Locale::ItIt] {
        let translator = Translator::new(locale).expect("load catalog");
        for key in &keys {
            assert!(
                translator.try_text(key).is_some(),
                "missing {key} in {}",
                locale.tag()
            );
        }
    }
}

#[test]
fn niri_gradient_spring_and_output_keys_exist_in_both_locales() {
    let keys = [
        "niri-animations-on",
        "niri-animation-damping-ratio",
        "niri-animation-stiffness",
        "niri-animation-epsilon",
        "niri-animation-custom-shader",
        "niri-layout-border-active-gradient",
        "niri-layout-insert-hint-gradient",
        "niri-rule-border-active-gradient",
        "niri-rule-tab-urgent-gradient",
        "niri-output-mode-custom",
    ];
    assert_keys_in_both_locales(&keys);
}

#[test]
fn niri_layout_override_keys_exist_in_both_locales() {
    let keys = [
        "niri-output-layout",
        "niri-workspace-layout",
        "niri-workspace-layout-hint",
        "niri-layout-override-clear",
        "niri-theming-overwrite-notice",
    ];
    assert_keys_in_both_locales(&keys);
}

#[test]
fn theming_keys_exist_in_both_locales() {
    let targets = [
        "gtk3",
        "gtk4",
        "gtk2",
        "qt5",
        "qt6",
        "kde",
        "flatpak",
        "cosmic",
        "niri",
        "environment",
        "portal",
        "firefox",
        "vscodium",
        "alacritty",
        "kitty",
        "ghostty",
        "foot",
        "wezterm",
        "cava",
        "electron",
        "galculator",
        "libreoffice",
        "raffi",
        "veila",
    ];
    let keys = vec![
        "nav-theming",
        "theming-title",
        "theming-subtitle",
        "theming-reload",
        "theming-apply",
        "theming-apply-pending",
        "theming-config",
        "theming-inactive",
        "theming-inactive-detail",
        "theming-palette",
        "theming-source",
        "theming-mode",
        "theming-mode-dark",
        "theming-mode-light",
        "theming-color-background",
        "theming-color-foreground",
        "theming-color-primary",
        "theming-color-secondary",
        "theming-color-surface",
        "theming-color-error",
        "theming-color-success",
        "theming-color-warning",
        "theming-color-outline",
        "theming-color-muted",
        "theming-fonts",
        "theming-font-ui",
        "theming-font-mono",
        "theming-font-weight",
        "theming-font-scale",
        "theming-font-unset",
        "theming-radius",
        "theming-workspace-colors",
        "theming-special-workspace-colors",
        "theming-show-minimize",
        "theming-show-minimize-hint",
        "theming-show-maximize",
        "theming-show-close",
        "theming-window-buttons-hint",
        "theming-targets",
        "theming-target-available",
        "theming-target-unavailable",
        "raffi-theming-overwrite-notice",
        "veila-theming-overwrite-notice",
        "theming-report",
        "theming-report-written",
        "theming-report-skipped",
        "theming-report-failed",
        "theming-apply-success",
        "theming-apply-partial",
        "theming-apply-failed",
        "theming-invalid-colors",
        "theming-home-missing",
        "theming-worker-failed",
        "confirm-theming",
        "confirm-theming-action",
    ];
    assert_keys_in_both_locales(&keys);
    for locale in [Locale::EnUs, Locale::ItIt] {
        let translator = Translator::new(locale).expect("load catalog");
        for target in targets {
            let key = format!("theming-target-{target}");
            assert!(
                translator.try_text(&key).is_some(),
                "missing {key} in {}",
                locale.tag()
            );
        }
    }
}

#[test]
fn awww_session_keys_exist_in_both_locales() {
    let keys = [
        "section-awww-session-title",
        "awww-session-subtitle",
        "awww-session-image",
        "awww-session-browse",
        "awww-session-apply",
        "awww-session-missing-image",
        "awww-session-not-found",
        "awww-session-applied",
        "awww-session-error",
        "awww-resize",
        "awww-resize-help",
        "awww-resize-save-error",
        "confirm-awww-session",
        "confirm-awww-session-action",
    ];
    assert_keys_in_both_locales(&keys);
}

#[test]
fn niri_recent_window_bind_keys_exist_in_both_locales() {
    let keys = [
        "niri-recent-binds",
        "niri-recent-binds-hint",
        "niri-recent-bind-key",
        "niri-recent-bind-action",
        "niri-recent-bind-scope",
        "niri-recent-bind-filter",
        "niri-recent-bind-allow-inhibiting",
        "niri-recent-bind-title",
        "niri-recent-bind-add",
    ];
    assert_keys_in_both_locales(&keys);
}
