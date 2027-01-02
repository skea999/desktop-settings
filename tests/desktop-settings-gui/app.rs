//! GUI state and CLI argument tests. Tests live outside `src/` by policy.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_core::system_config::{Feature, SystemConfig};
use desktop_settings_core::theming::ThemingStatus;
use desktop_settings_gui::app::{
    AshellField, ButtonField, ColorTarget, ConfirmKind, CustomModuleField, GradientEnd,
    GreetdField, LayoutMode, NiriAnimationField, NiriAnimationKind, NiriEnvField, NiriField,
    NiriLayerRuleField, NiriLayoutField, NiriOutputField, NiriRecentBindField, NiriRuleMatchField,
    NiriWindowRuleField, NiriWorkspaceField, PendingPhase, RaffiField, RegreetField,
    StasisActionField, StasisActionScope, StasisField, StasisListKind, ThemingData,
    ValidationPurpose, VeilaField, VeilaListKind, WebSearchField, WindowKind, WindowShortcut,
    child_window_settings_for_test, layout_mode_for_width, main_window_settings_for_test,
    niri_mode_options, page_bounds, parse_display_color, validation_dependencies_complete_for_test,
    validation_dependencies_hash_for_test, window_shortcut_for_event,
};
use desktop_settings_gui::{App, Args, Message, Section};
use desktop_settings_model::ashell::AshellConfig;
use desktop_settings_model::greetd::GreetdConfig;
use desktop_settings_model::niri::{
    NiriBindArg, NiriConfig, NiriRecentWindowAction, NiriRecentWindowFilter, NiriRecentWindowScope,
};
use desktop_settings_model::raffi::RaffiConfig;
use desktop_settings_model::regreet::RegreetConfig;
use desktop_settings_model::stasis::StasisConfig;
use desktop_settings_model::veila::{Color, VeilaConfig, VeilaValues};
use iced_gtk_theme::window_background_style;
use iced_headerbar::{
    Gtk4Appearance, HEADER_RADIUS, WindowButton, WindowButtonLayout, header_bar_style,
    header_button_style, read_gtk4_appearance,
};

fn args() -> Args {
    Args {
        ashell_config: None,
        niri_config: None,
        greetd_config: None,
        regreet_config: None,
        veila_config: None,
        stasis_config: None,
        raffi_config: None,
        log_notify_config: None,
        log_notify_system_config: None,
        mimeapps_config: None,
        lang: None,
        settings_config: None,
    }
}

fn app_with(detection: Detection) -> App {
    App::for_test(args(), detection)
}

fn detect_with_legacy(path: &std::ffi::OsStr, legacy_awww: bool) -> Detection {
    let mut config = SystemConfig::defaults();
    config.set(Feature::LegacyAwww, legacy_awww);
    Detection::from_path_var_and_config(path, config)
}

fn ashell_detected() -> Detection {
    Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        niri: None,
        greetd: None,
        regreet: None,
        veila: None,
        veila_validate: None,
        stasis: None,
        stasis_validate: None,
        raffi: None,
        awww: None,
        awww_session: None,
        ..Detection::default()
    }
}

#[test]
fn selecting_an_unavailable_component_does_nothing() {
    let mut app = app_with(Detection::default());

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn selecting_an_available_component_changes_section() {
    let mut app = app_with(ashell_detected());

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Ashell);
}

#[test]
fn ashell_without_validator_is_hidden() {
    let mut app = app_with(Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: None,
        niri: None,
        greetd: None,
        regreet: None,
        veila: None,
        veila_validate: None,
        stasis: None,
        stasis_validate: None,
        raffi: None,
        awww: None,
        awww_session: None,
        ..Detection::default()
    });

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn veila_without_validator_is_hidden() {
    let mut app = app_with(Detection {
        veila: Some(PathBuf::from("/bin/veila")),
        ..Detection::default()
    });

    let _ = app.update(Message::SelectComponent(Component::Veila));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn stasis_without_validator_is_hidden() {
    let mut app = app_with(Detection {
        stasis: Some(PathBuf::from("/bin/stasis")),
        ..Detection::default()
    });

    let _ = app.update(Message::SelectComponent(Component::Stasis));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn raffi_without_validator_is_hidden() {
    let mut app = app_with(Detection {
        raffi: Some(PathBuf::from("/bin/raffi")),
        ..Detection::default()
    });

    let _ = app.update(Message::SelectComponent(Component::Raffi));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn greetd_without_validator_is_hidden() {
    let mut app = app_with(Detection {
        greetd: Some(PathBuf::from("/bin/greetd")),
        ..Detection::default()
    });

    let _ = app.update(Message::SelectComponent(Component::Greetd));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn veila_and_stasis_and_raffi_validation_uses_external_validators() {
    let (mut greetd, _greetd_path) = greetd_app(
        "greetd-external-validator",
        b"[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"\n",
    );
    greetd.set_draft(
        Component::Greetd,
        b"[terminal]\nvt = 1\n# INVALID\n[default_session]\ncommand = \"agreety\"\n".to_vec(),
    );
    let _ = greetd.update(Message::ValidateCurrent);
    let state = greetd.validation().expect("greetd validation state");
    assert_eq!(state.component, Component::Greetd);
    assert!(
        state
            .result
            .as_ref()
            .is_ok_and(|report| report.exit_code == Some(1)),
        "{:?}",
        state.result
    );

    let (mut veila, _veila_path) = veila_app("veila-external-validator", b"");
    veila.set_draft(Component::Veila, b"# INVALID\n".to_vec());
    let _ = veila.update(Message::ValidateCurrent);
    let state = veila.validation().expect("veila validation state");
    assert_eq!(state.component, Component::Veila);
    assert!(
        state
            .result
            .as_ref()
            .is_ok_and(|report| report.exit_code == Some(1)),
        "{:?}",
        state.result
    );

    let (mut stasis, _stasis_path) = stasis_app("stasis-external-validator", b"default:\nend\n");
    stasis.set_draft(Component::Stasis, b"default:\n  # INVALID\nend\n".to_vec());
    let _ = stasis.update(Message::ValidateCurrent);
    let state = stasis.validation().expect("stasis validation state");
    assert_eq!(state.component, Component::Stasis);
    assert!(
        state
            .result
            .as_ref()
            .is_ok_and(|report| report.exit_code == Some(1)),
        "{:?}",
        state.result
    );

    let (mut raffi, _raffi_path) =
        raffi_app("raffi-external-validator", b"general:\n  theme: dark\n");
    raffi.set_draft(
        Component::Raffi,
        b"general:\n  # INVALID\n  theme: dark\n".to_vec(),
    );
    let _ = raffi.update(Message::ValidateCurrent);
    let state = raffi.validation().expect("raffi validation state");
    assert_eq!(state.component, Component::Raffi);
    assert!(
        state
            .result
            .as_ref()
            .is_ok_and(|report| report.exit_code == Some(1)),
        "{:?}",
        state.result
    );
}

#[test]
fn refresh_hides_a_section_that_disappeared() {
    let mut app = app_with(ashell_detected());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(app.section(), Section::Ashell);

    app.set_detection(Detection::default());

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn cli_defaults_have_no_overrides() {
    use clap::Parser;

    let parsed = Args::try_parse_from(["desktop-settings"]).expect("parse defaults");

    assert!(parsed.ashell_config.is_none());
    assert!(parsed.niri_config.is_none());
    assert!(parsed.settings_config.is_none());
    assert!(parsed.lang.is_none());
}

#[test]
fn cli_accepts_explicit_paths_and_language() {
    use clap::Parser;

    let parsed = Args::try_parse_from([
        "desktop-settings",
        "--ashell-config",
        "/tmp/ashell.toml",
        "--niri-config",
        "/tmp/niri.kdl",
        "--settings-config",
        "/tmp/settings.yaml",
        "--lang",
        "it-IT",
    ])
    .expect("parse explicit values");

    assert_eq!(
        parsed.ashell_config.as_deref(),
        Some(std::path::Path::new("/tmp/ashell.toml"))
    );
    assert_eq!(
        parsed.niri_config.as_deref(),
        Some(std::path::Path::new("/tmp/niri.kdl"))
    );
    assert_eq!(
        parsed.settings_config.as_deref(),
        Some(std::path::Path::new("/tmp/settings.yaml"))
    );
    assert_eq!(parsed.lang.as_deref(), Some("it-IT"));
}

#[test]
fn explicit_language_selects_the_catalog() {
    let args = Args {
        ashell_config: None,
        niri_config: None,
        greetd_config: None,
        regreet_config: None,
        veila_config: None,
        stasis_config: None,
        raffi_config: None,
        log_notify_config: None,
        log_notify_system_config: None,
        mimeapps_config: None,
        lang: Some("it-IT".to_owned()),
        settings_config: None,
    };

    let app = App::for_test(args, Detection::default());

    assert_eq!(app.locale(), desktop_settings_i18n::Locale::ItIt);
}

#[test]
fn startup_locale_precedence_honors_lc_all() {
    use desktop_settings_gui::app::resolve_initial_locale;
    use desktop_settings_i18n::Locale;

    assert_eq!(
        resolve_initial_locale(
            None,
            None,
            Some("it_IT.UTF-8"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8"),
        ),
        Locale::ItIt
    );
    assert_eq!(
        resolve_initial_locale(
            Some("en-US"),
            Some("it-IT"),
            Some("it_IT.UTF-8"),
            Some("it_IT.UTF-8"),
            Some("it_IT.UTF-8"),
        ),
        Locale::EnUs
    );
    assert_eq!(
        resolve_initial_locale(
            None,
            Some("it-IT"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8"),
            Some("en_US.UTF-8"),
        ),
        Locale::ItIt
    );
}

#[cfg(unix)]
#[test]
fn test_constructor_skips_niri_probe_but_detection_refresh_runs_it() {
    use std::os::unix::fs::PermissionsExt;

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gui")
        .join(format!("for-test-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create probe dir");
    let marker = directory.join("probed");
    let script = directory.join("niri");
    let body = format!(
        "#!/bin/sh\nprintf probed > '{}'\nprintf 'niri 25.11.0\\n'\n",
        marker.display()
    );
    std::fs::write(&script, body).expect("write probe script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("mark probe script executable");
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };

    let mut app = App::for_test(args(), detection.clone());
    assert!(!marker.exists(), "for_test must not spawn the niri probe");

    app.set_detection(detection);
    assert!(
        marker.exists(),
        "set_detection must refresh the niri version"
    );
    assert_eq!(app.niri_version(), Some("25.11.0"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[cfg(unix)]
#[test]
fn stale_niri_version_results_are_dropped_after_refresh() {
    use std::os::unix::fs::PermissionsExt;

    let directory = temp_root("niri-stale-probe");
    let first = directory.join("niri-one");
    let second = directory.join("niri-two");
    std::fs::write(&first, b"#!/bin/sh\nprintf 'niri 1.0\\n'\n").expect("write first probe");
    std::fs::write(&second, b"#!/bin/sh\nprintf 'niri 2.0\\n'\n").expect("write second probe");
    for script in [&first, &second] {
        std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o755))
            .expect("mark probe executable");
    }
    let mut app = App::for_test_deferred(args(), Detection::default());
    app.set_detection(Detection {
        niri: Some(first),
        ..Detection::default()
    });
    app.set_detection(Detection {
        niri: Some(second),
        ..Detection::default()
    });
    assert!(app.run_next_operation(), "stale probe job must run");
    assert_eq!(app.niri_version(), None, "stale result must be dropped");
    assert!(app.run_next_operation(), "current probe job must run");
    assert_eq!(app.niri_version(), Some("2.0"));
    let _ = std::fs::remove_dir_all(&directory);
}

#[cfg(unix)]
#[test]
fn hung_niri_version_probe_times_out_off_thread() {
    use std::os::unix::fs::PermissionsExt;

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gui")
        .join(format!("niri-hung-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create hung probe dir");
    let marker = directory.join("started");
    let script = directory.join("niri");
    let body = format!(
        "#!/bin/sh\nprintf started > '{}'\nsleep 30\n",
        marker.display()
    );
    std::fs::write(&script, body).expect("write hung probe script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("mark hung probe executable");
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_threaded(args(), detection.clone());
    app.set_niri_version_timeout_for_test(Duration::from_millis(100));

    let start = Instant::now();
    app.set_detection(detection);
    assert!(
        start.elapsed() < Duration::from_millis(500),
        "refresh handler blocked on the probe"
    );
    assert!(
        app.wait_for_operation(Duration::from_secs(5)),
        "version worker must deliver a bounded result"
    );
    assert_eq!(app.niri_version(), None);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "hung probe took {:?}",
        start.elapsed()
    );
    assert!(marker.exists(), "worker must have started the probe");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn validation_uses_the_detected_validator() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = workspace.join("tests/ashell-validate/fixtures/ashell-full.toml");
    let validator = workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/ashell-validate");
    let mut app = App::for_test(
        Args {
            ashell_config: Some(fixture),
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: Some(PathBuf::from("/bin/ashell")),
            ashell_validate: Some(validator),
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::ValidateCurrent);

    let state = app.validation().expect("validation state");
    assert_eq!(state.component, Component::Ashell);
    assert!(state.result.as_ref().is_ok_and(|report| report.is_valid()));
}

#[cfg(unix)]
fn counting_validator(name: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let directory = temp_root(name);
    let marker = directory.join("calls");
    let script = directory.join("ashell-validate");
    let body = format!(
        "#!/bin/sh\nprintf x >> '{}'\necho '{{\"valid\":true,\"errors\":[],\"warnings\":[]}}'\n",
        marker.display()
    );
    std::fs::write(&script, body).expect("write counting validator");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("chmod counting validator");
    (script, marker)
}

fn validation_calls(marker: &Path) -> usize {
    std::fs::read(marker).map_or(0, |bytes| bytes.len())
}

fn ashell_cache_app(name: &str, validator: PathBuf) -> (App, PathBuf) {
    let path = temp_config(name, b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(validator),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    (app, path)
}

#[cfg(unix)]
#[test]
fn validation_cache_reuses_reports_and_invalidates_on_edits_and_detection() {
    let (script, marker) = counting_validator("validation-cache");
    let (mut app, path) = ashell_cache_app("validation-cache-config", script.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };

    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&marker), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&marker),
        1,
        "repeated validation is cached"
    );

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&marker), 2, "edit invalidates the cache");

    std::fs::write(&path, b"position = \"Left\"\n").expect("external write");
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(validation_calls(&marker), 2);
    assert_eq!(
        std::fs::read(&path).expect("read external change"),
        b"position = \"Left\"\n"
    );
    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Ashell));
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        validation_calls(&marker),
        2,
        "overwrite confirmation reuses the cached report"
    );
    assert_eq!(
        std::fs::read(&path).expect("read overwritten config"),
        b"position = \"Bottom\"\n"
    );

    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(
        validation_calls(&marker),
        2,
        "unchanged draft apply skips validation"
    );
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&marker), 2);
    app.set_detection(detection);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&marker),
        3,
        "detection change invalidates the cache"
    );

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Right".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(
        validation_calls(&marker),
        4,
        "apply after an edit validates before writing"
    );
    assert!(
        std::fs::read_to_string(&path)
            .expect("read applied config")
            .contains("Right")
    );
}

#[cfg(unix)]
#[test]
fn validation_errors_are_not_cached_and_recover_after_detection_change() {
    let (script, marker) = counting_validator("validation-error");
    let (mut app, _path) = ashell_cache_app(
        "validation-error-config",
        PathBuf::from("/nonexistent/desktop-settings-validator"),
    );
    let _ = app.update(Message::ValidateCurrent);
    assert!(app.validation().is_some_and(|state| state.result.is_err()));
    let _ = app.update(Message::ValidateCurrent);
    assert!(app.validation().is_some_and(|state| state.result.is_err()));
    assert_eq!(validation_calls(&marker), 0);
    app.set_detection(Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    });
    let _ = app.update(Message::ValidateCurrent);
    assert!(app.validation().is_some_and(|state| state.result.is_ok()));
    assert_eq!(validation_calls(&marker), 1);
}

fn temp_file(name: &str, file_name: &str, contents: &[u8]) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gui")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create temp config dir");
    let path = directory.join(file_name);
    std::fs::write(&path, contents).expect("write temp config");
    path
}

fn temp_config(name: &str, contents: &[u8]) -> PathBuf {
    temp_file(name, "config.toml", contents)
}

fn temp_root(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gui")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create temp root");
    root
}

fn write_desktop(root: &Path, file_name: &str, name: &str, mime_types: &str) {
    let applications = root.join("data-home/applications");
    std::fs::create_dir_all(&applications).expect("create applications dir");
    let body = format!("[Desktop Entry]\nName={name}\nType=Application\nMimeType={mime_types}\n");
    std::fs::write(applications.join(file_name), body).expect("write desktop file");
}

fn apps_app(root: &Path, detection: Detection) -> App {
    let mimeapps = root.join("mimeapps.list");
    let mut args = args();
    args.mimeapps_config = Some(mimeapps);
    let mut app = App::for_test(args, detection);
    app.set_apps_data_roots(Some(root.join("data-home")), Vec::new());
    app
}

fn apps_detection() -> Detection {
    Detection {
        niri: Some(PathBuf::from("/bin/niri")),
        ..Detection::default()
    }
}

fn validator() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin/ashell-validate")
}

fn veila_validator() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin/veila-validate")
}

fn stasis_validator() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin/stasis-validate")
}

fn raffi_validator() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin/raffi-validate")
}

fn greetd_validator() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin/greetd-validate")
}

fn ashell_app(path: PathBuf) -> App {
    let mut args = args();
    args.ashell_config = Some(path);
    let mut detection = ashell_detected();
    detection.ashell_validate = Some(validator());
    App::for_test(args, detection)
}

fn ashell_app_selected(name: &str, source: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    (app, path)
}

fn ashell_app_with_draft(name: &str, source: &[u8], draft: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    app.set_draft(Component::Ashell, draft.to_vec());
    (app, path)
}

fn ashell_app_with_button(name: &str, button_name: &str) -> (App, PathBuf) {
    let path = temp_config(name, b"[settings]\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::ButtonAdd);
    let _ = app.update(Message::ButtonText(
        0,
        ButtonField::Name,
        button_name.to_owned(),
    ));
    (app, path)
}

fn confirm_window(app: &mut App, kind: ConfirmKind) -> iced::window::Id {
    let id = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(id, WindowKind::Confirm(kind)));
    id
}

fn niri_app(path: PathBuf) -> App {
    App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(path),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: Some(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
            ),
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    )
}

fn greetd_app(name: &str, source: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut args = args();
    args.greetd_config = Some(path.clone());
    let detection = Detection {
        greetd: Some(PathBuf::from("/bin/greetd")),
        greetd_validate: Some(greetd_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Greetd));
    (app, path)
}

fn raffi_app(name: &str, source: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut args = args();
    args.raffi_config = Some(path.clone());
    let detection = Detection {
        raffi: Some(PathBuf::from("/bin/raffi")),
        raffi_validate: Some(raffi_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    (app, path)
}

fn stasis_app(name: &str, source: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut args = args();
    args.stasis_config = Some(path.clone());
    let detection = Detection {
        stasis: Some(PathBuf::from("/bin/stasis")),
        stasis_validate: Some(stasis_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    (app, path)
}

#[test]
fn dirty_draft_applies_and_clears_dirty_state() {
    let (mut app, path) =
        ashell_app_with_draft("apply", b"position = \"Top\"\n", b"position = \"Bottom\"\n");
    assert!(app.is_dirty(Component::Ashell));

    let _ = app.update(Message::Apply(Component::Ashell));

    assert!(!app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read applied config"),
        b"position = \"Bottom\"\n"
    );
    let notice = app.notice(Component::Ashell).expect("apply notice");
    assert!(notice.contains("Backup"));
    assert!(notice.contains(".desktop-settings-backup-"));
    let backups = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-")
        })
        .count();
    assert_eq!(backups, 1);
}

#[test]
fn external_change_opens_overwrite_confirmation() {
    let (mut app, path) = ashell_app_with_draft(
        "external",
        b"position = \"Top\"\n",
        b"position = \"Bottom\"\n",
    );
    std::fs::write(&path, b"position = \"Left\"\n").expect("external change");

    let _ = app.update(Message::Apply(Component::Ashell));

    assert!(app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read unchanged"),
        b"position = \"Left\"\n"
    );

    let confirm = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(
        confirm,
        WindowKind::Confirm(ConfirmKind::Overwrite(Component::Ashell)),
    ));
    let _ = app.update(Message::Confirm(confirm));

    assert!(!app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read overwritten"),
        b"position = \"Bottom\"\n"
    );
}

#[test]
fn reload_discards_the_draft() {
    let path = temp_config("reload", b"position = \"Top\"\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    app.set_draft(Component::Ashell, b"position = \"Bottom\"\n".to_vec());
    std::fs::write(&path, b"position = \"Left\"\n").expect("external change");

    let _ = app.update(Message::Reload(Component::Ashell));

    assert!(!app.is_dirty(Component::Ashell));
    let _ = app.update(Message::ValidateCurrent);
    let state = app.validation().expect("validation state");
    assert!(state.result.as_ref().is_ok_and(|report| report.is_valid()));
}

#[test]
fn ashell_field_edit_reaches_the_file() {
    let (mut app, path) = ashell_app_selected("ashell-field", b"position = \"Top\"\n");

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    assert!(app.is_dirty(Component::Ashell));
    let _ = app.update(Message::Apply(Component::Ashell));

    assert!(!app.is_dirty(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read applied config");
    assert!(rendered.contains("position = \"Bottom\""));
}

fn temp_niri(name: &str, contents: &[u8]) -> PathBuf {
    temp_file(name, "config.kdl", contents)
}

fn relative_to_cwd(path: &Path) -> PathBuf {
    let cwd = std::env::current_dir().expect("current dir");
    let path_components: Vec<_> = path.components().collect();
    let cwd_components: Vec<_> = cwd.components().collect();
    let mut common = 0;
    while common < path_components.len()
        && common < cwd_components.len()
        && path_components[common] == cwd_components[common]
    {
        common += 1;
    }
    if common == 0 {
        return path.to_path_buf();
    }
    let mut relative = PathBuf::new();
    for _ in common..cwd_components.len() {
        relative.push("..");
    }
    for component in &path_components[common..] {
        relative.push(component.as_os_str());
    }
    relative
}

#[test]
fn dirty_close_request_keeps_the_window_open() {
    let path = temp_config("dirty-close", b"position = \"Top\"\n");
    let mut app = ashell_app(path);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    app.set_draft(Component::Ashell, b"position = \"Bottom\"\n".to_vec());
    let main = app.main_window().expect("test main window");

    let _ = app.update(Message::WindowCloseRequested(main));

    assert!(app.is_dirty(Component::Ashell));
    assert_eq!(app.main_window(), Some(main));

    let confirm = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(
        confirm,
        WindowKind::Confirm(ConfirmKind::DiscardAndQuit),
    ));
    let _ = app.update(Message::Confirm(confirm));

    assert!(!app.is_dirty(Component::Ashell));
}

#[test]
fn niri_field_edit_reaches_the_file() {
    let path = temp_niri("niri-field", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    assert!(app.is_dirty(Component::Niri));
    let _ = app.update(Message::Apply(Component::Niri));

    assert!(!app.is_dirty(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("gaps 20"));
}
#[test]
fn custom_module_icons_are_editable() {
    let path = temp_config(
        "module-icons",
        b"[[CustomModule]]\nname = \"foo\"\ncommand = \"bar\"\n",
    );
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::CustomModuleText(
        0,
        CustomModuleField::Icons,
        "spotify=icon-spotify".to_owned(),
    ));
    assert!(app.is_dirty(Component::Ashell));
    let _ = app.update(Message::Apply(Component::Ashell));

    let rendered = std::fs::read_to_string(&path).expect("read applied module");
    assert!(rendered.contains("spotify"));
    assert!(rendered.contains("icon-spotify"));
}

#[test]
fn settings_custom_buttons_are_editable() {
    let (mut app, path) = ashell_app_with_button("buttons", "Test");
    let _ = app.update(Message::ButtonText(
        0,
        ButtonField::Command,
        "true".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));

    let rendered = std::fs::read_to_string(&path).expect("read applied buttons");
    assert!(rendered.contains("Test"), "rendered: {rendered}");
    assert!(rendered.contains("command = \"true\""));
}
#[test]
fn reset_requires_confirmation_before_writing() {
    let (mut app, path) = ashell_app_with_draft(
        "reset-confirm",
        b"position = \"Top\"\n",
        b"position = \"Bottom\"\n",
    );

    let _ = app.update(Message::ResetDefaults(Component::Ashell));

    assert_eq!(
        std::fs::read(&path).expect("read before reset"),
        b"position = \"Top\"\n"
    );
    let confirm = confirm_window(&mut app, ConfirmKind::ResetDefaults(Component::Ashell));
    let _ = app.update(Message::Confirm(confirm));

    assert_eq!(std::fs::read(&path).expect("read reset"), b"");
    assert!(!app.is_dirty(Component::Ashell));
}

#[test]
fn niri_outputs_environment_and_binds_are_editable() {
    let path = temp_niri("niri-editors", b"gestures {\n    hot-corners {\n    }\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriOutputAdd);
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::Scale,
        "2".to_owned(),
    ));
    let _ = app.update(Message::NiriEnvAdd);
    let _ = app.update(Message::NiriEnvText(
        0,
        NiriEnvField::Name,
        "TEST_VAR".to_owned(),
    ));
    let _ = app.update(Message::NiriEnvText(0, NiriEnvField::Value, "1".to_owned()));
    let _ = app.update(Message::NiriSpawnAdd);
    let _ = app.update(Message::NiriSpawnText(0, "true".to_owned()));
    let _ = app.update(Message::NiriBindAdd);
    let _ = app.update(Message::NiriBindKey(0, "Mod+E".to_owned()));
    let _ = app.update(Message::NiriBindActions(0, "spawn foot".to_owned()));
    assert!(app.is_dirty(Component::Niri));

    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).expect("read niri editors");
    assert!(
        rendered.contains("output \"eDP-1\""),
        "rendered:\n{rendered}"
    );
    assert!(rendered.contains("TEST_VAR"));
    assert!(rendered.contains("spawn-at-startup"));
    assert!(rendered.contains("Mod+E"));
    assert!(rendered.contains("scale 2"));
}
#[test]
fn custom_module_add_and_delete_round_trip() {
    let path = temp_config("module-add", b"position = \"Top\"\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::CustomModuleAdd);
    let _ = app.update(Message::CustomModuleText(
        0,
        CustomModuleField::Name,
        "new-module".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read added module");
    assert!(rendered.contains("new-module"));

    let confirm = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(
        confirm,
        WindowKind::Confirm(ConfirmKind::DeleteCustomModule {
            index: 0,
            generation: app.custom_module_generation(),
        }),
    ));
    let _ = app.update(Message::Confirm(confirm));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read deleted module");
    assert!(!rendered.contains("new-module"), "rendered:\n{rendered}");
}

#[test]
fn settings_button_delete_round_trip() {
    let (mut app, path) = ashell_app_with_button("button-delete", "DeleteMe");
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(
        std::fs::read_to_string(&path)
            .expect("read added button")
            .contains("DeleteMe")
    );

    let _ = app.update(Message::ButtonDelete(0));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(
        !std::fs::read_to_string(&path)
            .expect("read deleted button")
            .contains("DeleteMe")
    );
}
#[test]
fn invalid_draft_is_not_written_and_stays_dirty() {
    let (mut invalid_app, invalid_path) =
        ashell_app_with_draft("invalid-draft", b"position = \"Top\"\n", b"INVALID\n");

    let _ = invalid_app.update(Message::Apply(Component::Ashell));

    assert!(invalid_app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&invalid_path).expect("read original"),
        b"position = \"Top\"\n"
    );
    assert!(invalid_app.form_error(Component::Ashell).is_some());
    assert!(invalid_app.validation().is_none());
}

#[test]
fn apply_without_a_validator_does_not_write() {
    let path = temp_config("missing-validator", b"position = \"Top\"\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    app.set_detection(Detection::default());
    app.set_draft(Component::Ashell, b"position = \"Bottom\"\n".to_vec());

    let _ = app.update(Message::Apply(Component::Ashell));

    assert_eq!(
        std::fs::read(&path).expect("read original"),
        b"position = \"Top\"\n"
    );
    assert!(app.validation().is_some_and(|state| state.result.is_err()));
}

#[test]
fn cancel_on_reset_keeps_the_file_and_draft() {
    let (mut app, path) = ashell_app_with_draft(
        "cancel-reset",
        b"position = \"Top\"\n",
        b"position = \"Bottom\"\n",
    );
    let _ = app.update(Message::ResetDefaults(Component::Ashell));
    let confirm = confirm_window(&mut app, ConfirmKind::ResetDefaults(Component::Ashell));
    let _ = app.update(Message::Cancel(confirm));

    assert!(app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read original"),
        b"position = \"Top\"\n"
    );
}
#[test]
fn module_layout_lists_reach_the_file() {
    let (mut app, path) = ashell_app_selected("module-layout", b"position = \"Top\"\n");

    let _ = app.update(Message::AshellText(
        AshellField::ModulesLeft,
        "[\"a\", \"b\"]".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));

    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let left = config
        .values()
        .modules
        .as_ref()
        .unwrap()
        .left
        .as_ref()
        .unwrap();
    assert_eq!(left.as_array().unwrap().len(), 2);
}

#[test]
fn custom_module_move_reorders_entries() {
    let path = temp_config(
        "module-move",
        b"[[CustomModule]]\nname = \"a\"\n[[CustomModule]]\nname = \"b\"\n",
    );
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::CustomModuleMove(1, -1));
    let _ = app.update(Message::Apply(Component::Ashell));

    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let modules = config.values().custom_modules.as_ref().unwrap();
    assert_eq!(modules[0].name.as_deref(), Some("b"));
    assert_eq!(modules[1].name.as_deref(), Some("a"));
}

#[test]
fn niri_list_deletes_and_quotes_round_trip() {
    let path = temp_niri(
        "niri-delete",
        b"output \"A\" {\n    scale 1\n}\noutput \"B\" {\n    scale 1\n}\nenvironment {\n    A \"1\"\n    B \"2\"\n}\nspawn-at-startup \"a\"\nspawn-at-startup \"b\"\nbinds {\n    Mod+A {\n        spawn \"a\"\n    }\n    Mod+B {\n        spawn \"b\"\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriOutputDelete(0));
    let _ = app.update(Message::NiriEnvDelete(0));
    let _ = app.update(Message::NiriSpawnDelete(0));
    let _ = app.update(Message::NiriBindDelete(0));
    let _ = app.update(Message::NiriSpawnText(0, "\"foot --server\"".to_owned()));
    let _ = app.update(Message::NiriBindActions(
        0,
        "spawn \"foot --server\"".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let config = NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let values = config.values();
    assert_eq!(values.outputs[0].name, "B");
    assert_eq!(values.environment[0].name, "B");
    assert_eq!(values.spawn_at_startup[0].command, ["foot --server"]);
    assert_eq!(values.keybinds[0].key, "Mod+B");
    assert_eq!(values.keybinds[0].actions[0].args, ["foot --server".into()]);
}

#[test]
fn boolean_fields_reach_the_file() {
    let path = temp_config("ashell-bool", b"position = \"Top\"\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellBool(AshellField::EscKey, true));
    let _ = app.update(Message::Apply(Component::Ashell));
    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(config.values().enable_esc_key, Some(true));
}

#[test]
fn niri_boolean_fields_reach_the_file() {
    let path = temp_niri("niri-bool", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriBool(NiriField::AnimationsOff, true));
    let _ = app.update(Message::Apply(Component::Niri));
    let config = NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(config.values().animations_off, Some(true));
}
#[test]
fn greetd_fields_reach_the_file() {
    let path = temp_config(
        "greetd",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: Some(path.clone()),
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: Some(PathBuf::from("/bin/greetd")),
            greetd_validate: Some(greetd_validator()),
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Greetd));
    let _ = app.update(Message::GreetdText(
        GreetdField::DefaultCommand,
        "agreety --cmd /bin/zsh".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Greetd));

    let config = GreetdConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        config
            .values()
            .default_session
            .as_ref()
            .unwrap()
            .command
            .as_deref(),
        Some("agreety --cmd /bin/zsh")
    );
}

#[test]
fn regreet_fields_and_env_reach_the_file() {
    let path = temp_config(
        "regreet",
        b"[background]\npath = \"/old.jpg\"\n\n[env]\nFOO = \"bar\"\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: Some(path.clone()),
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: Some(PathBuf::from("/bin/regreet")),
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Regreet));
    let _ = app.update(Message::RegreetText(
        RegreetField::BackgroundPath,
        "/new.jpg".to_owned(),
    ));
    let _ = app.update(Message::RegreetBool(RegreetField::SkipSelection, true));
    let _ = app.update(Message::RegreetEnvAdd);
    let _ = app.update(Message::RegreetEnvKey(1, "SHELL".to_owned()));
    let _ = app.update(Message::RegreetEnvValue(1, "/bin/sh".to_owned()));
    let _ = app.update(Message::Apply(Component::Regreet));

    let config = RegreetConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let values = config.values();
    assert_eq!(
        values.background.as_ref().unwrap().path.as_deref(),
        Some("/new.jpg")
    );
    assert_eq!(values.skip_selection, Some(true));
    let env = values.env.as_ref().unwrap();
    assert_eq!(env.get("FOO").map(String::as_str), Some("bar"));
    assert_eq!(env.get("SHELL").map(String::as_str), Some("/bin/sh"));
}

#[test]
fn veila_fields_reach_the_file() {
    let path = temp_config(
        "veila",
        b"theme = \"normandy\"\n\n[idle]\nenabled = false\nlock_after_seconds = 300\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: Some(path.clone()),
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: Some(PathBuf::from("/bin/veila")),
            veila_validate: Some(veila_validator()),
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Veila));
    let _ = app.update(Message::VeilaText(
        VeilaField::Theme,
        "catppuccin".to_owned(),
    ));
    let _ = app.update(Message::VeilaBool(VeilaField::IdleEnabled, true));
    let _ = app.update(Message::VeilaText(
        VeilaField::IdleLockAfterSeconds,
        "600".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Veila));

    let config = VeilaConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let values = config.values();
    assert_eq!(values.theme.as_deref(), Some("catppuccin"));
    let idle = values.idle.as_ref().unwrap();
    assert_eq!(idle.enabled, Some(true));
    assert_eq!(idle.lock_after_seconds, Some(600));
}

fn veila_app(name: &str, source: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut args = args();
    args.veila_config = Some(path.clone());
    let detection = Detection {
        veila: Some(PathBuf::from("/bin/veila")),
        veila_validate: Some(veila_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Veila));
    (app, path)
}

fn veila_set_text(app: &mut App, path: &'static str, value: &str) {
    let _ = app.update(Message::VeilaText(
        VeilaField::PathText(path),
        value.to_owned(),
    ));
}

fn veila_set_number(app: &mut App, field: VeilaField, value: &str) {
    let _ = app.update(Message::VeilaText(field, value.to_owned()));
}

fn veila_set_bool(app: &mut App, path: &'static str, value: bool) {
    let _ = app.update(Message::VeilaBool(VeilaField::PathBool(path), value));
}

fn veila_set_choice(app: &mut App, path: &'static str, value: &str) {
    let _ = app.update(Message::VeilaChoice(
        VeilaField::PathChoice(path),
        value.to_owned(),
    ));
}

fn veila_set_row_text(
    app: &mut App,
    base: &'static str,
    index: usize,
    field_name: &'static str,
    value: &str,
) {
    let _ = app.update(Message::VeilaText(
        VeilaField::RowText(base, index, field_name),
        value.to_owned(),
    ));
}

fn veila_file_values(path: &std::path::Path) -> VeilaValues {
    VeilaConfig::parse(std::fs::read_to_string(path).expect("read Veila"))
        .expect("parse Veila")
        .into_values()
}

fn color_str(color: &Option<Color>) -> Option<&str> {
    color.as_ref().and_then(Color::as_str)
}

fn veila_pointer_text(app: &App, pointer: &str) -> Option<String> {
    app.veila_json()
        .and_then(|json| json.pointer(pointer))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

#[test]
fn veila_json_cache_tracks_edits_lists_reloads_and_clears() {
    let (mut app, path) = veila_app(
        "veila-json-cache",
        b"theme = \"normandy\"\n[background]\nmode = \"solid\"\npath = \"/old.png\"\n\n[[background.outputs]]\nname = \"eDP-1\"\npath = \"/one.png\"\n",
    );
    assert_eq!(
        veila_pointer_text(&app, "/theme").as_deref(),
        Some("normandy")
    );
    assert_eq!(
        veila_pointer_text(&app, "/background/path").as_deref(),
        Some("/old.png")
    );
    assert_eq!(
        app.veila_json()
            .unwrap()
            .pointer("/background/outputs")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len),
        1
    );

    veila_set_text(&mut app, "background.path", "/new.png");
    assert_eq!(
        veila_pointer_text(&app, "/background/path").as_deref(),
        Some("/new.png")
    );
    app.render_content_for_test();
    veila_set_text(&mut app, "background.path", "");
    assert!(
        app.veila_json()
            .unwrap()
            .pointer("/background/path")
            .is_none_or(serde_json::Value::is_null)
    );
    veila_set_bool(&mut app, "background.slideshow.enabled", true);
    assert_eq!(
        app.veila_json()
            .unwrap()
            .pointer("/background/slideshow/enabled")
            .and_then(serde_json::Value::as_bool),
        Some(true)
    );
    veila_set_row_text(&mut app, "background.outputs", 0, "path", "/edited.png");
    assert_eq!(
        veila_pointer_text(&app, "/background/outputs/0/path").as_deref(),
        Some("/edited.png")
    );
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::BackgroundOutputs));
    assert_eq!(
        app.veila_json()
            .unwrap()
            .pointer("/background/outputs")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len),
        2
    );
    let _ = app.update(Message::VeilaListDelete(
        VeilaListKind::BackgroundOutputs,
        1,
    ));
    assert_eq!(
        veila_pointer_text(&app, "/background/outputs/0/path").as_deref(),
        Some("/edited.png")
    );
    let _ = app.update(Message::VeilaListDelete(
        VeilaListKind::BackgroundOutputs,
        0,
    ));
    assert!(
        app.veila_json()
            .unwrap()
            .pointer("/background/outputs")
            .is_none_or(|value| value.as_array().is_none_or(Vec::is_empty))
    );
    let _ = app.update(Message::VeilaText(
        VeilaField::Theme,
        "catppuccin".to_owned(),
    ));
    assert_eq!(
        veila_pointer_text(&app, "/theme").as_deref(),
        Some("catppuccin")
    );

    app.set_draft(
        Component::Veila,
        b"theme = \"undo\"\n[background]\npath = \"/undo.png\"\n".to_vec(),
    );
    assert_eq!(veila_pointer_text(&app, "/theme").as_deref(), Some("undo"));
    assert_eq!(
        veila_pointer_text(&app, "/background/path").as_deref(),
        Some("/undo.png")
    );
    assert!(
        app.veila_json()
            .unwrap()
            .pointer("/background/slideshow")
            .is_none_or(serde_json::Value::is_null)
    );

    std::fs::write(
        &path,
        b"theme = \"reloaded\"\n[background]\npath = \"/disk.png\"\n",
    )
    .expect("write reloaded veila");
    let _ = app.update(Message::Reload(Component::Veila));
    assert_eq!(
        veila_pointer_text(&app, "/theme").as_deref(),
        Some("reloaded")
    );
    assert_eq!(
        veila_pointer_text(&app, "/background/path").as_deref(),
        Some("/disk.png")
    );
    assert!(app.form_error(Component::Veila).is_none());
    app.render_content_for_test();
}

#[test]
fn veila_background_and_layered_gui_reach_the_file() {
    let (mut app, path) = veila_app(
        "veila-background-gui",
        b"# keep\n[background]\nmode = \"solid\"\n",
    );
    veila_set_choice(&mut app, "background.mode", "layered");
    veila_set_text(&mut app, "background.path", "/wall.png");
    veila_set_text(&mut app, "background.video_path", "/loop.mp4");
    veila_set_text(&mut app, "background.color", "#102030");
    veila_set_choice(&mut app, "background.scaling", "fit");
    veila_set_text(&mut app, "background.tint", "rgba(1, 2, 3, 0.5)");
    veila_set_number(
        &mut app,
        VeilaField::PathU64("background.blur_strength"),
        "5",
    );
    veila_set_number(
        &mut app,
        VeilaField::PathU64("background.dim_strength"),
        "7",
    );
    veila_set_text(&mut app, "background.gradient.top_left", "#111111");
    veila_set_text(&mut app, "background.gradient.bottom_right", "#222222");
    veila_set_text(&mut app, "background.radial.center", "#333333");
    veila_set_number(
        &mut app,
        VeilaField::PathU64("background.radial.radius"),
        "70",
    );
    veila_set_choice(&mut app, "background.layered.base.mode", "radial");
    veila_set_text(&mut app, "background.layered.base.color", "#444444");
    veila_set_text(
        &mut app,
        "background.layered.base.gradient.top_left",
        "#555555",
    );
    veila_set_text(&mut app, "background.layered.base.radial.center", "#666666");
    veila_set_number(
        &mut app,
        VeilaField::PathU64("background.layered.base.radial.radius"),
        "60",
    );

    let _ = app.update(Message::VeilaListAdd(VeilaListKind::BackgroundOutputs));
    veila_set_row_text(&mut app, "background.outputs", 0, "name", "eDP-1");
    veila_set_row_text(&mut app, "background.outputs", 0, "path", "/one.png");
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::BackgroundOutputs));
    veila_set_row_text(&mut app, "background.outputs", 1, "name", "HDMI-A-1");
    veila_set_row_text(&mut app, "background.outputs", 1, "path", "/two.png");
    let _ = app.update(Message::VeilaListDelete(
        VeilaListKind::BackgroundOutputs,
        0,
    ));

    veila_set_bool(&mut app, "background.slideshow.enabled", true);
    veila_set_text(&mut app, "background.slideshow.directory", "/walls");
    veila_set_choice(&mut app, "background.slideshow.order", "random");
    veila_set_choice(&mut app, "background.slideshow.mode", "lock_only");
    veila_set_number(
        &mut app,
        VeilaField::PathU64("background.slideshow.change_every_seconds"),
        "120",
    );
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::SlideshowFiles));
    veila_set_row_text(&mut app, "background.slideshow.files", 0, "", "/a.png");
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::SlideshowFiles));
    veila_set_row_text(&mut app, "background.slideshow.files", 1, "", "/b.png");
    let _ = app.update(Message::VeilaListDelete(VeilaListKind::SlideshowFiles, 0));

    let _ = app.update(Message::VeilaListAdd(VeilaListKind::LayeredBlobs));
    veila_set_row_text(&mut app, "background.layered.blobs", 0, "color", "#ffffff");
    veila_set_number(
        &mut app,
        VeilaField::RowU8("background.layered.blobs", 0, "opacity"),
        "42",
    );
    let _ = app.update(Message::Apply(Component::Veila));

    let rendered = std::fs::read_to_string(&path).expect("read Veila");
    assert!(rendered.contains("# keep"));
    let values = veila_file_values(&path);
    let background = values.background.as_ref().expect("background");
    assert_eq!(background.mode.as_deref(), Some("layered"));
    assert_eq!(background.path.as_deref(), Some("/wall.png"));
    assert_eq!(background.video_path.as_deref(), Some("/loop.mp4"));
    assert_eq!(color_str(&background.color), Some("#102030"));
    assert_eq!(background.scaling.as_deref(), Some("fit"));
    assert_eq!(color_str(&background.tint), Some("rgba(1, 2, 3, 0.5)"));
    assert_eq!(background.blur_strength, Some(5));
    assert_eq!(background.dim_strength, Some(7));
    let gradient = background.gradient.as_ref().unwrap();
    assert_eq!(color_str(&gradient.top_left), Some("#111111"));
    assert_eq!(color_str(&gradient.bottom_right), Some("#222222"));
    let radial = background.radial.as_ref().unwrap();
    assert_eq!(color_str(&radial.center), Some("#333333"));
    assert_eq!(radial.radius, Some(70));
    assert_eq!(background.outputs.len(), 1);
    assert_eq!(background.outputs[0].name, "HDMI-A-1");
    assert_eq!(background.outputs[0].path, "/two.png");
    let slideshow = background.slideshow.as_ref().unwrap();
    assert_eq!(slideshow.enabled, Some(true));
    assert_eq!(slideshow.directory.as_deref(), Some("/walls"));
    assert_eq!(slideshow.order.as_deref(), Some("random"));
    assert_eq!(slideshow.mode.as_deref(), Some("lock_only"));
    assert_eq!(slideshow.change_every_seconds, Some(120));
    assert_eq!(slideshow.files, vec!["/b.png"]);
    let layered = background.layered.as_ref().unwrap();
    let base = layered.base.as_ref().unwrap();
    assert_eq!(base.mode.as_deref(), Some("radial"));
    assert_eq!(color_str(&base.color), Some("#444444"));
    assert_eq!(
        color_str(&base.gradient.as_ref().unwrap().top_left),
        Some("#555555")
    );
    assert_eq!(
        color_str(&base.radial.as_ref().unwrap().center),
        Some("#666666")
    );
    assert_eq!(base.radial.as_ref().unwrap().radius, Some(60));
    assert_eq!(layered.blobs.len(), 1);
    assert_eq!(color_str(&layered.blobs[0].color), Some("#ffffff"));
    assert_eq!(layered.blobs[0].opacity, Some(42));
}

#[test]
fn veila_now_playing_gui_reaches_the_file() {
    let (mut app, path) = veila_app(
        "veila-now-playing-gui",
        b"[now_playing]\ninclude_players = [\"spotify\"]\n",
    );
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::NowPlayingInclude));
    veila_set_row_text(&mut app, "now_playing.include_players", 1, "", "mpv");
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::NowPlayingExclude));
    veila_set_row_text(&mut app, "now_playing.exclude_players", 0, "", "firefox");
    let _ = app.update(Message::Apply(Component::Veila));

    let values = veila_file_values(&path);
    let now_playing = values.now_playing.as_ref().expect("now playing");
    assert_eq!(now_playing.include_players, vec!["spotify", "mpv"]);
    assert_eq!(now_playing.exclude_players, vec!["firefox"]);
}

#[test]
fn veila_visuals_input_identity_and_indicators_gui_reach_the_file() {
    let (mut app, path) = veila_app("veila-visuals-gui-1", b"");
    veila_set_text(&mut app, "visuals.input.placeholder", "Pass");
    veila_set_bool(&mut app, "visuals.input.reveal_on_interaction", true);
    veila_set_choice(&mut app, "visuals.input.reveal_mode", "full");
    veila_set_text(&mut app, "visuals.input.reveal_hint", "Hint");
    veila_set_text(&mut app, "visuals.input.font_family", "Mono");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.input.font_weight"),
        "500",
    );
    veila_set_choice(&mut app, "visuals.input.font_style", "italic");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.input.font_size"),
        "18",
    );
    veila_set_text(&mut app, "visuals.input.background_color", "#010203");
    veila_set_text(&mut app, "visuals.input.border_color", "#040506");
    veila_set_number(&mut app, VeilaField::PathU16("visuals.input.width"), "310");
    veila_set_number(&mut app, VeilaField::PathU16("visuals.input.height"), "54");
    veila_set_number(&mut app, VeilaField::PathU16("visuals.input.radius"), "10");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.input.border_width"),
        "2",
    );
    veila_set_text(&mut app, "visuals.input.mask_color", "#ffffff");
    veila_set_choice(&mut app, "visuals.input.halign", "center");
    veila_set_choice(&mut app, "visuals.input.valign", "bottom");
    veila_set_number(&mut app, VeilaField::PathI16("visuals.input.x"), "-12");
    veila_set_number(&mut app, VeilaField::PathI16("visuals.input.y"), "34");
    veila_set_text(&mut app, "visuals.input.relative_to", "screen");

    veila_set_bool(&mut app, "visuals.avatar.enabled", true);
    veila_set_text(&mut app, "visuals.avatar.image_path", "/avatar.png");
    veila_set_number(&mut app, VeilaField::PathU16("visuals.avatar.size"), "150");
    veila_set_number(&mut app, VeilaField::PathU16("visuals.avatar.radius"), "75");
    veila_set_text(&mut app, "visuals.avatar.background_color", "#111111");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.avatar.placeholder_padding"),
        "28",
    );
    veila_set_text(&mut app, "visuals.avatar.ring_color", "#222222");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.avatar.ring_width"),
        "2",
    );
    veila_set_text(&mut app, "visuals.avatar.icon_color", "#333333");
    veila_set_choice(&mut app, "visuals.avatar.halign", "left");

    veila_set_bool(&mut app, "visuals.username.enabled", true);
    veila_set_text(&mut app, "visuals.username.text", "alice");
    veila_set_text(&mut app, "visuals.username.font_family", "Sans");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.username.font_weight"),
        "600",
    );
    veila_set_choice(&mut app, "visuals.username.font_style", "normal");
    veila_set_text(&mut app, "visuals.username.color", "#444444");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.username.font_size"),
        "28",
    );

    veila_set_bool(&mut app, "visuals.placeholder.enabled", true);
    veila_set_text(&mut app, "visuals.placeholder.color", "#555555");
    veila_set_choice(&mut app, "visuals.reveal.mode", "hidden");
    veila_set_text(&mut app, "visuals.reveal.text", "hidden");
    veila_set_text(&mut app, "visuals.reveal.color", "#666666");
    veila_set_text(&mut app, "visuals.reveal.font_family", "Sans");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.reveal.font_weight"),
        "400",
    );
    veila_set_choice(&mut app, "visuals.reveal.font_style", "italic");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.reveal.font_size"),
        "16",
    );
    veila_set_bool(&mut app, "visuals.status.enabled", true);
    veila_set_choice(&mut app, "visuals.status.mode", "external");
    veila_set_text(&mut app, "visuals.status.color", "#777777");
    veila_set_text(&mut app, "visuals.status.pending_color", "#888888");
    veila_set_text(&mut app, "visuals.status.rejected_color", "#999999");
    veila_set_bool(&mut app, "visuals.eye.enabled", true);
    veila_set_text(&mut app, "visuals.eye.color", "#aaaaaa");
    veila_set_bool(&mut app, "visuals.caps_lock.enabled", false);
    veila_set_text(&mut app, "visuals.caps_lock.color", "#bbbbbb");
    let _ = app.update(Message::Apply(Component::Veila));

    let values = veila_file_values(&path);
    let visuals = values.visuals.as_ref().expect("visuals");
    let input = visuals.input.as_ref().unwrap();
    assert_eq!(input.placeholder.as_deref(), Some("Pass"));
    assert_eq!(input.reveal_on_interaction, Some(true));
    assert_eq!(input.reveal_mode.as_deref(), Some("full"));
    assert_eq!(input.font_family.as_deref(), Some("Mono"));
    assert_eq!(input.font_weight, Some(500));
    assert_eq!(input.font_style.as_deref(), Some("italic"));
    assert_eq!(input.font_size, Some(18));
    assert_eq!(color_str(&input.mask_color), Some("#ffffff"));
    assert_eq!(input.position.halign.as_deref(), Some("center"));
    assert_eq!(input.position.valign.as_deref(), Some("bottom"));
    assert_eq!(input.position.x, Some(-12));
    assert_eq!(input.position.y, Some(34));
    assert_eq!(input.position.relative_to.as_deref(), Some("screen"));
    let avatar = visuals.avatar.as_ref().unwrap();
    assert_eq!(avatar.image_path.as_deref(), Some("/avatar.png"));
    assert_eq!(avatar.ring_width, Some(2));
    assert_eq!(avatar.position.halign.as_deref(), Some("left"));
    let username = visuals.username.as_ref().unwrap();
    assert_eq!(username.text.as_deref(), Some("alice"));
    assert_eq!(username.font_weight, Some(600));
    assert_eq!(
        color_str(&visuals.placeholder.as_ref().unwrap().color),
        Some("#555555")
    );
    let reveal = visuals.reveal.as_ref().unwrap();
    assert_eq!(reveal.mode.as_deref(), Some("hidden"));
    assert_eq!(reveal.font_size, Some(16));
    let status = visuals.status.as_ref().unwrap();
    assert_eq!(status.mode.as_deref(), Some("external"));
    assert_eq!(color_str(&status.rejected_color), Some("#999999"));
    assert_eq!(
        color_str(&visuals.eye.as_ref().unwrap().color),
        Some("#aaaaaa")
    );
    assert_eq!(visuals.caps_lock.as_ref().unwrap().enabled, Some(false));
}

#[test]
fn veila_visuals_clock_widgets_and_power_gui_reach_the_file() {
    let (mut app, path) = veila_app("veila-visuals-gui-2", b"");
    veila_set_bool(&mut app, "visuals.clock.enabled", true);
    veila_set_text(&mut app, "visuals.clock.font_family", "Geom");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.clock.font_weight"),
        "600",
    );
    veila_set_choice(&mut app, "visuals.clock.font_style", "normal");
    veila_set_choice(&mut app, "visuals.clock.style", "stacked");
    veila_set_choice(&mut app, "visuals.clock.format", "12h");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.clock.meridiem_font_size"),
        "22",
    );
    veila_set_number(
        &mut app,
        VeilaField::PathI16("visuals.clock.meridiem_x"),
        "6",
    );
    veila_set_number(
        &mut app,
        VeilaField::PathI16("visuals.clock.meridiem_y"),
        "7",
    );
    veila_set_text(&mut app, "visuals.clock.color", "#111111");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.clock.font_size"),
        "88",
    );
    veila_set_choice(&mut app, "visuals.clock.halign", "center");
    veila_set_bool(&mut app, "visuals.date.enabled", true);
    veila_set_choice(&mut app, "visuals.date.format", "iso");
    veila_set_text(&mut app, "visuals.date.font_family", "Geom");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.date.font_weight"),
        "600",
    );
    veila_set_choice(&mut app, "visuals.date.font_style", "normal");
    veila_set_text(&mut app, "visuals.date.color", "#222222");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.date.font_size"),
        "18",
    );
    veila_set_number(&mut app, VeilaField::PathI16("visuals.date.y"), "140");

    for (base, size, weight) in [
        ("visuals.keyboard", "16", "46"),
        ("visuals.battery", "20", "46"),
    ] {
        let enabled = if base == "visuals.keyboard" {
            "visuals.keyboard.enabled"
        } else {
            "visuals.battery.enabled"
        };
        let background_color = if base == "visuals.keyboard" {
            "visuals.keyboard.background_color"
        } else {
            "visuals.battery.background_color"
        };
        let background_size = if base == "visuals.keyboard" {
            "visuals.keyboard.background_size"
        } else {
            "visuals.battery.background_size"
        };
        let radius = if base == "visuals.keyboard" {
            "visuals.keyboard.radius"
        } else {
            "visuals.battery.radius"
        };
        let color = if base == "visuals.keyboard" {
            "visuals.keyboard.color"
        } else {
            "visuals.battery.color"
        };
        let size_path = if base == "visuals.keyboard" {
            "visuals.keyboard.size"
        } else {
            "visuals.battery.size"
        };
        veila_set_bool(&mut app, enabled, true);
        veila_set_text(&mut app, background_color, "#333333");
        veila_set_number(&mut app, VeilaField::PathU16(background_size), weight);
        veila_set_number(&mut app, VeilaField::PathU16(radius), "23");
        veila_set_text(&mut app, color, "#444444");
        veila_set_number(&mut app, VeilaField::PathU16(size_path), size);
    }
    veila_set_bool(&mut app, "visuals.power_status.enabled", true);
    veila_set_choice(&mut app, "visuals.power_status.halign", "right");
    for (prefix, confirm) in [
        ("visuals.power.suspend", false),
        ("visuals.power.reboot", true),
        ("visuals.power.poweroff", true),
    ] {
        let path = match prefix {
            "visuals.power.suspend" => (
                "visuals.power.suspend.enabled",
                "visuals.power.suspend.background_color",
                "visuals.power.suspend.background_size",
                "visuals.power.suspend.color",
                "visuals.power.suspend.radius",
                "visuals.power.suspend.size",
                "visuals.power.suspend.confirm",
            ),
            "visuals.power.reboot" => (
                "visuals.power.reboot.enabled",
                "visuals.power.reboot.background_color",
                "visuals.power.reboot.background_size",
                "visuals.power.reboot.color",
                "visuals.power.reboot.radius",
                "visuals.power.reboot.size",
                "visuals.power.reboot.confirm",
            ),
            _ => (
                "visuals.power.poweroff.enabled",
                "visuals.power.poweroff.background_color",
                "visuals.power.poweroff.background_size",
                "visuals.power.poweroff.color",
                "visuals.power.poweroff.radius",
                "visuals.power.poweroff.size",
                "visuals.power.poweroff.confirm",
            ),
        };
        veila_set_bool(&mut app, path.0, true);
        veila_set_text(&mut app, path.1, "#555555");
        veila_set_number(&mut app, VeilaField::PathU16(path.2), "46");
        veila_set_text(&mut app, path.3, "#666666");
        veila_set_number(&mut app, VeilaField::PathU16(path.4), "23");
        veila_set_number(&mut app, VeilaField::PathU16(path.5), "20");
        veila_set_bool(&mut app, path.6, confirm);
    }
    veila_set_bool(&mut app, "visuals.grid.enabled", true);
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.grid.cell_size"),
        "40",
    );
    veila_set_text(&mut app, "visuals.grid.color", "#777777");
    veila_set_number(
        &mut app,
        VeilaField::PathU8("visuals.grid.major_every"),
        "4",
    );
    veila_set_text(&mut app, "visuals.grid.major_color", "#888888");
    let _ = app.update(Message::Apply(Component::Veila));

    let values = veila_file_values(&path);
    let visuals = values.visuals.as_ref().expect("visuals");
    let clock = visuals.clock.as_ref().unwrap();
    assert_eq!(clock.style.as_deref(), Some("stacked"));
    assert_eq!(clock.format.as_deref(), Some("12h"));
    assert_eq!(clock.meridiem_x, Some(6));
    assert_eq!(clock.meridiem_y, Some(7));
    assert_eq!(clock.position.halign.as_deref(), Some("center"));
    let date = visuals.date.as_ref().unwrap();
    assert_eq!(date.format.as_deref(), Some("iso"));
    assert_eq!(date.position.y, Some(140));
    let keyboard = visuals.keyboard.as_ref().unwrap();
    assert_eq!(keyboard.background_size, Some(46));
    assert_eq!(keyboard.size, Some(16));
    let battery = visuals.battery.as_ref().unwrap();
    assert_eq!(battery.size, Some(20));
    assert_eq!(
        visuals
            .power_status
            .as_ref()
            .unwrap()
            .position
            .halign
            .as_deref(),
        Some("right")
    );
    let power = visuals.power.as_ref().unwrap();
    assert_eq!(power.suspend.as_ref().unwrap().enabled, Some(true));
    assert_eq!(power.suspend.as_ref().unwrap().confirm, Some(false));
    assert_eq!(power.reboot.as_ref().unwrap().confirm, Some(true));
    assert_eq!(power.poweroff.as_ref().unwrap().size, Some(20));
    let grid = visuals.grid.as_ref().unwrap();
    assert_eq!(grid.cell_size, Some(40));
    assert_eq!(grid.major_every, Some(4));
    assert_eq!(color_str(&grid.major_color), Some("#888888"));
}

#[test]
fn veila_visuals_weather_now_playing_outputs_and_palette_gui_reach_the_file() {
    let (mut app, path) = veila_app("veila-visuals-gui-3", b"");
    veila_set_bool(&mut app, "visuals.weather.icon.enabled", true);
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.weather.icon.size"),
        "40",
    );
    veila_set_number(
        &mut app,
        VeilaField::PathU8("visuals.weather.icon.opacity"),
        "80",
    );
    veila_set_choice(&mut app, "visuals.weather.icon.halign", "left");
    veila_set_bool(&mut app, "visuals.weather.temperature.enabled", true);
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.weather.temperature.font_size"),
        "40",
    );
    veila_set_text(&mut app, "visuals.weather.temperature.font_family", "Geom");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.weather.temperature.font_weight"),
        "600",
    );
    veila_set_choice(&mut app, "visuals.weather.temperature.font_style", "normal");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.weather.temperature.letter_spacing"),
        "2",
    );
    veila_set_text(&mut app, "visuals.weather.temperature.color", "#111111");
    veila_set_bool(&mut app, "visuals.weather.location.enabled", false);
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.weather.location.font_size"),
        "22",
    );
    veila_set_text(&mut app, "visuals.weather.location.font_family", "Sans");
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.weather.location.font_weight"),
        "400",
    );
    veila_set_choice(&mut app, "visuals.weather.location.font_style", "italic");
    veila_set_text(&mut app, "visuals.weather.location.color", "#222222");
    veila_set_bool(&mut app, "visuals.now_playing.enabled", true);
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.now_playing.fade_duration_ms"),
        "320",
    );
    veila_set_bool(&mut app, "visuals.now_playing.artwork.enabled", true);
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.now_playing.artwork.size"),
        "44",
    );
    veila_set_number(
        &mut app,
        VeilaField::PathU16("visuals.now_playing.artwork.radius"),
        "8",
    );
    veila_set_number(
        &mut app,
        VeilaField::PathU8("visuals.now_playing.artwork.opacity"),
        "90",
    );
    veila_set_text(
        &mut app,
        "visuals.now_playing.artwork.relative_to",
        "now_playing",
    );
    for (base, enabled, width, color, family, size, weight, style, x_path) in [
        (
            "visuals.now_playing.artist",
            "visuals.now_playing.artist.enabled",
            "visuals.now_playing.artist.width",
            "visuals.now_playing.artist.color",
            "visuals.now_playing.artist.font_family",
            "visuals.now_playing.artist.font_size",
            "visuals.now_playing.artist.font_weight",
            "visuals.now_playing.artist.font_style",
            "visuals.now_playing.artist.x",
        ),
        (
            "visuals.now_playing.title",
            "visuals.now_playing.title.enabled",
            "visuals.now_playing.title.width",
            "visuals.now_playing.title.color",
            "visuals.now_playing.title.font_family",
            "visuals.now_playing.title.font_size",
            "visuals.now_playing.title.font_weight",
            "visuals.now_playing.title.font_style",
            "visuals.now_playing.title.x",
        ),
    ] {
        let _ = base;
        veila_set_bool(&mut app, enabled, true);
        veila_set_number(&mut app, VeilaField::PathU16(width), "318");
        veila_set_text(&mut app, color, "#333333");
        veila_set_text(&mut app, family, "Sans");
        veila_set_number(&mut app, VeilaField::PathU16(size), "16");
        veila_set_number(&mut app, VeilaField::PathU16(weight), "400");
        veila_set_choice(&mut app, style, "normal");
        veila_set_number(&mut app, VeilaField::PathI16(x_path), "65");
    }
    veila_set_choice(&mut app, "visuals.outputs.ui_mode", "single");
    veila_set_text(&mut app, "visuals.outputs.ui_output", "eDP-1");
    veila_set_text(&mut app, "visuals.palette.foreground", "#ffffff");
    veila_set_text(&mut app, "visuals.palette.muted", "#aaaaaa");
    veila_set_text(&mut app, "visuals.palette.pending", "#bbbbbb");
    veila_set_text(&mut app, "visuals.palette.rejected", "#cccccc");
    let _ = app.update(Message::Apply(Component::Veila));

    let values = veila_file_values(&path);
    let visuals = values.visuals.as_ref().expect("visuals");
    let weather = visuals.weather.as_ref().unwrap();
    assert_eq!(weather.icon.as_ref().unwrap().opacity, Some(80));
    assert_eq!(
        weather.icon.as_ref().unwrap().position.halign.as_deref(),
        Some("left")
    );
    assert_eq!(
        weather.temperature.as_ref().unwrap().letter_spacing,
        Some(2)
    );
    assert_eq!(weather.location.as_ref().unwrap().enabled, Some(false));
    let now_playing = visuals.now_playing.as_ref().unwrap();
    assert_eq!(now_playing.fade_duration_ms, Some(320));
    let artwork = now_playing.artwork.as_ref().unwrap();
    assert_eq!(artwork.opacity, Some(90));
    assert_eq!(artwork.position.relative_to.as_deref(), Some("now_playing"));
    assert_eq!(now_playing.artist.as_ref().unwrap().position.x, Some(65));
    assert_eq!(now_playing.title.as_ref().unwrap().width, Some(318));
    assert_eq!(
        visuals.outputs.as_ref().unwrap().ui_mode.as_deref(),
        Some("single")
    );
    assert_eq!(
        color_str(&visuals.palette.as_ref().unwrap().rejected),
        Some("#cccccc")
    );
}

#[test]
fn veila_visuals_backdrop_and_layer_gui_reach_the_file() {
    let (mut app, path) = veila_app("veila-visuals-gui-4", b"");
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::VisualsBackdrop));
    let _ = app.update(Message::VeilaText(
        VeilaField::RowText("visuals.backdrop", 0, "name"),
        "card".to_owned(),
    ));
    let _ = app.update(Message::VeilaBool(
        VeilaField::RowBool("visuals.backdrop", 0, "enabled"),
        true,
    ));
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.backdrop", 0, "show_when"),
        "weather".to_owned(),
    ));
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.backdrop", 0, "mode"),
        "solid".to_owned(),
    ));
    veila_set_row_text(&mut app, "visuals.backdrop", 0, "color", "#111111");
    veila_set_row_text(&mut app, "visuals.backdrop", 0, "border_color", "#222222");
    let _ = app.update(Message::VeilaText(
        VeilaField::RowU8("visuals.backdrop", 0, "blur_strength"),
        "10".to_owned(),
    ));
    let _ = app.update(Message::VeilaText(
        VeilaField::RowU16("visuals.backdrop", 0, "radius"),
        "8".to_owned(),
    ));
    let _ = app.update(Message::VeilaText(
        VeilaField::RowU16("visuals.backdrop", 0, "border_width"),
        "1".to_owned(),
    ));
    let _ = app.update(Message::VeilaBool(
        VeilaField::RowBool("visuals.backdrop", 0, "full_width"),
        true,
    ));
    let _ = app.update(Message::VeilaBool(
        VeilaField::RowBool("visuals.backdrop", 0, "full_height"),
        false,
    ));
    for (field_name, value) in [
        ("inset_top", "1"),
        ("inset_bottom", "2"),
        ("inset_left", "3"),
        ("inset_right", "4"),
        ("width", "300"),
        ("height", "60"),
    ] {
        let _ = app.update(Message::VeilaText(
            VeilaField::RowU16("visuals.backdrop", 0, field_name),
            value.to_owned(),
        ));
    }
    for (field_name, value) in [("rotate", "90"), ("z", "4")] {
        let _ = app.update(Message::VeilaText(
            VeilaField::RowI16("visuals.backdrop", 0, field_name),
            value.to_owned(),
        ));
    }
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.backdrop", 0, "halign"),
        "right".to_owned(),
    ));
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.backdrop", 0, "valign"),
        "top".to_owned(),
    ));
    veila_set_row_text(&mut app, "visuals.backdrop", 0, "relative_to", "input");
    let _ = app.update(Message::VeilaText(
        VeilaField::RowI16("visuals.backdrop", 0, "x"),
        "-20".to_owned(),
    ));
    let _ = app.update(Message::VeilaText(
        VeilaField::RowI16("visuals.backdrop", 0, "y"),
        "10".to_owned(),
    ));
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::VisualsBackdrop));
    let _ = app.update(Message::VeilaListDelete(VeilaListKind::VisualsBackdrop, 1));

    let _ = app.update(Message::VeilaListAdd(VeilaListKind::VisualsLayer));
    veila_set_row_text(&mut app, "visuals.layer", 0, "name", "header");
    let _ = app.update(Message::VeilaBool(
        VeilaField::RowBool("visuals.layer", 0, "enabled"),
        true,
    ));
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.layer", 0, "kind"),
        "icon".to_owned(),
    ));
    veila_set_row_text(&mut app, "visuals.layer", 0, "text", "logo");
    veila_set_row_text(&mut app, "visuals.layer", 0, "font_family", "Mono");
    let _ = app.update(Message::VeilaText(
        VeilaField::RowU16("visuals.layer", 0, "font_weight"),
        "600".to_owned(),
    ));
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.layer", 0, "font_style"),
        "italic".to_owned(),
    ));
    let _ = app.update(Message::VeilaText(
        VeilaField::RowU16("visuals.layer", 0, "font_size"),
        "20".to_owned(),
    ));
    veila_set_row_text(&mut app, "visuals.layer", 0, "color", "#333333");
    veila_set_row_text(&mut app, "visuals.layer", 0, "background_color", "#444444");
    for (field_name, value) in [
        ("width", "100"),
        ("height", "30"),
        ("padding", "4"),
        ("radius", "6"),
    ] {
        let _ = app.update(Message::VeilaText(
            VeilaField::RowU16("visuals.layer", 0, field_name),
            value.to_owned(),
        ));
    }
    let _ = app.update(Message::VeilaText(
        VeilaField::RowI16("visuals.layer", 0, "z"),
        "9".to_owned(),
    ));
    let _ = app.update(Message::VeilaChoice(
        VeilaField::RowChoice("visuals.layer", 0, "halign"),
        "left".to_owned(),
    ));
    veila_set_row_text(&mut app, "visuals.layer", 0, "relative_to", "backdrop");
    let _ = app.update(Message::Apply(Component::Veila));

    let values = veila_file_values(&path);
    let visuals = values.visuals.as_ref().expect("visuals");
    assert_eq!(visuals.backdrop.len(), 1);
    let backdrop = &visuals.backdrop[0];
    assert_eq!(backdrop.name.as_deref(), Some("card"));
    assert_eq!(backdrop.enabled, Some(true));
    assert_eq!(backdrop.show_when.as_deref(), Some("weather"));
    assert_eq!(backdrop.mode.as_deref(), Some("solid"));
    assert_eq!(color_str(&backdrop.color), Some("#111111"));
    assert_eq!(backdrop.blur_strength, Some(10));
    assert_eq!(backdrop.radius, Some(8));
    assert_eq!(backdrop.full_width, Some(true));
    assert_eq!(backdrop.full_height, Some(false));
    assert_eq!(backdrop.inset_right, Some(4));
    assert_eq!(backdrop.rotate, Some(90));
    assert_eq!(backdrop.z, Some(4));
    assert_eq!(backdrop.position.halign.as_deref(), Some("right"));
    assert_eq!(backdrop.position.valign.as_deref(), Some("top"));
    assert_eq!(backdrop.position.x, Some(-20));
    assert_eq!(backdrop.position.y, Some(10));
    assert_eq!(backdrop.position.relative_to.as_deref(), Some("input"));
    assert_eq!(visuals.layer.len(), 1);
    let layer = &visuals.layer[0];
    assert_eq!(layer.name.as_deref(), Some("header"));
    assert_eq!(layer.kind.as_deref(), Some("icon"));
    assert_eq!(layer.text.as_deref(), Some("logo"));
    assert_eq!(layer.font_weight, Some(600));
    assert_eq!(layer.font_style.as_deref(), Some("italic"));
    assert_eq!(layer.padding, Some(4));
    assert_eq!(layer.z, Some(9));
    assert_eq!(layer.position.halign.as_deref(), Some("left"));
    assert_eq!(layer.position.relative_to.as_deref(), Some("backdrop"));
}

#[test]
fn veila_gui_color_arrays_preserve_source_and_reject_invalid() {
    let (mut app, path) = veila_app(
        "veila-color-arrays-gui",
        b"# keep\n[background]\nmode = \"solid\"\ncolor = [24, 30, 42]\ncustom = \"keep\"\n\n[visuals.palette]\nforeground = [ 1,2, 3,4 ]\n",
    );
    veila_set_text(&mut app, "background.tint", " [10, 20, 30] ");
    assert!(app.form_error(Component::Veila).is_none());
    let _ = app.update(Message::Apply(Component::Veila));
    let rendered = std::fs::read_to_string(&path).expect("read Veila");
    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(rendered.contains("custom = \"keep\""), "{rendered}");
    assert!(rendered.contains("color = [24, 30, 42]"), "{rendered}");
    assert!(rendered.contains("tint = [10, 20, 30]"), "{rendered}");
    assert!(rendered.contains("foreground = [ 1,2, 3,4 ]"), "{rendered}");
    let values = veila_file_values(&path);
    let background = values.background.as_ref().expect("background");
    assert_eq!(background.color, Some(Color::Array(vec![24, 30, 42])));
    assert_eq!(background.tint, Some(Color::Array(vec![10, 20, 30])));
    assert_eq!(
        values
            .visuals
            .as_ref()
            .unwrap()
            .palette
            .as_ref()
            .unwrap()
            .foreground,
        Some(Color::Array(vec![1, 2, 3, 4]))
    );

    veila_set_text(&mut app, "background.color", "[25, 30, 42]");
    veila_set_text(&mut app, "background.tint", "rgba(1, 2, 3, 0.5)");
    assert!(app.form_error(Component::Veila).is_none());
    let _ = app.update(Message::Apply(Component::Veila));
    let rendered = std::fs::read_to_string(&path).expect("read changed colors");
    assert!(rendered.contains("color = [25, 30, 42]"), "{rendered}");
    assert!(
        rendered.contains("tint = \"rgba(1, 2, 3, 0.5)\""),
        "{rendered}"
    );
    let values = veila_file_values(&path);
    let background = values.background.as_ref().unwrap();
    assert_eq!(background.color, Some(Color::Array(vec![25, 30, 42])));
    assert_eq!(
        background.tint,
        Some(Color::String("rgba(1, 2, 3, 0.5)".to_owned()))
    );

    for (path_name, invalid, valid, marker) in [
        (
            "background.color",
            "#12345",
            "[25, 30, 42]",
            "color = [25, 30, 42]",
        ),
        (
            "background.color",
            "[1, 2]",
            "[25, 30, 42]",
            "color = [25, 30, 42]",
        ),
        (
            "background.tint",
            "rgb(256, 0, 0)",
            "rgba(1, 2, 3, 0.5)",
            "tint = \"rgba(1, 2, 3, 0.5)\"",
        ),
    ] {
        veila_set_text(&mut app, path_name, invalid);
        assert!(
            app.form_error(Component::Veila)
                .is_some_and(|error| error.contains("invalid Veila color")),
            "accepted invalid color {invalid}"
        );
        let draft = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
        assert!(draft.contains(marker), "{draft}");
        veila_set_text(&mut app, path_name, valid);
        assert!(
            app.form_error(Component::Veila).is_none(),
            "recovery failed for {path_name}"
        );
        let draft = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
        assert!(draft.contains(marker), "{draft}");
    }
}

#[test]
fn veila_gui_rejects_invalid_closed_enum_values() {
    let (mut app, path) = veila_app(
        "veila-enums-gui-invalid",
        b"# keep\n[background]\nmode = \"solid\"\n",
    );
    for (path_name, invalid) in [
        ("background.mode", "bogus"),
        ("background.scaling", "bogus"),
        ("background.slideshow.order", "bogus"),
        ("background.slideshow.mode", "bogus"),
        ("background.layered.base.mode", "bogus"),
        ("weather.unit", "kelvin"),
        ("visuals.input.reveal_mode", "bogus"),
        ("visuals.input.font_style", "bold"),
        ("visuals.input.halign", "middle"),
        ("visuals.input.valign", "bottomless"),
        ("visuals.username.font_style", "bold"),
        ("visuals.clock.font_style", "bold"),
        ("visuals.clock.style", "plain"),
        ("visuals.clock.format", "24"),
        ("visuals.date.format", "slashes"),
        ("visuals.date.font_style", "bold"),
        ("visuals.reveal.mode", "opaque"),
        ("visuals.reveal.font_style", "bold"),
        ("visuals.status.mode", "floating"),
        ("visuals.weather.temperature.font_style", "bold"),
        ("visuals.weather.location.font_style", "bold"),
        ("visuals.now_playing.artist.font_style", "bold"),
        ("visuals.now_playing.title.font_style", "bold"),
        ("visuals.outputs.ui_mode", "dual"),
    ] {
        veila_set_choice(&mut app, path_name, invalid);
        assert!(
            app.form_error(Component::Veila)
                .is_some_and(|error| error.contains("expected one of")),
            "accepted invalid {path_name}={invalid}"
        );
    }
    veila_set_choice(&mut app, "weather.unit", "fahrenheit");
    assert!(app.form_error(Component::Veila).is_none());
    let _ = app.update(Message::Apply(Component::Veila));
    let values = veila_file_values(&path);
    assert_eq!(
        values.weather.as_ref().unwrap().unit.as_deref(),
        Some("fahrenheit")
    );
    assert!(std::fs::read_to_string(&path).unwrap().contains("# keep"));

    let _ = app.update(Message::VeilaListAdd(VeilaListKind::VisualsBackdrop));
    for (field, invalid) in [
        ("show_when", "sometimes"),
        ("mode", "blurred"),
        ("halign", "middle"),
        ("valign", "bottomless"),
    ] {
        let _ = app.update(Message::VeilaChoice(
            VeilaField::RowChoice("visuals.backdrop", 0, field),
            invalid.to_owned(),
        ));
        assert!(
            app.form_error(Component::Veila)
                .is_some_and(|error| error.contains("expected one of")),
            "accepted invalid backdrop.{field}={invalid}"
        );
    }
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::VisualsLayer));
    for (field, invalid) in [
        ("kind", "shape"),
        ("font_style", "bold"),
        ("halign", "middle"),
        ("valign", "bottomless"),
    ] {
        let _ = app.update(Message::VeilaChoice(
            VeilaField::RowChoice("visuals.layer", 0, field),
            invalid.to_owned(),
        ));
        assert!(
            app.form_error(Component::Veila)
                .is_some_and(|error| error.contains("expected one of")),
            "accepted invalid layer.{field}={invalid}"
        );
    }
}

#[test]
fn stasis_fields_reach_the_file() {
    let path = temp_config(
        "stasis",
        b"default:\n  monitor_games true\n  debounce_seconds 5\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: Some(path.clone()),
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: Some(PathBuf::from("/bin/stasis")),
            stasis_validate: Some(stasis_validator()),
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    let _ = app.update(Message::StasisBool(StasisField::MonitorGames, false));
    let _ = app.update(Message::StasisText(
        StasisField::DebounceSeconds,
        "15".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Stasis));

    let config = StasisConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let defaults = &config.values().default;
    assert_eq!(defaults.monitor_games, Some(false));
    assert_eq!(defaults.debounce_seconds, Some(15));
}

#[test]
fn stasis_lists_actions_and_chassis_reach_the_file() {
    let path = temp_config(
        "stasis-lists-actions",
        b"default:\n  # keep comment\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\n\n  custom-block:\n    value 1\n  end\nend\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: Some(path.clone()),
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: Some(PathBuf::from("/bin/stasis")),
            stasis_validate: Some(stasis_validator()),
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    let _ = app.update(Message::StasisListAdd(StasisListKind::GameBlacklist));
    let _ = app.update(Message::StasisListText(
        StasisListKind::GameBlacklist,
        0,
        "chess".to_owned(),
    ));
    let _ = app.update(Message::StasisListAdd(StasisListKind::GameBlacklist));
    let _ = app.update(Message::StasisListText(
        StasisListKind::GameBlacklist,
        1,
        "r\"steam.*\"".to_owned(),
    ));
    let _ = app.update(Message::StasisListDelete(StasisListKind::GameBlacklist, 1));
    let _ = app.update(Message::StasisListAdd(StasisListKind::InhibitApps));
    let _ = app.update(Message::StasisListText(
        StasisListKind::InhibitApps,
        0,
        "mpv".to_owned(),
    ));
    let _ = app.update(Message::StasisActionAdd(StasisActionScope::Default));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Name,
        "early_dpms".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Timeout,
        "120".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Command,
        "hyprctl dispatch dpms off".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::ResumeCommand,
        "hyprctl dispatch dpms on".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        0,
        StasisActionField::Command,
        "notify-send hi".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        0,
        StasisActionField::NotificationIcon,
        "dialog-warning".to_owned(),
    ));
    let _ = app.update(Message::StasisActionAdd(StasisActionScope::Ac));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Ac,
        0,
        StasisActionField::Name,
        "suspend".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Ac,
        0,
        StasisActionField::Timeout,
        "300".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Ac,
        0,
        StasisActionField::Command,
        "systemctl suspend".to_owned(),
    ));
    let _ = app.update(Message::StasisActionAdd(StasisActionScope::Battery));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Battery,
        0,
        StasisActionField::Name,
        "dpms".to_owned(),
    ));
    let _ = app.update(Message::StasisActionAdd(StasisActionScope::Battery));
    let _ = app.update(Message::StasisActionDelete(StasisActionScope::Battery, 1));
    let _ = app.update(Message::StasisText(
        StasisField::PrepareSleepCommand,
        "hyprlock".to_owned(),
    ));
    let _ = app.update(Message::StasisText(
        StasisField::NotificationIcon,
        "dialog-warning".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Stasis));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("# keep comment"));
    assert!(rendered.contains("custom-block:"));
    let config = StasisConfig::parse(rendered).unwrap();
    let defaults = &config.values().default;
    assert_eq!(
        defaults.game_blacklist,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("chess".to_owned())
        ])
    );
    assert_eq!(
        defaults.inhibit_apps,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("mpv".to_owned())
        ])
    );
    assert_eq!(defaults.actions.len(), 2);
    assert_eq!(
        defaults.actions[0].command.as_deref(),
        Some("notify-send hi")
    );
    assert_eq!(
        defaults.actions[0].notification_icon.as_deref(),
        Some("dialog-warning")
    );
    assert_eq!(defaults.actions[1].name, "early_dpms");
    assert_eq!(defaults.actions[1].timeout, Some(120));
    assert_eq!(
        defaults.actions[1].resume_command.as_deref(),
        Some("hyprctl dispatch dpms on")
    );
    assert_eq!(defaults.ac.as_ref().unwrap()[0].name, "suspend");
    assert_eq!(defaults.battery.as_ref().unwrap().len(), 1);
    assert_eq!(defaults.battery.as_ref().unwrap()[0].name, "dpms");
    assert_eq!(defaults.prepare_sleep_command.as_deref(), Some("hyprlock"));
    assert_eq!(
        defaults.notification_icon.as_deref(),
        Some("dialog-warning")
    );
}

#[test]
fn stasis_profile_editor_updates_fields_lists_actions_and_preserves_comments() {
    let path = temp_config(
        "stasis-profile-editor",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  # profile comment\n  mode \"overlay\"\n  unknown_profile_key \"keep me\"\n  monitor_games true\n  debounce_seconds 5\n\n  mystery_profile:\n    alpha 1\n  end\n\n  suspend:\n    timeout 600\n    command \"systemctl suspend\"\n  end\nend\n\nwork:\n  mode \"fresh\"\n  monitor_games false\nend\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: Some(path.clone()),
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: Some(PathBuf::from("/bin/stasis")),
            stasis_validate: Some(stasis_validator()),
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileMode("fresh".to_owned()));
    let _ = app.update(Message::StasisProfileBool(StasisField::MonitorGames, false));
    let _ = app.update(Message::StasisProfileBool(
        StasisField::LowPowerWhenIdle,
        true,
    ));
    let _ = app.update(Message::StasisProfileText(
        StasisField::DebounceSeconds,
        "12".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileText(
        StasisField::PreSuspendCommand,
        "loginctl lock-session".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileText(
        StasisField::PrepareSleepCommand,
        "hyprlock".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileText(
        StasisField::NotificationIcon,
        "dialog-warning".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileListAdd(StasisListKind::GameBlacklist));
    let _ = app.update(Message::StasisProfileListText(
        StasisListKind::GameBlacklist,
        0,
        "r\"steam.*\"".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileListAdd(StasisListKind::InhibitApps));
    let _ = app.update(Message::StasisProfileListText(
        StasisListKind::InhibitApps,
        0,
        "mpv".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Default,
        0,
        StasisActionField::Timeout,
        "900".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionAdd(StasisActionScope::Default));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Name,
        "early_dpms".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Timeout,
        "120".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Command,
        "hyprctl dispatch dpms off".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionAdd(StasisActionScope::Ac));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Ac,
        0,
        StasisActionField::Name,
        "lock_screen".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Ac,
        0,
        StasisActionField::Timeout,
        "30".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionAdd(StasisActionScope::Battery));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Battery,
        0,
        StasisActionField::Name,
        "dpms".to_owned(),
    ));
    let _ = app.update(Message::StasisProfileActionText(
        StasisActionScope::Battery,
        0,
        StasisActionField::Command,
        "hyprctl dispatch dpms off".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Stasis));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("# profile comment"));
    assert!(rendered.contains("unknown_profile_key \"keep me\""));
    assert!(rendered.contains("mystery_profile:"));
    assert!(rendered.contains("alpha 1"));
    let config = StasisConfig::parse(&rendered).unwrap();
    let gaming = config
        .values()
        .profiles
        .get("gaming")
        .expect("gaming profile");
    assert_eq!(gaming.mode.as_deref(), Some("fresh"));
    assert_eq!(gaming.values.monitor_games, Some(false));
    assert_eq!(gaming.values.low_power_when_idle, Some(true));
    assert_eq!(gaming.values.debounce_seconds, Some(12));
    assert_eq!(
        gaming.values.pre_suspend_command.as_deref(),
        Some("loginctl lock-session")
    );
    assert_eq!(
        gaming.values.prepare_sleep_command.as_deref(),
        Some("hyprlock")
    );
    assert_eq!(
        gaming.values.notification_icon.as_deref(),
        Some("dialog-warning")
    );
    assert_eq!(
        gaming.values.game_blacklist,
        Some(vec![desktop_settings_model::stasis::StasisPattern::Regex(
            "steam.*".to_owned()
        )])
    );
    assert_eq!(
        gaming.values.inhibit_apps,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("mpv".to_owned())
        ])
    );
    assert_eq!(gaming.values.actions.len(), 2);
    assert_eq!(gaming.values.actions[0].name, "suspend");
    assert_eq!(gaming.values.actions[0].timeout, Some(900));
    assert_eq!(gaming.values.actions[1].name, "early_dpms");
    assert_eq!(gaming.values.actions[1].timeout, Some(120));
    let ac = gaming.values.ac.as_ref().expect("profile ac");
    assert_eq!(ac[0].name, "lock_screen");
    assert_eq!(ac[0].timeout, Some(30));
    let battery = gaming.values.battery.as_ref().expect("profile battery");
    assert_eq!(battery[0].name, "dpms");
    assert_eq!(
        battery[0].command.as_deref(),
        Some("hyprctl dispatch dpms off")
    );
    let work = config.values().profiles.get("work").expect("work profile");
    assert_eq!(work.mode.as_deref(), Some("fresh"));
    assert_eq!(work.values.monitor_games, Some(false));
}

#[test]
fn stasis_profile_table_adds_renames_and_deletes() {
    let path = temp_config(
        "stasis-profile-table",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  # keep gaming\n  mode \"overlay\"\n  monitor_games true\nend\n\nwork:\n  # work comment\n  mode \"fresh\"\n  debounce_seconds 30\nend\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: Some(path.clone()),
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: Some(PathBuf::from("/bin/stasis")),
            stasis_validate: Some(stasis_validator()),
            raffi: None,
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    let _ = app.update(Message::StasisProfileAdd);
    let _ = app.update(Message::StasisProfileName("travel".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    let _ = app.update(Message::StasisProfileMode("fresh".to_owned()));
    let _ = app.update(Message::StasisProfileBool(StasisField::MonitorMedia, false));
    let _ = app.update(Message::StasisProfileListAdd(
        StasisListKind::MediaBlacklist,
    ));
    let _ = app.update(Message::StasisProfileListText(
        StasisListKind::MediaBlacklist,
        0,
        "vlc".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Stasis));

    let config = StasisConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let travel = config
        .values()
        .profiles
        .get("travel")
        .expect("travel profile");
    assert_eq!(travel.mode.as_deref(), Some("fresh"));
    assert_eq!(travel.values.monitor_media, Some(false));
    assert_eq!(
        travel.values.media_blacklist,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("vlc".to_owned())
        ])
    );
    assert!(config.values().profiles.contains_key("gaming"));
    assert!(config.values().profiles.contains_key("work"));

    let _ = app.update(Message::StasisProfileSelect("travel".to_owned()));
    let _ = app.update(Message::StasisProfileName("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("duplicate profile name"))
    );
    let _ = app.update(Message::StasisProfileName("desk".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(app.form_error(Component::Stasis).is_none());
    let _ = app.update(Message::StasisProfileSelect("work".to_owned()));
    let _ = app.update(Message::StasisProfileDelete("work".to_owned()));
    let _ = app.update(Message::Apply(Component::Stasis));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("# keep gaming"));
    assert!(!rendered.contains("# work comment"));
    let config = StasisConfig::parse(rendered).unwrap();
    assert!(!config.values().profiles.contains_key("work"));
    assert!(config.values().profiles.contains_key("gaming"));
    assert!(config.values().profiles.contains_key("desk"));
    assert!(!config.values().profiles.contains_key("travel"));
}

#[test]
fn raffi_fields_reach_the_file() {
    let path = temp_config(
        "raffi",
        b"version: 1\n\ngeneral:\n  font_size: 20\n  show_preview: true\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            awww: None,
            awww_session: None,
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiText(RaffiField::FontSize, "24".to_owned()));
    let _ = app.update(Message::RaffiChoice(RaffiField::Theme, "light".to_owned()));
    let _ = app.update(Message::RaffiBool(RaffiField::ShowPreview, false));
    let _ = app.update(Message::Apply(Component::Raffi));

    let config = RaffiConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let general = &config.values().general;
    assert_eq!(general.font_size, Some(24));
    assert_eq!(general.theme.as_deref(), Some("light"));
    assert_eq!(general.show_preview, Some(false));
}

#[test]
fn awww_selection_updates_the_niri_startup_entry() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let niri = temp_config(
        "awww-niri",
        b"spawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let image = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-image")
        .join("wallpaper.png");
    std::fs::create_dir_all(image.parent().unwrap()).unwrap();
    std::fs::write(&image, b"png").unwrap();
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(niri.clone()),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/awww")),
            awww_session: None,
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    let _ = app.update(Message::AwwwApply);

    let rendered = std::fs::read_to_string(&niri).unwrap();
    let canonical = std::fs::canonicalize(&image).unwrap();
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("awww-daemon"));
}

#[test]
fn awww_requires_niri_and_removes_startup_entries() {
    let niri = temp_config(
        "awww-remove",
        b"spawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\nspawn-at-startup \"foot\"\n",
    );
    let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(niri.clone()),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: Some(fake.join("niri")),
            greetd: None,
            regreet: None,
            veila: None,
            veila_validate: None,
            stasis: None,
            stasis_validate: None,
            raffi: None,
            awww: Some(fake.join("awww")),
            awww_session: None,
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));
    assert_eq!(app.section(), Section::Awww);
    let _ = app.update(Message::AwwwRemove);

    let rendered = std::fs::read_to_string(&niri).unwrap();
    assert!(!rendered.contains("awww"), "{rendered}");
    assert!(rendered.contains("foot"));
}

#[test]
fn awww_without_niri_is_hidden() {
    let mut app = App::for_test(
        args(),
        Detection {
            awww: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));

    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn awww_session_section_is_default_and_legacy_is_opt_in_only() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fake_bin = workspace.join("tests/desktop-settings-cli/fixtures/fake-bin");
    let detection = detect_with_legacy(fake_bin.as_os_str(), false);
    assert!(detection.is_available(Component::AwwwSession));
    assert!(!detection.is_available(Component::Awww));

    let mut app = App::for_test(args(), detection.clone());
    let _ = app.update(Message::SelectComponent(Component::Awww));
    assert_eq!(app.section(), Section::Overview);
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    assert_eq!(app.section(), Section::AwwwSession);
    app.render_content_for_test();

    let opted_in = detect_with_legacy(fake_bin.as_os_str(), true);
    let mut app = App::for_test(args(), opted_in);
    let _ = app.update(Message::SelectComponent(Component::Awww));
    assert_eq!(app.section(), Section::Awww);
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    assert_eq!(app.section(), Section::AwwwSession);
}

#[cfg(unix)]
#[test]
fn awww_session_set_wallpaper_confirms_runs_worker_and_creates_marker() {
    let root = temp_root("awww-session-apply");
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("create home");
    let niri = root.join("config.kdl");
    let niri_source = b"spawn-at-startup \"awww\" \"img\" \"/niri-untouched.jpg\"\n";
    std::fs::write(&niri, niri_source).expect("write niri sentinel");
    let image = test_image("awww-session-apply");
    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    let (awww, marker) = fake_awww("awww-session-apply");
    let mut test_args = args();
    test_args.niri_config = Some(niri.clone());
    let mut app = App::for_test_deferred(
        test_args,
        Detection {
            awww_session: Some(awww),
            ..Detection::default()
        },
    );
    app.set_home_for_test(home.clone());
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    assert_eq!(app.section(), Section::AwwwSession);
    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(app.has_pending_awww_session());
    assert!(!marker.exists(), "awww must wait for confirmation");

    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    assert!(!marker.exists());
    let _ = app.update(Message::Confirm(confirm));
    assert!(!app.has_pending_awww_session());
    assert_eq!(
        app.pending_phase(Component::AwwwSession),
        Some(PendingPhase::Runtime)
    );
    assert!(app.has_pending_work());
    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(
        app.pending_phase(Component::AwwwSession).is_some(),
        "duplicate apply must be ignored while pending"
    );
    assert!(app.run_next_operation());
    assert_eq!(app.pending_phase(Component::AwwwSession), None);
    assert!(!app.has_pending_work());

    let logged = std::fs::read_to_string(&marker).expect("read awww log");
    let expected = format!("img --resize crop -- {}", canonical.display());
    assert!(logged.contains(&expected), "{logged}");
    let seed = home.join(".config/wayle/.wallpaper-seeded");
    assert!(seed.is_file(), "seed guard marker missing");
    assert_eq!(std::fs::read(&seed).expect("read seed marker"), b"");
    assert!(app.awww_session_error().is_none());
    assert!(app.awww_session_notice().is_some());
    assert_eq!(
        std::fs::read(&niri).expect("read niri sentinel"),
        niri_source
    );
}

#[cfg(unix)]
#[test]
fn awww_session_invalid_path_and_runtime_error_paths() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("awww-session-errors");
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("create home");
    let image = test_image("awww-session-errors");
    let failing = root.join("awww");
    std::fs::write(
        &failing,
        b"#!/bin/sh\necho 'awww failed hard' >&2\nexit 1\n",
    )
    .expect("write failing awww");
    std::fs::set_permissions(&failing, std::fs::Permissions::from_mode(0o755))
        .expect("chmod failing awww");
    let mut app = App::for_test_deferred(
        args(),
        Detection {
            awww_session: Some(failing),
            ..Detection::default()
        },
    );
    app.set_home_for_test(home.clone());
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));

    let _ = app.update(Message::AwwwSessionApply);
    assert!(
        app.awww_session_error()
            .is_some_and(|error| error.contains("Select an existing image")),
        "{:?}",
        app.awww_session_error()
    );

    let missing = root.join("missing.png");
    let _ = app.update(Message::AwwwSessionPath(missing.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(
        app.awww_session_error()
            .is_some_and(|error| error.contains("cannot resolve image")),
        "{:?}",
        app.awww_session_error()
    );
    assert!(!app.has_pending_awww_session());

    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(app.has_pending_awww_session());
    assert!(app.awww_session_error().is_none());
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        app.pending_phase(Component::AwwwSession),
        Some(PendingPhase::Runtime)
    );
    assert!(app.run_next_operation());
    assert_eq!(app.pending_phase(Component::AwwwSession), None);
    assert!(
        app.awww_session_error()
            .is_some_and(|error| error.contains("awww failed hard")),
        "{:?}",
        app.awww_session_error()
    );
    assert!(app.awww_session_notice().is_none());
    assert!(
        !home.join(".config/wayle/.wallpaper-seeded").exists(),
        "marker must not be created when awww fails"
    );

    let mut missing_bin_app = App::for_test_deferred(args(), Detection::default());
    let _ = missing_bin_app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = missing_bin_app.update(Message::AwwwSessionApply);
    assert!(
        missing_bin_app
            .awww_session_error()
            .is_some_and(|error| error.contains("not found on PATH")),
        "{:?}",
        missing_bin_app.awww_session_error()
    );
}

#[test]
fn awww_session_cancelled_confirmation_clears_pending_request() {
    let mut app = App::for_test(
        args(),
        Detection {
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    let image = test_image("awww-session-cancel");
    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(app.has_pending_awww_session());
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::Cancel(confirm));
    assert!(!app.has_pending_awww_session());
}

#[test]
#[cfg(unix)]
fn awww_session_picker_resets_directory_entries_and_error() {
    let root = temp_root("awww-session-picker-reset");
    let home = root.join("home");
    let one = root.join("one");
    let two = root.join("two");
    std::fs::create_dir_all(&home).expect("create home");
    std::fs::create_dir_all(&one).expect("create one");
    std::fs::create_dir_all(&two).expect("create two");
    let image_one = one.join("pick.png");
    let image_two = two.join("other.png");
    std::fs::write(&image_one, b"png").expect("write image one");
    std::fs::write(&image_two, b"png").expect("write image two");
    let mut app = App::for_test(
        args(),
        Detection {
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    app.set_home_for_test(home.clone());
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(
        app.awww_session_error()
            .is_some_and(|error| error.contains("Select an existing image")),
        "{:?}",
        app.awww_session_error()
    );

    let _ = app.update(Message::AwwwSessionPath(image_one.display().to_string()));
    let _ = app.update(Message::AwwwSessionBrowse);
    assert!(app.awww_session_error().is_none());
    assert_eq!(
        app.awww_picker_dir_for_test(),
        std::fs::canonicalize(&one).expect("canonical one")
    );
    assert!(
        app.awww_picker_entries_for_test()
            .iter()
            .any(|entry| entry == &std::fs::canonicalize(&image_one).expect("canonical image")),
        "{:?}",
        app.awww_picker_entries_for_test()
    );

    let _ = app.update(Message::AwwwSessionPath(image_two.display().to_string()));
    let _ = app.update(Message::AwwwSessionBrowse);
    assert_eq!(
        app.awww_picker_dir_for_test(),
        std::fs::canonicalize(&two).expect("canonical two")
    );
    let entries = app.awww_picker_entries_for_test();
    assert!(
        entries.contains(&std::fs::canonicalize(&image_two).expect("canonical image two")),
        "{entries:?}"
    );
    assert!(
        !entries.contains(&std::fs::canonicalize(&image_one).expect("canonical image one")),
        "{entries:?}"
    );

    let _ = app.update(Message::AwwwSessionPath(String::new()));
    let _ = app.update(Message::AwwwSessionBrowse);
    assert_eq!(
        app.awww_picker_dir_for_test(),
        std::fs::canonicalize(&home).expect("canonical home")
    );
}

#[test]
#[cfg(unix)]
fn awww_session_marker_failure_surfaces_error() {
    use std::os::unix::fs::symlink;

    let root = temp_root("awww-session-marker-error");
    let home = root.join("home");
    std::fs::create_dir_all(home.join(".config")).expect("create config dir");
    let outside = root.join("outside");
    std::fs::create_dir_all(&outside).expect("create outside dir");
    symlink(&outside, home.join(".config/wayle")).expect("create wayle symlink");
    let image = test_image("awww-session-marker-error");
    let (awww, _log) = fake_awww("awww-session-marker-error");
    let mut app = App::for_test_deferred(
        args(),
        Detection {
            awww_session: Some(awww),
            ..Detection::default()
        },
    );
    app.set_home_for_test(home.clone());
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.run_next_operation());
    assert!(
        app.awww_session_error().is_some_and(|error| {
            error.contains("marker could not be created") && error.contains("symlinked")
        }),
        "{:?}",
        app.awww_session_error()
    );
    assert!(app.awww_session_notice().is_none());
    assert!(
        !outside.join(".wallpaper-seeded").exists(),
        "marker escaped home"
    );
}

#[test]
#[cfg(unix)]
fn awww_session_picker_updates_only_session_path() {
    let root = temp_root("awww-session-picker");
    let image = root.join("pick.png");
    std::fs::write(&image, b"png").expect("write pick image");
    let mut app = App::for_test(
        args(),
        Detection {
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    let _ = app.update(Message::AwwwSessionBrowse);
    let picker = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(picker, WindowKind::AwwwPicker));
    let _ = app.update(Message::AwwwPick(image.clone()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(app.has_pending_awww_session());
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::Cancel(confirm));
}

#[test]
fn applications_tab_requires_niri() {
    let mut app = App::for_test(args(), Detection::default());
    let _ = app.update(Message::OpenApps);
    assert_eq!(app.section(), Section::Overview);

    let mut app = App::for_test(
        args(),
        Detection {
            niri: Some(PathBuf::from("/bin/niri")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::OpenApps);
    assert_eq!(app.section(), Section::Apps);
}

#[test]
fn applications_role_and_type_writes_reach_the_file() {
    let mimeapps = temp_config("apps-write", b"");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: Some(mimeapps.clone()),
            lang: None,
            settings_config: None,
        },
        Detection {
            niri: Some(PathBuf::from("/bin/niri")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::OpenApps);
    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));

    let rendered = std::fs::read_to_string(&mimeapps).unwrap();
    assert!(rendered.contains("text/html=firefox.desktop"), "{rendered}");

    let _ = app.update(Message::AppsSetType(
        "application/pdf".to_owned(),
        "zathura.desktop".to_owned(),
    ));
    let rendered = std::fs::read_to_string(&mimeapps).unwrap();
    assert!(rendered.contains("application/pdf=zathura.desktop"));

    let _ = app.update(Message::AppsResetRole(0));
    let rendered = std::fs::read_to_string(&mimeapps).unwrap();
    assert!(!rendered.contains("text/html"));
    assert!(rendered.contains("application/pdf=zathura.desktop"));
}

#[test]
fn applications_write_rejects_an_oversized_mimeapps_file() {
    let mimeapps = temp_config("apps-oversized", b"");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&mimeapps)
        .unwrap();
    file.set_len(desktop_settings_core::fs::guard::MAX_CONFIG_BYTES + 1)
        .unwrap();
    drop(file);
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: Some(mimeapps.clone()),
            lang: None,
            settings_config: None,
        },
        Detection {
            niri: Some(PathBuf::from("/bin/niri")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::OpenApps);
    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));

    let error = app.apps_error().expect("oversized mimeapps error");
    assert!(error.contains("larger than 1 MiB"), "{error}");
    assert_eq!(
        std::fs::metadata(&mimeapps).unwrap().len(),
        desktop_settings_core::fs::guard::MAX_CONFIG_BYTES + 1
    );
}

#[test]
fn advanced_pages_cover_every_row() {
    assert_eq!(page_bounds(0, 0, 50), (0, 0, 0));
    assert_eq!(page_bounds(120, 0, 50), (0, 50, 3));
    assert_eq!(page_bounds(120, 2, 50), (100, 120, 3));
    assert_eq!(page_bounds(120, 9, 50), (100, 120, 3));
}

#[test]
fn apps_view_cache_reuses_until_reload_refresh_or_write() {
    let root = temp_root("apps-cache");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(
        &mimeapps,
        b"[Default Applications]\ntext/html=firefox.desktop\napplication/pdf=zathura.desktop\n",
    )
    .expect("write mimeapps");
    write_desktop(
        &root,
        "firefox.desktop",
        "Firefox",
        "text/html;application/pdf;",
    );
    write_desktop(&root, "zathura.desktop", "Zathura", "application/pdf;");
    let mut app = apps_app(&root, apps_detection());
    let _ = app.update(Message::OpenApps);

    assert_eq!(app.section(), Section::Apps);
    assert_eq!(app.apps_cache_loads(), 1);
    let snapshot = app.apps_view_snapshot().expect("apps snapshot");
    assert_eq!(snapshot.role_current[0].as_deref(), Some("firefox.desktop"));
    assert_eq!(snapshot.role_options[0], vec!["firefox.desktop"]);
    assert_eq!(snapshot.filtered_mimes, ["application/pdf", "text/html"]);
    assert_eq!(
        snapshot.page_current,
        [
            Some("zathura.desktop".to_owned()),
            Some("firefox.desktop".to_owned())
        ]
    );
    app.render_content_for_test();

    std::fs::write(
        &mimeapps,
        b"[Default Applications]\ntext/html=zathura.desktop\napplication/pdf=firefox.desktop\nx-scheme-handler/http=zathura.desktop\n",
    )
    .expect("write external mimeapps");
    write_desktop(
        &root,
        "firefox.desktop",
        "Firefox",
        "text/html;application/pdf;audio/mpeg;",
    );
    write_desktop(&root, "music.desktop", "Music", "audio/mpeg;");

    let _ = app.update(Message::AppsSearch("TEXT".to_owned()));
    let snapshot = app.apps_view_snapshot().expect("search snapshot");
    assert_eq!(snapshot.filtered_mimes, ["text/html"]);
    assert_eq!(snapshot.page_current, [Some("firefox.desktop".to_owned())]);
    assert_eq!(snapshot.page_options, [vec!["firefox.desktop".to_owned()]]);
    assert_eq!(app.apps_cache_loads(), 1, "search must reuse the cache");
    let _ = app.update(Message::AppsSearch("audio".to_owned()));
    assert!(app.apps_view_snapshot().unwrap().filtered_mimes.is_empty());
    assert_eq!(app.apps_cache_loads(), 1);
    app.render_content_for_test();

    let _ = app.update(Message::AppsSearch(String::new()));
    let _ = app.update(Message::Reload(Component::Niri));
    assert_eq!(app.apps_cache_loads(), 1);
    assert_eq!(app.apps_index_builds(), 1);
    app.set_detection(apps_detection());
    assert_eq!(app.apps_cache_loads(), 1);
    assert_eq!(app.apps_index_builds(), 1);
    let snapshot = app
        .apps_view_snapshot()
        .expect("unrelated updates keep cache");
    assert_eq!(snapshot.role_current[0].as_deref(), Some("firefox.desktop"));
    assert_eq!(snapshot.filtered_mimes, ["application/pdf", "text/html"]);

    let _ = app.update(Message::OpenApps);
    assert_eq!(app.apps_cache_loads(), 2);
    assert_eq!(app.apps_index_builds(), 2);
    let snapshot = app.apps_view_snapshot().expect("reloaded snapshot");
    assert_eq!(snapshot.role_current[0].as_deref(), Some("zathura.desktop"));
    assert_eq!(
        snapshot.filtered_mimes,
        ["application/pdf", "text/html", "x-scheme-handler/http"]
    );

    let _ = app.update(Message::AppsSearch("AUDIO".to_owned()));
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["audio/mpeg"]
    );
    std::fs::write(
        &mimeapps,
        b"[Default Applications]\napplication/pdf=firefox.desktop\n",
    )
    .expect("write refreshed mimeapps");
    app.set_detection(apps_detection());
    assert_eq!(app.apps_cache_loads(), 2);
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["audio/mpeg"]
    );

    let _ = app.update(Message::AppsSearch(String::new()));
    let _ = app.update(Message::OpenApps);
    assert_eq!(app.apps_cache_loads(), 3);
    assert_eq!(app.apps_index_builds(), 3);
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["application/pdf"]
    );
    std::fs::write(
        &mimeapps,
        b"[Default Applications]\napplication/pdf=zathura.desktop\n",
    )
    .expect("write before app apply");
    let _ = app.update(Message::AppsSetType(
        "application/pdf".to_owned(),
        "firefox.desktop".to_owned(),
    ));
    assert!(app.apps_error().is_none(), "{:?}", app.apps_error());
    assert_eq!(app.apps_cache_loads(), 4);
    assert_eq!(app.apps_index_builds(), 3, "write must reuse desktop index");
    assert_eq!(app.apps_mime_refreshes(), 1);
    let snapshot = app.apps_view_snapshot().expect("written snapshot");
    assert_eq!(snapshot.filtered_mimes, ["application/pdf"]);
    assert_eq!(snapshot.page_current, [Some("firefox.desktop".to_owned())]);
    let rendered = std::fs::read_to_string(&mimeapps).expect("read mimeapps");
    assert!(
        rendered.contains("application/pdf=firefox.desktop"),
        "{rendered}"
    );
}

#[test]
fn apps_cache_paginates_and_filters_cached_mime_rows() {
    let root = temp_root("apps-pages");
    let mimeapps = root.join("mimeapps.list");
    let mut source = String::from("[Default Applications]\n");
    for index in 0..55 {
        source.push_str(&format!("application/x-{index}=firefox.desktop\n"));
    }
    std::fs::write(&mimeapps, source).expect("write mimeapps");
    write_desktop(&root, "firefox.desktop", "Firefox", "application/x-0;");
    let mut app = apps_app(&root, apps_detection());
    let _ = app.update(Message::OpenApps);

    let mut expected: Vec<String> = (0..55)
        .map(|index| format!("application/x-{index}"))
        .collect();
    expected.sort();
    let snapshot = app.apps_view_snapshot().expect("first page");
    assert_eq!(snapshot.pages, 2);
    assert_eq!(snapshot.page, 0);
    assert_eq!(snapshot.filtered_mimes, expected);
    assert_eq!(snapshot.page_mimes, expected[..50]);
    let _ = app.update(Message::AppsNextPage);
    let snapshot = app.apps_view_snapshot().expect("second page");
    assert_eq!(snapshot.page, 1);
    assert_eq!(snapshot.page_mimes, expected[50..]);
    let _ = app.update(Message::AppsSearch("X-1".to_owned()));
    let snapshot = app.apps_view_snapshot().expect("filtered page");
    assert_eq!(snapshot.page, 0);
    assert_eq!(snapshot.filtered_mimes.len(), 11);
    assert_eq!(snapshot.page_mimes[0], "application/x-1");
    assert_eq!(snapshot.page_mimes[10], "application/x-19");
    assert_eq!(app.apps_cache_loads(), 1);
}

#[test]
fn raffi_addon_toggle_reaches_the_file() {
    let path = temp_config(
        "raffi-addons",
        b"version: 1\ngeneral:\n  theme: dark\naddons:\n  clipboard:\n    enabled: true\n    max_items: 20\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiAddon("clipboard".to_owned(), false));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("enabled: false"), "{rendered}");
    assert!(rendered.contains("max_items: 20"));
}

#[test]
fn raffi_new_general_fields_reach_the_file() {
    let path = temp_config("raffi-general", b"general:\n  theme: dark\n");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiChoice(
        RaffiField::UiType,
        "fuzzel".to_owned(),
    ));
    let _ = app.update(Message::RaffiBool(RaffiField::Blur, false));
    let _ = app.update(Message::Apply(Component::Raffi));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("ui_type: fuzzel"), "{rendered}");
    assert!(rendered.contains("blur: false"), "{rendered}");
}

#[test]
fn raffi_nested_general_fields_reach_the_file() {
    let path = temp_config(
        "raffi-nested",
        b"general:\n  theme: dark\n  theme_colors:\n    accent: \"#111111\"\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiText(
        RaffiField::ThemeColor(2),
        "#ff0000".to_owned(),
    ));
    let _ = app.update(Message::RaffiText(
        RaffiField::PreviewFontSize,
        "16".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Raffi));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("accent: \"#ff0000\""), "{rendered}");
    assert!(rendered.contains("font_size: 16"), "{rendered}");
}

#[test]
fn raffi_list_fields_reach_the_file() {
    let path = temp_config("raffi-lists", b"general:\n  theme: dark\n");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiText(
        RaffiField::MainViewEntries,
        "launchers, windows".to_owned(),
    ));
    let _ = app.update(Message::RaffiText(
        RaffiField::Fallbacks,
        "addons.terminal".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Raffi));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(
        rendered.contains("entries: [launchers, windows]"),
        "{rendered}"
    );
    assert!(
        rendered.contains("fallbacks: [addons.terminal]"),
        "{rendered}"
    );
}

#[test]
fn raffi_web_search_edits_reach_the_file() {
    let path = temp_config(
        "raffi-web-gui",
        b"general:\n  theme: dark\naddons:\n  web_searches:\n    - name: \"GitHub\"\n      keyword: \"gh\"\n      url: \"https://github.com/search?q={query}\"\n",
    );
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: None,
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiWebAdd);
    let _ = app.update(Message::RaffiWebText(
        1,
        WebSearchField::Name,
        "DDG".to_owned(),
    ));
    let _ = app.update(Message::RaffiWebText(
        1,
        WebSearchField::Keyword,
        "ddg".to_owned(),
    ));
    let _ = app.update(Message::RaffiWebText(
        1,
        WebSearchField::Url,
        "https://duckduckgo.com/?q={query}".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Raffi));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("DDG"), "{rendered}");
    assert!(rendered.contains("keyword: ddg"), "{rendered}");
}

#[test]
fn niri_validation_and_apply_resolve_sibling_and_nested_includes() {
    let path = temp_niri(
        "niri-include-gui",
        b"include \"extra.kdl\"\ninclude \"nested/outer.kdl\"\nlayout {\n    gaps 8\n}\n",
    );
    let directory = path.parent().expect("config parent");
    std::fs::create_dir_all(directory.join("nested")).expect("create nested dir");
    std::fs::write(directory.join("extra.kdl"), b"prefer-no-csd\n").expect("write include");
    std::fs::write(
        directory.join("nested/outer.kdl"),
        b"include \"inner.kdl\"\n",
    )
    .expect("write nested include");
    std::fs::write(
        directory.join("nested/inner.kdl"),
        b"environment {\n    FERALOS_TEST \"ok\"\n}\n",
    )
    .expect("write inner include");
    let original = std::fs::read(&path).expect("read original");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::ValidateCurrent);
    let state = app.validation().expect("validation state");
    assert_eq!(state.component, Component::Niri);
    assert!(
        state.result.as_ref().is_ok_and(|report| report.is_valid()),
        "{:?}",
        state.result
    );
    assert_eq!(std::fs::read(&path).expect("read config"), original);

    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied config");
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(rendered.contains("include \"extra.kdl\""), "{rendered}");
    assert_eq!(
        std::fs::read(directory.join("extra.kdl")).expect("read include"),
        b"prefer-no-csd\n"
    );
}

#[test]
fn niri_validation_rejects_invalid_included_content_and_blocks_apply() {
    let path = temp_niri(
        "niri-include-invalid-gui",
        b"include \"extra.kdl\"\nlayout {\n    gaps 8\n}\n",
    );
    std::fs::write(
        path.parent().expect("config parent").join("extra.kdl"),
        b"draw-behind-window\n",
    )
    .expect("write invalid include");
    let original = std::fs::read(&path).expect("read original");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::ValidateCurrent);
    let state = app.validation().expect("validation state");
    assert!(
        state.result.as_ref().is_ok_and(|report| !report.is_valid()),
        "{:?}",
        state.result
    );
    assert_eq!(std::fs::read(&path).expect("read config"), original);

    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(std::fs::read(&path).expect("read config"), original);
    assert!(
        app.validation()
            .is_some_and(|state| state.result.as_ref().is_ok_and(|report| !report.is_valid())),
        "apply must still surface the included-file validation error"
    );
}

#[test]
fn niri_workspace_edits_reach_the_file() {
    let path = temp_config("niri-workspace-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(path.clone()),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            niri: Some(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
            ),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriWorkspaceAdd);
    let _ = app.update(Message::NiriWorkspaceText(
        0,
        NiriWorkspaceField::Name,
        "web".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("workspace \"web\""), "{rendered}");
}

#[test]
fn niri_window_rule_edits_reach_the_file() {
    let path = temp_config("niri-rule-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(path.clone()),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            niri: Some(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
            ),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriWindowRuleAdd);
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::AppId,
        "firefox".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleBool(
        0,
        NiriWindowRuleField::OpenFloating,
        true,
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("window-rule"), "{rendered}");
    assert!(rendered.contains("app-id=\"firefox\""), "{rendered}");
    assert!(rendered.contains("open-floating"), "{rendered}");
}

#[test]
fn niri_layer_rule_edits_reach_the_file() {
    let path = temp_config("niri-layer-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(path.clone()),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            niri: Some(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
            ),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriLayerRuleAdd);
    let _ = app.update(Message::NiriLayerRuleText(
        0,
        NiriLayerRuleField::Namespace,
        "notifications".to_owned(),
    ));
    let _ = app.update(Message::NiriLayerRuleText(
        0,
        NiriLayerRuleField::Opacity,
        "0.8".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("layer-rule"), "{rendered}");
    assert!(
        rendered.contains("namespace=\"notifications\""),
        "{rendered}"
    );
}

#[test]
fn niri_rule_new_fields_excludes_and_shadow_offsets_reach_the_file() {
    let path = temp_niri("niri-rule-extras-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriWindowRuleAdd);
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::AppId,
        "firefox".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleExcludeAdd(0));
    let _ = app.update(Message::NiriWindowRuleExcludeText(
        0,
        0,
        NiriRuleMatchField::Title,
        "~".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleExcludeBool(
        0,
        0,
        NiriRuleMatchField::IsFloating,
        true,
    ));
    for (field, value) in [
        (NiriWindowRuleField::BorderWidth, "2"),
        (NiriWindowRuleField::BorderActiveColor, "#aa0000"),
        (NiriWindowRuleField::BorderInactiveColor, "#00aa00"),
        (NiriWindowRuleField::BorderUrgentColor, "#0000aa"),
        (NiriWindowRuleField::FocusRingWidth, "3"),
        (NiriWindowRuleField::FocusRingActiveColor, "#bb0000"),
        (NiriWindowRuleField::FocusRingInactiveColor, "#00bb00"),
        (NiriWindowRuleField::FocusRingUrgentColor, "#0000bb"),
        (NiriWindowRuleField::TabIndicatorActiveColor, "#ff0000"),
        (NiriWindowRuleField::TabIndicatorInactiveColor, "#00ff00"),
        (NiriWindowRuleField::TabIndicatorUrgentColor, "#0000ff"),
        (NiriWindowRuleField::GeometryCornerRadius, "12"),
        (NiriWindowRuleField::BlockOutFrom, "screen-capture"),
        (NiriWindowRuleField::DefaultColumnDisplay, "tabbed"),
        (NiriWindowRuleField::FloatingX, "100"),
        (NiriWindowRuleField::FloatingY, "-200"),
        (NiriWindowRuleField::FloatingRelativeTo, "bottom-left"),
        (NiriWindowRuleField::ScrollFactor, "0.75"),
        (NiriWindowRuleField::ShadowOffsetX, "4"),
        (NiriWindowRuleField::ShadowOffsetY, "-5"),
    ] {
        let _ = app.update(Message::NiriWindowRuleText(0, field, value.to_owned()));
    }
    for (field, value) in [
        (NiriWindowRuleField::DrawBorderWithBackground, true),
        (NiriWindowRuleField::ClipToGeometry, true),
        (NiriWindowRuleField::BabaIsFloat, true),
        (NiriWindowRuleField::VariableRefreshRate, true),
        (NiriWindowRuleField::TiledState, true),
    ] {
        let _ = app.update(Message::NiriWindowRuleBool(0, field, value));
    }
    let _ = app.update(Message::NiriLayerRuleAdd);
    let _ = app.update(Message::NiriLayerRuleText(
        0,
        NiriLayerRuleField::Namespace,
        "notifications".to_owned(),
    ));
    let _ = app.update(Message::NiriLayerRuleExcludeAdd(0));
    let _ = app.update(Message::NiriLayerRuleExcludeText(
        0,
        0,
        NiriRuleMatchField::Namespace,
        "osd".to_owned(),
    ));
    let _ = app.update(Message::NiriLayerRuleExcludeBool(
        0,
        0,
        NiriRuleMatchField::AtStartup,
        true,
    ));
    let _ = app.update(Message::NiriLayerRuleText(
        0,
        NiriLayerRuleField::ShadowOffsetX,
        "3".to_owned(),
    ));
    let _ = app.update(Message::NiriLayerRuleText(
        0,
        NiriLayerRuleField::ShadowOffsetY,
        "-4".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    for marker in [
        "exclude title=\"~\" is-floating=true",
        "border",
        "active-color \"#aa0000\"",
        "inactive-color \"#00aa00\"",
        "urgent-color \"#0000aa\"",
        "focus-ring",
        "active-color \"#bb0000\"",
        "inactive-color \"#00bb00\"",
        "urgent-color \"#0000bb\"",
        "tab-indicator",
        "active-color \"#ff0000\"",
        "inactive-color \"#00ff00\"",
        "urgent-color \"#0000ff\"",
        "draw-border-with-background true",
        "geometry-corner-radius 12",
        "clip-to-geometry true",
        "baba-is-float true",
        "block-out-from \"screen-capture\"",
        "variable-refresh-rate true",
        "default-column-display \"tabbed\"",
        "default-floating-position x=100 y=-200 relative-to=\"bottom-left\"",
        "scroll-factor 0.75",
        "tiled-state true",
        "offset x=4 y=-5",
        "exclude namespace=\"osd\" at-startup=true",
        "offset x=3 y=-4",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let parsed = NiriConfig::parse(rendered).expect("parse rule GUI output");
    let rule = &parsed.values().window_rules[0];
    assert_eq!(rule.border_width, Some(2.0));
    assert_eq!(rule.border_active_color.as_deref(), Some("#aa0000"));
    assert_eq!(rule.border_inactive_color.as_deref(), Some("#00aa00"));
    assert_eq!(rule.border_urgent_color.as_deref(), Some("#0000aa"));
    assert_eq!(rule.focus_ring_width, Some(3.0));
    assert_eq!(rule.focus_ring_active_color.as_deref(), Some("#bb0000"));
    assert_eq!(rule.focus_ring_inactive_color.as_deref(), Some("#00bb00"));
    assert_eq!(rule.focus_ring_urgent_color.as_deref(), Some("#0000bb"));
    assert_eq!(
        rule.tab_indicator.as_ref().unwrap().active_color.as_deref(),
        Some("#ff0000")
    );
}

#[test]
fn niri_all_gui_groups_reach_the_file() {
    let path = temp_config("niri-all-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(path.clone()),
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            log_notify_config: None,
            log_notify_system_config: None,
            mimeapps_config: None,
            lang: None,
            settings_config: None,
        },
        Detection {
            niri: Some(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
            ),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "12".to_owned()));
    let _ = app.update(Message::NiriBool(NiriField::AnimationsOff, true));
    let _ = app.update(Message::NiriBool(NiriField::TouchpadTap, true));
    let _ = app.update(Message::NiriBool(NiriField::TrackpointNaturalScroll, true));
    let _ = app.update(Message::NiriBool(NiriField::TrackballLeftHanded, true));
    let _ = app.update(Message::NiriText(
        NiriField::TabletMapOutput,
        "eDP-1".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::TouchMapOutput,
        "eDP-1".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::TouchCalibration,
        "1, 0, 0, 0, 1, 0".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::InputModKey,
        "Super".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::OverviewBackdropColor,
        "#112233".to_owned(),
    ));
    let _ = app.update(Message::NiriBool(NiriField::HotCornerTopRight, true));
    let _ = app.update(Message::NiriDebugFlag(
        "enable-overlay-planes".to_owned(),
        true,
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    for marker in [
        "gaps 12",
        "animations",
        "touchpad",
        "trackpoint",
        "trackball",
        "tablet",
        "touch",
        "mod-key",
        "overview",
        "hot-corners",
        "debug",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let parsed = NiriConfig::parse(rendered).expect("parse all GUI output");
    let values = parsed.values();
    assert_eq!(values.input_touch.map_to_output.as_deref(), Some("eDP-1"));
    assert_eq!(
        values.input_touch.calibration_matrix,
        Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0])
    );
    assert_eq!(values.touchpad_tap, Some(true));
    assert_eq!(values.input_trackpoint.natural_scroll, Some(true));
    assert_eq!(values.input_trackball.left_handed, Some(true));
}

#[test]
fn niri_layout_style_gui_reaches_the_file() {
    let path = temp_niri("niri-layout-style-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for (field, value) in [
        (NiriField::LayoutBorderActiveColor, "#ff0000"),
        (NiriField::LayoutBorderInactiveColor, "#00ff00"),
        (NiriField::LayoutBorderUrgentColor, "#0000ff"),
        (NiriField::LayoutFocusRingActiveColor, "#ff0001"),
        (NiriField::LayoutFocusRingInactiveColor, "#00ff01"),
        (NiriField::LayoutFocusRingUrgentColor, "#0000ff01"),
        (NiriField::LayoutShadowOffsetX, "3"),
        (NiriField::LayoutShadowOffsetY, "-4"),
        (NiriField::LayoutShadowSoftness, "12"),
        (NiriField::LayoutShadowSpread, "2"),
        (NiriField::LayoutShadowColor, "#00000080"),
        (NiriField::LayoutShadowInactiveColor, "#00000040"),
        (NiriField::LayoutTabIndicatorGap, "6"),
        (NiriField::LayoutTabIndicatorWidth, "4"),
        (NiriField::LayoutTabIndicatorLength, "0.75"),
        (NiriField::LayoutTabIndicatorPosition, "right"),
        (NiriField::LayoutTabIndicatorGapsBetween, "3"),
        (NiriField::LayoutTabIndicatorCornerRadius, "8"),
        (NiriField::LayoutTabIndicatorActiveColor, "#aa0000"),
        (NiriField::LayoutTabIndicatorInactiveColor, "#00aa00"),
        (NiriField::LayoutTabIndicatorUrgentColor, "#0000aa"),
        (NiriField::LayoutInsertHintColor, "#ffcc0080"),
        (
            NiriField::LayoutPresetColumnWidths,
            "proportion 0.5, fixed 1920",
        ),
        (NiriField::LayoutDefaultColumnWidth, "fixed:1200"),
        (NiriField::LayoutPresetWindowHeights, "proportion 0.25"),
        (NiriField::LayoutCenterFocusedColumn, "on-overflow"),
        (NiriField::LayoutDefaultColumnDisplay, "tabbed"),
        (NiriField::LayoutBackgroundColor, "#003300"),
    ] {
        let _ = app.update(Message::NiriText(field, value.to_owned()));
    }
    for field in [
        NiriField::LayoutBorderOn,
        NiriField::LayoutFocusRingOn,
        NiriField::LayoutShadowOn,
        NiriField::LayoutShadowDrawBehind,
        NiriField::LayoutTabIndicatorOff,
        NiriField::LayoutTabIndicatorHideSingle,
        NiriField::LayoutTabIndicatorPlaceWithinColumn,
        NiriField::LayoutInsertHintOn,
        NiriField::LayoutAlwaysCenterSingleColumn,
        NiriField::LayoutEmptyWorkspaceAboveFirst,
    ] {
        let _ = app.update(Message::NiriBool(field, true));
    }
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    let parsed = NiriConfig::parse(rendered).expect("parse layout style GUI output");
    let values = parsed.values();
    assert_eq!(
        values.layout_border_active_color.as_deref(),
        Some("#ff0000")
    );
    assert_eq!(
        values.layout_focus_ring_urgent_color.as_deref(),
        Some("#0000ff01")
    );
    assert_eq!(values.layout_shadow_offset_x, Some(3.0));
    assert_eq!(values.layout_shadow_offset_y, Some(-4.0));
    assert_eq!(values.layout_shadow_softness, Some(12.0));
    assert_eq!(values.layout_shadow_draw_behind_window, Some(true));
    assert_eq!(values.layout_tab_indicator_gap, Some(6.0));
    assert_eq!(
        values.layout_tab_indicator_length_total_proportion,
        Some(0.75)
    );
    assert_eq!(
        values.layout_tab_indicator_position.as_deref(),
        Some("right")
    );
    assert_eq!(values.layout_tab_indicator_corner_radius, Some(8.0));
    assert_eq!(
        values.layout_insert_hint_color.as_deref(),
        Some("#ffcc0080")
    );
    assert_eq!(
        values.layout_preset_column_widths,
        Some(vec!["proportion 0.5".to_owned(), "fixed 1920".to_owned()])
    );
    assert_eq!(
        values.layout_default_column_width.as_ref().unwrap().fixed,
        Some(1200)
    );
    assert_eq!(
        values.layout_preset_window_heights,
        Some(vec!["proportion 0.25".to_owned()])
    );
    assert_eq!(
        values.layout_center_focused_column.as_deref(),
        Some("on-overflow")
    );
    assert_eq!(values.layout_always_center_single_column, Some(true));
    assert_eq!(values.layout_empty_workspace_above_first, Some(true));
    assert_eq!(
        values.layout_default_column_display.as_deref(),
        Some("tabbed")
    );
    assert_eq!(values.layout_background_color.as_deref(), Some("#003300"));
    assert_eq!(values.layout_border_on, Some(true));
    assert_eq!(values.layout_tab_indicator_hide_when_single_tab, Some(true));
}

#[test]
fn niri_animation_groups_gui_reach_the_file() {
    let path = temp_niri("niri-animation-groups-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let kinds = [
        NiriAnimationKind::WorkspaceSwitch,
        NiriAnimationKind::HorizontalViewMovement,
        NiriAnimationKind::WindowMovement,
        NiriAnimationKind::WindowResize,
        NiriAnimationKind::ConfigNotification,
        NiriAnimationKind::ExitConfirmation,
        NiriAnimationKind::ScreenshotUi,
        NiriAnimationKind::OverviewOpenClose,
        NiriAnimationKind::RecentWindowsClose,
    ];
    for (index, kind) in kinds.into_iter().enumerate() {
        let _ = app.update(Message::NiriBool(
            NiriField::Animation(kind, NiriAnimationField::Off),
            true,
        ));
        let _ = app.update(Message::NiriText(
            NiriField::Animation(kind, NiriAnimationField::DurationMs),
            (100 + index).to_string(),
        ));
        let _ = app.update(Message::NiriText(
            NiriField::Animation(kind, NiriAnimationField::Curve),
            "linear".to_owned(),
        ));
    }
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    let parsed = NiriConfig::parse(rendered).expect("parse animation GUI output");
    let values = parsed.values();
    assert_eq!(values.animations_workspace_switch.duration_ms, Some(100));
    assert_eq!(
        values.animations_horizontal_view_movement.duration_ms,
        Some(101)
    );
    assert_eq!(values.animations_window_movement.duration_ms, Some(102));
    assert_eq!(values.animations_window_resize.duration_ms, Some(103));
    assert_eq!(
        values.animations_config_notification_open_close.duration_ms,
        Some(104)
    );
    assert_eq!(
        values.animations_exit_confirmation_open_close.duration_ms,
        Some(105)
    );
    assert_eq!(values.animations_screenshot_ui_open.duration_ms, Some(106));
    assert_eq!(values.animations_overview_open_close.duration_ms, Some(107));
    assert_eq!(
        values.animations_recent_windows_close.duration_ms,
        Some(108)
    );
    assert_eq!(values.animations_recent_windows_close.off, Some(true));
    assert_eq!(
        values
            .animations_config_notification_open_close
            .curve
            .as_deref(),
        Some("linear")
    );
}

#[test]
fn niri_input_extras_and_misc_gui_reach_the_file() {
    let path = temp_niri("niri-input-extras-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for (field, value) in [
        (NiriField::TouchpadClickMethod, "clickfinger"),
        (NiriField::TouchpadScrollMethod, "edge"),
        (NiriField::TouchpadScrollButton, "273"),
        (NiriField::TouchpadTapButtonMap, "left-middle-right"),
        (NiriField::TouchpadScrollFactor, "1.25"),
        (NiriField::MouseScrollMethod, "on-button-down"),
        (NiriField::MouseScrollButton, "274"),
        (NiriField::MouseScrollFactor, "0.75"),
        (NiriField::FocusFollowsMouseMaxScroll, "0%"),
        (NiriField::WarpMouseToFocusMode, "center-xy"),
        (NiriField::KeyboardXkbRules, "evdev"),
        (NiriField::KeyboardXkbModel, "pc105"),
        (NiriField::KeyboardXkbVariant, "colemak"),
        (NiriField::KeyboardXkbOptions, "compose:ralt"),
        (NiriField::KeyboardXkbFile, "~/.config/keymap.xkb"),
        (NiriField::CursorHideAfterInactiveMs, "1500"),
        (NiriField::OverviewShadowOffsetX, "2"),
        (NiriField::OverviewShadowOffsetY, "4"),
    ] {
        let _ = app.update(Message::NiriText(field, value.to_owned()));
    }
    for field in [
        NiriField::TouchpadOff,
        NiriField::TouchpadDrag,
        NiriField::TouchpadDragLock,
        NiriField::TouchpadDwtp,
        NiriField::TouchpadScrollButtonLock,
        NiriField::TouchpadLeftHanded,
        NiriField::TouchpadDisabledOnExternalMouse,
        NiriField::TouchpadMiddleEmulation,
        NiriField::MouseOff,
        NiriField::MouseScrollButtonLock,
        NiriField::MouseLeftHanded,
        NiriField::MouseMiddleEmulation,
        NiriField::FocusFollowsMouse,
        NiriField::WarpMouseToFocus,
        NiriField::CursorHideWhenTyping,
        NiriField::HotkeyHideNotBound,
        NiriField::XwaylandOn,
        NiriField::OverviewShadowOn,
    ] {
        let _ = app.update(Message::NiriBool(field, true));
    }
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("drag true"), "{rendered}");
    let parsed = NiriConfig::parse(rendered).expect("parse input extras GUI output");
    let values = parsed.values();
    assert_eq!(values.touchpad_drag, Some(true));
    assert_eq!(values.touchpad_click_method.as_deref(), Some("clickfinger"));
    assert_eq!(values.touchpad_scroll_button, Some(273));
    assert_eq!(
        values.touchpad_tap_button_map.as_deref(),
        Some("left-middle-right")
    );
    assert_eq!(values.touchpad_scroll_factor, Some(1.25));
    assert_eq!(values.touchpad_dwtp, Some(true));
    assert_eq!(values.touchpad_disabled_on_external_mouse, Some(true));
    assert_eq!(values.mouse_scroll_button, Some(274));
    assert_eq!(values.mouse_scroll_factor, Some(0.75));
    assert_eq!(values.mouse_middle_emulation, Some(true));
    assert_eq!(values.input_focus_follows_mouse, Some(true));
    assert_eq!(
        values
            .input_focus_follows_mouse_max_scroll_amount
            .as_deref(),
        Some("0%")
    );
    assert_eq!(values.input_warp_mouse_to_focus, Some(true));
    assert_eq!(
        values.input_warp_mouse_to_focus_mode.as_deref(),
        Some("center-xy")
    );
    assert_eq!(values.keyboard_xkb_rules.as_deref(), Some("evdev"));
    assert_eq!(values.keyboard_xkb_model.as_deref(), Some("pc105"));
    assert_eq!(values.keyboard_xkb_variant.as_deref(), Some("colemak"));
    assert_eq!(values.keyboard_xkb_options.as_deref(), Some("compose:ralt"));
    assert_eq!(
        values.keyboard_xkb_file.as_deref(),
        Some("~/.config/keymap.xkb")
    );
    assert_eq!(values.cursor_hide_when_typing, Some(true));
    assert_eq!(values.cursor_hide_after_inactive_ms, Some(1500));
    assert_eq!(values.hotkey_overlay_hide_not_bound, Some(true));
    assert_eq!(values.xwayland_satellite_on, Some(true));
    let shadow = values
        .overview_workspace_shadow
        .as_ref()
        .expect("overview shadow");
    assert_eq!(shadow.on, Some(true));
    assert_eq!(
        shadow.offset.as_ref().and_then(|offset| offset.x),
        Some(2.0)
    );
    assert_eq!(
        shadow.offset.as_ref().and_then(|offset| offset.y),
        Some(4.0)
    );
}

#[test]
fn niri_bool_argument_fields_round_trip_through_gui() {
    let path = temp_niri("niri-bool-args-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriBool(NiriField::LayoutShadowDrawBehind, true));
    let _ = app.update(Message::NiriBool(NiriField::TouchpadDrag, true));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("draw-behind-window true"), "{rendered}");
    assert!(rendered.contains("drag true"), "{rendered}");
    let parsed = NiriConfig::parse(rendered).expect("parse bool args");
    assert_eq!(parsed.values().layout_shadow_draw_behind_window, Some(true));
    assert_eq!(parsed.values().touchpad_drag, Some(true));

    let _ = app.update(Message::NiriBool(NiriField::LayoutShadowDrawBehind, false));
    let _ = app.update(Message::NiriBool(NiriField::TouchpadDrag, false));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("draw-behind-window false"), "{rendered}");
    assert!(rendered.contains("drag false"), "{rendered}");
    let parsed = NiriConfig::parse(rendered).expect("parse false bool args");
    assert_eq!(
        parsed.values().layout_shadow_draw_behind_window,
        Some(false)
    );
    assert_eq!(parsed.values().touchpad_drag, Some(false));
}

#[test]
fn niri_gui_invalid_values_do_not_apply() {
    let path = temp_niri("niri-invalid-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(
        NiriField::LayoutTabIndicatorLength,
        "NaN".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::TouchCalibration,
        "NaN, 0, 0, 0, 1, 0".to_owned(),
    ));
    let _ = app.update(Message::NiriBool(NiriField::LayoutBorderOff, true));
    let _ = app.update(Message::NiriBool(NiriField::LayoutBorderOn, true));
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "layout {\n    gaps 8\n}\n"
    );

    let path = temp_niri("niri-invalid-gui-touch", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(
        NiriField::TouchCalibration,
        "NaN, 0, 0, 0, 1, 0".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "layout {\n    gaps 8\n}\n"
    );
}

#[test]
fn niri_output_extras_switch_and_recent_gui_reach_the_file() {
    let path = temp_niri("niri-output-extras-gui", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriOutputAdd);
    let _ = app.update(Message::NiriOutputBool(0, NiriOutputField::Off, true));
    let _ = app.update(Message::NiriOutputBool(
        0,
        NiriOutputField::FocusAtStartup,
        true,
    ));
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::BackgroundColor,
        "#003300".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::BackdropColor,
        "#001100".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::HotCorners,
        "bottom-left, bottom-right".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::Modeline,
        "173 1920 2048 2248 2576 1080 1083 1088 1120 -hsync +vsync".to_owned(),
    ));
    for (field, value) in [
        (NiriField::SwitchLidOpen, "notify-send open"),
        (NiriField::SwitchLidClose, "notify-send close"),
        (NiriField::SwitchTabletModeOn, "true"),
        (NiriField::SwitchTabletModeOff, "false"),
        (NiriField::RecentWindowsDebounceMs, "500"),
        (NiriField::RecentWindowsOpenDelayMs, "100"),
        (NiriField::RecentWindowsHighlightActiveColor, "#999999ff"),
        (NiriField::RecentWindowsHighlightUrgentColor, "#ff9999ff"),
        (NiriField::RecentWindowsHighlightPadding, "20"),
        (NiriField::RecentWindowsHighlightCornerRadius, "8"),
        (NiriField::RecentWindowsPreviewsMaxHeight, "360"),
        (NiriField::RecentWindowsPreviewsMaxScale, "0.4"),
    ] {
        let _ = app.update(Message::NiriText(field, value.to_owned()));
    }
    let _ = app.update(Message::NiriBool(NiriField::RecentWindowsOff, true));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    let parsed = NiriConfig::parse(rendered).expect("parse output extras GUI output");
    let values = parsed.values();
    let output = &values.outputs[0];
    assert_eq!(output.off, Some(true));
    assert_eq!(output.focus_at_startup, Some(true));
    assert_eq!(output.background_color.as_deref(), Some("#003300"));
    assert_eq!(output.backdrop_color.as_deref(), Some("#001100"));
    let hot = output.hot_corners.as_ref().expect("hot corners");
    assert_eq!(hot.corners, ["bottom-left", "bottom-right"]);
    assert_eq!(output.modeline.as_ref().unwrap().len(), 11);
    assert_eq!(
        values.switch_events.lid_open,
        Some(vec!["notify-send".to_owned(), "open".to_owned()])
    );
    assert_eq!(
        values.switch_events.tablet_mode_off,
        Some(vec!["false".to_owned()])
    );
    assert_eq!(values.recent_windows_off, Some(true));
    assert_eq!(values.recent_windows_debounce_ms, Some(500));
    assert_eq!(values.recent_windows_highlight_padding, Some(20.0));
    assert_eq!(values.recent_windows_previews_max_scale, Some(0.4));
}

#[test]
fn niri_recent_window_binds_gui_crud_preserves_comments_and_values() {
    let source = b"recent-windows {\n    // keep recent comment\n    debounce-ms 500\n    binds {\n        // keep first bind comment\n        Alt+Tab allow-inhibiting=false {\n            next-window scope=\"output\"\n        }\n        Alt+Shift+Tab {\n            previous-window\n        }\n    }\n}\n";
    let path = temp_niri("niri-recent-binds-gui", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::Action,
        "previous-window".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::Scope,
        "workspace".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::Filter,
        "app-id".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindBool(0, true));
    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::Title,
        "Switch".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindAdd);
    let _ = app.update(Message::NiriRecentBindText(
        2,
        NiriRecentBindField::Key,
        "Mod+grave".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindText(
        2,
        NiriRecentBindField::Scope,
        "all".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindBool(2, false));
    let _ = app.update(Message::NiriRecentBindMove(2, -1));
    let _ = app.update(Message::NiriRecentBindDelete(2));
    assert!(app.form_error(Component::Niri).is_none());
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).expect("read recent binds gui");
    for marker in [
        "// keep recent comment",
        "// keep first bind comment",
        "debounce-ms 500",
        "previous-window",
        "scope=\"workspace\"",
        "filter=\"app-id\"",
        "hotkey-overlay-title=\"Switch\"",
        "Mod+grave",
        "scope=\"all\"",
        "allow-inhibiting=false",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = NiriConfig::parse(&rendered).expect("parse recent binds gui");
    let values = config.values();
    assert_eq!(values.recent_windows_debounce_ms, Some(500));
    let binds = values.recent_windows_binds.as_ref().expect("binds");
    assert_eq!(binds.len(), 2);
    assert_eq!(binds[0].key, "Alt+Tab");
    assert_eq!(binds[0].action, NiriRecentWindowAction::PreviousWindow);
    assert_eq!(binds[0].scope, Some(NiriRecentWindowScope::Workspace));
    assert_eq!(binds[0].filter, NiriRecentWindowFilter::AppId);
    assert!(binds[0].allow_inhibiting);
    assert_eq!(
        binds[0].hotkey_overlay_title,
        Some(Some("Switch".to_owned()))
    );
    assert_eq!(binds[1].key, "Mod+grave");
    assert_eq!(binds[1].action, NiriRecentWindowAction::NextWindow);
    assert_eq!(binds[1].scope, Some(NiriRecentWindowScope::All));
    assert!(!binds[1].allow_inhibiting);

    let _ = app.update(Message::NiriRecentBindDelete(0));
    let _ = app.update(Message::NiriRecentBindDelete(0));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read deleted binds");
    assert!(rendered.contains("recent-windows"), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse deleted binds");
    assert_eq!(config.values().recent_windows_binds, Some(Vec::new()));
}

#[test]
fn niri_recent_window_bind_title_gui_round_trips_three_states() {
    let source = b"recent-windows {\n    binds {\n        Alt+Tab hotkey-overlay-title=\"Switch\" {\n            next-window\n        }\n        Alt+Shift+Tab {\n            previous-window\n        }\n    }\n}\n";
    let path = temp_niri("niri-recent-title-gui", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::TitleMode,
        "null".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    let config = NiriConfig::parse(&rendered).expect("parse null title");
    let binds = config
        .values()
        .recent_windows_binds
        .as_ref()
        .expect("binds");
    assert_eq!(binds[0].hotkey_overlay_title, Some(None));
    assert_eq!(binds[1].hotkey_overlay_title, None);

    let _ = app.update(Message::NiriRecentBindText(
        1,
        NiriRecentBindField::TitleMode,
        "custom".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindText(
        1,
        NiriRecentBindField::Title,
        "Back".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    let config = NiriConfig::parse(&rendered).expect("parse custom title");
    let binds = config
        .values()
        .recent_windows_binds
        .as_ref()
        .expect("binds");
    assert_eq!(binds[1].hotkey_overlay_title, Some(Some("Back".to_owned())));

    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::TitleMode,
        "default".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    let config = NiriConfig::parse(&rendered).expect("parse absent title");
    let binds = config
        .values()
        .recent_windows_binds
        .as_ref()
        .expect("binds");
    assert_eq!(binds[0].hotkey_overlay_title, None);
    assert_eq!(binds[1].hotkey_overlay_title, Some(Some("Back".to_owned())));
}

#[test]
fn niri_recent_window_binds_gui_rejects_invalid_input() {
    let source = b"recent-windows {\n    binds {\n        Alt+Tab {\n            next-window\n        }\n    }\n}\n";
    let path = temp_niri("niri-recent-binds-invalid", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    for (field, value) in [
        (NiriRecentBindField::Key, "Tab"),
        (NiriRecentBindField::Key, "Mod+MouseLeft"),
        (NiriRecentBindField::Action, "next"),
        (NiriRecentBindField::Scope, "screen"),
        (NiriRecentBindField::Filter, "other"),
    ] {
        let _ = app.update(Message::NiriRecentBindText(0, field, value.to_owned()));
        assert!(
            app.form_error(Component::Niri).is_some(),
            "{field:?} {value} must fail"
        );
        let draft = String::from_utf8(app.draft(Component::Niri).unwrap().to_vec()).unwrap();
        assert!(draft.contains("Alt+Tab"), "{draft}");
        let _ = app.update(Message::Apply(Component::Niri));
        assert_eq!(std::fs::read(&path).unwrap(), source);
        let _ = app.update(Message::NiriRecentBindText(
            0,
            NiriRecentBindField::Key,
            "Alt+Tab".to_owned(),
        ));
        let _ = app.update(Message::NiriRecentBindText(
            0,
            NiriRecentBindField::Action,
            "next-window".to_owned(),
        ));
        let _ = app.update(Message::NiriRecentBindText(
            0,
            NiriRecentBindField::Scope,
            "default".to_owned(),
        ));
        let _ = app.update(Message::NiriRecentBindText(
            0,
            NiriRecentBindField::Filter,
            "all".to_owned(),
        ));
        assert!(
            app.form_error(Component::Niri).is_none(),
            "recovery clears error after {field:?} {value}"
        );
    }

    let _ = app.update(Message::NiriRecentBindText(
        0,
        NiriRecentBindField::Key,
        "Alt+Tab".to_owned(),
    ));
    let _ = app.update(Message::NiriRecentBindAdd);
    let _ = app.update(Message::NiriRecentBindText(
        1,
        NiriRecentBindField::Key,
        "alt+tab".to_owned(),
    ));
    assert!(app.form_error(Component::Niri).is_some());
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(std::fs::read(&path).unwrap(), source);
}

#[test]
fn niri_gradients_springs_cubic_and_custom_output_gui_reach_file() {
    let path = temp_niri(
        "niri-deferred-gui",
        b"layout {\n    gaps 8\n}\noutput \"eDP-1\" {\n    mode \"1920x1080@100\"\n}\nwindow-rule {\n    match app-id=\"firefox\"\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for (field, value) in [
        (
            NiriField::LayoutBorderActiveGradient,
            "from=\"#ff0000\" to=\"#0000ff\" angle=90 relative-to=\"workspace-view\" in=\"oklch longer hue\"",
        ),
        (
            NiriField::LayoutInsertHintGradient,
            "from=\"#ff0000\" to=\"#00ff00\" in=\"oklab\"",
        ),
        (
            NiriField::Animation(
                NiriAnimationKind::WorkspaceSwitch,
                NiriAnimationField::DampingRatio,
            ),
            "0.7",
        ),
        (
            NiriField::Animation(
                NiriAnimationKind::WorkspaceSwitch,
                NiriAnimationField::Stiffness,
            ),
            "900",
        ),
        (
            NiriField::Animation(
                NiriAnimationKind::WorkspaceSwitch,
                NiriAnimationField::Epsilon,
            ),
            "0.001",
        ),
        (
            NiriField::Animation(NiriAnimationKind::WindowMovement, NiriAnimationField::Curve),
            "cubic-bezier(0.1,0.2,0.3,1.0)",
        ),
        (
            NiriField::Animation(
                NiriAnimationKind::WindowResize,
                NiriAnimationField::CustomShader,
            ),
            "resize.glsl",
        ),
        (NiriField::WindowOpenSpringDampingRatio, "0.6"),
        (NiriField::WindowOpenSpringStiffness, "700"),
        (NiriField::WindowOpenSpringEpsilon, "0.002"),
        (NiriField::WindowOpenCustomShader, "open.glsl"),
        (NiriField::WindowCloseCurve, "linear"),
    ] {
        let _ = app.update(Message::NiriText(field, value.to_owned()));
    }
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::BorderActiveGradient,
        "from=\"#000000\" to=\"#ffffff\" angle=180".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::TabIndicatorActiveGradient,
        "from=\"#111111\" to=\"#222222\" in=\"oklch longer hue\"".to_owned(),
    ));
    let _ = app.update(Message::NiriBool(NiriField::WindowOpenOff, true));
    let _ = app.update(Message::NiriOutputBool(
        0,
        NiriOutputField::ModeCustom,
        true,
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(
        rendered.contains("mode custom=true \"1920x1080@100\""),
        "{rendered}"
    );
    let parsed = NiriConfig::parse(rendered).expect("parse deferred GUI output");
    let values = parsed.values();
    let gradient = values
        .layout_border_active_gradient
        .as_ref()
        .expect("border gradient");
    assert_eq!(gradient.from.as_deref(), Some("#ff0000"));
    assert_eq!(gradient.to.as_deref(), Some("#0000ff"));
    assert_eq!(gradient.angle, Some(90));
    assert_eq!(gradient.relative_to.as_deref(), Some("workspace-view"));
    assert_eq!(gradient.in_.as_deref(), Some("oklch longer hue"));
    assert_eq!(
        values
            .layout_insert_hint_gradient
            .as_ref()
            .and_then(|gradient| gradient.in_.as_deref()),
        Some("oklab")
    );
    let spring = values
        .animations_workspace_switch
        .spring
        .as_ref()
        .expect("workspace spring");
    assert_eq!(spring.damping_ratio, Some(0.7));
    assert_eq!(spring.stiffness, Some(900));
    assert_eq!(spring.epsilon, Some(0.001));
    assert_eq!(
        values.animations_window_movement.curve.as_deref(),
        Some("cubic-bezier 0.1 0.2 0.3 1")
    );
    assert_eq!(
        values.animations_window_resize.custom_shader.as_deref(),
        Some("resize.glsl")
    );
    assert_eq!(values.animations_window_open_off, Some(true));
    assert_eq!(
        values
            .animations_window_open_spring
            .as_ref()
            .and_then(|spring| spring.damping_ratio),
        Some(0.6)
    );
    assert_eq!(
        values.animations_window_open_custom_shader.as_deref(),
        Some("open.glsl")
    );
    assert_eq!(
        values.animations_window_close_curve.as_deref(),
        Some("linear")
    );
    let rule = &values.window_rules[0];
    assert_eq!(
        rule.border_active_gradient
            .as_ref()
            .and_then(|gradient| gradient.angle),
        Some(180)
    );
    assert_eq!(
        rule.tab_indicator
            .as_ref()
            .and_then(|tab| tab.active_gradient.as_ref())
            .and_then(|gradient| gradient.in_.as_deref()),
        Some("oklch longer hue")
    );
    assert_eq!(values.outputs[0].mode_custom, Some(true));
}

#[test]
fn niri_gui_invalid_spring_text_keeps_values() {
    let source = b"animations {\n    window-open {\n        duration-ms 120\n        curve \"linear\"\n    }\n    workspace-switch {\n        duration-ms 150\n        curve \"ease-out-quad\"\n    }\n}\n";
    let path = temp_niri("niri-invalid-spring-gui", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for (field, value) in [
        (NiriField::WindowOpenSpringDampingRatio, "nope"),
        (NiriField::WindowOpenSpringStiffness, ""),
        (
            NiriField::Animation(
                NiriAnimationKind::WorkspaceSwitch,
                NiriAnimationField::DampingRatio,
            ),
            "NaN",
        ),
        (
            NiriField::Animation(
                NiriAnimationKind::WorkspaceSwitch,
                NiriAnimationField::Stiffness,
            ),
            "",
        ),
    ] {
        let _ = app.update(Message::NiriText(field, value.to_owned()));
        assert!(
            app.form_error(Component::Niri).is_some(),
            "expected error for {field:?} value {value:?}"
        );
    }
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "12".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(
        app.form_error(Component::Niri).is_some(),
        "invalid raw spring text must keep blocking after unrelated edits"
    );
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        String::from_utf8_lossy(source)
    );
    let draft = String::from_utf8(app.draft(Component::Niri).unwrap().to_vec()).unwrap();
    assert!(!draft.contains("spring"), "{draft}");
    let parsed = NiriConfig::parse(draft).expect("parse unchanged easing draft");
    let values = parsed.values();
    assert_eq!(values.layout_gaps, Some(12.0));
    assert_eq!(values.animations_window_open_ms, Some(120));
    assert_eq!(
        values.animations_window_open_curve.as_deref(),
        Some("linear")
    );
    assert!(values.animations_window_open_spring.is_none());
    assert_eq!(values.animations_workspace_switch.duration_ms, Some(150));
    assert_eq!(
        values.animations_workspace_switch.curve.as_deref(),
        Some("ease-out-quad")
    );
    assert!(values.animations_workspace_switch.spring.is_none());
}

#[test]
fn niri_gui_clears_spring_and_switches_to_easing() {
    let source = b"animations {\n    workspace-switch {\n        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001\n    }\n    window-open {\n        spring damping-ratio=0.6 stiffness=900 epsilon=0.001\n    }\n}\n";
    let path = temp_niri("niri-clear-spring-gui", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(
        NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::Curve,
        ),
        "linear".to_owned(),
    ));
    assert!(app.form_error(Component::Niri).is_some());
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        String::from_utf8_lossy(source)
    );
    let _ = app.update(Message::NiriClearSpring(NiriAnimationKind::WorkspaceSwitch));
    assert!(app.form_error(Component::Niri).is_none());
    let _ = app.update(Message::NiriText(
        NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::DurationMs,
        ),
        "120".to_owned(),
    ));
    let _ = app.update(Message::NiriClearSpring(NiriAnimationKind::WindowOpen));
    let _ = app.update(Message::NiriText(
        NiriField::WindowOpenCurve,
        "ease-out-quad".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    assert!(app.form_error(Component::Niri).is_none());
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(!rendered.contains("spring"), "{rendered}");
    let parsed = NiriConfig::parse(rendered).expect("parse spring cleared config");
    let values = parsed.values();
    assert!(values.animations_workspace_switch.spring.is_none());
    assert_eq!(values.animations_workspace_switch.duration_ms, Some(120));
    assert_eq!(
        values.animations_workspace_switch.curve.as_deref(),
        Some("linear")
    );
    assert!(values.animations_window_open_spring.is_none());
    assert_eq!(
        values.animations_window_open_curve.as_deref(),
        Some("ease-out-quad")
    );
}

#[test]
fn niri_spring_edit_clears_raw_easing_for_top_level_and_generic_animations() {
    let source = b"animations {\n    window-open {\n        duration-ms 120\n        curve \"linear\"\n    }\n    workspace-switch {\n        duration-ms 150\n        curve \"ease-out-quad\"\n    }\n}\n";
    let path = temp_niri("niri-spring-raw-easing", source);
    let mut app = niri_app(path);
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriText(
        NiriField::WindowOpenMs,
        "not-a-number".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::WindowOpenCurve,
        "not-a-curve".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::WindowOpenSpringDampingRatio,
        "0.8".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(app.form_error(Component::Niri).is_none());
    assert_eq!(app.niri_raw_text(NiriField::WindowOpenMs), None);
    assert_eq!(app.niri_raw_text(NiriField::WindowOpenCurve), None);
    let draft = String::from_utf8(app.draft(Component::Niri).unwrap().to_vec()).unwrap();
    let parsed = NiriConfig::parse(&draft).unwrap();
    let values = parsed.values();
    assert_eq!(values.animations_window_open_ms, None);
    assert_eq!(values.animations_window_open_curve, None);
    assert!(values.animations_window_open_spring.is_some());

    let _ = app.update(Message::NiriText(
        NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::DurationMs,
        ),
        "150".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::Curve,
        ),
        "linear".to_owned(),
    ));
    let _ = app.update(Message::NiriText(
        NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::DampingRatio,
        ),
        "0.9".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(app.form_error(Component::Niri).is_none());
    assert_eq!(
        app.niri_raw_text(NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::DurationMs,
        )),
        None
    );
    assert_eq!(
        app.niri_raw_text(NiriField::Animation(
            NiriAnimationKind::WorkspaceSwitch,
            NiriAnimationField::Curve,
        )),
        None
    );
    let draft = String::from_utf8(app.draft(Component::Niri).unwrap().to_vec()).unwrap();
    assert!(!draft.contains("duration-ms"), "{draft}");
    assert!(!draft.contains("curve"), "{draft}");
    let parsed = NiriConfig::parse(&draft).unwrap();
    let values = parsed.values();
    assert_eq!(values.animations_window_open_ms, None);
    assert_eq!(values.animations_window_open_curve, None);
    assert_eq!(values.animations_workspace_switch.duration_ms, None);
    assert_eq!(values.animations_workspace_switch.curve, None);
    assert!(values.animations_workspace_switch.spring.is_some());
}

#[test]
fn stasis_mode_only_profile_reloads_in_gui() {
    let (mut app, path) = stasis_app(
        "stasis-mode-only",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n",
    );
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileMode("fresh".to_owned()));
    let _ = app.update(Message::Apply(Component::Stasis));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("gaming:"));
    assert!(rendered.contains("mode \"fresh\""));
    let config = StasisConfig::parse(rendered).unwrap();
    assert_eq!(
        config
            .values()
            .profiles
            .get("gaming")
            .expect("gaming profile")
            .mode
            .as_deref(),
        Some("fresh")
    );
}

#[test]
fn stasis_profile_rename_preserves_body_and_validates_names() {
    let source = b"default:\n  monitor_games true\nend\n\ngaming:\n  # keep profile comment\n  mode \"overlay\"\n  unknown_key \"keep me\"\n  mystery:\n    alpha 1\n  end\n  monitor_games true\nend\n";
    let (mut app, path) = stasis_app("stasis-rename-gui", source);
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileName("bad name".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("invalid profile name"))
    );
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::StasisProfileName("travel".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(app.form_error(Component::Stasis).is_none());
    let _ = app.update(Message::Apply(Component::Stasis));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("travel:"));
    assert!(!rendered.contains("gaming:"));
    assert!(rendered.contains("# keep profile comment"));
    assert!(rendered.contains("unknown_key \"keep me\""));
    assert!(rendered.contains("mystery:"));
    assert!(rendered.contains("alpha 1"));
    let config = StasisConfig::parse(rendered).unwrap();
    let travel = config
        .values()
        .profiles
        .get("travel")
        .expect("travel profile");
    assert_eq!(travel.mode.as_deref(), Some("overlay"));
    assert_eq!(travel.values.monitor_games, Some(true));
}

#[test]
fn stasis_render_error_surfaces_and_clears_on_recovery() {
    let source = b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n\nextra:\n  alpha 1\nend\n";
    let (mut app, path) = stasis_app("stasis-render-error", source);
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileName("extra".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("top-level block extra already exists"))
    );
    assert!(!app.is_dirty(Component::Stasis));
    let _ = app.update(Message::Apply(Component::Stasis));
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::StasisProfileName("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(app.form_error(Component::Stasis).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), source);
}

#[test]
fn stasis_invalid_initial_source_preserves_bytes_and_blocks_apply() {
    let source = b"default:\n  monitor_games maybe\n";
    let (mut app, path) = stasis_app("stasis-invalid-source", source);
    assert!(app.form_error(Component::Stasis).is_some());
    let _ = app.update(Message::StasisBool(StasisField::MonitorGames, false));
    assert!(!app.is_dirty(Component::Stasis));
    let _ = app.update(Message::Apply(Component::Stasis));
    assert_eq!(std::fs::read(&path).unwrap(), source);
    assert!(app.form_error(Component::Stasis).is_some());
}

#[test]
fn stasis_action_name_edits_validate_names_and_duplicates() {
    let source = b"default:\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\nend\n";
    let (mut app, path) = stasis_app("stasis-action-errors", source);
    let _ = app.update(Message::StasisActionAdd(StasisActionScope::Default));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Name,
        "bad name".to_owned(),
    ));
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("invalid action name"))
    );
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Name,
        "startup".to_owned(),
    ));
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("duplicate action name"))
    );
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Name,
        "early_dpms".to_owned(),
    ));
    assert!(app.form_error(Component::Stasis).is_none());
    let _ = app.update(Message::Apply(Component::Stasis));

    let config = StasisConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let names: Vec<&str> = config
        .values()
        .default
        .actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    assert_eq!(names, ["startup", "early_dpms"]);
}

#[test]
fn stasis_section_switch_preserves_draft_and_selection() {
    let path = temp_config(
        "stasis-switch",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n",
    );
    let mut args = args();
    args.stasis_config = Some(path.clone());
    args.veila_config = Some(path.clone());
    let detection = Detection {
        stasis: Some(PathBuf::from("/bin/stasis")),
        stasis_validate: Some(stasis_validator()),
        veila: Some(PathBuf::from("/bin/veila")),
        veila_validate: Some(veila_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    let _ = app.update(Message::StasisBool(StasisField::MonitorGames, false));
    let _ = app.update(Message::SelectComponent(Component::Veila));
    assert_eq!(app.section(), Section::Veila);
    let _ = app.update(Message::SelectComponent(Component::Stasis));
    assert_eq!(app.section(), Section::Stasis);
    assert!(app.is_dirty(Component::Stasis));
    let _ = app.update(Message::Apply(Component::Stasis));
    let config = StasisConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(config.values().default.monitor_games, Some(false));
    assert!(config.values().profiles.contains_key("gaming"));
}

#[test]
fn niri_gui_clearing_scalars_updates_draft_and_removes_keys() {
    let path = temp_niri(
        "niri-clear-scalars",
        b"layout {\n    gaps 8\n    border {\n        active-color \"#ff0000\"\n        active-gradient from=\"#000000\" to=\"#ffffff\"\n    }\n}\nanimations {\n    window-open {\n        duration-ms 120\n        curve \"ease-out-expo\"\n        custom-shader \"shader.kdl\"\n    }\n    window-resize {\n        duration-ms 80\n        curve \"linear\"\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let before = app.draft(Component::Niri).expect("initial draft").to_vec();
    for field in [
        NiriField::LayoutGaps,
        NiriField::LayoutBorderActiveColor,
        NiriField::LayoutBorderActiveGradient,
        NiriField::WindowOpenMs,
        NiriField::WindowOpenCurve,
        NiriField::WindowOpenCustomShader,
        NiriField::Animation(
            NiriAnimationKind::WindowResize,
            NiriAnimationField::DurationMs,
        ),
        NiriField::Animation(NiriAnimationKind::WindowResize, NiriAnimationField::Curve),
    ] {
        let _ = app.update(Message::NiriText(field, String::new()));
    }
    assert!(app.is_dirty(Component::Niri));
    let draft = app.draft(Component::Niri).expect("cleared draft").to_vec();
    assert_ne!(draft, before);
    let draft = String::from_utf8(draft).expect("utf8 draft");
    let draft_config = NiriConfig::parse(draft).expect("parse cleared draft");
    let draft_values = draft_config.values();
    assert_eq!(draft_values.layout_gaps, None);
    assert_eq!(draft_values.layout_border_active_color, None);
    assert_eq!(draft_values.layout_border_active_gradient, None);
    assert_eq!(draft_values.animations_window_open_ms, None);
    assert_eq!(draft_values.animations_window_open_curve, None);
    assert_eq!(draft_values.animations_window_open_custom_shader, None);
    assert_eq!(draft_values.animations_window_resize.duration_ms, None);
    assert_eq!(draft_values.animations_window_resize.curve, None);

    let _ = app.update(Message::Apply(Component::Niri));
    assert!(!app.is_dirty(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read cleared niri config");
    for marker in [
        "gaps",
        "active-color",
        "active-gradient",
        "duration-ms",
        "curve",
        "custom-shader",
    ] {
        assert!(
            !rendered.contains(marker),
            "marker remained {marker}:\n{rendered}"
        );
    }
    let parsed = NiriConfig::parse(&rendered).expect("parse cleared file");
    assert_eq!(parsed.values().layout_gaps, None);
    assert_eq!(parsed.values().layout_border_active_color, None);
    assert_eq!(parsed.values().layout_border_active_gradient, None);
    assert_eq!(parsed.values().animations_window_open_curve, None);
    assert_eq!(parsed.values().animations_window_open_custom_shader, None);
}

#[test]
fn niri_gui_bind_actions_parse_and_preserve_typed_args() {
    let path = temp_niri(
        "niri-bind-typed-gui",
        b"include \"extra.kdl\"\nbinds {\n    Mod+W {\n        focus-workspace 2\n    }\n    Mod+F {\n        toggle-window-floating false\n    }\n    Mod+Q {\n        close-window\n    }\n}\n",
    );
    std::fs::write(path.parent().expect("config parent").join("extra.kdl"), b"")
        .expect("write include");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriBindActions(0, "focus-workspace 2".to_owned()));
    let _ = app.update(Message::NiriBindActions(
        1,
        "toggle-window-floating true".to_owned(),
    ));
    let _ = app.update(Message::NiriBindKey(2, "Mod+E".to_owned()));
    let _ = app.update(Message::NiriBindActions(2, "spawn foot".to_owned()));
    assert!(app.is_dirty(Component::Niri));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).expect("read typed bind gui");
    assert!(rendered.contains("focus-workspace 2"), "{rendered}");
    assert!(
        rendered.contains("toggle-window-floating true"),
        "{rendered}"
    );
    assert!(rendered.contains("Mod+E"), "{rendered}");
    let parsed = NiriConfig::parse(&rendered).expect("parse typed bind gui");
    let binds = &parsed.values().keybinds;
    assert_eq!(binds[0].actions[0].args, [NiriBindArg::Integer(2)]);
    assert_eq!(binds[1].actions[0].args, [NiriBindArg::Bool(true)]);
    assert_eq!(binds[2].key, "Mod+E");
}

#[test]
fn niri_gui_edge_gesture_exposes_all_four_trigger_fields() {
    let path = temp_niri(
        "niri-edge-all-gui",
        b"include \"edge.kdl\"\nlayout {\n    gaps 8\n}\n",
    );
    std::fs::write(path.parent().expect("config parent").join("edge.kdl"), b"")
        .expect("write include");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for (field, value) in [
        (NiriField::EdgeViewWidth, "31"),
        (NiriField::EdgeViewHeight, "32"),
        (NiriField::EdgeWorkspaceWidth, "33"),
        (NiriField::EdgeWorkspaceHeight, "34"),
    ] {
        let _ = app.update(Message::NiriText(field, value.to_owned()));
    }
    let _ = app.update(Message::Apply(Component::Niri));
    let parsed =
        NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).expect("parse edge gesture gui");
    let gestures = &parsed.values().gestures;
    assert_eq!(gestures.dnd_edge_view_scroll.trigger_width, Some(31.0));
    assert_eq!(gestures.dnd_edge_view_scroll.trigger_height, Some(32.0));
    assert_eq!(gestures.dnd_edge_workspace_switch.trigger_width, Some(33.0));
    assert_eq!(
        gestures.dnd_edge_workspace_switch.trigger_height,
        Some(34.0)
    );
}

fn regreet_app(name: &str, source: &[u8]) -> (App, PathBuf) {
    let path = temp_config(name, source);
    let mut args = args();
    args.regreet_config = Some(path.clone());
    let detection = Detection {
        regreet: Some(PathBuf::from("/bin/regreet")),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Regreet));
    (app, path)
}

fn fake_awww(name: &str) -> (PathBuf, PathBuf) {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gui")
        .join(format!("fake-awww-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create fake awww dir");
    let marker = directory.join("awww.log");
    let script = directory.join("awww");
    let body = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit 0\n",
        marker.display()
    );
    std::fs::write(&script, body).expect("write fake awww script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
            .expect("chmod fake awww script");
    }
    (script, marker)
}

fn test_image(name: &str) -> PathBuf {
    let image = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gui")
        .join(format!("image-{name}-{}", std::process::id()))
        .join("wallpaper.png");
    std::fs::create_dir_all(image.parent().unwrap()).expect("create image dir");
    std::fs::write(&image, b"png").expect("write image");
    image
}

#[test]
fn ashell_invalid_toml_keeps_old_value_and_blocks_apply() {
    let source = b"language = \"en-US\"\n\n[system_info]\nindicators = [\"Cpu\"]\n";
    let (mut app, path) = ashell_app_selected("ashell-invalid-toml", source);
    let _ = app.update(Message::AshellText(
        AshellField::Language,
        "it-IT".to_owned(),
    ));
    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[broken".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_some());
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("Cpu"), "{draft}");
    assert!(!draft.contains("broken"), "{draft}");
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[\"Cpu\", \"Memory\"]".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_none());
    let _ = app.update(Message::Apply(Component::Ashell));
    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(config.values().language.as_deref(), Some("it-IT"));
    let indicators = config
        .values()
        .system_info
        .as_ref()
        .unwrap()
        .indicators
        .as_ref()
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(indicators.len(), 2);
}

#[test]
fn raffi_invalid_numbers_keep_old_values_and_block_apply() {
    let source =
        b"version: 1\ngeneral:\n  font_size: 20\n  window_width: 800\n  opacity: 0.9\n  preview:\n    font_size: 12\n    width_percent: 40\n";
    let path = temp_config("raffi-invalid-numbers", source);
    let mut app = App::for_test(
        Args {
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            ..args()
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    for (field, invalid) in [
        (RaffiField::FontSize, "large"),
        (RaffiField::WindowWidth, "wide"),
        (RaffiField::Opacity, "NaN"),
        (RaffiField::PreviewFontSize, "huge"),
        (RaffiField::PreviewWidth, "wide"),
    ] {
        let _ = app.update(Message::RaffiText(field, invalid.to_owned()));
        assert!(
            app.form_error(Component::Raffi).is_some(),
            "expected error for {field:?}"
        );
        let draft = String::from_utf8(app.draft(Component::Raffi).unwrap().to_vec()).unwrap();
        assert!(draft.contains("font_size: 20"), "{draft}");
        assert!(draft.contains("window_width: 800"), "{draft}");
        assert!(draft.contains("font_size: 12"), "{draft}");
        assert!(!draft.contains(invalid), "{draft}");
        let _ = app.update(Message::Apply(Component::Raffi));
        assert_eq!(std::fs::read(&path).unwrap(), source);
    }
    let _ = app.update(Message::RaffiText(RaffiField::FontSize, "24".to_owned()));
    let _ = app.update(Message::RaffiText(RaffiField::Theme, "light".to_owned()));
    assert!(app.form_error(Component::Raffi).is_none());
    let _ = app.update(Message::Apply(Component::Raffi));
    let config = RaffiConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let general = &config.values().general;
    assert_eq!(general.font_size, Some(24));
    assert_eq!(general.window_width, Some(800));
    assert_eq!(general.opacity, Some(0.9));
    assert_eq!(
        general
            .preview
            .as_ref()
            .and_then(|preview| preview.font_size),
        Some(12)
    );
    assert_eq!(
        general
            .preview
            .as_ref()
            .and_then(|preview| preview.width_percent),
        Some(40.0)
    );
    assert_eq!(general.theme.as_deref(), Some("light"));
}

#[test]
fn stasis_invalid_numbers_keep_old_values_and_block_apply() {
    let source = b"default:\n  debounce_seconds 5\n  low_power_when_idle_timeout 30\n  monitor_games true\n\n  startup:\n    timeout 10\n    notify_seconds_before 5\n    command \"true\"\n  end\nend\n";
    let (mut app, path) = stasis_app("stasis-invalid-numbers", source);
    let _ = app.update(Message::StasisBool(StasisField::MonitorGames, false));
    for invalid in [
        (Some(StasisField::DebounceSeconds), None),
        (Some(StasisField::LowPowerTimeout), None),
        (None, Some(StasisActionField::Timeout)),
        (None, Some(StasisActionField::NotifySecondsBefore)),
    ] {
        if let Some(field) = invalid.0 {
            let _ = app.update(Message::StasisText(field, "later".to_owned()));
        } else if let Some(field) = invalid.1 {
            let _ = app.update(Message::StasisActionText(
                StasisActionScope::Default,
                0,
                field,
                "later".to_owned(),
            ));
        }
        assert!(app.form_error(Component::Stasis).is_some());
        let draft = String::from_utf8(app.draft(Component::Stasis).unwrap().to_vec()).unwrap();
        assert!(draft.contains("debounce_seconds 5"), "{draft}");
        assert!(draft.contains("low_power_when_idle_timeout 30"), "{draft}");
        assert!(draft.contains("timeout 10"), "{draft}");
        assert!(draft.contains("notify_seconds_before 5"), "{draft}");
        assert!(!draft.contains("later"), "{draft}");
        let _ = app.update(Message::Apply(Component::Stasis));
        assert_eq!(std::fs::read(&path).unwrap(), source);
    }
    let _ = app.update(Message::StasisText(
        StasisField::DebounceSeconds,
        "15".to_owned(),
    ));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        0,
        StasisActionField::Timeout,
        "20".to_owned(),
    ));
    assert!(app.form_error(Component::Stasis).is_none());
    let _ = app.update(Message::Apply(Component::Stasis));
    let config = StasisConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let defaults = &config.values().default;
    assert_eq!(defaults.monitor_games, Some(false));
    assert_eq!(defaults.debounce_seconds, Some(15));
    assert_eq!(defaults.low_power_when_idle_timeout, Some(30));
    assert_eq!(defaults.actions[0].timeout, Some(20));
    assert_eq!(defaults.actions[0].notify_seconds_before, Some(5));
}

#[test]
fn regreet_invalid_label_width_keeps_old_value_and_blocks_apply() {
    let source = b"[widget.clock]\nlabel_width = 150\n";
    let (mut app, path) = regreet_app("regreet-invalid-label-width", source);
    let _ = app.update(Message::RegreetText(
        RegreetField::Greeting,
        "Welcome".to_owned(),
    ));
    let _ = app.update(Message::RegreetText(
        RegreetField::ClockLabelWidth,
        "wide".to_owned(),
    ));
    assert!(app.form_error(Component::Regreet).is_some());
    let draft = String::from_utf8(app.draft(Component::Regreet).unwrap().to_vec()).unwrap();
    assert!(draft.contains("label_width = 150"), "{draft}");
    assert!(!draft.contains("wide"), "{draft}");
    let _ = app.update(Message::Apply(Component::Regreet));
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::RegreetText(
        RegreetField::ClockLabelWidth,
        "200".to_owned(),
    ));
    assert!(app.form_error(Component::Regreet).is_none());
    let _ = app.update(Message::Apply(Component::Regreet));
    let config = RegreetConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let values = config.values();
    assert_eq!(
        values
            .widget
            .as_ref()
            .and_then(|widget| widget.clock.as_ref())
            .and_then(|clock| clock.label_width),
        Some(200)
    );
    assert_eq!(
        values
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.greeting_msg.as_deref()),
        Some("Welcome")
    );
}

#[test]
fn ashell_keyboard_labels_parse_comma_separated_entries() {
    let source = b"[keyboard_layout]\nlabels = { \"Italian\" = \"IT\", \"French\" = \"FR\" }\n";
    let (mut app, path) = ashell_app_selected("ashell-keyboard-labels", source);
    let _ = app.update(Message::AshellText(
        AshellField::KeyboardLayoutLabels,
        "Italian=IT, French=CA".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_none());
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("French"), "{draft}");
    assert!(draft.contains("CA"), "{draft}");
    let _ = app.update(Message::Apply(Component::Ashell));
    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let labels = config
        .values()
        .keyboard_layout
        .as_ref()
        .and_then(|layout| layout.labels.as_ref())
        .expect("keyboard labels");
    assert_eq!(labels.len(), 2);
    assert_eq!(labels.get("Italian").map(String::as_str), Some("IT"));
    assert_eq!(labels.get("French").map(String::as_str), Some("CA"));

    let _ = app.update(Message::AshellText(
        AshellField::KeyboardLayoutLabels,
        "Italian:IT".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_some());
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("Italian"), "{draft}");
    assert!(draft.contains("French"), "{draft}");
    let _ = app.update(Message::Apply(Component::Ashell));
    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let labels = config
        .values()
        .keyboard_layout
        .as_ref()
        .and_then(|layout| layout.labels.as_ref())
        .expect("keyboard labels retained");
    assert_eq!(labels.len(), 2);
    let _ = app.update(Message::AshellText(
        AshellField::KeyboardLayoutLabels,
        "Italian=IT, French=FR".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_none());
    let _ = app.update(Message::Apply(Component::Ashell));
    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let labels = config
        .values()
        .keyboard_layout
        .as_ref()
        .and_then(|layout| layout.labels.as_ref())
        .expect("keyboard labels recovered");
    assert_eq!(labels.len(), 2);
    assert_eq!(labels.get("French").map(String::as_str), Some("FR"));
}

#[test]
fn awww_invalid_niri_draft_blocks_runtime_and_shows_error() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let niri_source =
        b"spawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n";
    let niri = temp_niri("awww-invalid-niri", niri_source);
    let image = test_image("awww-invalid-niri");
    let (awww, marker) = fake_awww("invalid-niri");
    let mut app = App::for_test(
        Args {
            niri_config: Some(niri.clone()),
            ..args()
        },
        Detection {
            niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
            awww: Some(awww),
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    app.set_draft(Component::Niri, b"not valid kdl {{{".to_vec());
    let _ = app.update(Message::AwwwApply);
    assert!(app.awww_error().is_some());
    assert!(app.form_error(Component::Niri).is_some());
    assert!(!marker.exists(), "awww must not run for invalid Niri");
    assert_eq!(std::fs::read(&niri).unwrap(), niri_source);
    assert!(app.awww_notice().is_none());
}

#[test]
fn awww_external_change_opens_confirmation_before_runtime() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let original =
        b"spawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n";
    let external = b"spawn-at-startup \"foot\"\n";
    let niri = temp_niri("awww-external-niri", original);
    let image = test_image("awww-external-niri");
    let (awww, marker) = fake_awww("external-niri");
    let mut app = App::for_test(
        Args {
            niri_config: Some(niri.clone()),
            ..args()
        },
        Detection {
            niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
            awww: Some(awww),
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    std::fs::write(&niri, external).expect("external niri change");
    let _ = app.update(Message::AwwwApply);
    assert_eq!(std::fs::read(&niri).unwrap(), external);
    assert!(app.is_dirty(Component::Niri));
    assert!(!marker.exists(), "runtime must wait for overwrite confirm");
    assert!(app.awww_notice().is_none());

    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Niri));
    let _ = app.update(Message::Confirm(confirm));
    let rendered = std::fs::read_to_string(&niri).unwrap();
    let canonical = std::fs::canonicalize(&image).unwrap();
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("awww-daemon"));
    assert!(marker.exists(), "runtime should run after confirmation");
}

#[test]
fn raffi_section_comments_and_empty_addons_mapping_are_editable() {
    let source =
        b"version: 1\ngeneral: # General settings\n  theme: dark\n  unknown_general: 7\naddons: {} # Addons comment\n";
    let path = temp_config("raffi-addon-empty-map", source);
    let mut app = App::for_test(
        Args {
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            ..args()
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    assert!(app.form_error(Component::Raffi).is_none());
    let _ = app.update(Message::RaffiText(RaffiField::FontSize, "24".to_owned()));
    let _ = app.update(Message::Apply(Component::Raffi));
    assert!(app.form_error(Component::Raffi).is_none());
    let _ = app.update(Message::RaffiAddon("clipboard".to_owned(), true));
    assert!(app.form_error(Component::Raffi).is_none());

    let rendered = std::fs::read_to_string(&path).expect("read raffi gui");
    for marker in [
        "general: # General settings",
        "unknown_general: 7",
        "font_size: 24",
        "addons: # Addons comment",
        "enabled: true",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = RaffiConfig::parse(&rendered).expect("parse raffi gui");
    assert_eq!(config.values().general.font_size, Some(24));
    assert!(desktop_settings_model::raffi::addons::addon_enabled(
        &rendered,
        "clipboard"
    ));
}

#[test]
fn raffi_flow_mapping_is_rejected_in_gui() {
    let source = b"general: { theme: dark }\n";
    let path = temp_config("raffi-flow-gui", source);
    let mut app = App::for_test(
        Args {
            raffi_config: Some(path.clone()),
            log_notify_config: None,
            log_notify_system_config: None,
            ..args()
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
            raffi_validate: Some(raffi_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let error = app
        .form_error(Component::Raffi)
        .expect("flow mapping error");
    assert!(error.contains("flow mapping"), "{error}");
    assert_eq!(app.draft(Component::Raffi).unwrap(), source.as_slice());
    let _ = app.update(Message::RaffiAddon("clipboard".to_owned(), true));
    let _ = app.update(Message::Apply(Component::Raffi));
    assert_eq!(std::fs::read(&path).unwrap(), source);
}

#[test]
fn niri_output_and_workspace_layout_override_gui_reaches_the_file() {
    let source = r#"layout {
    gaps 8
}
output "eDP-1" {
    // keep output comment
    layout {
        gaps 8
    }
}
workspace "web" {
    // keep workspace comment
    layout {
        gaps 10
    }
}
"#;
    let invalid_path = temp_niri("niri-layout-override-invalid-gui", source.as_bytes());
    let mut invalid_app = niri_app(invalid_path.clone());
    let _ = invalid_app.update(Message::SelectComponent(Component::Niri));
    let _ = invalid_app.update(Message::NiriOutputLayoutText(
        0,
        NiriLayoutField::Gaps,
        "NaN".to_owned(),
    ));
    let _ = invalid_app.update(Message::Apply(Component::Niri));
    assert_eq!(std::fs::read_to_string(&invalid_path).unwrap(), source);

    let path = temp_niri("niri-layout-override-gui", source.as_bytes());
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for (field, value) in [
        (NiriLayoutField::Gaps, "14"),
        (NiriLayoutField::BorderWidth, "2"),
        (NiriLayoutField::BorderActiveColor, "#112233"),
        (
            NiriLayoutField::BorderActiveGradient,
            "from=\"#000000\" to=\"#ffffff\" angle=90 relative-to=\"window\" in=\"oklab\"",
        ),
        (NiriLayoutField::FocusRingWidth, "3"),
        (NiriLayoutField::ShadowOffsetX, "4"),
        (NiriLayoutField::ShadowOffsetY, "-5"),
        (NiriLayoutField::ShadowSoftness, "8"),
        (NiriLayoutField::ShadowSpread, "2"),
        (NiriLayoutField::ShadowColor, "#00000080"),
        (NiriLayoutField::TabIndicatorGap, "4"),
        (NiriLayoutField::TabIndicatorWidth, "2"),
        (NiriLayoutField::TabIndicatorLength, "0.75"),
        (NiriLayoutField::TabIndicatorPosition, "right"),
        (NiriLayoutField::TabIndicatorCornerRadius, "8"),
        (NiriLayoutField::TabIndicatorActiveColor, "#aa0000"),
        (
            NiriLayoutField::TabIndicatorActiveGradient,
            "from=\"#000000\" to=\"#ffffff\" in=\"oklab\"",
        ),
        (NiriLayoutField::InsertHintColor, "#ffcc0080"),
        (
            NiriLayoutField::InsertHintGradient,
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        (
            NiriLayoutField::PresetColumnWidths,
            "proportion 0.5, fixed 1920",
        ),
        (NiriLayoutField::DefaultColumnWidth, "fixed:1200"),
        (NiriLayoutField::PresetWindowHeights, "proportion 0.25"),
        (NiriLayoutField::CenterFocusedColumn, "on-overflow"),
        (NiriLayoutField::DefaultColumnDisplay, "tabbed"),
        (NiriLayoutField::BackgroundColor, "#003300"),
        (NiriLayoutField::StrutLeft, "10"),
        (NiriLayoutField::StrutTop, "20"),
    ] {
        let _ = app.update(Message::NiriOutputLayoutText(0, field, value.to_owned()));
    }
    for field in [
        NiriLayoutField::BorderOn,
        NiriLayoutField::FocusRingOff,
        NiriLayoutField::ShadowOn,
        NiriLayoutField::ShadowDrawBehind,
        NiriLayoutField::TabIndicatorOn,
        NiriLayoutField::TabIndicatorHideSingle,
        NiriLayoutField::TabIndicatorPlaceWithinColumn,
        NiriLayoutField::InsertHintOn,
        NiriLayoutField::AlwaysCenterSingleColumn,
        NiriLayoutField::EmptyWorkspaceAboveFirst,
    ] {
        let _ = app.update(Message::NiriOutputLayoutBool(0, field, true));
    }
    for (field, value) in [
        (NiriLayoutField::Gaps, "20"),
        (NiriLayoutField::BorderWidth, "5"),
        (NiriLayoutField::BorderActiveColor, "#123456"),
        (NiriLayoutField::FocusRingWidth, "6"),
        (NiriLayoutField::ShadowSoftness, "9"),
        (NiriLayoutField::TabIndicatorGap, "7"),
        (NiriLayoutField::PresetColumnWidths, "proportion 0.5"),
        (NiriLayoutField::DefaultColumnWidth, "proportion:0.5"),
        (NiriLayoutField::CenterFocusedColumn, "always"),
        (NiriLayoutField::BackgroundColor, "#010203"),
        (NiriLayoutField::StrutTop, "22"),
    ] {
        let _ = app.update(Message::NiriWorkspaceLayoutText(0, field, value.to_owned()));
    }
    let _ = app.update(Message::NiriWorkspaceLayoutBool(
        0,
        NiriLayoutField::AlwaysCenterSingleColumn,
        true,
    ));
    let _ = app.update(Message::NiriWorkspaceLayoutBool(
        0,
        NiriLayoutField::TabIndicatorHideSingle,
        true,
    ));
    let _ = app.update(Message::Apply(Component::Niri));

    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("// keep output comment"), "{rendered}");
    assert!(rendered.contains("// keep workspace comment"), "{rendered}");
    let parsed = NiriConfig::parse(rendered).expect("parse GUI layout overrides");
    let values = parsed.values();
    let layout = values.outputs[0].layout.as_ref().expect("output layout");
    assert_eq!(layout.gaps, Some(14.0));
    assert_eq!(
        layout.border.as_ref().and_then(|border| border.width),
        Some(2.0)
    );
    assert_eq!(
        layout
            .border
            .as_ref()
            .and_then(|border| border.active_color.as_deref()),
        Some("#112233")
    );
    let gradient = layout
        .border
        .as_ref()
        .and_then(|border| border.active_gradient.as_ref())
        .expect("output gradient");
    assert_eq!(gradient.from.as_deref(), Some("#000000"));
    assert_eq!(gradient.to.as_deref(), Some("#ffffff"));
    assert_eq!(gradient.angle, Some(90));
    assert_eq!(gradient.relative_to.as_deref(), Some("window"));
    assert_eq!(gradient.in_.as_deref(), Some("oklab"));
    let shadow = layout.shadow.as_ref().expect("output shadow");
    assert_eq!(
        shadow.offset.as_ref().and_then(|offset| offset.x),
        Some(4.0)
    );
    assert_eq!(
        shadow.offset.as_ref().and_then(|offset| offset.y),
        Some(-5.0)
    );
    assert_eq!(shadow.on, Some(true));
    assert_eq!(shadow.draw_behind_window, Some(true));
    let tab = layout.tab_indicator.as_ref().expect("output tab");
    assert_eq!(tab.gap, Some(4.0));
    assert_eq!(tab.length_total_proportion, Some(0.75));
    assert_eq!(tab.position.as_deref(), Some("right"));
    assert_eq!(tab.hide_when_single_tab, Some(true));
    assert!(tab.active_gradient.is_some());
    let insert = layout.insert_hint.as_ref().expect("output insert hint");
    assert_eq!(insert.on, Some(true));
    assert_eq!(insert.color.as_deref(), Some("#ffcc0080"));
    assert!(insert.gradient.is_some());
    assert_eq!(
        layout.preset_column_widths.as_deref().expect("presets"),
        ["proportion 0.5", "fixed 1920"]
    );
    assert_eq!(
        layout
            .default_column_width
            .as_ref()
            .and_then(|size| size.fixed),
        Some(1200)
    );
    assert_eq!(
        layout.struts.as_ref().and_then(|struts| struts.left),
        Some(10.0)
    );
    assert_eq!(layout.empty_workspace_above_first, Some(true));
    assert_eq!(layout.background_color.as_deref(), Some("#003300"));

    let workspace_layout = values.workspaces[0]
        .layout
        .as_ref()
        .expect("workspace layout");
    assert_eq!(workspace_layout.gaps, Some(20.0));
    assert_eq!(
        workspace_layout
            .border
            .as_ref()
            .and_then(|border| border.width),
        Some(5.0)
    );
    assert_eq!(
        workspace_layout.center_focused_column.as_deref(),
        Some("always")
    );
    assert_eq!(
        workspace_layout
            .struts
            .as_ref()
            .and_then(|struts| struts.top),
        Some(22.0)
    );
    assert_eq!(workspace_layout.always_center_single_column, Some(true));
    assert_eq!(
        workspace_layout
            .tab_indicator
            .as_ref()
            .and_then(|tab| tab.hide_when_single_tab),
        Some(true)
    );
    assert!(workspace_layout.insert_hint.is_none());
    assert!(workspace_layout.empty_workspace_above_first.is_none());

    let _ = app.update(Message::NiriWorkspaceLayoutBool(
        0,
        NiriLayoutField::InsertHintOn,
        true,
    ));
    let _ = app.update(Message::NiriWorkspaceLayoutBool(
        0,
        NiriLayoutField::EmptyWorkspaceAboveFirst,
        true,
    ));
    let _ = app.update(Message::NiriWorkspaceLayoutText(
        0,
        NiriLayoutField::Gaps,
        "21".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let parsed = NiriConfig::parse(std::fs::read_to_string(&path).unwrap())
        .expect("parse after forbidden GUI message");
    let workspace_layout = parsed.values().workspaces[0]
        .layout
        .as_ref()
        .expect("workspace layout after forbidden message");
    assert_eq!(workspace_layout.gaps, Some(21.0));
    assert!(workspace_layout.insert_hint.is_none());
    assert!(workspace_layout.empty_workspace_above_first.is_none());

    let _ = app.update(Message::NiriOutputLayoutClear(0));
    let _ = app.update(Message::NiriWorkspaceLayoutClear(0));
    let _ = app.update(Message::Apply(Component::Niri));
    let cleared = std::fs::read_to_string(&path).unwrap();
    let parsed = NiriConfig::parse(&cleared).expect("parse cleared overrides");
    assert!(parsed.values().outputs[0].layout.is_none());
    assert!(parsed.values().workspaces[0].layout.is_none());
    assert!(cleared.contains("// keep output comment"), "{cleared}");
    assert!(cleared.contains("// keep workspace comment"), "{cleared}");
}

#[test]
fn greetd_invalid_semantics_block_apply() {
    for (name, source, needle) in [
        ("empty", b"".as_slice(), "terminal"),
        (
            "vt-bogus",
            b"[terminal]\nvt = \"bogus\"\n[default_session]\ncommand = \"true\"\n".as_slice(),
            "terminal.vt",
        ),
        (
            "missing-session",
            b"[terminal]\nvt = 1\n".as_slice(),
            "default_session",
        ),
    ] {
        let path = temp_config(&format!("greetd-gui-invalid-{name}"), source);
        let mut app = App::for_test(
            Args {
                greetd_config: Some(path.clone()),
                ..args()
            },
            Detection {
                greetd: Some(PathBuf::from("/bin/greetd")),
                greetd_validate: Some(greetd_validator()),
                ..Detection::default()
            },
        );
        let _ = app.update(Message::SelectComponent(Component::Greetd));
        assert!(
            app.form_error(Component::Greetd)
                .is_some_and(|error| error.contains(needle)),
            "{name}: {:?}",
            app.form_error(Component::Greetd)
        );
        let _ = app.update(Message::Apply(Component::Greetd));
        assert_eq!(std::fs::read(&path).expect("read unchanged"), source);
    }
}

#[test]
fn stasis_reserved_and_unsafe_action_names_block_apply() {
    let source = b"default:\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\nend\n";
    let (mut app, path) = stasis_app("stasis-reserved-actions", source);
    for bad in ["ac", "battery", "end", "bad:name", "bad\nname"] {
        let _ = app.update(Message::StasisActionText(
            StasisActionScope::Default,
            0,
            StasisActionField::Name,
            bad.to_owned(),
        ));
        assert!(
            app.form_error(Component::Stasis)
                .is_some_and(|error| error.contains("invalid action name")),
            "{bad:?}: {:?}",
            app.form_error(Component::Stasis)
        );
        let _ = app.update(Message::Apply(Component::Stasis));
        assert_eq!(std::fs::read(&path).expect("read unchanged"), source);
    }
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        0,
        StasisActionField::Name,
        "startup".to_owned(),
    ));
    assert!(app.form_error(Component::Stasis).is_none());

    let _ = app.update(Message::StasisActionAdd(StasisActionScope::Default));
    let _ = app.update(Message::StasisActionText(
        StasisActionScope::Default,
        1,
        StasisActionField::Timeout,
        String::new(),
    ));
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("needs at least one field")),
        "{:?}",
        app.form_error(Component::Stasis)
    );
    let _ = app.update(Message::Apply(Component::Stasis));
    assert_eq!(std::fs::read(&path).expect("read unchanged"), source);
}

#[test]
fn stasis_profile_rename_rejects_reserved_and_injected_names() {
    let source = b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n";
    let (mut app, path) = stasis_app("stasis-reserved-profiles", source);
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    for bad in ["ac", "battery", "end", "bad:name", "bad\nname"] {
        let _ = app.update(Message::StasisProfileName(bad.to_owned()));
        let _ = app.update(Message::StasisProfileRename);
        assert!(
            app.form_error(Component::Stasis)
                .is_some_and(|error| error.contains("invalid profile name")),
            "{bad:?}: {:?}",
            app.form_error(Component::Stasis)
        );
        let _ = app.update(Message::Apply(Component::Stasis));
        assert_eq!(std::fs::read(&path).expect("read unchanged"), source);
    }
}

#[cfg(unix)]
fn slow_validator(name: &str, delay: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let directory = temp_root(name);
    let marker = directory.join("calls");
    let script = directory.join("ashell-validate");
    let body = format!(
        "#!/bin/sh\nprintf x >> '{}'\nsleep {delay}\necho '{{\"valid\":true,\"errors\":[],\"warnings\":[]}}'\n",
        marker.display()
    );
    std::fs::write(&script, body).expect("write slow validator");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("chmod slow validator");
    (script, marker)
}

#[cfg(unix)]
#[test]
fn slow_validator_does_not_block_update_and_blocks_duplicates() {
    let (script, marker) = slow_validator("async-slow-validator", "0.3");
    let path = temp_config("async-slow-config", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_threaded(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));

    let started = Instant::now();
    let _ = app.update(Message::Apply(Component::Ashell));
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_millis(200),
        "apply blocked update for {elapsed:?}"
    );
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::Apply(Component::Ashell));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating),
        "duplicate operations must be ignored while pending"
    );

    let mut steps = 0;
    while app.is_pending_operation(Component::Ashell) {
        assert!(
            app.wait_for_operation(Duration::from_secs(5)),
            "async operation timed out"
        );
        steps += 1;
        assert!(steps < 5, "unexpected extra async steps: {steps}");
    }
    assert_eq!(
        validation_calls(&marker),
        1,
        "duplicate apply/validate must not spawn extra validators"
    );
    assert!(!app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read applied config"),
        b"position = \"Bottom\"\n"
    );
    assert!(app.pending_phase(Component::Ashell).is_none());
}

#[cfg(unix)]
#[test]
fn async_validation_errors_associate_with_component_and_apply_completes() {
    let ashell_path = temp_config("deferred-ashell", b"position = \"Top\"\n");
    let niri_path = temp_niri("deferred-niri", b"layout {\n    gaps 8\n}\n");
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut args = args();
    args.ashell_config = Some(ashell_path.clone());
    args.niri_config = Some(niri_path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/nonexistent/desktop-settings-validator")),
        niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "12".to_owned()));
    let _ = app.update(Message::Apply(Component::Niri));
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::Apply(Component::Niri));

    assert!(app.run_next_operation());
    let state = app.validation().expect("ashell validation error");
    assert_eq!(state.component, Component::Ashell);
    assert!(state.result.is_err());
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    assert_eq!(
        std::fs::read(&ashell_path).expect("read unchanged ashell"),
        b"position = \"Top\"\n"
    );

    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Applying)
    );
    assert!(app.run_next_operation());
    assert!(!app.is_pending_operation(Component::Niri));
    let state = app.validation().expect("niri validation state");
    assert_eq!(state.component, Component::Niri);
    assert!(state.result.as_ref().is_ok_and(|report| report.is_valid()));
    assert!(
        std::fs::read_to_string(&niri_path)
            .expect("read applied niri")
            .contains("gaps 12")
    );
    assert!(
        !app.run_next_operation(),
        "duplicate apply must not queue extra work"
    );
}

#[cfg(unix)]
#[test]
fn async_overwrite_confirmation_reuses_validation_and_writes_draft() {
    let (script, marker) = counting_validator("deferred-overwrite");
    let path = temp_config("deferred-overwrite-config", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    std::fs::write(&path, b"position = \"Left\"\n").expect("external write");

    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Applying)
    );
    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert!(app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read external change"),
        b"position = \"Left\"\n"
    );
    assert_eq!(validation_calls(&marker), 1);

    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Ashell));
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating),
        "overwrite cache verification runs in the worker"
    );
    assert!(
        app.run_next_operation(),
        "overwrite cache verification completes"
    );
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Applying),
        "overwrite cache hit applies asynchronously after verification"
    );
    assert!(app.run_next_operation());
    assert_eq!(
        validation_calls(&marker),
        1,
        "overwrite confirmation reuses cached validation"
    );
    assert_eq!(
        std::fs::read(&path).expect("read overwritten config"),
        b"position = \"Bottom\"\n"
    );
    assert!(!app.is_dirty(Component::Ashell));
}

#[cfg(unix)]
#[test]
fn deferred_draft_rendering_coalesces_edits_and_flushes_before_apply() {
    let (script, _marker) = counting_validator("debounce-draft");
    let path = temp_config("debounce-draft-config", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    for value in ["Bottom", "Left", "Right"] {
        let _ = app.update(Message::AshellText(AshellField::Position, value.to_owned()));
    }
    assert!(app.draft_render_pending(Component::Ashell));
    assert_eq!(
        app.draft_render_count(Component::Ashell),
        0,
        "rapid edits must not render per keystroke"
    );
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(!app.draft_render_pending(Component::Ashell));
    assert_eq!(
        app.draft_render_count(Component::Ashell),
        1,
        "debounced flush renders once"
    );
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("Right"), "{draft}");
    assert!(!draft.contains("Bottom"), "{draft}");
    assert!(app.is_dirty(Component::Ashell));

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    assert_eq!(app.draft_render_count(Component::Ashell), 1);
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(
        !app.draft_render_pending(Component::Ashell),
        "apply must flush pending draft"
    );
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("Bottom"), "{draft}");
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps < 5, "unexpected extra operations: {steps}");
    }
    assert!(steps >= 2, "validation and apply must both run");
    assert_eq!(
        std::fs::read(&path).expect("read applied config"),
        b"position = \"Bottom\"\n"
    );
    assert!(!app.is_dirty(Component::Ashell));
}

#[test]
fn debounce_generation_restarts_trailing_timer_and_flushes_deterministically() {
    let path = temp_config("debounce-generation", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path);
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let first = app.draft_render_generation();
    assert!(app.draft_render_pending(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Left".to_owned(),
    ));
    let second = app.draft_render_generation();
    assert!(second > first, "each edit must change the subscription key");
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Right".to_owned(),
    ));
    let third = app.draft_render_generation();
    assert!(third > second);
    assert_eq!(app.draft_render_count(Component::Ashell), 0);

    let _ = app.update(Message::FlushPendingDrafts);
    assert!(!app.draft_render_pending(Component::Ashell));
    assert_eq!(app.draft_render_count(Component::Ashell), 1);
    assert_eq!(app.draft_render_generation(), third);
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("Right"), "{draft}");

    let _ = app.update(Message::AshellText(AshellField::Position, "Top".to_owned()));
    let fourth = app.draft_render_generation();
    assert!(fourth > third);
    assert!(app.draft_render_pending(Component::Ashell));
    let _ = app.draft(Component::Ashell);
    assert!(
        !app.draft_render_pending(Component::Ashell),
        "accessor flush must bypass the trailing timer"
    );
    assert_eq!(app.draft_render_count(Component::Ashell), 2);
}

#[cfg(unix)]
#[test]
fn debounced_rendering_preserves_invalid_input_error_until_recovery() {
    let (script, _marker) = counting_validator("debounce-invalid");
    let source = b"language = \"en-US\"\n\n[system_info]\nindicators = [\"Cpu\"]\n";
    let path = temp_config("debounce-invalid-config", source);
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Language,
        "it-IT".to_owned(),
    ));
    assert_eq!(app.draft_render_count(Component::Ashell), 0);
    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[broken".to_owned(),
    ));
    assert!(app.draft_render_pending(Component::Ashell));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(!app.draft_render_pending(Component::Ashell));
    assert!(
        app.form_error(Component::Ashell).is_some(),
        "invalid input error must survive debounced flush"
    );
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("it-IT"), "{draft}");
    assert!(draft.contains("Cpu"), "{draft}");
    assert!(!draft.contains("broken"), "{draft}");

    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(
        app.pending_phase(Component::Ashell).is_none(),
        "invalid form must block apply before spawning work"
    );
    assert!(!app.run_next_operation());
    assert_eq!(std::fs::read(&path).expect("read unchanged"), source);

    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[\"Cpu\", \"Memory\"]".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_none());
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("it-IT"), "{draft}");
    assert!(draft.contains("Memory"), "{draft}");
    let _ = app.update(Message::Apply(Component::Ashell));
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps < 5, "unexpected extra operations: {steps}");
    }
    let rendered = std::fs::read_to_string(&path).expect("read recovered config");
    assert!(rendered.contains("it-IT"), "{rendered}");
    assert!(rendered.contains("Memory"), "{rendered}");
}

#[cfg(unix)]
#[test]
fn pending_apply_aborts_when_draft_changes_during_validation() {
    let (script, _marker) = counting_validator("stale-validation");
    let path = temp_config("stale-validation-config", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Left".to_owned(),
    ));

    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert!(
        !app.run_next_operation(),
        "stale snapshot must not start an apply job"
    );
    assert_eq!(
        std::fs::read(&path).expect("read unchanged"),
        b"position = \"Top\"\n"
    );

    let _ = app.update(Message::Apply(Component::Ashell));
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps < 5, "unexpected extra operations: {steps}");
    }
    assert_eq!(
        std::fs::read(&path).expect("read applied newer draft"),
        b"position = \"Left\"\n"
    );
    assert!(!app.is_dirty(Component::Ashell));
}

#[cfg(unix)]
#[test]
fn applying_newer_edits_after_apply_completes_preserves_dirty_draft() {
    let (script, _marker) = counting_validator("stale-apply-write");
    let path = temp_config("stale-apply-write-config", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Applying)
    );
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Right".to_owned(),
    ));

    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert_eq!(
        std::fs::read(&path).expect("read applied snapshot"),
        b"position = \"Bottom\"\n"
    );
    assert!(
        app.is_dirty(Component::Ashell),
        "newer edit must stay dirty after apply completion"
    );
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("Right"), "{draft}");
    assert!(!draft.contains("Bottom"), "{draft}");
}

#[test]
fn deferred_apps_write_completes_after_update() {
    let root = temp_root("apps-deferred-cache");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(&mimeapps, b"").expect("write mimeapps");
    write_desktop(&root, "firefox.desktop", "Firefox", "text/html;");
    let mut args = args();
    args.mimeapps_config = Some(mimeapps.clone());
    let mut app = App::for_test_deferred(args, apps_detection());
    app.set_apps_data_roots(Some(root.join("data-home")), Vec::new());
    let _ = app.update(Message::OpenApps);
    assert_eq!(app.section(), Section::Apps);
    assert!(app.apps_loading(), "open must queue a discovery worker");
    assert!(app.apps_view_snapshot().is_none());
    app.render_content_for_test();
    assert!(app.has_pending_work());
    assert!(
        app.run_next_operation(),
        "deferred apps discovery job must be queued"
    );
    assert!(!app.apps_loading());
    assert!(!app.has_pending_work());
    assert_eq!(app.apps_cache_loads(), 1);
    assert_eq!(app.apps_index_builds(), 1);
    assert!(app.apps_view_snapshot().is_some());

    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));
    assert_eq!(
        std::fs::read_to_string(&mimeapps).expect("read before worker"),
        ""
    );
    let _ = app.update(Message::AppsSetRole(0, "other.desktop".to_owned()));
    assert!(
        app.apps_error().is_some(),
        "second edit while a write is pending must be visibly rejected"
    );
    assert!(
        app.run_next_operation(),
        "deferred apps apply job must be queued"
    );
    assert!(!app.run_next_operation(), "duplicate write must be ignored");
    assert!(!app.apps_loading());
    assert!(!app.has_pending_work());
    assert_eq!(app.apps_cache_loads(), 2);
    assert_eq!(app.apps_index_builds(), 1);
    assert_eq!(app.apps_mime_refreshes(), 1);
    let rendered = std::fs::read_to_string(&mimeapps).expect("read after worker");
    assert!(rendered.contains("text/html=firefox.desktop"), "{rendered}");
    assert!(!rendered.contains("other.desktop"), "{rendered}");
}

#[test]
fn threaded_apps_open_and_write_run_off_thread_and_reuse_index() {
    let root = temp_root("apps-threaded-cache");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(&mimeapps, b"").expect("write mimeapps");
    write_desktop(&root, "firefox.desktop", "Firefox", "text/html;");
    let mut args = args();
    args.mimeapps_config = Some(mimeapps.clone());
    let mut app = App::for_test_threaded(args, apps_detection());
    app.set_apps_data_roots(Some(root.join("data-home")), Vec::new());

    let _ = app.update(Message::OpenApps);
    assert!(app.apps_loading());
    assert!(app.has_pending_work());
    assert!(app.apps_view_snapshot().is_none());
    assert!(
        app.wait_for_operation(Duration::from_secs(5)),
        "threaded discovery must complete"
    );
    assert!(!app.apps_loading());
    assert_eq!(app.apps_cache_loads(), 1);
    assert_eq!(app.apps_index_builds(), 1);
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        Vec::<String>::new()
    );

    write_desktop(&root, "late.desktop", "Late", "application/x-late;");
    let _ = app.update(Message::AppsSetType(
        "text/html".to_owned(),
        "firefox.desktop".to_owned(),
    ));
    assert!(app.wait_for_operation(Duration::from_secs(5)));
    assert!(!app.apps_loading());
    assert!(!app.has_pending_work());
    assert_eq!(app.apps_index_builds(), 1, "write must reuse desktop index");
    assert_eq!(app.apps_mime_refreshes(), 1);
    assert_eq!(app.apps_cache_loads(), 2);
    let rendered = std::fs::read_to_string(&mimeapps).expect("read mimeapps");
    assert!(rendered.contains("text/html=firefox.desktop"), "{rendered}");
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["text/html"]
    );
    let _ = app.update(Message::AppsSearch("X-LATE".to_owned()));
    assert!(
        app.apps_view_snapshot().unwrap().filtered_mimes.is_empty(),
        "late desktop entry must not be discovered by a write refresh"
    );
}

#[cfg(unix)]
#[test]
fn toml_form_cache_ashell_reuses_and_invalidates_on_lifecycle() {
    let source = b"# keep\nunknown_key = 7\nposition = \"Top\"\n";
    let (script, _marker) = counting_validator("toml-cache-ashell");
    let path = temp_config("toml-cache-ashell-config", source);
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(app.form_cache_builds(Component::Ashell), 1);

    for (value, expected) in [
        ("Bottom", "# keep\nunknown_key = 7\nposition = \"Bottom\"\n"),
        ("Left", "# keep\nunknown_key = 7\nposition = \"Left\"\n"),
    ] {
        let _ = app.update(Message::AshellText(AshellField::Position, value.to_owned()));
        let _ = app.update(Message::FlushPendingDrafts);
        assert_eq!(app.form_cache_builds(Component::Ashell), 1);
        let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
        assert_eq!(draft, expected);
    }

    let _ = app.update(Message::SetLanguage("it-IT".to_owned()));
    let _ = app.update(Message::ShowOverview);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(
        app.form_cache_builds(Component::Ashell),
        1,
        "language and component switches must keep the baseline cache"
    );
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Right".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Ashell), 1);

    let _ = app.update(Message::Reload(Component::Ashell));
    assert_eq!(app.form_cache_builds(Component::Ashell), 2);
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert_eq!(draft, String::from_utf8_lossy(source));

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(app.form_cache_builds(Component::Ashell), 3);
    assert!(!app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read applied ashell"),
        b"# keep\nunknown_key = 7\nposition = \"Bottom\"\n"
    );

    std::fs::write(&path, b"# external\nposition = \"External\"\n").expect("external write");
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Right".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(app.form_cache_builds(Component::Ashell), 3);
    assert!(app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read external"),
        b"# external\nposition = \"External\"\n"
    );
    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Ashell));
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(app.form_cache_builds(Component::Ashell), 4);
    assert!(!app.is_dirty(Component::Ashell));
    assert_eq!(
        std::fs::read(&path).expect("read overwritten"),
        b"# keep\nunknown_key = 7\nposition = \"Right\"\n"
    );
}

#[test]
fn toml_form_cache_greetd_reuses_cache_and_retains_invalid_draft() {
    let source = b"# greetd keep\n[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\nunknown_key = \"keep\"\n";
    let path = temp_config("toml-cache-greetd-config", source);
    let mut args = args();
    args.greetd_config = Some(path.clone());
    let detection = Detection {
        greetd: Some(PathBuf::from("/bin/greetd")),
        greetd_validate: Some(greetd_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Greetd));
    assert_eq!(app.form_cache_builds(Component::Greetd), 1);

    let _ = app.update(Message::GreetdText(
        GreetdField::DefaultCommand,
        "agreety --cmd /bin/zsh".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Greetd), 1);
    let draft = String::from_utf8(app.draft(Component::Greetd).unwrap().to_vec()).unwrap();
    assert!(draft.contains("# greetd keep"), "{draft}");
    assert!(draft.contains("unknown_key = \"keep\""), "{draft}");
    assert!(draft.contains("/bin/zsh"), "{draft}");

    let _ = app.update(Message::GreetdText(
        GreetdField::DefaultUser,
        "nobody".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Greetd), 1);
    let previous = String::from_utf8(app.draft(Component::Greetd).unwrap().to_vec()).unwrap();
    assert!(previous.contains("user = \"nobody\""), "{previous}");

    let _ = app.update(Message::GreetdText(
        GreetdField::TerminalVt,
        "bogus".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(app.form_error(Component::Greetd).is_some());
    assert_eq!(app.form_cache_builds(Component::Greetd), 1);
    let draft = String::from_utf8(app.draft(Component::Greetd).unwrap().to_vec()).unwrap();
    assert_eq!(draft, previous);
    assert!(!draft.contains("bogus"), "{draft}");

    let _ = app.update(Message::GreetdText(
        GreetdField::TerminalVt,
        "next".to_owned(),
    ));
    assert!(app.form_error(Component::Greetd).is_none());
    let draft = String::from_utf8(app.draft(Component::Greetd).unwrap().to_vec()).unwrap();
    assert!(draft.contains("vt = \"next\""), "{draft}");
    assert_eq!(app.form_cache_builds(Component::Greetd), 1);

    let _ = app.update(Message::Reload(Component::Greetd));
    assert_eq!(app.form_cache_builds(Component::Greetd), 2);
    let draft = String::from_utf8(app.draft(Component::Greetd).unwrap().to_vec()).unwrap();
    assert_eq!(draft, String::from_utf8_lossy(source));
}

#[test]
fn toml_form_cache_regreet_reuses_cache_and_retains_invalid_draft() {
    let source = b"# regreet keep\n[background]\npath = \"/old.jpg\"\nunknown_field = \"keep\"\n\n[widget.clock]\nlabel_width = 150\n";
    let path = temp_config("toml-cache-regreet-config", source);
    let mut args = args();
    args.regreet_config = Some(path.clone());
    let detection = Detection {
        regreet: Some(PathBuf::from("/bin/regreet")),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Regreet));
    assert_eq!(app.form_cache_builds(Component::Regreet), 1);

    let _ = app.update(Message::RegreetText(
        RegreetField::Greeting,
        "Welcome back".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Regreet), 1);
    let draft = String::from_utf8(app.draft(Component::Regreet).unwrap().to_vec()).unwrap();
    assert!(draft.contains("# regreet keep"), "{draft}");
    assert!(draft.contains("unknown_field = \"keep\""), "{draft}");
    assert!(draft.contains("Welcome back"), "{draft}");

    let _ = app.update(Message::RegreetText(
        RegreetField::BackgroundPath,
        "/new.jpg".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Regreet), 1);
    let previous = String::from_utf8(app.draft(Component::Regreet).unwrap().to_vec()).unwrap();
    assert!(previous.contains("/new.jpg"), "{previous}");

    let _ = app.update(Message::RegreetText(
        RegreetField::BackgroundFit,
        "Stretch".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(app.form_error(Component::Regreet).is_some());
    assert_eq!(app.form_cache_builds(Component::Regreet), 1);
    let draft = String::from_utf8(app.draft(Component::Regreet).unwrap().to_vec()).unwrap();
    assert_eq!(draft, previous);
    assert!(!draft.contains("Stretch"), "{draft}");

    let _ = app.update(Message::RegreetText(
        RegreetField::BackgroundFit,
        "Contain".to_owned(),
    ));
    assert!(app.form_error(Component::Regreet).is_none());
    let draft = String::from_utf8(app.draft(Component::Regreet).unwrap().to_vec()).unwrap();
    assert!(draft.contains("fit = \"Contain\""), "{draft}");
    assert_eq!(app.form_cache_builds(Component::Regreet), 1);

    let _ = app.update(Message::Reload(Component::Regreet));
    assert_eq!(app.form_cache_builds(Component::Regreet), 2);
    let draft = String::from_utf8(app.draft(Component::Regreet).unwrap().to_vec()).unwrap();
    assert_eq!(draft, String::from_utf8_lossy(source));
}

#[test]
fn toml_form_cache_veila_reuses_cache_and_retains_invalid_draft() {
    let source = b"# veila keep\ntheme = \"normandy\"\nunknown_top = 1\n\n[background]\nmode = \"solid\"\ncolor = [1, 2, 3]\nunknown_bg = \"keep\"\n";
    let path = temp_config("toml-cache-veila-config", source);
    let mut args = args();
    args.veila_config = Some(path.clone());
    let detection = Detection {
        veila: Some(PathBuf::from("/bin/veila")),
        veila_validate: Some(veila_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Veila));
    assert_eq!(app.form_cache_builds(Component::Veila), 1);

    let _ = app.update(Message::VeilaText(
        VeilaField::Theme,
        "catppuccin".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Veila), 1);
    let draft = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
    assert!(draft.contains("# veila keep"), "{draft}");
    assert!(draft.contains("unknown_top = 1"), "{draft}");
    assert!(draft.contains("unknown_bg = \"keep\""), "{draft}");
    assert!(draft.contains("catppuccin"), "{draft}");

    veila_set_text(&mut app, "background.color", "[25, 30, 42]");
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.form_cache_builds(Component::Veila), 1);
    let previous = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
    assert!(previous.contains("[25, 30, 42]"), "{previous}");

    let _ = app.update(Message::VeilaText(
        VeilaField::Theme,
        "bad\nvalue".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(app.form_error(Component::Veila).is_some());
    assert_eq!(app.form_cache_builds(Component::Veila), 1);
    let draft = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
    assert_eq!(draft, previous);

    let _ = app.update(Message::VeilaText(VeilaField::Theme, "tokyo".to_owned()));
    assert!(app.form_error(Component::Veila).is_none());
    let draft = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
    assert!(draft.contains("tokyo"), "{draft}");
    assert_eq!(app.form_cache_builds(Component::Veila), 1);

    let _ = app.update(Message::Reload(Component::Veila));
    assert_eq!(app.form_cache_builds(Component::Veila), 2);
    let draft = String::from_utf8(app.draft(Component::Veila).unwrap().to_vec()).unwrap();
    assert_eq!(draft, String::from_utf8_lossy(source));
}

#[cfg(unix)]
fn awww_harness_opts(
    name: &str,
    source: &[u8],
    threaded: bool,
    image: Option<PathBuf>,
    validator: Option<PathBuf>,
) -> (App, PathBuf, PathBuf, PathBuf) {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let niri = temp_niri(&format!("{name}-niri"), source);
    let image = image.unwrap_or_else(|| test_image(name));
    let (awww, marker) = fake_awww(name);
    let validator = validator
        .unwrap_or_else(|| workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri"));
    let mut args = args();
    args.niri_config = Some(niri.clone());
    let detection = Detection {
        niri: Some(validator),
        awww: Some(awww),
        ..Detection::default().with_feature(Feature::LegacyAwww, true)
    };
    let mut app = if threaded {
        App::for_test_threaded(args, detection)
    } else {
        App::for_test_deferred(args, detection)
    };
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    (app, niri, image, marker)
}

#[cfg(unix)]
fn awww_harness(name: &str, source: &[u8], threaded: bool) -> (App, PathBuf, PathBuf, PathBuf) {
    awww_harness_opts(name, source, threaded, None, None)
}

#[cfg(unix)]
fn run_all_deferred(app: &mut App, max: usize) {
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps <= max, "unexpected deferred operations: {steps}");
    }
}

#[cfg(unix)]
const AWWW_BASE_NIRI: &[u8] = b"layout {\n    gaps 8\n}\nspawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n";

#[cfg(unix)]
#[test]
fn slow_fake_awww_times_out_and_clears_pending_runtime() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("awww-timeout");
    let image = root.join("wall.png");
    std::fs::write(&image, b"png").expect("write image");
    let slow = root.join("awww");
    std::fs::write(&slow, b"#!/bin/sh\nsleep 30\n").expect("write slow awww");
    std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755))
        .expect("chmod slow awww");
    let niri = temp_niri("awww-timeout-niri", AWWW_BASE_NIRI);
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let validator = workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri");
    let mut args = args();
    args.niri_config = Some(niri);
    let mut app = App::for_test_deferred(
        args,
        Detection {
            niri: Some(validator),
            awww: Some(slow),
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    app.set_awww_timeout_for_test(Duration::from_millis(100));
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    let start = Instant::now();

    let _ = app.update(Message::AwwwApply);
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps <= 5, "unexpected deferred operations: {steps}");
    }

    assert!(steps >= 3, "validation, apply, and runtime must run");
    assert!(
        app.pending_phase(Component::Niri).is_none(),
        "timeout must clear pending runtime"
    );
    assert!(!app.has_pending_work());
    assert!(
        app.awww_error()
            .is_some_and(|error| error.contains("timed out")),
        "{:?}",
        app.awww_error()
    );
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "slow awww timeout took {:?}",
        start.elapsed()
    );
}

#[cfg(unix)]
#[test]
fn awww_apply_stale_validation_reports_error_and_retry_keeps_wallpaper_and_gaps() {
    let (mut app, niri, image, marker) =
        awww_harness("awww-apply-stale-validation", AWWW_BASE_NIRI, false);
    let _ = app.update(Message::AwwwApply);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(app.awww_error().is_some());
    assert!(!app.has_pending_awww());
    assert!(!marker.exists());
    assert_eq!(
        std::fs::read(&niri).expect("niri unchanged"),
        AWWW_BASE_NIRI
    );

    let _ = app.update(Message::AwwwApply);
    run_all_deferred(&mut app, 5);
    let rendered = std::fs::read_to_string(&niri).expect("niri applied");
    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("awww-daemon"), "{rendered}");
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(!rendered.contains("/old.jpg"), "{rendered}");
    assert!(marker.exists());
    assert!(!app.is_dirty(Component::Niri));
    assert!(app.awww_notice().is_some());
}

#[cfg(unix)]
#[test]
fn awww_apply_edit_during_apply_keeps_wallpaper_and_newer_gaps() {
    let (mut app, niri, image, marker) =
        awww_harness("awww-apply-during-apply", AWWW_BASE_NIRI, true);
    let _ = app.update(Message::AwwwApply);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    assert!(app.wait_for_operation(Duration::from_secs(5)));
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Applying)
    );
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    assert!(app.wait_for_operation(Duration::from_secs(5)));
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Runtime)
    );
    assert!(app.is_dirty(Component::Niri));
    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    assert!(
        std::fs::read_to_string(&niri)
            .expect("applied snapshot")
            .contains(&canonical.display().to_string())
    );
    assert!(app.wait_for_operation(Duration::from_secs(5)));
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(marker.exists());

    let _ = app.update(Message::Apply(Component::Niri));
    assert!(app.wait_for_operation(Duration::from_secs(5)));
    assert!(app.wait_for_operation(Duration::from_secs(5)));
    let rendered = std::fs::read_to_string(&niri).expect("second apply");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("awww-daemon"), "{rendered}");
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(!rendered.contains("/old.jpg"), "{rendered}");
    assert!(!app.is_dirty(Component::Niri));
}

#[cfg(unix)]
#[test]
fn awww_remove_stale_validation_reports_error_and_retry_removes_entries() {
    let source = b"layout {\n    gaps 8\n}\nspawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\nspawn-at-startup \"foot\"\n";
    let (mut app, niri, _image, marker) = awww_harness("awww-remove-stale", source, false);
    let _ = app.update(Message::AwwwRemove);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    assert!(app.run_next_operation());
    assert!(app.awww_error().is_some());
    assert!(!app.has_pending_awww());
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(!marker.exists());
    let unchanged = std::fs::read_to_string(&niri).expect("niri unchanged");
    assert!(unchanged.contains("awww"), "{unchanged}");

    let _ = app.update(Message::AwwwRemove);
    run_all_deferred(&mut app, 5);
    let rendered = std::fs::read_to_string(&niri).expect("removed entries");
    assert!(!rendered.contains("awww"), "{rendered}");
    assert!(rendered.contains("foot"), "{rendered}");
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(!app.is_dirty(Component::Niri));
    assert!(app.awww_notice().is_some());
}

#[cfg(unix)]
#[test]
fn awww_remove_edit_during_apply_keeps_removal_and_newer_gaps() {
    let source = b"layout {\n    gaps 8\n}\nspawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\nspawn-at-startup \"foot\"\n";
    let (mut app, niri, _image, marker) = awww_harness("awww-remove-during-apply", source, false);
    let _ = app.update(Message::AwwwRemove);
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Applying)
    );
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(app.is_dirty(Component::Niri));
    assert!(!marker.exists());
    let snapshot = std::fs::read_to_string(&niri).expect("removal snapshot");
    assert!(!snapshot.contains("awww"), "{snapshot}");
    assert!(snapshot.contains("gaps 8"), "{snapshot}");

    let _ = app.update(Message::Apply(Component::Niri));
    run_all_deferred(&mut app, 5);
    let rendered = std::fs::read_to_string(&niri).expect("second apply");
    assert!(!rendered.contains("awww"), "{rendered}");
    assert!(rendered.contains("foot"), "{rendered}");
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(!app.is_dirty(Component::Niri));
}

#[cfg(unix)]
#[test]
fn awww_confirm_stale_validation_reports_error_and_retry_keeps_wallpaper_and_gaps() {
    let (mut app, niri, image, marker) = awww_harness("awww-confirm-stale", AWWW_BASE_NIRI, false);
    let external = b"layout {\n    gaps 9\n}\nspawn-at-startup \"foot\"\n";
    std::fs::write(&niri, external).expect("external niri change");
    let _ = app.update(Message::AwwwApply);
    assert!(app.run_next_operation());
    assert!(app.run_next_operation());
    assert!(app.has_pending_awww());
    assert_eq!(std::fs::read(&niri).expect("external unchanged"), external);

    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "14".to_owned()));
    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Niri));
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "22".to_owned()));
    assert!(app.run_next_operation());
    assert!(app.awww_error().is_some());
    assert!(!app.has_pending_awww());
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(!marker.exists());
    assert_eq!(std::fs::read(&niri).expect("external unchanged"), external);

    let _ = app.update(Message::AwwwApply);
    run_all_deferred(&mut app, 6);
    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Niri));
    let _ = app.update(Message::Confirm(confirm));
    run_all_deferred(&mut app, 6);
    let rendered = std::fs::read_to_string(&niri).expect("overwritten niri");
    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("awww-daemon"), "{rendered}");
    assert!(rendered.contains("gaps 22"), "{rendered}");
    assert!(!rendered.contains("foot"), "{rendered}");
    assert!(!app.has_pending_awww());
    assert!(marker.exists());
}

#[cfg(unix)]
#[test]
fn awww_confirm_edit_during_apply_runs_runtime_and_keeps_newer_edits() {
    let (mut app, niri, image, marker) =
        awww_harness("awww-confirm-during-apply", AWWW_BASE_NIRI, false);
    let external = b"layout {\n    gaps 9\n}\nspawn-at-startup \"foot\"\n";
    std::fs::write(&niri, external).expect("external niri change");
    let _ = app.update(Message::AwwwApply);
    assert!(app.run_next_operation());
    assert!(app.run_next_operation());
    assert!(app.has_pending_awww());

    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Niri));
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    assert!(app.run_next_operation(), "cached validation worker");
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Applying)
    );
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "26".to_owned()));
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Runtime)
    );
    assert!(app.is_dirty(Component::Niri));
    assert!(app.awww_error().is_none());
    assert!(app.run_next_operation());
    assert!(marker.exists());
    assert!(app.pending_phase(Component::Niri).is_none());

    let _ = app.update(Message::Apply(Component::Niri));
    run_all_deferred(&mut app, 5);
    let rendered = std::fs::read_to_string(&niri).expect("second apply");
    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("awww-daemon"), "{rendered}");
    assert!(rendered.contains("gaps 26"), "{rendered}");
    assert!(!app.is_dirty(Component::Niri));
}

#[cfg(unix)]
#[test]
fn awww_recorded_image_still_checks_validation_and_external_change() {
    let image = test_image("awww-recorded");
    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    let source = format!(
        "layout {{\n    gaps 8\n}}\nspawn-at-startup \"awww-daemon\"\nspawn-at-startup \"awww\" \"img\" \"{}\"\n",
        canonical.display()
    );
    let (script, calls) = counting_validator("awww-recorded-validator");
    let (mut app, niri, _image, marker) = awww_harness_opts(
        "awww-recorded",
        source.as_bytes(),
        false,
        Some(image),
        Some(script),
    );
    let external = b"layout {\n    gaps 9\n}\nspawn-at-startup \"foot\"\n";
    std::fs::write(&niri, external).expect("external niri change");
    let _ = app.update(Message::AwwwApply);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Applying)
    );
    assert_eq!(validation_calls(&calls), 1);
    assert!(app.run_next_operation());
    assert!(app.has_pending_awww());
    assert_eq!(std::fs::read(&niri).expect("external unchanged"), external);
    assert!(!marker.exists());

    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Niri));
    let _ = app.update(Message::Confirm(confirm));
    run_all_deferred(&mut app, 5);
    let rendered = std::fs::read_to_string(&niri).expect("overwritten niri");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(rendered.contains("gaps 8"), "{rendered}");
    assert!(!rendered.contains("foot"), "{rendered}");
    assert!(marker.exists());
    assert_eq!(validation_calls(&calls), 1, "cached validation is reused");
}

#[cfg(unix)]
#[test]
fn awww_detection_refresh_aborts_pending_request_and_clears_state() {
    let (mut app, niri, _image, marker) =
        awww_harness("awww-detection-abort", AWWW_BASE_NIRI, false);
    let _ = app.update(Message::AwwwApply);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    app.set_detection(Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        niri: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
        ),
        awww: Some(fake_awww("awww-detection-abort").0),
        ..Detection::default().with_feature(Feature::LegacyAwww, true)
    });
    assert!(app.run_next_operation());
    assert!(app.awww_error().is_some());
    assert!(!app.has_pending_awww());
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(!marker.exists());
    assert_eq!(std::fs::read(&niri).expect("unchanged"), AWWW_BASE_NIRI);
}

#[cfg(unix)]
#[test]
fn close_and_quit_refuse_pending_work_and_allow_after_completion() {
    let (script, marker) = counting_validator("close-pending");
    let path = temp_config("close-pending-config", b"position = \"Top\"\n");
    let mut args = args();
    args.ashell_config = Some(path.clone());
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let main = app.main_window().expect("main window");
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::Quit);
    assert!(app.shutdown_refused());
    assert!(app.has_pending_work());
    let _ = app.update(Message::WindowCloseRequested(main));
    assert!(app.shutdown_refused());
    assert_eq!(app.main_window(), Some(main));
    assert!(app.run_next_operation());
    assert!(!app.has_pending_work());
    let _ = app.update(Message::Quit);
    assert!(!app.shutdown_refused());

    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Applying)
    );
    let _ = app.update(Message::WindowCloseRequested(main));
    assert!(app.shutdown_refused());
    assert!(app.is_dirty(Component::Ashell));
    let confirm = confirm_window(&mut app, ConfirmKind::DiscardAndQuit);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.shutdown_refused());
    assert!(app.is_dirty(Component::Ashell));
    assert!(app.run_next_operation());
    assert!(!app.has_pending_work());
    let _ = app.update(Message::WindowCloseRequested(main));
    assert!(!app.shutdown_refused());
    assert_eq!(validation_calls(&marker), 2);
}

#[cfg(unix)]
#[test]
fn raffi_addon_failure_restores_old_draft_only_without_newer_edits() {
    let source = b"version: 1\ngeneral:\n  theme: dark\naddons:\n  clipboard:\n    enabled: true\n    max_items: 20\n";
    let path = temp_config("raffi-addon-rollback", source);
    let mut args = args();
    args.raffi_config = Some(path.clone());
    let detection = Detection {
        raffi: Some(PathBuf::from("/bin/raffi")),
        raffi_validate: Some(raffi_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiAddon("clipboard".to_owned(), false));
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Raffi),
        Some(PendingPhase::Applying)
    );
    std::fs::remove_file(&path).expect("remove config");
    std::fs::create_dir(&path).expect("replace config with directory");
    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Raffi).is_none());
    assert_eq!(app.draft(Component::Raffi).unwrap(), source.as_slice());
    assert!(!app.is_dirty(Component::Raffi));
    assert!(app.form_error(Component::Raffi).is_some());
    let _ = std::fs::remove_dir(&path);
}

#[test]
fn raffi_addon_failure_preserves_newer_edits_during_apply() {
    let source = b"version: 1\ngeneral:\n  theme: dark\naddons:\n  clipboard:\n    enabled: true\n    max_items: 20\n";
    let path = temp_config("raffi-addon-preserve", source);
    let mut args = args();
    args.raffi_config = Some(path.clone());
    let detection = Detection {
        raffi: Some(PathBuf::from("/bin/raffi")),
        raffi_validate: Some(raffi_validator()),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Raffi));
    let _ = app.update(Message::RaffiAddon("clipboard".to_owned(), false));
    assert!(app.run_next_operation());
    assert_eq!(
        app.pending_phase(Component::Raffi),
        Some(PendingPhase::Applying)
    );
    let _ = app.update(Message::RaffiText(RaffiField::FontSize, "24".to_owned()));
    std::fs::remove_file(&path).expect("remove config");
    std::fs::create_dir(&path).expect("replace config with directory");
    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Raffi).is_none());
    let draft = String::from_utf8(app.draft(Component::Raffi).unwrap().to_vec()).unwrap();
    assert!(draft.contains("enabled: false"), "{draft}");
    assert!(draft.contains("font_size: 24"), "{draft}");
    assert!(app.is_dirty(Component::Raffi));
    assert!(app.form_error(Component::Raffi).is_some());
    let _ = std::fs::remove_dir(&path);
}

#[test]
fn stale_custom_module_delete_confirm_does_not_delete_wrong_entry() {
    let source = b"[[CustomModule]]\nname = \"alpha\"\ncommand = \"a\"\n\n[[CustomModule]]\nname = \"beta\"\ncommand = \"b\"\n";
    let path = temp_config("custom-module-stale-confirm", source);
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let generation = app.custom_module_generation();
    let stale = confirm_window(
        &mut app,
        ConfirmKind::DeleteCustomModule {
            index: 0,
            generation,
        },
    );
    let _ = app.update(Message::CustomModuleMove(0, 1));
    let _ = app.update(Message::Confirm(stale));
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(draft.contains("alpha"), "{draft}");
    assert!(draft.contains("beta"), "{draft}");
    assert_eq!(std::fs::read(&path).expect("unchanged"), source);

    let generation = app.custom_module_generation();
    let fresh = confirm_window(
        &mut app,
        ConfirmKind::DeleteCustomModule {
            index: 0,
            generation,
        },
    );
    let _ = app.update(Message::Confirm(fresh));
    let draft = String::from_utf8(app.draft(Component::Ashell).unwrap().to_vec()).unwrap();
    assert!(!draft.contains("beta"), "{draft}");
    assert!(draft.contains("alpha"), "{draft}");
}

#[cfg(unix)]
#[test]
fn replacing_validator_same_path_invalidates_cache_and_blocks_apply() {
    use std::os::unix::fs::PermissionsExt;

    let directory = temp_root("validator-replace");
    let marker = directory.join("calls");
    let script = directory.join("ashell-validate");
    let valid = format!(
        "#!/bin/sh\nprintf x >> '{}'\necho '{{\"valid\":true,\"errors\":[],\"warnings\":[]}}'\n",
        marker.display()
    );
    std::fs::write(&script, valid).expect("write valid validator");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("chmod validator");
    let (mut app, path) = ashell_cache_app("validator-replace-config", script.clone());
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&marker), 1);
    assert!(app.validation().is_some_and(|state| state.result.is_ok()));
    assert_eq!(app.validation_dependency_reads_for_test(), 0);

    let invalid = format!(
        "#!/bin/sh\nprintf x >> '{}'\necho '{{\"valid\":false,\"errors\":[\"new validator\"],\"warnings\":[]}}'\nexit 1\n",
        marker.display()
    );
    std::fs::write(&script, invalid).expect("replace validator content");
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(
        validation_calls(&marker),
        2,
        "cached report for old validator must be rejected"
    );
    assert_eq!(
        app.validation_dependency_reads_for_test(),
        0,
        "validator cheap check must reject before dependency I/O"
    );
    assert_eq!(
        std::fs::read(&path).expect("read unchanged"),
        b"position = \"Top\"\n"
    );
    assert!(app.is_dirty(Component::Ashell));
    assert!(
        app.validation()
            .is_some_and(|state| state.result.as_ref().is_ok_and(|report| !report.is_valid()))
    );
}

#[cfg(unix)]
#[test]
fn validation_cache_reuses_reports_per_component() {
    let (ashell_script, ashell_calls) = counting_validator("per-component-ashell");
    let (niri_script, niri_calls) = counting_validator("per-component-niri");
    let ashell_path = temp_config("per-component-ashell-config", b"position = \"Top\"\n");
    let niri_path = temp_niri("per-component-niri-config", b"layout {\n    gaps 8\n}\n");
    let mut args = args();
    args.ashell_config = Some(ashell_path);
    args.niri_config = Some(niri_path);
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(ashell_script),
        niri: Some(niri_script),
        ..Detection::default()
    };
    let mut app = App::for_test(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&ashell_calls), 1);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&niri_calls), 1);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&ashell_calls),
        1,
        "Ashell cache survives Niri validation"
    );
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "12".to_owned()));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&niri_calls), 2);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&ashell_calls), 1);
}

#[cfg(unix)]
#[test]
fn invalid_form_validation_and_stale_completion_never_display_valid() {
    let (script, marker) = counting_validator("invalid-form-validate");
    let mut args = args();
    args.ashell_config = Some(temp_config("invalid-form-config", b"position = \"Top\"\n"));
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(args.clone(), detection.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[broken".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_some());
    let _ = app.update(Message::ValidateCurrent);
    assert!(app.validation().is_some_and(|state| state.result.is_err()));
    assert_eq!(validation_calls(&marker), 0);
    assert!(app.pending_phase(Component::Ashell).is_none());

    let mut app = App::for_test_deferred(args, detection);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[broken".to_owned(),
    ));
    assert!(app.form_error(Component::Ashell).is_some());
    assert!(app.run_next_operation());
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert!(
        app.validation().is_some_and(|state| state.result.is_err()),
        "stale validator result must not override form error"
    );
    assert_eq!(validation_calls(&marker), 1);
}

const THEMING_SOURCE: &[u8] = br##"[appearance]
background_color = "#101010"
primary_color = "#112233"
success_color = "#223344"
warning_color = "#334455"
danger_color = "#445566"
text_color = "#f0f0f0"
font_name = "Noto Sans"
"##;

fn theming_detection() -> Detection {
    Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(validator()),
        ..Detection::default()
    }
}

fn theming_app(name: &str, source: &[u8]) -> (App, PathBuf, PathBuf) {
    let home = temp_root(&format!("theming-{name}"));
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).expect("create ashell config dir");
    std::fs::write(&config, source).expect("write theming config");
    let mut args = args();
    args.ashell_config = Some(config.clone());
    let mut app = App::for_test(args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    (app, home, config)
}

#[test]
fn theming_section_visibility_and_inactive_state() {
    let mut app = app_with(Detection::default());
    let _ = app.update(Message::OpenTheming);
    assert_eq!(app.section(), Section::Overview);

    let home = temp_root("theming-missing");
    let missing = home.join(".config/ashell/config.toml");
    let mut args = args();
    args.ashell_config = Some(missing);
    let mut app = App::for_test(args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home);
    let _ = app.update(Message::OpenTheming);
    assert_eq!(app.section(), Section::Theming);
    let status = app.theming_status().expect("theming status");
    assert!(!status.available);
    assert!(app.theming_snapshot().is_none());
    assert_eq!(app.current_theme(), iced::Theme::Dark);
    app.render_content_for_test();

    app.set_detection(Detection::default());
    assert_eq!(app.section(), Section::Overview);
}

#[test]
fn theming_snapshot_palette_and_global_theme() {
    let (mut app, _home, _config) = theming_app("palette", THEMING_SOURCE);
    let _ = app.update(Message::OpenTheming);
    assert_eq!(app.section(), Section::Theming);
    let snapshot = app.theming_snapshot().expect("theming snapshot");
    assert!(snapshot.dark);
    assert_eq!(snapshot.colors.primary, "#112233");
    assert_eq!(snapshot.fonts.ui, "Noto Sans");
    let status = app.theming_status().expect("theming status");
    assert!(status.available);
    assert_eq!(status.targets.len(), 26);
    for system_target in [
        "gtk3", "gtk4", "gtk2", "qt5", "qt6", "kde", "flatpak", "portal",
    ] {
        let row = status
            .targets
            .iter()
            .find(|row| row.target.as_str() == system_target)
            .expect("system target row");
        assert!(
            row.available,
            "{system_target} must be available without apps"
        );
    }
    let app_target = status
        .targets
        .iter()
        .find(|row| row.target.as_str() == "vscodium")
        .expect("app target row");
    assert!(
        !app_target.available,
        "single-app target must stay presence-gated"
    );
    assert!(app.theming_show_minimize());

    let theme = app.current_theme();
    assert_eq!(
        theme,
        iced::Theme::Dark,
        "app chrome follows GTK4 only, not the Ashell snapshot"
    );
    app.render_content_for_test();
}

#[test]
fn theming_apply_requires_confirmation_and_writes_after_confirm() {
    use desktop_settings_core::theming::{ApplyOutcome, ThemingTarget};

    let (mut app, home, config) = theming_app("confirm", THEMING_SOURCE);
    let before = std::fs::read(&config).expect("read config before");
    let _ = app.update(Message::OpenTheming);
    let settings_ini = home.join(".config/gtk-4.0/settings.ini");
    assert!(!settings_ini.exists());

    let _ = app.update(Message::ApplyTheming);
    assert!(
        !settings_ini.exists(),
        "ApplyTheming must only open confirmation"
    );
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    assert!(
        !settings_ini.exists(),
        "opening confirmation must not write"
    );
    let _ = app.update(Message::Confirm(confirm));

    assert!(!app.theming_pending());
    assert!(settings_ini.is_file(), "confirm must run the writer");
    let report = app.theming_report().expect("apply report");
    let gtk4 = report
        .results
        .iter()
        .find(|result| result.target == ThemingTarget::Gtk4)
        .expect("gtk4 result");
    assert_eq!(gtk4.outcome, ApplyOutcome::Written);
    assert!(app.theming_notice().is_some());
    assert!(app.theming_error().is_none());
    assert_eq!(std::fs::read(&config).expect("read config after"), before);
    assert!(
        std::fs::read_to_string(&settings_ini)
            .expect("read gtk4 settings")
            .contains("gtk-decoration-layout=:minimize,maximize,close")
    );
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0x11, 0x22, 0x33),
        "post-apply refresh must load the generated GTK4 palette"
    );
    app.render_content_for_test();
}

#[test]
fn theming_show_minimize_toggle_reaches_gtk_layout() {
    let (mut app, home, _config) = theming_app("minimize", THEMING_SOURCE);
    let _ = app.update(Message::OpenTheming);
    assert!(app.theming_show_minimize());
    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        false,
    ));
    assert!(!app.theming_show_minimize());
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    let settings_ini = home.join(".config/gtk-4.0/settings.ini");
    let text = std::fs::read_to_string(&settings_ini).expect("read gtk4 settings off");
    assert!(
        text.contains("gtk-decoration-layout=:maximize,close"),
        "{text}"
    );
    assert!(!text.contains(":minimize"));
    assert!(!app.theming_show_minimize());
    assert!(
        app.theming_status()
            .is_some_and(|status| !status.show_minimize)
    );
    assert!(
        !app.header_button_layout_for_test()
            .contains(WindowButton::Minimize)
    );

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        true,
    ));
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(
        std::fs::read_to_string(&settings_ini)
            .expect("read gtk4 settings on")
            .contains("gtk-decoration-layout=:minimize,maximize,close")
    );
    assert!(app.theming_show_minimize());
    assert!(
        app.header_button_layout_for_test()
            .contains(WindowButton::Minimize)
    );
}

#[test]
fn theming_apply_errors_and_target_failure_report() {
    use desktop_settings_core::theming::{ApplyOutcome, ThemingTarget};

    let (mut app, home, _config) = theming_app(
        "invalid-colors",
        b"[appearance]\nprimary_color = \"zzzzzz\"\n",
    );
    let _ = app.update(Message::OpenTheming);
    assert!(
        app.theming_error()
            .is_some_and(|error| error.contains("hex"))
    );
    assert!(app.theming_snapshot().is_none());
    assert_eq!(app.current_theme(), iced::Theme::Dark);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.theming_report().is_none());
    assert!(
        app.theming_error()
            .is_some_and(|error| error.contains("hex"))
    );
    assert!(!home.join(".config/gtk-4.0/settings.ini").exists());

    let (mut app, home, _config) = theming_app("target-failure", THEMING_SOURCE);
    let vscodium = home.join(".config/VSCodium/User/settings.json");
    std::fs::create_dir_all(vscodium.parent().unwrap()).expect("create vscodium dir");
    std::fs::write(&vscodium, "{broken").expect("write broken settings");
    let _ = app.update(Message::OpenTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    let report = app.theming_report().expect("report");
    let failed = report
        .results
        .iter()
        .find(|result| result.target == ThemingTarget::Vscodium)
        .expect("vscodium result");
    assert_eq!(failed.outcome, ApplyOutcome::Failed);
    assert!(
        app.theming_error().is_some(),
        "partial failure must surface"
    );
    assert!(app.theming_notice().is_none());
    assert!(matches!(app.current_theme(), iced::Theme::Custom(_)));
    assert!(home.join(".config/gtk-4.0/settings.ini").is_file());
    app.render_content_for_test();
}

#[test]
fn theming_theme_updates_on_reload_and_applied_ashell_only() {
    let (mut app, _home, config) = theming_app("reload-theme", THEMING_SOURCE);
    let _ = app.update(Message::OpenTheming);
    assert_eq!(
        app.current_theme(),
        iced::Theme::Dark,
        "app chrome stays on GTK4 default until theming writes gtk.css"
    );

    let changed = br##"[appearance]
primary_color = "#aa0000"
"##;
    std::fs::write(&config, changed).expect("write changed config");
    let _ = app.update(Message::ReloadTheming);
    assert_eq!(
        app.theming_snapshot().expect("snapshot").colors.primary,
        "#aa0000"
    );
    assert_eq!(
        app.current_theme(),
        iced::Theme::Dark,
        "reloading Ashell config must not change the app theme without theming apply"
    );

    let _ = app.update(Message::SelectComponent(Component::Ashell));
    app.set_draft(
        Component::Ashell,
        br##"[appearance]
primary_color = "#00ff00"
"##
        .to_vec(),
    );
    let _ = app.update(Message::OpenTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0xaa, 0x00, 0x00),
        "theming apply must derive GTK4 chrome from persisted Ashell config, not the draft"
    );

    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(
        std::fs::read_to_string(&config)
            .expect("read applied config")
            .contains("#00ff00")
    );
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0xaa, 0x00, 0x00),
        "applying Ashell config alone must not rewrite GTK4 files"
    );

    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0x00, 0xff, 0x00),
        "theming apply must write the applied Ashell palette into GTK4"
    );

    std::fs::write(
        &config,
        br##"[appearance]
primary_color = "#123456"
"##,
    )
    .expect("write external config");
    let _ = app.update(Message::Reload(Component::Ashell));
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0x00, 0xff, 0x00),
        "reloading Ashell without theming apply must keep the GTK4-derived theme"
    );

    std::fs::remove_file(&config).expect("remove config");
    let _ = app.update(Message::ReloadTheming);
    assert!(app.theming_snapshot().is_none());
    assert!(app.theming_status().is_some_and(|status| !status.available));
    assert!(
        matches!(app.current_theme(), iced::Theme::Custom(_)),
        "GTK4 palette persists after the Ashell config is removed"
    );
}

#[test]
fn theming_apply_reads_persisted_ashell_config_not_draft() {
    let (mut app, home, config) = theming_app("disk-not-draft", THEMING_SOURCE);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    app.set_draft(
        Component::Ashell,
        br##"[appearance]
primary_color = "#ff0000"
"##
        .to_vec(),
    );
    let _ = app.update(Message::OpenTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    let css = std::fs::read_to_string(home.join(".config/gtk-4.0/gtk.css")).expect("read gtk css");
    assert!(css.contains("#112233"), "persisted color missing:\n{css}");
    assert!(!css.contains("#ff0000"), "draft color leaked:\n{css}");
    assert_eq!(
        app.theming_snapshot().expect("snapshot").colors.primary,
        "#112233"
    );
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0x11, 0x22, 0x33)
    );
    assert!(
        std::fs::read_to_string(&config)
            .expect("read config")
            .contains("#112233")
    );
}

#[test]
fn theming_deferred_apply_runs_only_when_driven() {
    let home = temp_root("theming-deferred");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).expect("create config dir");
    std::fs::write(&config, THEMING_SOURCE).expect("write config");
    let mut args = args();
    args.ashell_config = Some(config);
    let mut app = App::for_test_deferred(args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::OpenTheming);
    assert!(
        app.run_next_operation(),
        "open theming queues an off-thread refresh"
    );
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.theming_pending());
    assert!(app.has_pending_work());
    let settings_ini = home.join(".config/gtk-4.0/settings.ini");
    assert!(!settings_ini.exists());

    let _ = app.update(Message::ThemingApplyFinished {
        id: u64::MAX,
        result: Err("stale".to_owned()),
    });
    assert!(app.theming_pending(), "stale result must be ignored");
    assert!(app.theming_error().is_none());

    assert!(app.run_next_operation());
    assert!(!app.theming_pending());
    assert!(!app.has_pending_work());
    assert!(settings_ini.is_file());
    assert!(app.theming_report().is_some());
}

#[cfg(unix)]
fn temp_settings(name: &str, source: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root(&format!("settings-{name}"));
    let path = root.join("config.yaml");
    if !source.is_empty() {
        std::fs::write(&path, source).expect("write settings fixture");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640))
            .expect("chmod settings fixture");
    }
    path
}

#[cfg(unix)]
fn settings_detection(path: &Path) -> Detection {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = desktop_settings_core::system_config::load_file(path)
        .map(|loaded| loaded.config)
        .unwrap_or_default();
    Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
        awww: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/awww")),
        ..Detection::default()
    }
    .with_system_config(config)
}

#[cfg(unix)]
#[test]
fn settings_page_is_accessible_when_all_features_are_disabled_and_shows_load_errors() {
    let source = "features:\n  ashell: false\n  niri: false\n  greetd: false\n  regreet: false\n  veila: false\n  stasis: false\n  raffi: false\n  awww_session: false\n  legacy_awww: false\n  theming: false\n  applications: false\n  log_notify: false\n";
    let path = temp_settings("all-disabled", source);
    let mut app_args = args();
    app_args.settings_config = Some(path.clone());
    let mut app = App::for_test(app_args, settings_detection(&path));
    let _ = app.update(Message::OpenSettings);
    assert_eq!(app.section(), Section::Settings);
    assert_eq!(app.settings_path(), path.as_path());
    assert_eq!(app.settings_config(), &SystemConfig::parse(source).unwrap());
    assert!(app.settings_load_error().is_none());
    for feature in Feature::ALL {
        assert!(!app.settings_config().enabled(feature));
        assert!(!app.settings_draft().enabled(feature));
    }
    assert!(!app.settings_pending());
    app.render_content_for_test();

    let invalid = temp_settings("load-error", "features:\n  ashell: maybe\n");
    let mut broken_args = args();
    broken_args.settings_config = Some(invalid);
    let mut broken = App::for_test(broken_args, Detection::default());
    let _ = broken.update(Message::OpenSettings);
    assert_eq!(broken.section(), Section::Settings);
    assert!(
        broken
            .settings_load_error()
            .is_some_and(|error| error.contains("ashell")),
        "{:?}",
        broken.settings_load_error()
    );
    let _ = broken.update(Message::SettingsBool(Feature::Niri, false));
    assert!(
        broken.settings_draft().enabled(Feature::Niri),
        "load errors block edits"
    );
    let _ = broken.update(Message::SettingsApply);
    assert!(!broken.settings_pending());
    broken.render_content_for_test();
}

#[cfg(unix)]
#[test]
fn settings_save_confirms_runs_worker_preserves_comments_and_refreshes_features() {
    let source = "# custom header\nunknown:\n  keep: 1\nfeatures:\n  ashell: false # keep inline\n  niri: true\n  legacy_awww: false\n  theming: true\n  applications: true\n";
    let path = temp_settings("save", source);
    let mut args = args();
    args.settings_config = Some(path.clone());
    let mut app = App::for_test_deferred(args, settings_detection(&path));
    let _ = app.update(Message::OpenSettings);
    assert_eq!(app.section(), Section::Settings);
    assert!(!app.settings_config().enabled(Feature::Ashell));
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(app.section(), Section::Settings);
    let _ = app.update(Message::OpenSettings);

    let _ = app.update(Message::SettingsBool(Feature::Ashell, true));
    assert!(app.settings_draft().enabled(Feature::Ashell));
    assert!(!app.settings_config().enabled(Feature::Ashell));
    app.render_content_for_test();
    let _ = app.update(Message::SettingsApply);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplySettings);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.settings_pending());
    assert!(app.has_pending_work());
    let _ = app.update(Message::SettingsBool(Feature::Niri, false));
    assert!(
        app.settings_draft().enabled(Feature::Niri),
        "edits blocked while pending"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    run_all_deferred(&mut app, 10);
    assert!(!app.settings_pending());
    assert!(!app.has_pending_work());
    assert!(app.settings_notice().is_some());
    assert!(app.settings_error().is_none());
    assert!(app.settings_config().enabled(Feature::Ashell));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("# custom header\n"), "{rendered}");
    assert!(rendered.contains("unknown:\n  keep: 1\n"), "{rendered}");
    assert!(
        rendered.contains("ashell: true # keep inline\n"),
        "{rendered}"
    );

    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(app.section(), Section::Ashell);
    let _ = app.update(Message::OpenTheming);
    assert_eq!(app.section(), Section::Theming);
    let _ = app.update(Message::SettingsBool(Feature::Theming, false));
    let _ = app.update(Message::SettingsApply);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplySettings);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.settings_pending());
    run_all_deferred(&mut app, 10);
    assert!(!app.settings_pending());
    assert!(!app.settings_config().enabled(Feature::Theming));
    assert_eq!(
        app.section(),
        Section::Overview,
        "disabled active section falls back"
    );
    let _ = app.update(Message::OpenTheming);
    assert_eq!(app.section(), Section::Overview);
}

#[cfg(unix)]
#[test]
fn settings_reload_and_external_change_errors_surface_and_recover() {
    let source = "features:\n  legacy_awww: false\n";
    let path = temp_settings("reload", source);
    let mut args = args();
    args.settings_config = Some(path.clone());
    let mut app = App::for_test_deferred(args, settings_detection(&path));
    let _ = app.update(Message::OpenSettings);
    let _ = app.update(Message::SettingsBool(Feature::LegacyAwww, true));
    let _ = app.update(Message::SettingsApply);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplySettings);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.settings_pending());
    let external = "features:\n  legacy_awww: false\n  niri: false\n";
    std::fs::write(&path, external).expect("write external change");
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o640))
        .expect("chmod external");
    assert!(app.run_next_operation());
    assert!(!app.settings_pending());
    assert!(app.settings_notice().is_none());
    assert!(
        app.settings_error()
            .is_some_and(|error| error.contains("changed on disk")),
        "{:?}",
        app.settings_error()
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), external);

    let _ = app.update(Message::SettingsReload);
    assert!(app.settings_error().is_none());
    assert!(app.settings_load_error().is_none());
    assert!(!app.settings_config().enabled(Feature::Niri));
    assert_eq!(app.settings_draft(), app.settings_config());

    std::fs::write(&path, "features:\n  niri: nope\n").expect("write invalid reload");
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o640))
        .expect("chmod invalid");
    let _ = app.update(Message::SettingsReload);
    assert!(
        app.settings_load_error()
            .is_some_and(|error| error.contains("niri")),
        "{:?}",
        app.settings_load_error()
    );
    let _ = app.update(Message::OpenSettings);
    assert_eq!(app.section(), Section::Settings);
    app.render_content_for_test();

    std::fs::write(&path, "features:\n  niri: true\n").expect("write fixed reload");
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o640))
        .expect("chmod fixed");
    let _ = app.update(Message::SettingsReload);
    assert!(app.settings_load_error().is_none());
    assert!(app.settings_config().enabled(Feature::Niri));
    assert_eq!(app.settings_draft(), app.settings_config());
}

#[test]
fn failed_initial_read_surfaces_error_and_blocks_apply() {
    let root = temp_root("read-error-initial");
    let config_dir = root.join("config.kdl");
    std::fs::create_dir_all(&config_dir).expect("create directory in place of config");
    let mut app = niri_app(config_dir.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    assert!(
        app.read_error(Component::Niri).is_some(),
        "initial read error must be retained"
    );
    app.render_content_for_test();

    let _ = app.update(Message::Apply(Component::Niri));
    assert!(
        app.pending_phase(Component::Niri).is_none(),
        "Apply must be blocked when the initial read failed"
    );
    assert!(app.validation().is_some_and(|state| state.result.is_err()));
    assert_eq!(
        std::fs::read_dir(&config_dir).unwrap().count(),
        0,
        "blocked Apply must not create or overwrite anything"
    );
}

#[cfg(unix)]
#[test]
fn failed_apply_does_not_poison_later_validation() {
    let (script, marker) = counting_validator("read-error-apply-recover");
    let path = temp_config("apply-fail-recover-config", b"position = \"Top\"\n");
    let mut test_args = args();
    test_args.ashell_config = Some(path.clone());
    let broken = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/nonexistent/validator-for-gui-test")),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, broken);
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));

    assert!(app.read_error(Component::Ashell).is_none());
    assert!(app.validation().is_some_and(|state| state.result.is_err()));

    app.set_detection(Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(script),
        ..Detection::default()
    });
    let _ = app.update(Message::ValidateCurrent);
    assert!(
        app.validation()
            .is_some_and(|state| state.result.as_ref().is_ok_and(|report| report.is_valid())),
        "validation must recover after an apply failure"
    );
    assert_eq!(validation_calls(&marker), 1);
    assert_eq!(std::fs::read(&path).unwrap(), b"position = \"Top\"\n");
}

#[test]
fn ashell_toml_inputs_keep_partial_text_until_flush() {
    let source = b"language = \"en-US\"\n\n[system_info]\nindicators = [\"Cpu\"]\n";
    let (mut app, path) = ashell_app_selected("ashell-raw-toml", source);
    for value in [
        "[",
        "[\"",
        "[\"Cpu\"",
        "[\"Cpu\",",
        "[\"Cpu\", ",
        "[\"Cpu\", \"Memory\"]",
    ] {
        let _ = app.update(Message::AshellText(
            AshellField::SystemIndicators,
            value.to_owned(),
        ));
        assert_eq!(
            app.ashell_raw_text(AshellField::SystemIndicators),
            Some(value),
            "raw TOML text must survive partial syntax"
        );
        if value == "[\"Cpu\"," {
            let _ = app.update(Message::FlushPendingDrafts);
            assert_eq!(
                app.ashell_raw_text(AshellField::SystemIndicators),
                Some(value),
                "invalid raw text must remain visible after flush"
            );
            assert!(
                app.form_error(Component::Ashell).is_some(),
                "incomplete TOML must keep a visible error"
            );
            let _ = app.update(Message::Apply(Component::Ashell));
            assert!(
                app.pending_phase(Component::Ashell).is_none(),
                "invalid raw TOML must block Apply before spawning workers"
            );
            assert_eq!(std::fs::read(&path).unwrap(), source);
        }
    }
    let _ = app.update(Message::Apply(Component::Ashell));
    let config = AshellConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let indicators = config
        .values()
        .system_info
        .as_ref()
        .and_then(|info| info.indicators.as_ref())
        .and_then(toml::Value::as_array)
        .expect("indicators array");
    assert_eq!(indicators.len(), 2);
}

#[test]
fn regreet_commands_keep_incremental_spaces_and_apply() {
    let (mut app, path) = regreet_app(
        "regreet-raw-commands",
        b"[commands]\nreboot = [\"systemctl\", \"reboot\"]\n",
    );
    for value in [
        "systemctl",
        "systemctl ",
        "systemctl r",
        "systemctl re",
        "systemctl reboot",
        "systemctl reboot --force",
    ] {
        let _ = app.update(Message::RegreetText(RegreetField::Reboot, value.to_owned()));
        if value == "systemctl " {
            let _ = app.update(Message::FlushPendingDrafts);
        }
        assert_eq!(
            app.regreet_raw_text(RegreetField::Reboot),
            Some(value),
            "raw command text must retain spaces"
        );
    }
    let _ = app.update(Message::RegreetText(
        RegreetField::Poweroff,
        "systemctl poweroff".to_owned(),
    ));
    let _ = app.update(Message::RegreetText(
        RegreetField::X11Prefix,
        "startx /usr/bin/env".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Regreet));
    let config = RegreetConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let commands = config.values().commands.as_ref().expect("commands");
    assert_eq!(
        commands.reboot.as_deref(),
        Some(
            &[
                "systemctl".to_owned(),
                "reboot".to_owned(),
                "--force".to_owned()
            ][..]
        )
    );
    assert_eq!(
        commands.poweroff.as_deref(),
        Some(&["systemctl".to_owned(), "poweroff".to_owned()][..])
    );
    assert_eq!(
        commands.x11_prefix.as_deref(),
        Some(&["startx".to_owned(), "/usr/bin/env".to_owned()][..])
    );
}

#[test]
fn niri_incremental_inputs_keep_raw_text_and_commit_on_apply() {
    let path = temp_niri("niri-raw-incremental", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriSpawnAdd);
    for value in ["foot", "foot ", "foot -", "foot --", "foot --server"] {
        let _ = app.update(Message::NiriSpawnText(0, value.to_owned()));
        if value == "foot " {
            let _ = app.update(Message::FlushPendingDrafts);
        }
        assert_eq!(app.niri_spawn_raw_text(0), Some(value));
    }

    let _ = app.update(Message::NiriBindAdd);
    for value in [
        "spawn",
        "spawn ",
        "spawn \"",
        "spawn \"foot",
        "spawn \"foot\"",
        "spawn \"foot --server\"",
    ] {
        let _ = app.update(Message::NiriBindActions(0, value.to_owned()));
        if value == "spawn " {
            let _ = app.update(Message::FlushPendingDrafts);
        }
        assert_eq!(app.niri_bind_actions_raw_text(0), Some(value));
    }

    let _ = app.update(Message::NiriWindowRuleAdd);
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::AppId,
        "foot".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::MinWidth,
        "800".to_owned(),
    ));
    for value in ["f", "fi", "fix", "fixed", "fixed:", "fixed:1200"] {
        let _ = app.update(Message::NiriWindowRuleText(
            0,
            NiriWindowRuleField::DefaultColumnWidth,
            value.to_owned(),
        ));
        if value == "fixed:" {
            let _ = app.update(Message::FlushPendingDrafts);
            assert!(app.form_error(Component::Niri).is_some());
        }
        assert_eq!(
            app.niri_window_rule_raw_text(0, NiriWindowRuleField::DefaultColumnWidth),
            Some(value)
        );
    }
    for value in [
        "from=\"#000000\"",
        "from=\"#000000\" ",
        "from=\"#000000\" to=\"#ffffff\"",
        "from=\"#000000\" to=\"#ffffff\" angle=90",
    ] {
        let _ = app.update(Message::NiriWindowRuleText(
            0,
            NiriWindowRuleField::BorderActiveGradient,
            value.to_owned(),
        ));
        assert_eq!(
            app.niri_window_rule_raw_text(0, NiriWindowRuleField::BorderActiveGradient),
            Some(value)
        );
    }

    for value in [
        "1",
        "1, 0",
        "1, 0, 0",
        "1, 0, 0, 1",
        "1, 0, 0, 1, 0",
        "1, 0, 0, 1, 0, 0",
    ] {
        let _ = app.update(Message::NiriText(
            NiriField::TabletCalibration,
            value.to_owned(),
        ));
        assert_eq!(app.niri_raw_text(NiriField::TabletCalibration), Some(value));
    }
    let form_error = app.form_error(Component::Niri).map(str::to_owned);
    assert!(form_error.is_none(), "{form_error:?}");
    let _ = app.update(Message::Apply(Component::Niri));

    let parsed =
        NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).expect("parse raw niri");
    let values = parsed.values();
    assert_eq!(
        values.spawn_at_startup[0].command,
        vec!["foot".to_owned(), "--server".to_owned()]
    );
    assert_eq!(values.keybinds[0].key, "Mod+Return");
    assert_eq!(values.keybinds[0].actions.len(), 1);
    assert_eq!(values.keybinds[0].actions[0].name, "spawn");
    assert!(!values.keybinds[0].actions[0].args.is_empty());
    let rule = &values.window_rules[0];
    assert_eq!(rule.min_width, Some(800));
    assert_eq!(
        rule.default_column_width
            .as_ref()
            .and_then(|size| size.fixed),
        Some(1200)
    );
    assert_eq!(
        rule.border_active_gradient
            .as_ref()
            .and_then(|gradient| gradient.angle),
        Some(90)
    );
    assert_eq!(
        values.input_tablet.calibration_matrix.as_deref(),
        Some(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0][..])
    );
}

#[test]
fn niri_output_layout_incremental_gradient_keeps_partial_text() {
    let source = b"output \"eDP-1\" {\n    layout {\n        gaps 8\n    }\n}\n";
    let path = temp_niri("niri-raw-output-layout", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    for value in [
        "from=\"#000000\"",
        "from=",
        "from=\"#000000\" ",
        "from=\"#000000\" to=\"#ffffff\" angle=45",
    ] {
        let _ = app.update(Message::NiriOutputLayoutText(
            0,
            NiriLayoutField::BorderActiveGradient,
            value.to_owned(),
        ));
        assert_eq!(
            app.niri_output_layout_raw_text(0, NiriLayoutField::BorderActiveGradient),
            Some(value),
            "raw output layout text must survive partial syntax"
        );
        if value == "from=" {
            let _ = app.update(Message::FlushPendingDrafts);
            assert_eq!(
                app.niri_output_layout_raw_text(0, NiriLayoutField::BorderActiveGradient),
                Some(value),
                "invalid raw layout text must remain visible after flush"
            );
            assert!(
                app.form_error(Component::Niri).is_some(),
                "incomplete gradient must keep a visible error"
            );
            let _ = app.update(Message::Apply(Component::Niri));
            assert!(
                app.pending_phase(Component::Niri).is_none(),
                "invalid raw gradient must block Apply before spawning workers"
            );
            assert_eq!(std::fs::read(&path).unwrap(), source);
        }
    }
    let _ = app.update(Message::Apply(Component::Niri));
    let parsed = NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let gradient = parsed.values().outputs[0]
        .layout
        .as_ref()
        .and_then(|layout| layout.border.as_ref())
        .and_then(|border| border.active_gradient.as_ref())
        .expect("output gradient");
    assert_eq!(gradient.angle, Some(45));
}

#[test]
fn greetd_general_and_initial_fields_reach_file_and_block_incomplete() {
    let source = b"[terminal]\nvt = 1\n\n[general]\nrunfile = \"/run/greetd.run\"\nservice = \"greetd\"\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n\n[initial_session]\ncommand = \"startx\"\nuser = \"alice\"\nservice = \"greetd-initial\"\n";
    let path = temp_config("greetd-general-initial", source);
    let mut test_args = args();
    test_args.greetd_config = Some(path.clone());
    let mut app = App::for_test(
        test_args,
        Detection {
            greetd: Some(PathBuf::from("/bin/greetd")),
            greetd_validate: Some(greetd_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Greetd));
    for (field, value) in [
        (GreetdField::GeneralRunfile, "/run/greetd-next.run"),
        (GreetdField::GeneralService, "greetd-next"),
        (GreetdField::InitialCommand, "startx -- :1"),
        (GreetdField::InitialUser, "bob"),
        (GreetdField::InitialService, "greetd-initial-next"),
    ] {
        for end in 1..=value.len() {
            if value.is_char_boundary(end) {
                let partial = &value[..end];
                let _ = app.update(Message::GreetdText(field, partial.to_owned()));
                assert_eq!(
                    app.greetd_raw_text(field),
                    Some(partial),
                    "raw Greetd text must be retained while typing"
                );
                if field == GreetdField::GeneralService && end == 3 {
                    let _ = app.update(Message::FlushPendingDrafts);
                    assert_eq!(
                        app.greetd_raw_text(field),
                        Some(partial),
                        "partial raw text must survive a mid-input flush"
                    );
                }
            }
        }
    }
    let _ = app.update(Message::Apply(Component::Greetd));
    let parsed = GreetdConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let values = parsed.values();
    let general = values.general.as_ref().expect("general");
    assert_eq!(general.runfile.as_deref(), Some("/run/greetd-next.run"));
    assert_eq!(general.service.as_deref(), Some("greetd-next"));
    let initial = values.initial_session.as_ref().expect("initial");
    assert_eq!(initial.command.as_deref(), Some("startx -- :1"));
    assert_eq!(initial.user.as_deref(), Some("bob"));
    assert_eq!(initial.service.as_deref(), Some("greetd-initial-next"));

    let before = std::fs::read(&path).unwrap();
    let _ = app.update(Message::GreetdText(GreetdField::InitialUser, String::new()));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.greetd_raw_text(GreetdField::InitialUser),
        Some(""),
        "incomplete raw text must remain visible after flush"
    );
    assert!(
        app.form_error(Component::Greetd).is_some(),
        "incomplete Greetd state must keep a visible error"
    );
    let _ = app.update(Message::Apply(Component::Greetd));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(app.form_error(Component::Greetd).is_some());

    let _ = app.update(Message::GreetdText(
        GreetdField::InitialUser,
        "carol".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.greetd_raw_text(GreetdField::InitialUser), Some("carol"));
    assert!(app.form_error(Component::Greetd).is_none());
    let _ = app.update(Message::Apply(Component::Greetd));
    let parsed = GreetdConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        parsed
            .values()
            .initial_session
            .as_ref()
            .and_then(|session| session.user.as_deref()),
        Some("carol")
    );
}

#[test]
fn language_choice_persists_and_invalid_tag_keeps_catalog() {
    use desktop_settings_core::prefs::Preferences;

    let root = temp_root("language-preference");
    let preferences = root.join("preferences.toml");
    let mut app = App::for_test(args(), Detection::default());
    app.set_preferences_path_for_test(preferences.clone());
    let _ = app.update(Message::SetLanguage("it-IT".to_owned()));
    assert_eq!(app.locale(), desktop_settings_i18n::Locale::ItIt);
    let saved = Preferences::load(&preferences).expect("load preferences");
    assert_eq!(saved.language.as_deref(), Some("it-IT"));

    let _ = app.update(Message::SetLanguage("not-a-locale".to_owned()));
    assert_eq!(
        app.locale(),
        desktop_settings_i18n::Locale::ItIt,
        "invalid tag must keep the active catalog"
    );
    let saved = Preferences::load(&preferences).expect("reload preferences");
    assert_eq!(saved.language.as_deref(), Some("it-IT"));
    app.render_content_for_test();
}

#[test]
fn xwayland_off_and_on_toggles_clear_opposite_value() {
    let path = temp_niri("xwayland-toggle", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriBool(NiriField::XwaylandOff, true));
    let _ = app.update(Message::NiriBool(NiriField::XwaylandOn, true));
    let _ = app.update(Message::Apply(Component::Niri));
    let parsed = NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(parsed.values().xwayland_satellite_on, Some(true));
    assert_eq!(parsed.values().xwayland_satellite_off, None);

    let _ = app.update(Message::NiriBool(NiriField::XwaylandOff, true));
    let _ = app.update(Message::Apply(Component::Niri));
    let parsed = NiriConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(parsed.values().xwayland_satellite_off, Some(true));
    assert_eq!(parsed.values().xwayland_satellite_on, None);
}

#[test]
fn theme_color_parser_handles_three_six_and_eight_digits() {
    assert_eq!(
        iced_gtk_theme::parse_color("#abc"),
        Some(iced::Color::from_rgb8(0xaa, 0xbb, 0xcc))
    );
    assert_eq!(
        iced_gtk_theme::parse_color("#112233"),
        Some(iced::Color::from_rgb8(0x11, 0x22, 0x33))
    );
    assert_eq!(
        iced_gtk_theme::parse_color("#11223380"),
        Some(iced::Color::from_rgba8(
            0x11,
            0x22,
            0x33,
            f32::from(0x80u8) / 255.0
        ))
    );
    assert!(iced_gtk_theme::parse_color("#12345").is_none());
    assert!(iced_gtk_theme::parse_color("112233").is_none());
}

#[test]
fn theming_show_minimize_draft_survives_refresh_and_resets_on_reload_and_apply() {
    let (mut app, _home, _config) = theming_app("minimize-draft", THEMING_SOURCE);
    let _ = app.update(Message::OpenTheming);
    assert!(app.theming_show_minimize());

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        false,
    ));
    assert!(!app.theming_show_minimize());
    let main = app.main_window().expect("main window");
    let _ = app.update(Message::WindowCloseRequested(main));
    assert_eq!(
        app.main_window(),
        Some(main),
        "dirty show_minimize must prompt before closing"
    );

    let _ = app.update(Message::ShowOverview);
    let _ = app.update(Message::OpenTheming);
    assert!(
        !app.theming_show_minimize(),
        "refresh/re-entry must not overwrite the draft"
    );
    let _ = app.update(Message::ReloadTheming);
    assert!(
        app.theming_show_minimize(),
        "explicit reload resets the draft to the persisted baseline"
    );

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        false,
    ));
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(!app.theming_show_minimize());
    assert!(
        app.theming_status()
            .is_some_and(|status| !status.show_minimize)
    );

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        true,
    ));
    let discard = confirm_window(&mut app, ConfirmKind::DiscardAndQuit);
    let _ = app.update(Message::Confirm(discard));
    assert!(
        !app.theming_show_minimize(),
        "discard resets the draft to the persisted baseline"
    );
}

#[test]
fn theming_show_minimize_ignored_while_apply_pending() {
    let home = temp_root("theming-minimize-pending");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, THEMING_SOURCE).unwrap();
    let mut test_args = args();
    test_args.ashell_config = Some(config);
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::OpenTheming);
    assert!(app.run_next_operation(), "drain theming refresh");
    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        false,
    ));
    let _ = app.update(Message::ApplyTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.theming_pending());
    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        true,
    ));
    assert!(
        !app.theming_show_minimize(),
        "toggle must be ignored while theming apply is pending"
    );
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps < 10, "unexpected extra operations: {steps}");
    }
    assert!(!app.theming_pending());
    assert!(!app.theming_show_minimize());
}

#[test]
fn theming_and_ashell_apply_do_not_overlap() {
    let home = temp_root("theming-ashell-race");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, THEMING_SOURCE).unwrap();
    let mut test_args = args();
    test_args.ashell_config = Some(config.clone());
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    assert_eq!(
        app.pending_phase(Component::Ashell),
        Some(PendingPhase::Validating)
    );
    let _ = app.update(Message::ApplyTheming);
    assert!(app.theming_error().is_some());
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(!app.theming_pending());
    assert!(!home.join(".config/gtk-4.0/settings.ini").exists());
    assert_eq!(std::fs::read(&config).unwrap(), THEMING_SOURCE);

    let home = temp_root("ashell-theming-race");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, THEMING_SOURCE).unwrap();
    let mut test_args = args();
    test_args.ashell_config = Some(config.clone());
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::ApplyTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.theming_pending());
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(
        app.pending_phase(Component::Ashell).is_none(),
        "Ashell apply must not start while theming apply is pending"
    );
    let mut steps = 0;
    while app.run_next_operation() {
        steps += 1;
        assert!(steps < 10, "unexpected extra operations: {steps}");
    }
    assert_eq!(std::fs::read(&config).unwrap(), THEMING_SOURCE);
    assert!(home.join(".config/gtk-4.0/settings.ini").is_file());
}

#[test]
fn apps_stale_load_does_not_overwrite_completed_write() {
    let root = temp_root("apps-stale-load");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(&mimeapps, b"").unwrap();
    write_desktop(&root, "firefox.desktop", "Firefox", "text/html;");
    write_desktop(&root, "zathura.desktop", "Zathura", "application/pdf;");
    let mut test_args = args();
    test_args.mimeapps_config = Some(mimeapps.clone());
    let mut app = App::for_test_deferred(test_args, apps_detection());
    app.set_apps_data_roots(Some(root.join("data-home")), Vec::new());
    let _ = app.update(Message::OpenApps);
    assert!(app.run_next_operation());
    assert_eq!(app.apps_view_snapshot().unwrap().filtered_mimes.len(), 0);
    assert_eq!(app.apps_index_builds(), 1);

    let _ = app.update(Message::AppsSetType(
        "application/pdf".to_owned(),
        "zathura.desktop".to_owned(),
    ));
    assert!(
        app.apps_write_pending_id_for_test().is_some(),
        "write in flight"
    );
    write_desktop(&root, "late.desktop", "Late", "application/x-late;");
    let _ = app.update(Message::OpenApps);
    assert!(
        app.apps_loading(),
        "a load queued while the write is in flight must still deliver its index"
    );
    assert!(app.run_next_operation(), "write worker completes first");
    assert!(app.apps_write_pending_id_for_test().is_none());
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["application/pdf"]
    );
    assert!(app.apps_loading());
    assert!(app.run_next_operation(), "queued load worker delivers");
    assert!(!app.apps_loading());
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["application/pdf"],
        "stale load must not replace completed write defaults"
    );
    assert_eq!(
        app.apps_view_snapshot().unwrap().page_current,
        [Some("zathura.desktop".to_owned())]
    );
    assert_eq!(
        app.apps_index_builds(),
        2,
        "stale load must still adopt its newly discovered desktop index"
    );
    let _ = app.update(Message::AppsSearch("X-LATE".to_owned()));
    assert_eq!(
        app.apps_view_snapshot().unwrap().filtered_mimes,
        ["application/x-late"],
        "new desktop entries must be visible after stale load adoption"
    );
    assert!(app.apps_error().is_none());
}

#[test]
fn apps_load_completion_preserves_write_failure_recorded_after_load_start() {
    let root = temp_root("apps-load-write-error");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(&mimeapps, b"").unwrap();
    write_desktop(&root, "firefox.desktop", "Firefox", "text/html;");
    let mut test_args = args();
    test_args.mimeapps_config = Some(mimeapps.clone());
    let mut app = App::for_test_deferred(test_args, apps_detection());
    app.set_apps_data_roots(Some(root.join("data-home")), Vec::new());
    let _ = app.update(Message::OpenApps);
    assert!(app.run_next_operation(), "initial apps load");
    assert!(app.apps_error().is_none());

    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));
    assert!(app.apps_write_pending_id_for_test().is_some());
    std::fs::write(&mimeapps, [0xff, 0xfe]).unwrap();
    let _ = app.update(Message::OpenApps);
    assert!(
        app.apps_loading(),
        "a load queued while the write is in flight must still deliver its index"
    );
    assert!(
        app.run_next_operation(),
        "write worker fails on invalid UTF-8"
    );
    assert!(app.apps_write_pending_id_for_test().is_none());
    let write_error = app
        .apps_error()
        .expect("write failure must be recorded")
        .to_owned();
    assert!(app.apps_loading());
    assert!(app.run_next_operation(), "queued apps load worker delivers");
    assert!(!app.apps_loading());
    assert_eq!(
        app.apps_error(),
        Some(write_error.as_str()),
        "stale load completion must not clear a newer write failure"
    );
}

#[test]
fn apps_controls_reject_edits_while_loading_or_write_pending() {
    let root = temp_root("apps-reject-controls");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(&mimeapps, b"").unwrap();
    write_desktop(&root, "firefox.desktop", "Firefox", "text/html;");
    write_desktop(&root, "zathura.desktop", "Zathura", "application/pdf;");
    let mut test_args = args();
    test_args.mimeapps_config = Some(mimeapps.clone());
    let mut app = App::for_test_deferred(test_args, apps_detection());
    app.set_apps_data_roots(Some(root.join("data-home")), Vec::new());
    let _ = app.update(Message::OpenApps);
    assert!(app.apps_loading());

    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));
    assert!(
        app.apps_error().is_some(),
        "edits while loading must be visibly rejected"
    );
    assert!(app.apps_write_pending_id_for_test().is_none());
    assert_eq!(std::fs::read_to_string(&mimeapps).unwrap(), "");
    assert!(app.run_next_operation(), "initial load completes");

    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));
    let write_id = app
        .apps_write_pending_id_for_test()
        .expect("write in flight");
    app.render_content_for_test();
    let _ = app.update(Message::AppsSetType(
        "application/pdf".to_owned(),
        "zathura.desktop".to_owned(),
    ));
    assert!(
        app.apps_error().is_some(),
        "second edit while a write is pending must be visibly rejected"
    );
    assert_eq!(app.apps_write_pending_id_for_test(), Some(write_id));
    assert!(app.run_next_operation(), "first write runs");
    assert!(
        !app.run_next_operation(),
        "second edit must not queue a write"
    );
    let rendered = std::fs::read_to_string(&mimeapps).unwrap();
    assert!(rendered.contains("text/html=firefox.desktop"), "{rendered}");
    assert!(
        !rendered.contains("application/pdf=zathura.desktop"),
        "{rendered}"
    );
    assert!(!app.has_pending_work());
}

#[test]
fn awww_picker_scan_sorts_caps_and_discards_stale_results() {
    let root = temp_root("picker-scan");
    std::fs::create_dir_all(root.join("dir-b")).unwrap();
    std::fs::create_dir_all(root.join("dir-a")).unwrap();
    std::fs::write(root.join("a.jpg"), b"jpg").unwrap();
    std::fs::write(root.join("z.png"), b"png").unwrap();
    std::fs::write(root.join("skip.txt"), b"txt").unwrap();
    for index in 0..450 {
        std::fs::write(root.join(format!("img-{index:03}.png")), b"png").unwrap();
    }
    let canonical = std::fs::canonicalize(&root).unwrap();
    let mut app = App::for_test_deferred(args(), Detection::default());
    let _ = app.update(Message::AwwwEnter(root.clone()));
    assert!(app.run_next_operation());
    let entries = app.awww_picker_entries_for_test();
    assert_eq!(entries.len(), 400, "picker entries must be capped");
    assert_eq!(entries[0], canonical.join("dir-a"));
    assert_eq!(entries[1], canonical.join("dir-b"));
    assert_eq!(entries[2], canonical.join("a.jpg"));
    assert!(!entries.iter().any(|path| path.ends_with("skip.txt")));

    std::fs::create_dir_all(root.join("dir-a")).unwrap();
    std::fs::create_dir_all(root.join("dir-b")).unwrap();
    std::fs::write(root.join("dir-a/dir-a-only.png"), b"png").unwrap();
    std::fs::write(root.join("dir-b/dir-b-only.png"), b"png").unwrap();
    let _ = app.update(Message::AwwwEnter(root.join("dir-a")));
    let _ = app.update(Message::AwwwEnter(root.join("dir-b")));
    assert!(app.run_next_operation(), "stale scan runs first");
    assert!(
        !app.awww_picker_entries_for_test()
            .iter()
            .any(|path| path.ends_with("dir-a-only.png")),
        "stale scan result must be discarded"
    );
    assert!(app.run_next_operation(), "current scan runs next");
    assert_eq!(app.awww_picker_dir_for_test(), canonical.join("dir-b"));
    assert!(
        app.awww_picker_entries_for_test()
            .iter()
            .any(|path| path.ends_with("dir-b-only.png"))
    );
}

#[test]
fn awww_picker_targets_are_per_window() {
    let root = temp_root("picker-windows");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let image_one = root.join("one.png");
    let image_two = root.join("two.png");
    std::fs::write(&image_one, b"png").unwrap();
    std::fs::write(&image_two, b"png").unwrap();
    let mut app = App::for_test(
        args(),
        Detection {
            awww: Some(PathBuf::from("/bin/awww")),
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    app.set_home_for_test(home.clone());
    let _ = app.update(Message::AwwwSessionBrowse);
    let session_picker = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(session_picker, WindowKind::AwwwPicker));
    let _ = app.update(Message::AwwwBrowse);
    let wallpaper_picker = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(
        wallpaper_picker,
        WindowKind::AwwwPicker,
    ));

    let _ = app.update(Message::AwwwPickerPick(session_picker, image_one.clone()));
    let _ = app.update(Message::AwwwPickerPick(wallpaper_picker, image_two.clone()));
    assert_eq!(
        app.awww_session_path_for_test(),
        image_one.display().to_string()
    );
    assert_eq!(app.awww_path_for_test(), image_two.display().to_string());
}

#[test]
fn stale_overwrite_confirmation_fails_without_plain_apply() {
    use desktop_settings_core::system_config::Feature;

    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = temp_root("confirm-stale-awww");
    let niri = root.join("config.kdl");
    let external = b"layout {\n    gaps 9\n}\nspawn-at-startup \"foot\"\n";
    std::fs::write(&niri, AWWW_BASE_NIRI).unwrap();
    let image = root.join("wall.png");
    std::fs::write(&image, b"png").unwrap();
    let (awww, marker) = fake_awww("confirm-stale-awww");
    let mut test_args = args();
    test_args.niri_config = Some(niri.clone());
    let mut app = App::for_test_deferred(
        test_args,
        Detection {
            niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
            awww: Some(awww),
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    std::fs::write(&niri, external).unwrap();
    let _ = app.update(Message::AwwwApply);
    assert!(app.run_next_operation(), "validation");
    assert!(app.run_next_operation(), "apply detects external change");
    assert!(app.has_pending_awww());
    let confirm = confirm_window(&mut app, ConfirmKind::Overwrite(Component::Niri));
    app.set_draft(
        Component::Niri,
        b"layout {\n    gaps 20\n}\nspawn-at-startup \"foot\"\n".to_vec(),
    );
    let _ = app.update(Message::Confirm(confirm));
    assert!(
        app.awww_error().is_some(),
        "stale confirmation must fail visibly"
    );
    assert_eq!(
        std::fs::read(&niri).unwrap(),
        external,
        "stale confirmation must not write the Niri draft"
    );
    assert!(!marker.exists());
}

#[test]
fn stale_window_close_does_not_clear_new_session_confirmation() {
    let root = temp_root("session-window-close");
    let image_one = root.join("one.png");
    let image_two = root.join("two.png");
    std::fs::write(&image_one, b"png").unwrap();
    std::fs::write(&image_two, b"png").unwrap();
    let mut app = App::for_test(
        args(),
        Detection {
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::AwwwSessionPath(image_one.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    let first = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::WindowClosed(first));
    assert!(!app.has_pending_awww_session());
    let _ = app.update(Message::AwwwSessionPath(image_two.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(app.has_pending_awww_session());
    let _ = app.update(Message::WindowClosed(first));
    assert!(
        app.has_pending_awww_session(),
        "old window close must not clear a newer pending request"
    );
    let second = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::Cancel(second));
    assert!(!app.has_pending_awww_session());
}

#[test]
fn stale_session_confirmation_fails_visibly() {
    let root = temp_root("session-stale-confirm");
    let image = root.join("wall.png");
    std::fs::write(&image, b"png").unwrap();
    let mut app = App::for_test_deferred(
        args(),
        Detection {
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    app.set_detection(Detection::default());
    let _ = app.update(Message::Confirm(confirm));
    assert!(
        app.awww_session_error().is_some(),
        "stale confirmation must surface an error"
    );
    assert!(app.pending_phase(Component::AwwwSession).is_none());
    assert!(!app.has_pending_awww_session());
}

#[cfg(unix)]
#[test]
fn validation_cache_invalidates_when_included_files_change() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-deps-niri");
    let calls = root.join("niri-calls");
    let script = root.join("niri");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf x >> '{}'\nexit 0\n", calls.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = root.join("config.kdl");
    std::fs::write(
        &config,
        b"include \"extra.kdl\"\ninclude \"nested/outer.kdl\"\nlayout {\n    gaps 8\n}\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("nested")).unwrap();
    std::fs::write(root.join("extra.kdl"), b"prefer-no-csd\n").unwrap();
    std::fs::write(root.join("nested/outer.kdl"), b"include \"inner.kdl\"\n").unwrap();
    std::fs::write(
        root.join("nested/inner.kdl"),
        b"environment {\n    FOO \"1\"\n}\n",
    )
    .unwrap();
    let mut test_args = args();
    test_args.niri_config = Some(config);
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1, "unchanged includes hit cache");
    std::fs::write(
        root.join("nested/inner.kdl"),
        b"environment {\n    FOO \"2\"\n}\n",
    )
    .unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "nested include change invalidates cache"
    );
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 2);
}

#[cfg(unix)]
#[test]
fn validation_cache_invalidates_when_relative_niri_config_include_changes() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-relative-config");
    let subdir = root.join("configs");
    std::fs::create_dir_all(&subdir).unwrap();
    let config = subdir.join("config.kdl");
    let draft = b"include \"extra.kdl\"\nlayout {\n    gaps 8\n}\n";
    std::fs::write(&config, draft).unwrap();
    let extra = subdir.join("extra.kdl");
    std::fs::write(&extra, b"prefer-no-csd\n").unwrap();
    let calls = root.join("niri-calls");
    let script = root.join("niri");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf x >> '{}'\nexit 0\n", calls.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let relative_config = relative_to_cwd(&config);
    assert!(relative_config.is_relative());
    let mut test_args = args();
    test_args.niri_config = Some(relative_config.clone());
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        1,
        "relative config include must be fingerprinted and cached"
    );
    let first_hash =
        validation_dependencies_hash_for_test(Component::Niri, draft, Some(&relative_config), None);
    std::fs::write(&extra, b"prefer-no-csd\nchanged\n").unwrap();
    let second_hash =
        validation_dependencies_hash_for_test(Component::Niri, draft, Some(&relative_config), None);
    assert_ne!(
        first_hash, second_hash,
        "relative config include change must change the dependency hash"
    );

    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "relative config include change must invalidate the cache"
    );
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 2);
}

#[cfg(unix)]
#[test]
fn validation_cache_verifies_niri_dependencies_in_worker() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-worker-cache");
    let calls = root.join("niri-calls");
    let script = root.join("niri");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf x >> '{}'\nexit 0\n", calls.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = root.join("config.kdl");
    std::fs::write(&config, b"include \"extra.kdl\"\nlayout {\n    gaps 8\n}\n").unwrap();
    let extra = root.join("extra.kdl");
    std::fs::write(&extra, b"prefer-no-csd\n").unwrap();
    let mut test_args = args();
    test_args.niri_config = Some(config);
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    assert_eq!(app.validation_dependency_reads_for_test(), 0);
    assert_eq!(validation_calls(&calls), 0);
    assert!(app.run_next_operation(), "initial validation worker");
    assert_eq!(validation_calls(&calls), 1);
    assert!(app.validation().is_some_and(|state| state.result.is_ok()));

    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating),
        "cached dependency verification must run in the worker"
    );
    assert_eq!(app.validation_dependency_reads_for_test(), 1);
    assert_eq!(validation_calls(&calls), 1);
    assert!(
        app.run_next_operation(),
        "cached dependency verification worker"
    );
    assert_eq!(
        validation_calls(&calls),
        1,
        "matching cached dependencies must skip the validator"
    );
    assert!(app.validation().is_some_and(|state| state.result.is_ok()));

    std::fs::write(&extra, b"prefer-no-csd\nchanged\n").unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        app.pending_phase(Component::Niri),
        Some(PendingPhase::Validating)
    );
    assert_eq!(app.validation_dependency_reads_for_test(), 2);
    assert_eq!(validation_calls(&calls), 1);
    assert!(
        app.run_next_operation(),
        "changed dependency worker reruns validation"
    );
    assert_eq!(
        validation_calls(&calls),
        2,
        "stale cache candidate must run the validator once"
    );
    assert!(app.validation().is_some_and(|state| state.result.is_ok()));
    assert!(!app.run_next_operation());
}

#[cfg(unix)]
#[test]
fn validation_cache_invalidates_when_veila_theme_changes() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-deps-veila");
    let calls = root.join("veila-calls");
    let script = root.join("veila-validate");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf x >> '{}'\necho '{{\"valid\":true,\"errors\":[],\"warnings\":[]}}'\n",
            calls.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir_all(root.join("themes")).unwrap();
    std::fs::write(root.join("themes/custom.toml"), b"background = {}\n").unwrap();
    let config = root.join("config.toml");
    std::fs::write(&config, b"theme = \"custom\"\n").unwrap();
    let mut test_args = args();
    test_args.veila_config = Some(config);
    let detection = Detection {
        veila: Some(PathBuf::from("/bin/veila")),
        veila_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Veila));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    std::fs::write(root.join("themes/custom.toml"), b"background = {}\n").unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1, "unchanged theme hits cache");
    std::fs::write(
        root.join("themes/custom.toml"),
        b"[appearance]\nopacity = 0.5\n",
    )
    .unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "theme change invalidates cache"
    );
}

#[test]
fn out_of_order_validation_results_stay_per_component() {
    let ashell_path = temp_config("out-of-order-ashell", b"position = \"Top\"\n");
    let niri_path = temp_niri("out-of-order-niri", b"layout {\n    gaps 8\n}\n");
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut test_args = args();
    test_args.ashell_config = Some(ashell_path);
    test_args.niri_config = Some(niri_path);
    let detection = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(validator()),
        niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(test_args, detection.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "12".to_owned()));
    let _ = app.update(Message::ValidateCurrent);
    let niri_id = app.pending_operation_id(Component::Niri).expect("niri id");
    let niri_draft = app.draft(Component::Niri).unwrap().to_vec();

    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let _ = app.update(Message::AshellText(
        AshellField::Position,
        "Bottom".to_owned(),
    ));
    let _ = app.update(Message::ValidateCurrent);
    let ashell_id = app
        .pending_operation_id(Component::Ashell)
        .expect("ashell id");
    let ashell_draft = app.draft(Component::Ashell).unwrap().to_vec();

    let valid_report = desktop_settings_core::validate::ValidationReport {
        exit_code: Some(0),
        stdout: String::new(),
        stderr: String::new(),
        truncated: false,
    };
    let invalid_report = desktop_settings_core::validate::ValidationReport {
        exit_code: Some(1),
        stdout: String::new(),
        stderr: "invalid".to_owned(),
        truncated: false,
    };
    let _ = app.update(Message::ValidationFinished {
        id: niri_id,
        component: Component::Niri,
        draft: niri_draft,
        detection: Box::new(detection.clone()),
        purpose: ValidationPurpose::Validate,
        fingerprint: Default::default(),
        fingerprint_stable: true,
        result: Ok(valid_report),
    });
    let _ = app.update(Message::ValidationFinished {
        id: ashell_id,
        component: Component::Ashell,
        draft: ashell_draft,
        detection: Box::new(detection),
        purpose: ValidationPurpose::Validate,
        fingerprint: Default::default(),
        fingerprint_stable: true,
        result: Ok(invalid_report),
    });

    let _ = app.update(Message::SelectComponent(Component::Niri));
    let niri_state = app.validation().expect("niri state");
    assert_eq!(niri_state.component, Component::Niri);
    assert!(
        niri_state
            .result
            .as_ref()
            .is_ok_and(|report| report.is_valid()),
        "stale Ashell result must not overwrite newer Niri validation"
    );
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let ashell_state = app.validation().expect("ashell state");
    assert_eq!(ashell_state.component, Component::Ashell);
    assert!(
        ashell_state
            .result
            .as_ref()
            .is_ok_and(|report| !report.is_valid())
    );
}

#[test]
fn error_state_waits_for_debounced_render() {
    let source = b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n\nextra:\n  alpha 1\nend\n";
    let (mut app, _path) = stasis_app("debounce-error-state", source);
    let _ = app.update(Message::StasisProfileSelect("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileName("extra".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    let _ = app.update(Message::FlushPendingDrafts);
    assert!(
        app.form_error(Component::Stasis)
            .is_some_and(|error| error.contains("already exists")),
        "{:?}",
        app.form_error(Component::Stasis)
    );
    let renders_before = app.draft_render_count(Component::Stasis);

    let _ = app.update(Message::StasisProfileName("gaming".to_owned()));
    let _ = app.update(Message::StasisProfileRename);
    assert!(
        app.draft_render_pending(Component::Stasis),
        "recovery must be deferred, not flushed immediately"
    );
    assert_eq!(
        app.draft_render_count(Component::Stasis),
        renders_before,
        "error state must not bypass debounce"
    );
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.draft_render_count(Component::Stasis),
        renders_before + 1
    );
    assert!(app.form_error(Component::Stasis).is_none());
}

#[test]
fn stale_theming_refresh_results_are_dropped() {
    let home = temp_root("theming-stale-refresh");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, THEMING_SOURCE).unwrap();
    let mut test_args = args();
    test_args.ashell_config = Some(config.clone());
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::OpenTheming);
    std::fs::write(&config, b"[appearance]\nprimary_color = \"#aa0000\"\n").unwrap();
    let _ = app.update(Message::OpenTheming);
    assert!(app.run_next_operation(), "stale refresh");
    assert_eq!(
        app.theming_snapshot().expect("old snapshot").colors.primary,
        "#112233",
        "stale refresh must not overwrite newer state"
    );
    assert!(app.run_next_operation(), "current refresh");
    assert_eq!(
        app.theming_snapshot().expect("new snapshot").colors.primary,
        "#aa0000"
    );
}

#[test]
fn ashell_raw_error_survives_unrelated_flush_and_blocks_apply_until_fixed() {
    let source = b"language = \"en-US\"\n\n[system_info]\nindicators = [\"Cpu\"]\n";
    let (mut app, path) = ashell_app_selected("raw-error-ashell", source);
    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[broken".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.ashell_raw_text(AshellField::SystemIndicators),
        Some("[broken")
    );
    assert!(app.form_error(Component::Ashell).is_some());

    let _ = app.update(Message::AshellText(
        AshellField::SettingsLockCmd,
        "swaylock".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.ashell_raw_text(AshellField::SystemIndicators),
        Some("[broken"),
        "invalid raw text must remain visible after an unrelated flush"
    );
    assert!(
        app.form_error(Component::Ashell).is_some(),
        "unrelated flush must not clear the raw parse error"
    );
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::AshellText(
        AshellField::SystemIndicators,
        "[\"Cpu\"]".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.ashell_raw_text(AshellField::SystemIndicators),
        Some("[\"Cpu\"]")
    );
    assert!(app.form_error(Component::Ashell).is_none());
    let _ = app.update(Message::Apply(Component::Ashell));
    assert!(!app.is_dirty(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("swaylock"), "{rendered}");
    assert!(rendered.contains("Cpu"), "{rendered}");
    assert!(!rendered.contains("broken"), "{rendered}");
}

#[test]
fn niri_raw_error_survives_unrelated_flush_and_blocks_apply_until_fixed() {
    let source = b"layout {\n    gaps 8\n}\n";
    let path = temp_niri("raw-error-niri", source);
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "abc".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.niri_raw_text(NiriField::LayoutGaps), Some("abc"));
    assert!(app.form_error(Component::Niri).is_some());

    let _ = app.update(Message::NiriText(
        NiriField::KeyboardLayout,
        "us".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.niri_raw_text(NiriField::LayoutGaps), Some("abc"));
    assert_eq!(app.niri_raw_text(NiriField::KeyboardLayout), Some("us"));
    assert!(
        app.form_error(Component::Niri).is_some(),
        "unrelated Niri flush must not clear the raw parse error"
    );
    let _ = app.update(Message::Apply(Component::Niri));
    assert!(app.pending_phase(Component::Niri).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.niri_raw_text(NiriField::LayoutGaps), Some("20"));
    assert!(app.form_error(Component::Niri).is_none());
    let _ = app.update(Message::Apply(Component::Niri));
    assert!(!app.is_dirty(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(rendered.contains("layout \"us\""), "{rendered}");
    assert!(!rendered.contains("abc"), "{rendered}");
}

#[test]
fn regreet_raw_error_survives_unrelated_flush_and_blocks_apply_until_fixed() {
    let source = b"# regreet keep\n[background]\npath = \"/old.jpg\"\nunknown_field = \"keep\"\n\n[widget.clock]\nlabel_width = 150\n";
    let path = temp_config("raw-error-regreet", source);
    let mut test_args = args();
    test_args.regreet_config = Some(path.clone());
    let mut app = App::for_test(
        test_args,
        Detection {
            regreet: Some(PathBuf::from("/bin/regreet")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Regreet));
    let _ = app.update(Message::RegreetText(
        RegreetField::ClockLabelWidth,
        "abc".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.regreet_raw_text(RegreetField::ClockLabelWidth),
        Some("abc")
    );
    assert!(app.form_error(Component::Regreet).is_some());

    let _ = app.update(Message::RegreetText(
        RegreetField::Greeting,
        "Welcome".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.regreet_raw_text(RegreetField::ClockLabelWidth),
        Some("abc")
    );
    assert_eq!(
        app.regreet_raw_text(RegreetField::Greeting),
        Some("Welcome")
    );
    assert!(
        app.form_error(Component::Regreet).is_some(),
        "unrelated ReGreet flush must not clear the raw parse error"
    );
    let _ = app.update(Message::Apply(Component::Regreet));
    assert!(app.pending_phase(Component::Regreet).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::RegreetText(
        RegreetField::ClockLabelWidth,
        "120".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(
        app.regreet_raw_text(RegreetField::ClockLabelWidth),
        Some("120")
    );
    assert!(app.form_error(Component::Regreet).is_none());
    let _ = app.update(Message::Apply(Component::Regreet));
    assert!(!app.is_dirty(Component::Regreet));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("label_width = 120"), "{rendered}");
    assert!(rendered.contains("Welcome"), "{rendered}");
    assert!(!rendered.contains("abc"), "{rendered}");
}

#[test]
fn greetd_raw_error_survives_unrelated_flush_and_blocks_apply_until_fixed() {
    let source = b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n";
    let path = temp_config("raw-error-greetd", source);
    let mut test_args = args();
    test_args.greetd_config = Some(path.clone());
    let mut app = App::for_test(
        test_args,
        Detection {
            greetd: Some(PathBuf::from("/bin/greetd")),
            greetd_validate: Some(greetd_validator()),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Greetd));
    let _ = app.update(Message::GreetdText(
        GreetdField::TerminalVt,
        "bogus".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.greetd_raw_text(GreetdField::TerminalVt), Some("bogus"));
    assert!(app.form_error(Component::Greetd).is_some());

    let _ = app.update(Message::GreetdText(
        GreetdField::DefaultUser,
        "nobody".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.greetd_raw_text(GreetdField::TerminalVt), Some("bogus"));
    assert_eq!(
        app.greetd_raw_text(GreetdField::DefaultUser),
        Some("nobody")
    );
    assert!(
        app.form_error(Component::Greetd).is_some(),
        "unrelated Greetd flush must not clear the invalid raw error"
    );
    let _ = app.update(Message::Apply(Component::Greetd));
    assert!(app.pending_phase(Component::Greetd).is_none());
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let _ = app.update(Message::GreetdText(
        GreetdField::TerminalVt,
        "next".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.greetd_raw_text(GreetdField::TerminalVt), Some("next"));
    assert!(app.form_error(Component::Greetd).is_none());
    let _ = app.update(Message::Apply(Component::Greetd));
    assert!(!app.is_dirty(Component::Greetd));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("vt = \"next\""), "{rendered}");
    assert!(rendered.contains("nobody"), "{rendered}");
    assert!(!rendered.contains("bogus"), "{rendered}");
}

#[test]
fn niri_structural_edits_flush_and_preserve_pending_raw_rows() {
    let path = temp_niri("structural-raw", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriSpawnAdd);
    let _ = app.update(Message::NiriSpawnAdd);
    let _ = app.update(Message::NiriSpawnText(1, "kitty".to_owned()));
    let _ = app.update(Message::NiriSpawnAdd);
    assert_eq!(
        app.niri_spawn_raw_text(1),
        Some("kitty"),
        "adding another spawn row must keep pending raw text"
    );
    let _ = app.update(Message::NiriSpawnDelete(0));
    assert_eq!(
        app.niri_spawn_raw_text(0),
        Some("kitty"),
        "deleting an earlier spawn row must reindex pending raw text"
    );

    let _ = app.update(Message::NiriBindAdd);
    let _ = app.update(Message::NiriBindKey(0, "Mod+A".to_owned()));
    let _ = app.update(Message::NiriBindAdd);
    let _ = app.update(Message::NiriBindKey(1, "Mod+B".to_owned()));
    let _ = app.update(Message::NiriBindActions(1, "spawn kitty".to_owned()));
    let _ = app.update(Message::NiriBindAdd);
    let _ = app.update(Message::NiriBindKey(2, "Mod+C".to_owned()));
    assert_eq!(app.niri_bind_actions_raw_text(1), Some("spawn kitty"));
    let _ = app.update(Message::NiriBindDelete(0));
    assert_eq!(
        app.niri_bind_actions_raw_text(0),
        Some("spawn kitty"),
        "wire-actions raw text must follow row reindexing"
    );

    let _ = app.update(Message::NiriWindowRuleAdd);
    let _ = app.update(Message::NiriWindowRuleAdd);
    let _ = app.update(Message::NiriWindowRuleText(
        0,
        NiriWindowRuleField::AppId,
        "foot".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleText(
        1,
        NiriWindowRuleField::AppId,
        "kitty".to_owned(),
    ));
    let _ = app.update(Message::NiriWindowRuleAdd);
    let _ = app.update(Message::NiriWindowRuleText(
        2,
        NiriWindowRuleField::AppId,
        "rofi".to_owned(),
    ));
    assert_eq!(
        app.niri_window_rule_raw_text(1, NiriWindowRuleField::AppId),
        Some("kitty")
    );
    let _ = app.update(Message::NiriWindowRuleDelete(0));
    assert_eq!(
        app.niri_window_rule_raw_text(0, NiriWindowRuleField::AppId),
        Some("kitty")
    );
    assert_eq!(
        app.niri_window_rule_raw_text(1, NiriWindowRuleField::AppId),
        Some("rofi")
    );

    let _ = app.update(Message::NiriLayerRuleAdd);
    let _ = app.update(Message::NiriLayerRuleAdd);
    let _ = app.update(Message::NiriLayerRuleText(
        0,
        NiriLayerRuleField::Namespace,
        "waybar".to_owned(),
    ));
    let _ = app.update(Message::NiriLayerRuleText(
        1,
        NiriLayerRuleField::Namespace,
        "mako".to_owned(),
    ));
    let _ = app.update(Message::NiriLayerRuleAdd);
    let _ = app.update(Message::NiriLayerRuleText(
        2,
        NiriLayerRuleField::Namespace,
        "swaybg".to_owned(),
    ));
    assert_eq!(
        app.niri_layer_rule_raw_text(1, NiriLayerRuleField::Namespace),
        Some("mako")
    );
    let _ = app.update(Message::NiriLayerRuleDelete(0));
    assert_eq!(
        app.niri_layer_rule_raw_text(0, NiriLayerRuleField::Namespace),
        Some("mako")
    );
    assert_eq!(
        app.niri_layer_rule_raw_text(1, NiriLayerRuleField::Namespace),
        Some("swaybg")
    );

    let _ = app.update(Message::NiriOutputAdd);
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::Name,
        "eDP-1".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputAdd);
    let _ = app.update(Message::NiriOutputText(
        1,
        NiriOutputField::Name,
        "HDMI-A-1".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputText(
        1,
        NiriOutputField::Scale,
        "2".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputLayoutText(
        1,
        NiriLayoutField::BorderActiveGradient,
        "from=\"#000000\" to=\"#ffffff\" angle=45".to_owned(),
    ));
    let _ = app.update(Message::NiriOutputAdd);
    let _ = app.update(Message::NiriOutputText(
        2,
        NiriOutputField::Name,
        "DP-1".to_owned(),
    ));
    assert_eq!(
        app.niri_output_raw_text(1, NiriOutputField::Name),
        Some("HDMI-A-1")
    );
    assert_eq!(
        app.niri_output_raw_text(1, NiriOutputField::Scale),
        Some("2")
    );
    let _ = app.update(Message::NiriOutputDelete(0));
    assert_eq!(
        app.niri_output_raw_text(0, NiriOutputField::Name),
        Some("HDMI-A-1")
    );
    assert_eq!(
        app.niri_output_raw_text(0, NiriOutputField::Scale),
        Some("2")
    );
    assert_eq!(
        app.niri_output_layout_raw_text(0, NiriLayoutField::BorderActiveGradient),
        Some("from=\"#000000\" to=\"#ffffff\" angle=45")
    );

    let _ = app.update(Message::NiriWorkspaceAdd);
    let _ = app.update(Message::NiriWorkspaceText(
        0,
        NiriWorkspaceField::Name,
        "one".to_owned(),
    ));
    let _ = app.update(Message::NiriWorkspaceLayoutText(
        0,
        NiriLayoutField::Gaps,
        "12".to_owned(),
    ));
    let _ = app.update(Message::NiriWorkspaceAdd);
    let _ = app.update(Message::NiriWorkspaceText(
        1,
        NiriWorkspaceField::Name,
        "two".to_owned(),
    ));
    let _ = app.update(Message::NiriWorkspaceLayoutText(
        1,
        NiriLayoutField::Gaps,
        "16".to_owned(),
    ));
    assert_eq!(
        app.niri_workspace_layout_raw_text(0, NiriLayoutField::Gaps),
        Some("12")
    );
    let _ = app.update(Message::NiriWorkspaceDelete(0));
    assert_eq!(
        app.niri_workspace_layout_raw_text(0, NiriLayoutField::Gaps),
        Some("16")
    );

    let _ = app.update(Message::Apply(Component::Niri));
    assert!(!app.is_dirty(Component::Niri));
    let rendered = std::fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("kitty"), "{rendered}");
    assert!(rendered.contains("Mod+B"), "{rendered}");
    assert!(rendered.contains("HDMI-A-1"), "{rendered}");
    assert!(rendered.contains("scale 2"), "{rendered}");
    assert!(rendered.contains("DP-1"), "{rendered}");
    assert!(rendered.contains("workspace \"two\""), "{rendered}");
    assert!(rendered.contains("gaps 16"), "{rendered}");
    assert!(!rendered.contains("waybar"), "{rendered}");
    assert!(!rendered.contains("eDP-1"), "{rendered}");
}

#[cfg(unix)]
#[test]
fn replace_detection_invalidates_stale_refresh_detection() {
    let settings_path = temp_settings("stale-refresh-generation", "features:\n  ashell: true\n");
    let ashell_path = temp_config("stale-refresh-ashell", b"position = \"Top\"\n");
    let mut test_args = args();
    test_args.settings_config = Some(settings_path.clone());
    test_args.ashell_config = Some(ashell_path);
    let initial = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        system_config: SystemConfig::parse("features:\n  ashell: true\n").unwrap(),
        system_config_path: settings_path.clone(),
        ..Detection::default()
    };
    let mut app = App::for_test_deferred(test_args, initial);
    let _ = app.update(Message::RefreshDetection);
    std::fs::write(&settings_path, "features:\n  ashell: false\n").unwrap();
    let _ = app.update(Message::SettingsReload);
    let stale = Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        system_config: SystemConfig::parse("features:\n  ashell: true\n").unwrap(),
        system_config_path: settings_path.clone(),
        ..Detection::default()
    };
    let _ = app.update(Message::DetectionLoaded {
        generation: 1,
        detection: Box::new(stale),
    });
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    assert_eq!(
        app.section(),
        Section::Overview,
        "stale detection refresh must be ignored after a synchronous settings reload"
    );
}

#[test]
fn overlapping_picker_opens_get_distinct_states_and_unique_generations() {
    let root = temp_root("picker-overlap");
    let session_dir = root.join("session");
    let wallpaper_dir = root.join("wallpaper");
    std::fs::create_dir_all(&session_dir).unwrap();
    std::fs::create_dir_all(&wallpaper_dir).unwrap();
    let session_image = session_dir.join("session-only.png");
    let wallpaper_image = wallpaper_dir.join("wallpaper-only.png");
    std::fs::write(&session_image, b"png").unwrap();
    std::fs::write(&wallpaper_image, b"png").unwrap();
    let session_canonical = std::fs::canonicalize(&session_dir).unwrap();
    let wallpaper_canonical = std::fs::canonicalize(&wallpaper_dir).unwrap();
    let mut app = App::for_test_deferred(
        args(),
        Detection {
            awww: Some(PathBuf::from("/bin/awww")),
            awww_session: Some(PathBuf::from("/bin/awww")),
            ..Detection::default()
        },
    );
    let _ = app.update(Message::AwwwSessionPath(
        session_dir.join("current.png").display().to_string(),
    ));
    let _ = app.update(Message::AwwwSessionBrowse);
    let _ = app.update(Message::AwwwPath(
        wallpaper_dir.join("current.png").display().to_string(),
    ));
    let _ = app.update(Message::AwwwBrowse);

    let session_picker = iced::window::Id::unique();
    let wallpaper_picker = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(session_picker, WindowKind::AwwwPicker));
    let _ = app.update(Message::ChildOpened(
        wallpaper_picker,
        WindowKind::AwwwPicker,
    ));
    assert!(app.run_next_operation(), "first scan runs");
    assert!(app.run_next_operation(), "second scan runs");
    assert_eq!(
        app.awww_picker_dir_for_window_for_test(session_picker),
        Some(session_canonical.as_path()),
        "session picker must receive the session scan result"
    );
    assert_eq!(
        app.awww_picker_dir_for_window_for_test(wallpaper_picker),
        Some(wallpaper_canonical.as_path()),
        "wallpaper picker must receive the wallpaper scan result"
    );
    assert!(
        app.awww_picker_entries_for_window_for_test(session_picker)
            .is_some_and(
                |entries| entries.contains(&std::fs::canonicalize(&session_image).unwrap())
            )
    );
    assert!(
        app.awww_picker_entries_for_window_for_test(wallpaper_picker)
            .is_some_and(
                |entries| entries.contains(&std::fs::canonicalize(&wallpaper_image).unwrap())
            )
    );

    let _ = app.update(Message::AwwwPickerPick(
        session_picker,
        session_image.clone(),
    ));
    let _ = app.update(Message::AwwwPickerPick(
        wallpaper_picker,
        wallpaper_image.clone(),
    ));
    assert_eq!(
        app.awww_session_path_for_test(),
        session_image.display().to_string()
    );
    assert_eq!(
        app.awww_path_for_test(),
        wallpaper_image.display().to_string()
    );
}

#[cfg(unix)]
#[test]
fn validation_cache_skips_store_when_dependency_changes_during_validation() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-deps-race");
    let calls = root.join("calls");
    let flag = root.join("changed");
    let include = root.join("extra.kdl");
    std::fs::write(&include, b"prefer-no-csd\n").unwrap();
    let script = root.join("niri");
    let body = format!(
        "#!/bin/sh\nprintf x >> '{}'\nif [ ! -f '{}' ]; then printf 'environment {{\\n    FOO \"2\"\\n}}\\n' > '{}'; : > '{}'; fi\nexit 0\n",
        calls.display(),
        flag.display(),
        include.display(),
        flag.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = root.join("config.kdl");
    std::fs::write(&config, b"include \"extra.kdl\"\nlayout {\n    gaps 8\n}\n").unwrap();
    let mut test_args = args();
    test_args.niri_config = Some(config);
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    assert!(
        app.validation()
            .is_some_and(|state| state.result.as_ref().is_ok_and(|report| report.is_valid()))
    );
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "report validated across an include change must not be cached"
    );
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "stable dependency fingerprint is cached"
    );
}

#[cfg(unix)]
#[test]
fn validation_dependency_hash_is_bounded_for_special_and_huge_includes() {
    let root = temp_root("validation-deps-bounded");
    let fifo = root.join("pipe.kdl");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo must run");
    assert!(status.success());
    let huge = root.join("huge.kdl");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&huge)
        .unwrap();
    file.set_len(256 * 1024 * 1024).unwrap();
    drop(file);
    let normal = root.join("extra.kdl");
    std::fs::write(&normal, b"prefer-no-csd\n").unwrap();
    let config = root.join("config.kdl");
    let path = config.clone();
    let draft: &'static [u8] = b"include \"pipe.kdl\"\ninclude \"/dev/zero\"\ninclude \"huge.kdl\"\ninclude \"extra.kdl\"\nlayout {\n    gaps 8\n}\n";
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let first =
            validation_dependencies_hash_for_test(Component::Niri, draft, Some(&path), None);
        let second =
            validation_dependencies_hash_for_test(Component::Niri, draft, Some(&path), None);
        let _ = sender.send((first, second));
    });
    let (first, second) = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("dependency probe must not hang on nonregular or huge files");
    assert!(worker.join().is_ok());
    assert_eq!(first, second);
    std::fs::write(&normal, b"prefer-no-csd\nchanged\n").unwrap();
    let third = validation_dependencies_hash_for_test(Component::Niri, draft, Some(&config), None);
    assert_ne!(first, third, "regular include changes must change the hash");
}

#[cfg(unix)]
#[test]
fn validation_cache_invalidates_when_veila_relative_include_changes() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-deps-veila-include");
    let calls = root.join("veila-calls");
    let script = root.join("veila-validate");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf x >> '{}'\necho '{{\"valid\":true,\"errors\":[],\"warnings\":[]}}'\n",
            calls.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let extra = root.join("extra.toml");
    std::fs::write(&extra, b"background = {}\n").unwrap();
    let config = root.join("config.toml");
    std::fs::write(&config, b"include = \"extra.toml\"\n").unwrap();
    let mut test_args = args();
    test_args.veila_config = Some(config);
    let detection = Detection {
        veila: Some(PathBuf::from("/bin/veila")),
        veila_validate: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Veila));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1, "unchanged include hits cache");
    std::fs::write(&extra, b"background = { color = [1, 2, 3] }\n").unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "relative include change invalidates the Veila cache"
    );
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 2);
}

#[test]
fn validation_dependency_hash_resolves_veila_tilde_include() {
    let root = temp_root("validation-deps-veila-tilde");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let layer = home.join("layer.toml");
    std::fs::write(&layer, b"background = {}\n").unwrap();
    let config = root.join("config.toml");
    let draft = b"include = \"~/layer.toml\"\n";
    let first =
        validation_dependencies_hash_for_test(Component::Veila, draft, Some(&config), Some(&home));
    let second =
        validation_dependencies_hash_for_test(Component::Veila, draft, Some(&config), Some(&home));
    assert_eq!(first, second);
    std::fs::write(&layer, b"background = { color = [4, 5, 6] }\n").unwrap();
    let third =
        validation_dependencies_hash_for_test(Component::Veila, draft, Some(&config), Some(&home));
    assert_ne!(
        first, third,
        "tilde include change must change the dependency hash"
    );
}

#[cfg(unix)]
#[test]
fn awww_apply_flushes_pending_niri_raw_edit_once() {
    let (mut app, niri, image, marker) = awww_harness("awww-pending-raw", AWWW_BASE_NIRI, false);
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    assert_eq!(app.draft_render_count(Component::Niri), 0);
    let _ = app.update(Message::AwwwApply);
    run_all_deferred(&mut app, 5);
    assert_eq!(
        app.draft_render_count(Component::Niri),
        1,
        "wallpaper apply must flush and render pending Niri edits only once"
    );
    assert!(!app.is_dirty(Component::Niri));
    let rendered = std::fs::read_to_string(&niri).unwrap();
    let canonical = std::fs::canonicalize(&image).unwrap();
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(marker.exists());
}

#[cfg(unix)]
#[test]
fn disabled_niri_feature_skips_version_probe() {
    use std::os::unix::fs::PermissionsExt;

    let directory = temp_root("disabled-niri-probe");
    let marker = directory.join("probed");
    let script = directory.join("niri");
    let body = format!(
        "#!/bin/sh\nprintf probed > '{}'\nprintf 'niri 25.11.0\\n'\n",
        marker.display()
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut app = App::for_test_deferred(args(), Detection::default());
    app.set_detection(Detection {
        niri: Some(script),
        ..Detection::default().with_feature(Feature::Niri, false)
    });
    assert!(
        !marker.exists(),
        "disabled Niri feature must not spawn the version probe"
    );
    assert_eq!(app.niri_version(), None);
    assert!(!app.run_next_operation(), "no probe worker may be queued");
}

#[test]
fn disabled_theming_feature_rejects_stale_confirmation_without_worker() {
    let home = temp_root("theming-stale-disabled");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, THEMING_SOURCE).unwrap();
    let mut test_args = args();
    test_args.ashell_config = Some(config);
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::OpenTheming);
    assert!(app.run_next_operation(), "initial theming refresh");
    let _ = app.update(Message::ApplyTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    app.set_detection(theming_detection().with_feature(Feature::Theming, false));
    let _ = app.update(Message::Confirm(confirm));
    assert!(
        app.theming_error().is_some(),
        "disabled theming must reject a stale confirmation visibly"
    );
    assert!(!app.theming_pending());
    assert!(!app.run_next_operation(), "no theming worker may be queued");
    assert!(!home.join(".config/gtk-4.0/settings.ini").exists());
}

#[test]
fn disabled_awww_session_feature_rejects_before_confirmation() {
    let root = temp_root("awww-session-disabled");
    let image = root.join("wall.png");
    std::fs::write(&image, b"png").unwrap();
    let detection = (Detection {
        awww_session: Some(PathBuf::from("/bin/awww")),
        ..Detection::default()
    })
    .with_feature(Feature::AwwwSession, false);
    let mut app = App::for_test_deferred(args(), detection);
    app.set_home_for_test(root);
    let _ = app.update(Message::AwwwSessionPath(image.display().to_string()));
    let _ = app.update(Message::AwwwSessionApply);
    assert!(app.awww_session_error().is_some());
    assert!(!app.has_pending_awww_session());
    assert!(!app.run_next_operation());
}

#[test]
fn disabled_legacy_awww_feature_rejects_apply_without_worker() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = b"layout {\n    gaps 8\n}\n";
    let niri = temp_niri("disabled-legacy-awww", source);
    let image = temp_root("disabled-legacy-awww-image").join("wall.png");
    std::fs::create_dir_all(image.parent().unwrap()).unwrap();
    std::fs::write(&image, b"png").unwrap();
    let mut test_args = args();
    test_args.niri_config = Some(niri.clone());
    let detection = (Detection {
        niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
        awww: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/awww")),
        ..Detection::default()
    })
    .with_feature(Feature::LegacyAwww, false);
    let mut app = App::for_test_deferred(test_args, detection);
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    let _ = app.update(Message::AwwwApply);
    assert!(app.awww_error().is_some());
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(!app.has_pending_work());
    assert_eq!(std::fs::read(&niri).unwrap(), source);
}

#[test]
fn disabled_niri_feature_rejects_start_apply_without_worker() {
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = b"layout {\n    gaps 8\n}\n";
    let path = temp_niri("disabled-niri-apply", source);
    let mut test_args = args();
    test_args.niri_config = Some(path.clone());
    let detection = Detection {
        niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
        ..Detection::default()
    };
    let disabled = detection.clone().with_feature(Feature::Niri, false);
    let mut app = App::for_test_deferred(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "20".to_owned()));
    app.set_detection(disabled);
    let _ = app.update(Message::Apply(Component::Niri));
    assert!(
        app.validation().is_some_and(|state| state.result.is_err()),
        "disabled feature must surface a validation error"
    );
    assert!(app.pending_phase(Component::Niri).is_none());
    assert!(
        !app.run_next_operation(),
        "no validation worker may be queued"
    );
    assert_eq!(std::fs::read(&path).unwrap(), source);
}

#[test]
fn disabled_ashell_rejects_stale_reset_and_delete_confirms_without_mutation() {
    let source = b"position = \"Top\"\n\n[[CustomModule]]\nname = \"alpha\"\ncommand = \"a\"\n\n[[CustomModule]]\nname = \"beta\"\ncommand = \"b\"\n";
    let draft = b"position = \"Bottom\"\n\n[[CustomModule]]\nname = \"alpha\"\ncommand = \"a\"\n\n[[CustomModule]]\nname = \"beta\"\ncommand = \"b\"\n";
    let (mut app, path) = ashell_app_with_draft("disabled-stale-reset", source, draft);
    let reset_confirm = confirm_window(&mut app, ConfirmKind::ResetDefaults(Component::Ashell));
    let draft_before = app.draft(Component::Ashell).unwrap().to_vec();
    app.set_detection(ashell_detected().with_feature(Feature::Ashell, false));
    let _ = app.update(Message::Confirm(reset_confirm));
    assert_eq!(
        app.draft(Component::Ashell).unwrap(),
        draft_before.as_slice(),
        "stale reset confirmation must not mutate the draft"
    );
    assert!(app.is_dirty(Component::Ashell));
    assert!(
        app.validation().is_some_and(|state| state
            .result
            .as_ref()
            .is_err_and(|error| { error.contains("disabled or unavailable") })),
        "stale reset confirmation must report the disabled component"
    );
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert!(!app.run_next_operation());
    assert_eq!(std::fs::read(&path).unwrap(), source);

    let path = temp_config("disabled-stale-delete", source);
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    let generation = app.custom_module_generation();
    let delete_confirm = confirm_window(
        &mut app,
        ConfirmKind::DeleteCustomModule {
            index: 0,
            generation,
        },
    );
    let draft_before = app.draft(Component::Ashell).unwrap().to_vec();
    let generation_before = app.custom_module_generation();
    app.set_detection(ashell_detected().with_feature(Feature::Ashell, false));
    let _ = app.update(Message::Confirm(delete_confirm));
    assert_eq!(
        app.draft(Component::Ashell).unwrap(),
        draft_before.as_slice(),
        "stale delete confirmation must not mutate the draft"
    );
    assert_eq!(app.custom_module_generation(), generation_before);
    assert!(
        app.validation().is_some_and(|state| state
            .result
            .as_ref()
            .is_err_and(|error| { error.contains("disabled or unavailable") })),
        "stale delete confirmation must report the disabled component"
    );
    assert!(app.pending_phase(Component::Ashell).is_none());
    assert!(!app.run_next_operation());
    assert_eq!(std::fs::read(&path).unwrap(), source);
}

#[test]
fn disabled_applications_feature_rejects_write_without_worker() {
    let root = temp_root("disabled-apps-write");
    let mimeapps = root.join("mimeapps.list");
    std::fs::write(&mimeapps, b"").unwrap();
    write_desktop(&root, "firefox.desktop", "Firefox", "text/html;");
    let mut app = apps_app(&root, apps_detection());
    let _ = app.update(Message::OpenApps);
    app.set_detection(apps_detection().with_feature(Feature::Applications, false));
    let _ = app.update(Message::AppsSetRole(0, "firefox.desktop".to_owned()));
    assert!(app.apps_error().is_some());
    assert!(app.apps_write_pending_id_for_test().is_none());
    assert_eq!(std::fs::read_to_string(&mimeapps).unwrap(), "");
}

fn write_gtk4_appearance(
    config_home: &Path,
    layout: &str,
    dark: Option<bool>,
    colors: Option<[&str; 6]>,
) {
    let dir = config_home.join("gtk-4.0");
    std::fs::create_dir_all(&dir).expect("create gtk4 dir");
    let mut ini = format!(
        "[Settings]\ngtk-decoration-layout={layout}\ngtk-theme-name=Adwaita\ngtk-font-name=Noto Sans 11\n"
    );
    if let Some(dark) = dark {
        ini.push_str(&format!("gtk-application-prefer-dark-theme={dark}\n"));
    }
    std::fs::write(dir.join("settings.ini"), ini).expect("write gtk4 settings");
    let css_path = dir.join("gtk.css");
    if let Some([background, foreground, primary, success, warning, error]) = colors {
        let scheme = if dark.unwrap_or(true) {
            "dark"
        } else {
            "light"
        };
        let css = format!(
            concat!(
                "@define-color theme_bg_color {background};\n",
                "@define-color theme_fg_color {foreground};\n",
                "@define-color theme_selected_bg_color {primary};\n",
                "@define-color error_color {error};\n",
                "@define-color warning_color {warning};\n",
                "@define-color success_color {success};\n",
                "@define-color window_bg_color {background};\n",
                "@define-color window_fg_color {foreground};\n",
                "@define-color headerbar_bg_color {background};\n",
                "@define-color headerbar_fg_color {foreground};\n",
                "@define-color accent_bg_color {primary};\n",
                "@define-color destructive_bg_color {error};\n",
                "@define-color error_bg_color {error};\n",
                "color-scheme: {scheme};\n",
            ),
            background = background,
            foreground = foreground,
            primary = primary,
            error = error,
            warning = warning,
            success = success,
            scheme = scheme,
        );
        std::fs::write(css_path, css).expect("write gtk4 css");
    } else if css_path.exists() {
        std::fs::remove_file(css_path).expect("remove gtk4 css");
    }
}

fn assert_header_follows_theme(app: &App) {
    let theme = app.current_theme();
    let palette = theme.palette();
    let surface = window_background_style(&theme);
    assert_eq!(surface.background, Some(palette.background.into()));
    assert_eq!(surface.text_color, Some(palette.text));
    let header = header_bar_style(&theme, HEADER_RADIUS);
    assert!(header.background.is_none());
    assert_eq!(header.text_color, Some(palette.text));
    assert_eq!(
        header.border.radius,
        iced::border::Radius {
            top_left: HEADER_RADIUS,
            top_right: HEADER_RADIUS,
            bottom_right: 0.0,
            bottom_left: 0.0,
        }
    );
}

#[test]
fn window_settings_route_close_requests_and_enable_transparency() {
    let appearance = Gtk4Appearance {
        present: true,
        dark: false,
        buttons: WindowButtonLayout {
            left: Vec::new(),
            right: vec![WindowButton::Close],
        },
        ..Gtk4Appearance::default()
    };
    let main = main_window_settings_for_test(&appearance);
    assert!(!main.exit_on_close_request);
    assert!(main.transparent);
    assert!(!main.decorations);
    assert!(main.closeable);
    assert!(!main.minimizable);
    assert_eq!(main.size, iced::Size::new(1080.0, 720.0));
    assert_eq!(main.min_size, Some(iced::Size::new(640.0, 480.0)));

    let child = child_window_settings_for_test(&appearance, (480.0, 280.0));
    assert!(!child.exit_on_close_request);
    assert!(child.transparent);
    assert!(!child.decorations);
    assert!(child.closeable);
    assert!(!child.minimizable);
    assert_eq!(child.min_size, Some(iced::Size::new(260.0, 160.0)));

    #[cfg(target_os = "linux")]
    {
        assert_eq!(main.platform_specific.application_id, "desktop-settings");
        assert_eq!(child.platform_specific.application_id, "desktop-settings");
    }
}

#[test]
fn desktop_entry_matches_window_application_id_and_icon() {
    let entry = include_str!("../../assets/desktop-settings.desktop");
    assert!(entry.contains("Icon=desktop-settings"));
    assert!(entry.contains("StartupWMClass=desktop-settings"));
    assert!(entry.contains("Exec=desktop-settings"));
    let icon =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/desktop-settings.svg");
    assert!(icon.is_file(), "missing desktop-settings icon asset");
}

#[test]
fn gtk4_appearance_drives_gui_theme_and_header_bar() {
    let (mut app, home, _config) = theming_app("gtk4-gui", THEMING_SOURCE);
    let config_home = home.join(".config");
    assert_eq!(
        app.current_theme(),
        iced::Theme::Dark,
        "missing GTK4 files default to Dark"
    );
    assert_header_follows_theme(&app);
    app.reload_system_appearance_for_test();

    write_gtk4_appearance(
        &config_home,
        "close:minimize",
        Some(true),
        Some([
            "#0a0b0c", "#eeeeee", "#ff0000", "#00ff00", "#ffff00", "#0000ff",
        ]),
    );
    app.reload_system_appearance_for_test();
    let theme = app.current_theme();
    let palette = theme.palette();
    assert_eq!(palette.background, iced::Color::from_rgb8(0x0a, 0x0b, 0x0c));
    assert_eq!(palette.text, iced::Color::from_rgb8(0xee, 0xee, 0xee));
    assert_eq!(palette.primary, iced::Color::from_rgb8(0xff, 0x00, 0x00));
    assert_eq!(palette.success, iced::Color::from_rgb8(0x00, 0xff, 0x00));
    assert_eq!(palette.warning, iced::Color::from_rgb8(0xff, 0xff, 0x00));
    assert_eq!(palette.danger, iced::Color::from_rgb8(0x00, 0x00, 0xff));
    assert_header_follows_theme(&app);
    match header_button_style(&theme, iced::widget::button::Status::Hovered, 16.0).background {
        Some(iced::Background::Color(color)) => {
            assert_eq!(color.r, palette.text.r);
            assert_eq!(color.g, palette.text.g);
            assert_eq!(color.b, palette.text.b);
        }
        other => panic!("expected text-colour overlay, got {other:?}"),
    }
    let layout = app.header_button_layout_for_test();
    assert_eq!(layout.left, vec![WindowButton::Close]);
    assert_eq!(layout.right, vec![WindowButton::Minimize]);
    app.render_content_for_test();
    if let Some(id) = app.main_window_id_for_test() {
        app.render_window_for_test(id);
    }
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    app.render_window_for_test(confirm);

    // GTK3 layout files are no longer read for the GUI header bar.
    let gtk3 = config_home.join("gtk-3.0");
    std::fs::create_dir_all(&gtk3).expect("create gtk3 dir");
    std::fs::write(
        gtk3.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=:minimize,maximize,close\n",
    )
    .expect("write gtk3 settings");
    write_gtk4_appearance(
        &config_home,
        ":close",
        Some(true),
        Some([
            "#0a0b0c", "#eeeeee", "#ff0000", "#00ff00", "#ffff00", "#0000ff",
        ]),
    );
    app.reload_system_appearance_for_test();
    assert_eq!(
        app.header_button_layout_for_test(),
        WindowButtonLayout {
            left: Vec::new(),
            right: vec![WindowButton::Close],
        }
    );

    // An explicit empty GTK layout hides every window control.
    write_gtk4_appearance(
        &config_home,
        ":",
        Some(true),
        Some([
            "#0a0b0c", "#eeeeee", "#ff0000", "#00ff00", "#ffff00", "#0000ff",
        ]),
    );
    app.reload_system_appearance_for_test();
    assert_eq!(
        app.header_button_layout_for_test(),
        WindowButtonLayout {
            left: Vec::new(),
            right: Vec::new(),
        }
    );

    write_gtk4_appearance(
        &config_home,
        ":close",
        Some(true),
        Some([
            "#0a0b0c", "#eeeeee", "#ff0000", "#00ff00", "#ffff00", "#0000ff",
        ]),
    );
    app.reload_system_appearance_for_test();

    // Server-side decoration preference is gone; the iced header bar is always drawn.
    let preference = config_home.join("cosmic/com.system76.CosmicComp/v1/decoration_preference");
    std::fs::create_dir_all(preference.parent().expect("parent")).expect("create cosmic comp dir");
    std::fs::write(&preference, "ServerSide\n").expect("write server side preference");
    app.reload_system_appearance_for_test();
    assert_eq!(
        app.header_button_layout_for_test(),
        WindowButtonLayout {
            left: Vec::new(),
            right: vec![WindowButton::Close],
        }
    );
}

#[test]
fn niri_clear_spring_discards_raw_text_and_programmatic_flush_keeps_cleared() {
    let path = temp_niri("niri-clear-spring-raw", b"layout {\n    gaps 8\n}\n");
    let mut app = niri_app(path);
    let _ = app.update(Message::SelectComponent(Component::Niri));

    let _ = app.update(Message::NiriText(
        NiriField::WindowOpenSpringStiffness,
        "900".to_owned(),
    ));
    assert_eq!(
        app.niri_raw_text(NiriField::WindowOpenSpringStiffness),
        Some("900")
    );
    let _ = app.update(Message::NiriClearSpring(NiriAnimationKind::WindowOpen));
    assert_eq!(
        app.niri_raw_text(NiriField::WindowOpenSpringStiffness),
        None,
        "clearing a spring must discard its raw input buffer"
    );
    let _ = app.update(Message::FlushPendingDrafts);
    let draft = String::from_utf8(app.draft(Component::Niri).expect("draft").to_vec()).unwrap();
    assert!(!draft.contains("900"), "{draft}");
    assert!(!draft.contains("spring"), "{draft}");

    let _ = app.update(Message::NiriText(
        NiriField::WindowCloseSpringStiffness,
        "901".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    let draft = String::from_utf8(app.draft(Component::Niri).expect("draft").to_vec()).unwrap();
    assert!(draft.contains("901"), "{draft}");
    let _ = app.update(Message::NiriClearSpring(NiriAnimationKind::WindowClose));
    assert_eq!(
        app.niri_raw_text(NiriField::WindowCloseSpringStiffness),
        None
    );
    let _ = app.update(Message::NiriText(
        NiriField::KeyboardLayout,
        "us".to_owned(),
    ));
    let _ = app.update(Message::FlushPendingDrafts);
    let draft = String::from_utf8(app.draft(Component::Niri).expect("draft").to_vec()).unwrap();
    assert!(draft.contains("layout \"us\""), "{draft}");
    assert!(!draft.contains("901"), "{draft}");
    assert!(!draft.contains("spring"), "{draft}");
}

#[cfg(unix)]
#[test]
fn niri_wallpaper_and_remove_discard_raw_spawn_buffers() {
    let (mut app, niri, image, _marker) = awww_harness("awww-raw-spawn", AWWW_BASE_NIRI, false);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriSpawnText(1, "awww img /old.jpg".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.niri_spawn_raw_text(1), Some("awww img /old.jpg"));

    let canonical = std::fs::canonicalize(&image).expect("canonical image");
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    let _ = app.update(Message::AwwwApply);
    assert_eq!(
        app.niri_spawn_raw_text(1),
        None,
        "wallpaper update must clear stale spawn raw text before the async apply finishes"
    );
    run_all_deferred(&mut app, 6);
    assert_eq!(app.niri_spawn_raw_text(1), None);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "12".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    let rendered = std::fs::read_to_string(&niri).expect("read niri");
    assert!(
        rendered.contains(&canonical.display().to_string()),
        "{rendered}"
    );
    assert!(!rendered.contains("/old.jpg"), "{rendered}");

    let (mut app, niri, _image, _marker) = awww_harness("awww-raw-remove", AWWW_BASE_NIRI, false);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriSpawnText(0, "awww-daemon".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    assert_eq!(app.niri_spawn_raw_text(0), Some("awww-daemon"));
    let _ = app.update(Message::AwwwRemove);
    assert_eq!(
        app.niri_spawn_raw_text(0),
        None,
        "remove must clear stale spawn raw text before the async apply finishes"
    );
    run_all_deferred(&mut app, 6);
    assert_eq!(app.niri_spawn_raw_text(0), None);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriText(NiriField::LayoutGaps, "14".to_owned()));
    let _ = app.update(Message::FlushPendingDrafts);
    let rendered = std::fs::read_to_string(&niri).expect("read niri");
    assert!(!rendered.contains("awww"), "{rendered}");
}

#[test]
fn appearance_generation_rejects_stale_and_skips_equal_apply() {
    let root = temp_root("appearance-generation");
    let config_home = root.join("config");
    write_gtk4_appearance(&config_home, "close:minimize", Some(true), None);

    let mut app = App::for_test_deferred(args(), Detection::default());
    app.set_appearance_config_home_for_test(config_home.clone());
    let before = app.appearance_apply_count_for_test();
    let _ = app.update(Message::RefreshSystemAppearance);
    let generation = app.appearance_generation_for_test();
    assert!(generation > 0);
    assert!(app.run_next_operation(), "focus refresh worker");
    let layout = app.header_button_layout_for_test();
    assert_eq!(layout.left, vec![WindowButton::Close]);
    assert_eq!(layout.right, vec![WindowButton::Minimize]);
    let applied = app.appearance_apply_count_for_test();
    assert_eq!(applied, before + 1);

    let stale_generation = generation.wrapping_sub(1);
    let _ = app.update(Message::SystemAppearanceLoaded {
        generation: stale_generation,
        appearance: Box::new(Gtk4Appearance::default()),
    });
    assert_eq!(
        app.header_button_layout_for_test(),
        layout,
        "stale appearance completion must be dropped"
    );
    assert_eq!(app.appearance_apply_count_for_test(), applied);

    let current = read_gtk4_appearance(&config_home);
    let _ = app.update(Message::SystemAppearanceLoaded {
        generation,
        appearance: Box::new(current),
    });
    assert_eq!(
        app.appearance_apply_count_for_test(),
        applied,
        "equal fallback appearance must skip reapplying the theme"
    );
}

#[test]
fn appearance_generations_reject_stale_cross_source_completions() {
    let home = temp_root("appearance-cross-source");
    let config_home = home.join(".config");
    let ashell_config = config_home.join("ashell/config.toml");
    std::fs::create_dir_all(ashell_config.parent().expect("parent")).expect("create ashell dir");
    std::fs::write(&ashell_config, THEMING_SOURCE).expect("write ashell config");
    let settings_ini = config_home.join("gtk-4.0/settings.ini");
    let write_layout = |layout: &str| {
        std::fs::create_dir_all(settings_ini.parent().expect("parent")).expect("create gtk dir");
        std::fs::write(
            &settings_ini,
            format!("[Settings]\ngtk-decoration-layout={layout}\n"),
        )
        .expect("write gtk layout");
    };
    write_layout("close:minimize");

    let mut test_args = args();
    test_args.ashell_config = Some(ashell_config);
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(config_home.clone());
    app.set_theming_home_for_test(home.clone());
    let old_appearance = read_gtk4_appearance(&config_home);
    app.reload_system_appearance_for_test();
    assert_eq!(
        app.header_button_layout_for_test().left,
        vec![WindowButton::Close]
    );

    let _ = app.update(Message::RefreshSystemAppearance);
    let stale_focus_generation = app.appearance_generation_for_test();
    let _ = app.update(Message::OpenTheming);
    let theming_generation = app.theming_data_generation_for_test();
    let theming_appearance_generation = app.appearance_generation_for_test();
    assert!(theming_appearance_generation > stale_focus_generation);
    let _ = app.update(Message::SystemAppearanceLoaded {
        generation: stale_focus_generation,
        appearance: Box::new(old_appearance.clone()),
    });
    assert_eq!(
        app.header_button_layout_for_test().left,
        vec![WindowButton::Close],
        "older focus completion must not overwrite newer theming request state"
    );

    write_layout(":maximize,close");
    let new_appearance = read_gtk4_appearance(&config_home);
    let _ = app.update(Message::RefreshSystemAppearance);
    let newest_focus_generation = app.appearance_generation_for_test();
    let _ = app.update(Message::SystemAppearanceLoaded {
        generation: newest_focus_generation,
        appearance: Box::new(new_appearance),
    });
    let new_layout = app.header_button_layout_for_test();
    assert!(new_layout.left.is_empty());
    assert_eq!(
        new_layout.right,
        vec![WindowButton::Maximize, WindowButton::Close]
    );

    let stale_fallback = ThemingData::for_test(
        None,
        None,
        Some("stale fallback".to_owned()),
        old_appearance.clone(),
    );
    let _ = app.update(Message::ThemingDataLoaded {
        generation: theming_generation,
        appearance_generation: theming_appearance_generation,
        window_buttons_edit_generation: 0,
        reset_window_buttons: false,
        preserve_error: false,
        data: Box::new(stale_fallback),
    });
    assert_eq!(
        app.header_button_layout_for_test(),
        new_layout,
        "stale fallback appearance must not revert newer focus state"
    );

    let stale_status = ThemingData::for_test(
        Some(ThemingStatus {
            available: false,
            source: None,
            targets: Vec::new(),
            show_minimize: true,
            show_maximize: true,
            show_close: true,
        }),
        None,
        None,
        old_appearance,
    );
    let _ = app.update(Message::ThemingDataLoaded {
        generation: theming_generation,
        appearance_generation: theming_appearance_generation,
        window_buttons_edit_generation: 0,
        reset_window_buttons: false,
        preserve_error: false,
        data: Box::new(stale_status),
    });
    assert_eq!(app.header_button_layout_for_test(), new_layout);
}

#[test]
fn focus_refresh_coalesces_inflight_requests_and_skips_equal_apply() {
    let root = temp_root("appearance-coalesce");
    let config_home = root.join("config");
    std::fs::create_dir_all(&config_home).expect("create config home");
    let mut app = App::for_test_deferred(args(), Detection::default());
    app.set_appearance_config_home_for_test(config_home);
    let before = app.appearance_apply_count_for_test();
    let _ = app.update(Message::RefreshSystemAppearance);
    let _ = app.update(Message::RefreshSystemAppearance);
    let _ = app.update(Message::RefreshSystemAppearance);
    assert!(app.run_next_operation(), "first coalesced worker");
    assert!(
        !app.run_next_operation(),
        "unchanged focus storm must not spawn a trailing worker"
    );
    assert_eq!(
        app.appearance_apply_count_for_test(),
        before,
        "equal appearance must skip applying the theme"
    );
}

#[test]
fn focus_refresh_skips_unchanged_gtk4_files_and_runs_on_change() {
    let root = temp_root("appearance-fingerprint");
    let config_home = root.join("config");
    write_gtk4_appearance(&config_home, "close:minimize", Some(true), None);
    let mut app = App::for_test_deferred(args(), Detection::default());
    app.set_appearance_config_home_for_test(config_home.clone());
    let _ = app.update(Message::RefreshSystemAppearance);
    let first_generation = app.appearance_generation_for_test();
    assert!(first_generation > 0);
    assert!(app.run_next_operation(), "initial appearance worker");
    let layout = app.header_button_layout_for_test();
    assert_eq!(layout.left, vec![WindowButton::Close]);
    assert_eq!(layout.right, vec![WindowButton::Minimize]);
    let applies = app.appearance_apply_count_for_test();

    let _ = app.update(Message::RefreshSystemAppearance);
    assert_eq!(
        app.appearance_generation_for_test(),
        first_generation,
        "unchanged GTK4 files must skip the focus refresh"
    );
    assert!(!app.run_next_operation());
    assert_eq!(app.appearance_apply_count_for_test(), applies);

    write_gtk4_appearance(&config_home, "close:", Some(true), None);
    let _ = app.update(Message::RefreshSystemAppearance);
    assert!(app.appearance_generation_for_test() > first_generation);
    assert!(app.run_next_operation(), "changed appearance worker");
    let changed = app.header_button_layout_for_test();
    assert_eq!(changed.left, vec![WindowButton::Close]);
    assert!(changed.right.is_empty());
    assert_eq!(app.appearance_apply_count_for_test(), applies + 1);
}

#[test]
fn responsive_layout_breakpoints_and_resize_routing() {
    assert_eq!(layout_mode_for_width(1080.0), LayoutMode::Wide);
    assert_eq!(layout_mode_for_width(900.0), LayoutMode::Wide);
    assert_eq!(layout_mode_for_width(899.0), LayoutMode::Compact);
    assert_eq!(layout_mode_for_width(760.0), LayoutMode::Compact);
    assert_eq!(layout_mode_for_width(759.0), LayoutMode::Narrow);
    assert_eq!(layout_mode_for_width(640.0), LayoutMode::Narrow);

    let mut app = app_with(Detection::default());
    let main = app.main_window().expect("main window");
    assert_eq!(app.layout_mode_for_test(), LayoutMode::Wide);
    app.render_window_for_test(main);

    let _ = app.update(Message::WindowResized(main, iced::Size::new(840.0, 620.0)));
    assert_eq!(app.layout_mode_for_test(), LayoutMode::Compact);
    app.render_window_for_test(main);

    let _ = app.update(Message::WindowResized(main, iced::Size::new(700.0, 520.0)));
    assert_eq!(app.layout_mode_for_test(), LayoutMode::Narrow);
    app.render_window_for_test(main);

    let child = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(child, WindowKind::About));
    let _ = app.update(Message::WindowResized(child, iced::Size::new(300.0, 240.0)));
    assert_eq!(
        app.layout_mode_for_test(),
        LayoutMode::Narrow,
        "child window size must not change the main responsive mode"
    );
}

#[test]
fn header_maximize_tracks_state_and_child_windows() {
    let mut app = app_with(Detection::default());
    let main = app.main_window().expect("main window");
    assert!(!app.window_maximized_for_test(main));

    let _ = app.update(Message::HeaderMaximize(main));
    assert!(app.window_maximized_for_test(main));
    let _ = app.update(Message::HeaderMaximize(main));
    assert!(!app.window_maximized_for_test(main));

    let _ = app.update(Message::WindowMaximizedLoaded {
        window: main,
        maximized: true,
    });
    assert!(app.window_maximized_for_test(main));

    let child = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(child, WindowKind::About));
    assert!(!app.window_maximized_for_test(child));
    let _ = app.update(Message::HeaderMaximize(child));
    assert!(app.window_maximized_for_test(child));
    let _ = app.update(Message::WindowClosed(child));
    assert!(!app.window_maximized_for_test(child));
}

#[test]
fn window_keyboard_shortcuts_map_alt_fkeys() {
    fn key_press(
        named: iced::keyboard::key::Named,
        modifiers: iced::keyboard::Modifiers,
        repeat: bool,
    ) -> iced::keyboard::Event {
        let key = iced::keyboard::Key::Named(named);
        iced::keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat,
        }
    }

    let alt = iced::keyboard::Modifiers::ALT;
    assert_eq!(
        window_shortcut_for_event(&key_press(iced::keyboard::key::Named::F9, alt, false)),
        Some(WindowShortcut::Minimize)
    );
    assert_eq!(
        window_shortcut_for_event(&key_press(iced::keyboard::key::Named::F10, alt, false)),
        Some(WindowShortcut::Maximize)
    );
    assert_eq!(
        window_shortcut_for_event(&key_press(iced::keyboard::key::Named::F4, alt, false)),
        Some(WindowShortcut::Close)
    );
    for event in [
        key_press(
            iced::keyboard::key::Named::F4,
            iced::keyboard::Modifiers::NONE,
            false,
        ),
        key_press(
            iced::keyboard::key::Named::F4,
            alt | iced::keyboard::Modifiers::CTRL,
            false,
        ),
        key_press(
            iced::keyboard::key::Named::F10,
            alt | iced::keyboard::Modifiers::SHIFT,
            false,
        ),
        key_press(iced::keyboard::key::Named::F9, alt, true),
        key_press(iced::keyboard::key::Named::F5, alt, false),
    ] {
        assert_eq!(window_shortcut_for_event(&event), None);
    }
}

#[test]
fn initial_theming_reuses_supplied_appearance_without_second_read() {
    let root = temp_root("initial-theming-reuse");
    let config_home = root.join(".config");
    write_gtk4_appearance(
        &config_home,
        "close:",
        Some(true),
        Some([
            "#010203", "#040506", "#070809", "#0a0b0c", "#0d0e0f", "#101112",
        ]),
    );
    let ashell = root.join("ashell.toml");
    std::fs::write(&ashell, THEMING_SOURCE).expect("write ashell config");
    let supplied = read_gtk4_appearance(&config_home);
    write_gtk4_appearance(
        &config_home,
        ":maximize,close",
        Some(false),
        Some([
            "#f1f2f3", "#111213", "#3366cc", "#22aa44", "#e0aa00", "#cc2233",
        ]),
    );
    let mut test_args = args();
    test_args.ashell_config = Some(ashell);
    let mut app = App::for_test(test_args, theming_detection());
    app.set_appearance_config_home_for_test(config_home);
    let _ = app.apply_initial_theming_for_test(supplied.clone());
    assert_eq!(
        app.current_theme().palette().background,
        iced::Color::from_rgb8(0x01, 0x02, 0x03)
    );
    assert_eq!(app.header_button_layout_for_test(), supplied.buttons);
    assert_eq!(
        app.header_button_layout_for_test().left,
        vec![WindowButton::Close]
    );
    assert_header_follows_theme(&app);
    assert_ne!(
        app.current_theme().palette().background,
        iced::Color::from_rgb8(0xf1, 0xf2, 0xf3),
        "startup theming must reuse the supplied appearance without re-reading disk"
    );
}

#[test]
fn gtk4_partial_css_selects_inferred_dark_and_removal_falls_back_to_preference() {
    let (mut app, home, _config) = theming_app("gtk4-fallback-light", THEMING_SOURCE);
    let config_home = home.join(".config");
    let gtk4 = config_home.join("gtk-4.0");
    std::fs::create_dir_all(&gtk4).expect("create gtk4 dir");
    std::fs::write(
        gtk4.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=close:minimize\ngtk-application-prefer-dark-theme=false\n",
    )
    .expect("write gtk4 settings");

    // A partial dark palette still infers dark from the background color even
    // when prefer-dark says false.
    std::fs::write(
        gtk4.join("gtk.css"),
        "@define-color theme_bg_color #0a0b0c;\n@define-color theme_fg_color #eeeeee;\n",
    )
    .expect("write partial dark gtk4 css");
    app.reload_system_appearance_for_test();
    assert_eq!(app.current_theme(), iced::Theme::Dark);
    assert_header_follows_theme(&app);
    assert_eq!(
        app.header_button_layout_for_test().left,
        vec![WindowButton::Close]
    );

    // A partial light palette keeps the Light fallback.
    std::fs::write(
        gtk4.join("gtk.css"),
        "@define-color theme_bg_color #faf4ed;\n@define-color theme_fg_color #222222;\n",
    )
    .expect("write partial light gtk4 css");
    app.reload_system_appearance_for_test();
    assert_eq!(app.current_theme(), iced::Theme::Light);
    assert_header_follows_theme(&app);

    write_gtk4_appearance(
        &config_home,
        "close:minimize",
        Some(false),
        Some([
            "#f1f2f3", "#111213", "#3366cc", "#22aa44", "#e0aa00", "#cc2233",
        ]),
    );
    app.reload_system_appearance_for_test();
    let palette = app.current_theme().palette();
    assert_eq!(palette.background, iced::Color::from_rgb8(0xf1, 0xf2, 0xf3));
    assert_eq!(palette.text, iced::Color::from_rgb8(0x11, 0x12, 0x13));
    assert_eq!(palette.primary, iced::Color::from_rgb8(0x33, 0x66, 0xcc));
    assert_eq!(palette.success, iced::Color::from_rgb8(0x22, 0xaa, 0x44));
    assert_eq!(palette.warning, iced::Color::from_rgb8(0xe0, 0xaa, 0x00));
    assert_eq!(palette.danger, iced::Color::from_rgb8(0xcc, 0x22, 0x33));
    assert_header_follows_theme(&app);

    // Removing gtk.css reverts to the Light/Dark preference fallback.
    std::fs::remove_file(gtk4.join("gtk.css")).expect("remove gtk4 css");
    app.reload_system_appearance_for_test();
    assert_eq!(app.current_theme(), iced::Theme::Light);
    assert_header_follows_theme(&app);
    std::fs::write(
        gtk4.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=close:minimize\ngtk-application-prefer-dark-theme=true\n",
    )
    .expect("write dark gtk4 settings");
    app.reload_system_appearance_for_test();
    assert_eq!(app.current_theme(), iced::Theme::Dark);
    assert_header_follows_theme(&app);

    // Missing GTK4 files also default to Dark.
    std::fs::remove_dir_all(&gtk4).expect("remove gtk4 files");
    app.reload_system_appearance_for_test();
    assert_eq!(app.current_theme(), iced::Theme::Dark);
    assert_header_follows_theme(&app);
}

#[test]
fn gtk4_imported_wrapper_palette_selects_dark_and_custom_theme() {
    let (mut app, home, _config) = theming_app("gtk4-import", THEMING_SOURCE);
    let gtk4 = home.join(".config/gtk-4.0");
    std::fs::create_dir_all(&gtk4).expect("create gtk4 dir");
    std::fs::write(
        gtk4.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=:maximize,close\n",
    )
    .expect("write gtk4 settings");

    // Ursine/DMS wrapper: imported palette, success/warning omitted and derived.
    std::fs::write(
        gtk4.join("dank-colors.css"),
        "@define-color window_bg_color #1d211b;\n@define-color window_fg_color #e0e4db;\n@define-color accent_bg_color #4caf50;\n@define-color error_bg_color #f2b8b5;\n",
    )
    .expect("write shell palette");
    std::fs::write(gtk4.join("gtk.css"), "@import url(\"dank-colors.css\");\n")
        .expect("write gtk wrapper");
    app.reload_system_appearance_for_test();
    assert_eq!(
        app.current_theme().palette().background,
        iced::Color::from_rgb8(0x1d, 0x21, 0x1b)
    );
    assert_eq!(
        app.current_theme().palette().primary,
        iced::Color::from_rgb8(0x4c, 0xaf, 0x50)
    );
    assert_header_follows_theme(&app);

    // A complete imported palette becomes the custom GTK4-tinted theme.
    std::fs::write(
        gtk4.join("dank-colors.css"),
        "@define-color window_bg_color #1d211b;\n@define-color window_fg_color #e0e4db;\n@define-color accent_bg_color #4caf50;\n@define-color success_color #9ece6a;\n@define-color warning_color #e0af68;\n@define-color error_bg_color #f2b8b5;\n",
    )
    .expect("write complete shell palette");
    app.reload_system_appearance_for_test();
    assert_eq!(
        app.current_theme().palette().background,
        iced::Color::from_rgb8(0x1d, 0x21, 0x1b)
    );
    assert_header_follows_theme(&app);
}

#[test]
fn theming_apply_minimize_toggle_updates_header_layout() {
    let (mut app, home, _config) = theming_app("minimize-header", THEMING_SOURCE);
    let _ = app.update(Message::OpenTheming);
    assert!(
        app.header_button_layout_for_test()
            .contains(WindowButton::Minimize)
    );
    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        false,
    ));
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    let layout = app.header_button_layout_for_test();
    assert!(!layout.contains(WindowButton::Minimize));
    assert!(layout.left.is_empty());
    assert_eq!(
        layout.right,
        vec![WindowButton::Maximize, WindowButton::Close]
    );
    assert!(home.join(".config/gtk-4.0/settings.ini").is_file());

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        true,
    ));
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    let layout = app.header_button_layout_for_test();
    assert!(layout.left.is_empty());
    assert_eq!(
        layout.right,
        vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close
        ]
    );
}

#[test]
fn stale_theming_refresh_does_not_revert_header_layout() {
    let home = temp_root("theming-stale-header");
    let config_home = home.join(".config");
    let config = config_home.join("ashell/config.toml");
    std::fs::create_dir_all(config.parent().expect("parent")).expect("create ashell dir");
    std::fs::write(&config, THEMING_SOURCE).expect("write ashell config");
    let settings_ini = config_home.join("gtk-4.0/settings.ini");
    std::fs::create_dir_all(settings_ini.parent().expect("parent")).expect("create gtk dir");
    std::fs::write(
        &settings_ini,
        "[Settings]\ngtk-decoration-layout=close:minimize\n",
    )
    .expect("write old layout");
    let mut test_args = args();
    test_args.ashell_config = Some(config);
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(config_home.clone());
    app.set_theming_home_for_test(home.clone());
    let old_appearance = read_gtk4_appearance(&config_home);
    assert_eq!(
        app.header_button_layout_for_test().left,
        vec![WindowButton::Close]
    );

    let _ = app.update(Message::OpenTheming);
    let theming_generation = app.theming_data_generation_for_test();
    let old_appearance_generation = app.appearance_generation_for_test();
    std::fs::write(
        &settings_ini,
        "[Settings]\ngtk-decoration-layout=:maximize,close\n",
    )
    .expect("write new layout");
    let _ = app.update(Message::RefreshSystemAppearance);
    let new_appearance_generation = app.appearance_generation_for_test();
    let new_appearance = read_gtk4_appearance(&config_home);
    let _ = app.update(Message::SystemAppearanceLoaded {
        generation: new_appearance_generation,
        appearance: Box::new(new_appearance),
    });
    let new_layout = app.header_button_layout_for_test();
    assert!(!new_layout.contains(WindowButton::Minimize));

    let stale = ThemingData::for_test(
        Some(ThemingStatus {
            available: false,
            source: None,
            targets: Vec::new(),
            show_minimize: true,
            show_maximize: true,
            show_close: true,
        }),
        None,
        None,
        old_appearance,
    );
    let _ = app.update(Message::ThemingDataLoaded {
        generation: theming_generation,
        appearance_generation: old_appearance_generation,
        window_buttons_edit_generation: 0,
        reset_window_buttons: false,
        preserve_error: false,
        data: Box::new(stale),
    });
    assert_eq!(app.header_button_layout_for_test(), new_layout);
    assert!(app.run_next_operation(), "stale theming refresh completes");
    assert_eq!(
        app.header_button_layout_for_test(),
        new_layout,
        "stale theming refresh must not revert header layout"
    );
}

#[test]
fn focus_during_inflight_theming_refresh_keeps_theming_data_and_newer_appearance() {
    let home = temp_root("theming-focus-inflight");
    let config_home = home.join(".config");
    let config = config_home.join("ashell/config.toml");
    std::fs::create_dir_all(config.parent().expect("parent")).expect("create ashell dir");
    std::fs::write(&config, THEMING_SOURCE).expect("write ashell config");
    let settings_ini = config_home.join("gtk-4.0/settings.ini");
    std::fs::create_dir_all(settings_ini.parent().expect("parent")).expect("create gtk dir");
    std::fs::write(
        &settings_ini,
        "[Settings]\ngtk-decoration-layout=close:minimize\n",
    )
    .expect("write old layout");
    let mut test_args = args();
    test_args.ashell_config = Some(config.clone());
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(config_home.clone());
    app.set_theming_home_for_test(home.clone());
    assert!(app.theming_show_minimize());
    assert_eq!(
        app.theming_snapshot()
            .expect("initial snapshot")
            .colors
            .primary,
        "#112233"
    );

    std::fs::write(
        &config,
        b"[appearance]\nbackground_color = \"#101010\"\nprimary_color = \"#aa0000\"\n",
    )
    .expect("write updated ashell config");
    let _ = app.update(Message::OpenTheming);
    assert!(app.theming_refresh_pending_for_test());
    std::fs::write(
        &settings_ini,
        "[Settings]\ngtk-decoration-layout=:maximize,close\n",
    )
    .expect("write new layout");
    let _ = app.update(Message::RefreshSystemAppearance);
    assert!(app.theming_refresh_pending_for_test());
    let appearance_applies = app.appearance_apply_count_for_test();

    assert!(app.run_next_operation(), "theming refresh completes");
    assert!(!app.theming_refresh_pending_for_test());
    assert_eq!(
        app.theming_snapshot()
            .expect("updated snapshot")
            .colors
            .primary,
        "#aa0000",
        "matching theming result must update the snapshot even with a newer appearance"
    );
    let status = app.theming_status().expect("updated status");
    assert!(status.available);
    assert!(!status.show_minimize);
    assert!(
        !app.theming_show_minimize(),
        "matching theming result must refresh the show-minimize baseline"
    );
    assert_eq!(
        app.appearance_apply_count_for_test(),
        appearance_applies,
        "stale appearance from the theming worker must not be reapplied"
    );
    assert!(
        app.header_button_layout_for_test()
            .contains(WindowButton::Minimize),
        "the newer appearance worker has not completed yet"
    );

    assert!(app.run_next_operation(), "focus appearance completes");
    assert!(
        !app.header_button_layout_for_test()
            .contains(WindowButton::Minimize)
    );
    assert!(app.appearance_apply_count_for_test() > appearance_applies);
    let _ = app.update(Message::ApplyTheming);
    assert!(
        app.theming_error().is_none(),
        "theming apply must be enabled after the completed refresh"
    );
}

#[test]
fn theming_post_apply_refresh_preserves_edit_gates_apply_and_skips_focus() {
    let home = temp_root("theming-post-apply-refresh");
    let config = home.join(".config/ashell/config.toml");
    std::fs::create_dir_all(config.parent().expect("parent")).expect("create ashell dir");
    std::fs::write(&config, THEMING_SOURCE).expect("write ashell config");
    let mut test_args = args();
    test_args.ashell_config = Some(config);
    let mut app = App::for_test_deferred(test_args, theming_detection());
    app.set_appearance_config_home_for_test(home.join(".config"));
    app.set_theming_home_for_test(home.clone());
    let _ = app.update(Message::OpenTheming);
    assert!(app.run_next_operation(), "initial theming refresh");

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        false,
    ));
    let _ = app.update(Message::ApplyTheming);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    assert!(app.theming_pending());
    let _ = app.update(Message::RefreshSystemAppearance);
    assert!(app.run_next_operation(), "apply worker completes");
    assert!(app.theming_refresh_pending_for_test());

    let _ = app.update(Message::ThemingWindowButton(
        iced_headerbar::WindowButton::Minimize,
        true,
    ));
    assert!(
        app.theming_show_minimize(),
        "user toggle during post-apply refresh must take effect"
    );
    let _ = app.update(Message::ApplyTheming);
    assert!(
        app.theming_error().is_some(),
        "apply must be gated while the refresh is pending"
    );
    assert!(!app.theming_pending());
    assert!(app.run_next_operation(), "post-apply refresh completes");
    assert!(!app.theming_refresh_pending_for_test());
    assert!(
        app.theming_show_minimize(),
        "newer user toggle must survive the post-apply refresh"
    );
    assert!(
        !app.run_next_operation(),
        "focus refresh must be skipped while apply is pending"
    );
}

#[test]
fn header_close_matches_window_close_requested_for_dirty_pending_and_clean() {
    for use_header in [true, false] {
        let name = format!("header-close-dirty-{use_header}");
        let path = temp_config(&name, b"position = \"Top\"\n");
        let mut app = ashell_app(path);
        let _ = app.update(Message::SelectComponent(Component::Ashell));
        app.set_draft(Component::Ashell, b"position = \"Bottom\"\n".to_vec());
        let main = app.main_window().expect("main window");
        let message = if use_header {
            Message::HeaderClose(main)
        } else {
            Message::WindowCloseRequested(main)
        };
        let _ = app.update(message);
        assert!(app.is_dirty(Component::Ashell));
        assert_eq!(app.main_window(), Some(main));
        assert!(!app.shutdown_refused());
        let confirm = iced::window::Id::unique();
        let _ = app.update(Message::ChildOpened(
            confirm,
            WindowKind::Confirm(ConfirmKind::DiscardAndQuit),
        ));
        let _ = app.update(Message::Confirm(confirm));
        assert!(!app.is_dirty(Component::Ashell));
    }

    for use_header in [true, false] {
        let (script, marker) = counting_validator(&format!("header-close-pending-{use_header}"));
        let path = temp_config(
            &format!("header-close-pending-config-{use_header}"),
            b"position = \"Top\"\n",
        );
        let mut test_args = args();
        test_args.ashell_config = Some(path);
        let detection = Detection {
            ashell: Some(PathBuf::from("/bin/ashell")),
            ashell_validate: Some(script),
            ..Detection::default()
        };
        let mut app = App::for_test_deferred(test_args, detection);
        let _ = app.update(Message::SelectComponent(Component::Ashell));
        let main = app.main_window().expect("main window");
        let _ = app.update(Message::ValidateCurrent);
        assert_eq!(
            app.pending_phase(Component::Ashell),
            Some(PendingPhase::Validating)
        );
        let message = if use_header {
            Message::HeaderClose(main)
        } else {
            Message::WindowCloseRequested(main)
        };
        let _ = app.update(message);
        assert!(app.shutdown_refused());
        assert_eq!(app.main_window(), Some(main));
        assert_eq!(
            app.pending_phase(Component::Ashell),
            Some(PendingPhase::Validating)
        );
        assert!(app.run_next_operation());
        assert_eq!(validation_calls(&marker), 1);
        let _ = app.update(Message::WindowCloseRequested(main));
        assert!(!app.shutdown_refused());
        assert_eq!(app.main_window(), Some(main));
    }

    for use_header in [true, false] {
        let name = format!("header-close-clean-{use_header}");
        let path = temp_config(&name, b"position = \"Top\"\n");
        let mut app = ashell_app(path);
        let _ = app.update(Message::SelectComponent(Component::Ashell));
        let main = app.main_window().expect("main window");
        let message = if use_header {
            Message::HeaderClose(main)
        } else {
            Message::WindowCloseRequested(main)
        };
        let _ = app.update(message);
        assert!(!app.shutdown_refused());
        assert_eq!(app.main_window(), Some(main));
        assert!(!app.is_dirty(Component::Ashell));
    }
}

#[cfg(unix)]
#[test]
fn validation_cache_invalidates_for_raw_string_niri_include() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-raw-include");
    let calls = root.join("calls");
    let script = root.join("niri");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf x >> '{}'\nexit 0\n", calls.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = root.join("config.kdl");
    let draft = b"include r\"extra.kdl\"\nlayout {\n    gaps 8\n}\n";
    std::fs::write(&config, draft).unwrap();
    let extra = root.join("extra.kdl");
    std::fs::write(&extra, b"prefer-no-csd\n").unwrap();
    let mut test_args = args();
    test_args.niri_config = Some(config.clone());
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        1,
        "raw include must be fingerprinted and cached while unchanged"
    );
    assert!(validation_dependencies_complete_for_test(
        Component::Niri,
        draft,
        Some(&config),
        None
    ));
    std::fs::write(&extra, b"prefer-no-csd\nchanged\n").unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "raw include change must invalidate the cache"
    );
}

#[cfg(unix)]
#[test]
fn validation_cache_refuses_incomplete_include_set_over_limit() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_root("validation-include-limit");
    let calls = root.join("calls");
    let script = root.join("niri");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf x >> '{}'\nexit 0\n", calls.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut source = String::new();
    for index in 0..66 {
        let name = format!("part-{index:02}.kdl");
        source.push_str(&format!("include \"{name}\"\n"));
        std::fs::write(
            root.join(&name),
            format!("environment {{\n    VAR{index} \"1\"\n}}\n"),
        )
        .unwrap();
    }
    source.push_str("layout {\n    gaps 8\n}\n");
    let config = root.join("config.kdl");
    std::fs::write(&config, &source).unwrap();
    let mut test_args = args();
    test_args.niri_config = Some(config.clone());
    let detection = Detection {
        niri: Some(script),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::Niri));
    assert!(!validation_dependencies_complete_for_test(
        Component::Niri,
        source.as_bytes(),
        Some(&config),
        None
    ));
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(validation_calls(&calls), 1);
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        2,
        "incomplete include fingerprint must not be cached"
    );
    std::fs::write(root.join("part-65.kdl"), b"prefer-no-csd\n").unwrap();
    let _ = app.update(Message::ValidateCurrent);
    assert_eq!(
        validation_calls(&calls),
        3,
        "65th include change must never hit a stale cache"
    );
}

#[test]
fn validation_dependency_scan_stops_at_file_cap_without_hashing_omitted_paths() {
    let root = temp_root("validation-deps-cap");
    let mut source = String::new();
    for index in 0..70 {
        let name = format!("part-{index:02}.kdl");
        source.push_str(&format!("include \"{name}\"\n"));
        std::fs::write(
            root.join(&name),
            format!("environment {{\n    VAR{index} \"1\"\n}}\n"),
        )
        .unwrap();
    }
    source.push_str("layout {\n    gaps 8\n}\n");
    let config = root.join("config.kdl");
    std::fs::write(&config, &source).unwrap();
    assert!(!validation_dependencies_complete_for_test(
        Component::Niri,
        source.as_bytes(),
        Some(&config),
        None
    ));
    let first = validation_dependencies_hash_for_test(
        Component::Niri,
        source.as_bytes(),
        Some(&config),
        None,
    );
    std::fs::write(root.join("late-extra.kdl"), b"prefer-no-csd\n").unwrap();
    let mut extended = source.clone();
    extended.push_str("include \"late-extra.kdl\"\n");
    let second = validation_dependencies_hash_for_test(
        Component::Niri,
        extended.as_bytes(),
        Some(&config),
        None,
    );
    assert_eq!(
        first, second,
        "incomplete scan must stop at the file cap and not hash omitted paths"
    );
    std::fs::write(root.join("part-00.kdl"), b"prefer-no-csd\n").unwrap();
    let third = validation_dependencies_hash_for_test(
        Component::Niri,
        source.as_bytes(),
        Some(&config),
        None,
    );
    assert_ne!(
        first, third,
        "scanned include content remains part of the fingerprint"
    );
}

#[test]
fn validation_dependency_hash_dedups_repeated_include_lines() {
    let root = temp_root("validation-repeat-includes");
    let config = root.join("config.kdl");
    let large = root.join("large.kdl");
    std::fs::write(&large, vec![b'\n'; 120 * 1024]).unwrap();
    let extra = root.join("extra.kdl");
    std::fs::write(&extra, b"prefer-no-csd\n").unwrap();
    let single = b"include \"large.kdl\"\nlayout {\n    gaps 8\n}\n".to_vec();
    let mut repeated = String::new();
    for _ in 0..4096 {
        repeated.push_str("include \"large.kdl\"\n");
    }
    repeated.push_str("layout {\n    gaps 8\n}\n");
    let first =
        validation_dependencies_hash_for_test(Component::Niri, &single, Some(&config), None);
    let second = validation_dependencies_hash_for_test(
        Component::Niri,
        repeated.as_bytes(),
        Some(&config),
        None,
    );
    assert_eq!(first, second, "duplicate includes must hash once");
    assert!(validation_dependencies_complete_for_test(
        Component::Niri,
        repeated.as_bytes(),
        Some(&config),
        None
    ));
    let mut with_extra = repeated.clone();
    with_extra.push_str("include \"extra.kdl\"\n");
    let third = validation_dependencies_hash_for_test(
        Component::Niri,
        with_extra.as_bytes(),
        Some(&config),
        None,
    );
    assert!(
        validation_dependencies_complete_for_test(
            Component::Niri,
            with_extra.as_bytes(),
            Some(&config),
            None
        ),
        "repeated includes must not consume the file cap"
    );
    assert_ne!(
        first, third,
        "deduplicated includes must leave room to fingerprint another include"
    );
    std::fs::write(&large, vec![b'\n'; 120 * 1024 + 1]).unwrap();
    let fourth =
        validation_dependencies_hash_for_test(Component::Niri, &single, Some(&config), None);
    assert_ne!(
        first, fourth,
        "deduplicated include content changes must change the fingerprint"
    );
}

#[test]
fn log_notify_copy_system_button_creates_user_config() {
    let root = temp_root("log-notify-copy");
    let home = root.join("home");
    let config_home = home.join(".config");
    let system = root.join("system-log-notify.toml");
    let system_text = r#"
[general]
line_cap_bytes = 4096
dropped_log = "/var/log/log-notify-dropped.log"

[[source]]
path = "/var/log/app.log"
pattern = "ERROR"
summary = "error"
body = "{line}"
urgency = "normal"
"#;
    std::fs::create_dir_all(&config_home).expect("create config home");
    std::fs::write(&system, system_text).expect("write system config");
    let user = config_home.join("log-notify/log-notify.toml");
    let fake_bin = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/desktop-settings-cli/fixtures/fake-bin");
    let mut test_args = args();
    test_args.log_notify_config = Some(user.clone());
    test_args.log_notify_system_config = Some(system);
    let detection = Detection {
        log_notify: Some(fake_bin.join("log-notify")),
        ..Detection::default()
    };
    let mut app = App::for_test(test_args, detection);
    let _ = app.update(Message::SelectComponent(Component::LogNotify));
    assert_eq!(app.section(), Section::LogNotify);
    app.render_window_for_test(app.main_window().expect("main window"));
    assert!(!user.exists());

    let _ = app.update(Message::LogNotifyCopySystem);
    assert_eq!(
        app.read_error(Component::LogNotify),
        None,
        "copy should not leave a read error"
    );
    assert_eq!(
        std::fs::read_to_string(&user).expect("read copied user config"),
        system_text
    );
    app.render_content_for_test();
    assert_eq!(
        app.form_error(Component::LogNotify),
        None,
        "copied config must parse as a valid editor form"
    );
}

#[test]
fn awww_resize_dropdown_persists_and_applies_to_session_and_legacy_flows() {
    use desktop_settings_core::prefs::Preferences;
    use desktop_settings_core::wallpaper::ResizeMode;

    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = temp_root("awww-resize-dropdown");
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("create home");
    let prefs = root.join("preferences.toml");
    let niri = temp_config(
        "awww-resize-dropdown-niri",
        b"spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let session_image = std::fs::canonicalize(test_image("awww-resize-session")).unwrap();
    let (session_awww, session_log) = fake_awww("awww-resize-session");
    let legacy_image = std::fs::canonicalize(test_image("awww-resize-legacy")).unwrap();
    let (legacy_awww, legacy_log) = fake_awww("awww-resize-legacy");
    let mut test_args = args();
    test_args.niri_config = Some(niri.clone());
    let mut app = App::for_test_deferred(
        test_args,
        Detection {
            niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
            awww: Some(legacy_awww),
            awww_session: Some(session_awww),
            ..Detection::default().with_feature(Feature::LegacyAwww, true)
        },
    );
    app.set_home_for_test(home);
    app.set_preferences_path_for_test(prefs.clone());

    let _ = app.update(Message::SelectComponent(Component::AwwwSession));
    let _ = app.update(Message::AwwwResize(ResizeMode::Fit));
    let saved = Preferences::load(&prefs).expect("load saved resize");
    assert_eq!(saved.awww_resize, Some(ResizeMode::Fit));
    let _ = app.update(Message::AwwwSessionPath(
        session_image.display().to_string(),
    ));
    let _ = app.update(Message::AwwwSessionApply);
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyAwwwSession);
    let _ = app.update(Message::Confirm(confirm));
    while app.run_next_operation() {}
    let logged = std::fs::read_to_string(&session_log).expect("read session log");
    let expected = format!("img --resize fit -- {}", session_image.display());
    assert!(logged.contains(&expected), "{logged}");
    assert!(app.awww_session_error().is_none());
    app.render_content_for_test();

    let _ = app.update(Message::SetLanguage("it-IT".to_owned()));
    let saved = Preferences::load(&prefs).expect("reload after language");
    assert_eq!(saved.awww_resize, Some(ResizeMode::Fit));
    assert_eq!(saved.language.as_deref(), Some("it-IT"));

    let _ = app.update(Message::AwwwResize(ResizeMode::Stretch));
    let saved = Preferences::load(&prefs).expect("reload stretch");
    assert_eq!(saved.awww_resize, Some(ResizeMode::Stretch));
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(legacy_image.display().to_string()));
    let _ = app.update(Message::AwwwApply);
    while app.run_next_operation() {}
    let config = desktop_settings_model::niri::NiriConfig::parse(
        std::fs::read_to_string(&niri).expect("read niri"),
    )
    .expect("parse niri");
    assert_eq!(
        config.values().spawn_at_startup[0].command,
        vec![
            "awww".to_owned(),
            "img".to_owned(),
            "--resize".to_owned(),
            "stretch".to_owned(),
            legacy_image.to_string_lossy().into_owned(),
        ]
    );
    let logged = std::fs::read_to_string(&legacy_log).expect("read legacy log");
    let expected = format!("img --resize stretch -- {}", legacy_image.display());
    assert!(logged.contains(&expected), "{logged}");
    assert!(app.awww_error().is_none(), "{:?}", app.awww_error());
}

#[test]
fn theming_maximize_and_close_toggles_reach_gtk_kde_and_cosmic_icons() {
    let (mut app, home, _config) = theming_app("window-controls", THEMING_SOURCE);
    let _ = app.update(Message::OpenTheming);
    let _ = app.update(Message::ThemingWindowButton(WindowButton::Maximize, false));
    let _ = app.update(Message::ThemingWindowButton(WindowButton::Close, false));
    assert_eq!(
        app.theming_window_buttons(),
        desktop_settings_core::theming::WindowButtons {
            minimize: true,
            maximize: false,
            close: false,
        }
    );
    app.render_content_for_test();
    let confirm = confirm_window(&mut app, ConfirmKind::ApplyTheming);
    let _ = app.update(Message::Confirm(confirm));
    let gtk4 = std::fs::read_to_string(home.join(".config/gtk-4.0/settings.ini"))
        .expect("read gtk4 settings");
    assert!(gtk4.contains("gtk-decoration-layout=:minimize"), "{gtk4}");
    assert!(
        gtk4.contains("gtk-icon-theme-name=desktop-settings-cosmic"),
        "{gtk4}"
    );
    let kde = std::fs::read_to_string(home.join(".config/kdeglobals")).expect("read kdeglobals");
    assert!(kde.contains("ButtonsOnRight=I\n"), "{kde}");
    assert!(
        home.join(
            ".local/share/icons/desktop-settings-cosmic/scalable/actions/window-close-symbolic.svg"
        )
        .is_file(),
        "COSMIC close icon missing"
    );
    assert!(app.theming_status().is_some_and(|status| {
        status.show_minimize && !status.show_maximize && !status.show_close
    }));
}

#[test]
fn color_picker_toggles_single_target_and_closes() {
    let mut app = app_with(Detection::default());
    let target = ColorTarget::NiriMain(NiriField::LayoutBorderActiveColor);
    let _ = app.update(Message::ColorPickerToggle(target));
    assert_eq!(app.active_color_picker_for_test(), Some(target));

    let other = ColorTarget::RaffiThemeColor(0);
    let _ = app.update(Message::ColorPickerToggle(other));
    assert_eq!(app.active_color_picker_for_test(), Some(other));
    let _ = app.update(Message::ColorPickerToggle(other));
    assert_eq!(app.active_color_picker_for_test(), None);

    let _ = app.update(Message::ColorPickerToggle(other));
    let _ = app.update(Message::ColorPickerClose);
    assert_eq!(app.active_color_picker_for_test(), None);
}

#[test]
fn color_targets_only_clear_where_clear_is_safe() {
    assert!(ColorTarget::NiriMain(NiriField::LayoutBackgroundColor).allows_clear());
    assert!(ColorTarget::RaffiPreviewColor(3).allows_clear());
    assert!(
        !ColorTarget::NiriGradient {
            field: NiriField::LayoutBorderActiveGradient,
            end: GradientEnd::From,
        }
        .allows_clear()
    );
    assert!(
        !ColorTarget::AshellWorkspaceColor {
            special: false,
            index: 0,
        }
        .allows_clear()
    );
}

#[test]
fn display_color_parser_accepts_hex_rgb_and_veila_arrays() {
    assert_eq!(
        parse_display_color("#7fc8ff"),
        Some(iced::Color::from_rgb8(0x7f, 0xc8, 0xff))
    );
    assert_eq!(
        parse_display_color("#7c8"),
        Some(iced::Color::from_rgb8(0x77, 0xcc, 0x88))
    );
    let rgba = parse_display_color("#7fc8ff40").expect("rgba hex");
    assert_eq!(rgba.into_rgba8()[3], 0x40);
    assert_eq!(
        parse_display_color("rgb(1, 2, 3)"),
        Some(iced::Color::from_rgb8(1, 2, 3))
    );
    let alpha = parse_display_color("rgba(1, 2, 3, 0.5)").expect("rgba()");
    assert!((alpha.a - 0.5).abs() < f32::EPSILON);
    assert_eq!(
        parse_display_color("[10, 20, 30]"),
        Some(iced::Color::from_rgb8(10, 20, 30))
    );
    assert_eq!(parse_display_color("nope"), None);
    assert_eq!(parse_display_color("#12345"), None);
    assert_eq!(parse_display_color("rgb(300, 0, 0)"), None);
}

#[test]
fn niri_mode_options_preferred_first_presets_then_custom() {
    let options = niri_mode_options("1234x567@60", "Preferred");
    assert_eq!(options.first().map(String::as_str), Some("Preferred"));
    assert!(options.contains(&"1920x1080".to_owned()));
    assert!(options.contains(&"3840x2160".to_owned()));
    assert_eq!(
        options
            .iter()
            .filter(|option| **option == "1234x567@60")
            .count(),
        1
    );
    let options = niri_mode_options("1920x1080", "Preferred");
    assert_eq!(
        options
            .iter()
            .filter(|option| **option == "1920x1080")
            .count(),
        1
    );
    let options = niri_mode_options("", "Preferred");
    assert_eq!(
        options
            .iter()
            .filter(|option| **option == "Preferred")
            .count(),
        1
    );
}

#[test]
fn ashell_color_pick_reaches_the_file() {
    let (mut app, path) = ashell_app_selected("ashell-color", b"position = \"Top\"\n");
    let _ = app.update(Message::ColorPicked(
        ColorTarget::AshellColor(AshellField::AppearanceBackgroundColor),
        "#112233".to_owned(),
    ));
    assert!(app.is_dirty(Component::Ashell));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read applied config");
    assert!(
        rendered.contains("background_color = \"#112233\""),
        "{rendered}"
    );

    let _ = app.update(Message::ColorPicked(
        ColorTarget::AshellColor(AshellField::AppearanceBackgroundColor),
        String::new(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read cleared config");
    assert!(!rendered.contains("background_color"), "{rendered}");
}

#[test]
fn ashell_bar_border_color_pick_reaches_the_file() {
    let (mut app, path) = ashell_app_selected("ashell-border-color", b"[appearance]\n");
    let _ = app.update(Message::ColorPicked(
        ColorTarget::AshellColor(AshellField::AppearanceBarBorderColor),
        "#123456".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read applied config");
    assert!(rendered.contains("[appearance.bar.border]"), "{rendered}");
    assert!(rendered.contains("color = \"#123456\""), "{rendered}");
}

#[test]
fn ashell_workspace_color_lists_add_edit_delete_reach_the_file() {
    let (mut app, path) = ashell_app_selected("ashell-workspace-colors", b"[appearance]\n");
    let _ = app.update(Message::AshellWorkspaceColorAdd(false));
    let _ = app.update(Message::AshellWorkspaceColorAdd(false));
    let _ = app.update(Message::AshellWorkspaceColorAdd(true));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::AshellWorkspaceColor {
            special: false,
            index: 0,
        },
        "#ff0000".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read applied config");
    assert!(rendered.contains("\"#ff0000\""), "{rendered}");
    assert!(rendered.contains("\"#89b4fa\""), "{rendered}");
    assert!(rendered.contains("special_workspace_colors"), "{rendered}");

    let _ = app.update(Message::AshellWorkspaceColorDelete(false, 0));
    let _ = app.update(Message::Apply(Component::Ashell));
    let rendered = std::fs::read_to_string(&path).expect("read deleted config");
    assert!(!rendered.contains("\"#ff0000\""), "{rendered}");
    assert!(rendered.contains("\"#89b4fa\""), "{rendered}");
}

#[test]
fn niri_main_color_and_gradient_endpoints_reach_the_file() {
    let path = temp_niri(
        "niri-colors",
        b"layout {\n    border {\n        active-color \"#000000\"\n        active-gradient from=\"#000000\" to=\"#ffffff\" angle=90\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriMain(NiriField::LayoutBorderActiveColor),
        "#112233".to_owned(),
    ));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriGradient {
            field: NiriField::LayoutBorderActiveGradient,
            end: GradientEnd::To,
        },
        "#aabbcc".to_owned(),
    ));
    assert!(app.is_dirty(Component::Niri));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("active-color \"#112233\""), "{rendered}");
    assert!(rendered.contains("to=\"#aabbcc\""), "{rendered}");
    assert!(rendered.contains("angle=90"), "{rendered}");
    assert!(rendered.contains("from=\"#000000\""), "{rendered}");
}

#[test]
fn niri_output_mode_dropdown_applies_and_preferred_clears() {
    let path = temp_niri(
        "niri-mode",
        b"output \"eDP-1\" {\n    mode \"1920x1080\"\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::Mode,
        "2560x1440".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("2560x1440"), "{rendered}");
    assert!(!rendered.contains("1920x1080"), "{rendered}");

    let _ = app.update(Message::NiriOutputText(
        0,
        NiriOutputField::Mode,
        String::new(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read cleared niri config");
    assert!(!rendered.contains("mode"), "{rendered}");
}

#[test]
fn niri_output_color_pick_reaches_the_file() {
    let path = temp_niri("niri-output-color", b"output \"DP-1\" {\n}\n");
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriOutput {
            index: 0,
            field: NiriOutputField::BackgroundColor,
        },
        "#0a0b0c".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(
        rendered.contains("background-color \"#0a0b0c\""),
        "{rendered}"
    );
}

#[test]
fn niri_output_layout_gradient_endpoint_reaches_the_file() {
    let path = temp_niri(
        "niri-output-layout-gradient",
        b"output \"DP-1\" {\n    layout {\n        border {\n            active-gradient from=\"#000000\" to=\"#ffffff\"\n        }\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriOutputLayoutGradient {
            index: 0,
            field: NiriLayoutField::BorderActiveGradient,
            end: GradientEnd::From,
        },
        "#010203".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("from=\"#010203\""), "{rendered}");
    assert!(rendered.contains("to=\"#ffffff\""), "{rendered}");
}

#[test]
fn niri_workspace_layout_color_pick_reaches_the_file() {
    let path = temp_niri(
        "niri-workspace-layout-color",
        b"workspace \"web\" {\n    layout {\n        background-color \"#000000\"\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriWorkspaceLayout {
            index: 0,
            field: NiriLayoutField::BackgroundColor,
        },
        "#121212".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(
        rendered.contains("background-color \"#121212\""),
        "{rendered}"
    );
}

#[test]
fn niri_window_rule_gradient_endpoint_and_colors_reach_the_file() {
    let path = temp_niri(
        "niri-rule-colors",
        b"window-rule {\n    match app-id=\"firefox\"\n    border {\n        active-gradient from=\"#000000\" to=\"#ffffff\" angle=45\n    }\n    shadow {\n        color \"#000000\"\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriWindowRuleGradient {
            index: 0,
            field: NiriWindowRuleField::BorderActiveGradient,
            end: GradientEnd::To,
        },
        "#0a0b0c".to_owned(),
    ));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriWindowRule {
            index: 0,
            field: NiriWindowRuleField::ShadowColor,
        },
        "#111213".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("to=\"#0a0b0c\""), "{rendered}");
    assert!(rendered.contains("angle=45"), "{rendered}");
    assert!(rendered.contains("color \"#111213\""), "{rendered}");
}

#[test]
fn niri_layer_rule_shadow_color_pick_reaches_the_file() {
    let path = temp_niri(
        "niri-layer-color",
        b"layer-rule {\n    match namespace=\"notifications\"\n    shadow {\n        color \"#000000\"\n    }\n}\n",
    );
    let mut app = niri_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Niri));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::NiriLayerRule {
            index: 0,
            field: NiriLayerRuleField::ShadowColor,
        },
        "#202122".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Niri));
    let rendered = std::fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("color \"#202122\""), "{rendered}");
}

#[test]
fn raffi_theme_and_preview_color_picks_reach_the_file() {
    let (mut app, path) = raffi_app(
        "raffi-colors",
        b"version: 1\n\ngeneral:\n  theme_colors:\n    bg_base: \"#010101\"\n    accent: \"#020202\"\n",
    );
    let _ = app.update(Message::ColorPicked(
        ColorTarget::RaffiThemeColor(0),
        "#a0b0c0".to_owned(),
    ));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::RaffiPreviewColor(2),
        "#d0e0f0".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Raffi));
    let config = RaffiConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let general = &config.values().general;
    let theme_colors = general.theme_colors.as_ref().expect("theme colors");
    assert_eq!(theme_colors.bg_base.as_deref(), Some("#a0b0c0"));
    assert_eq!(theme_colors.accent.as_deref(), Some("#020202"));
    let preview = general.preview.as_ref().expect("preview");
    let preview_colors = preview.colors.as_ref().expect("preview colors");
    assert_eq!(preview_colors.text_main.as_deref(), Some("#d0e0f0"));

    let _ = app.update(Message::ColorPicked(
        ColorTarget::RaffiThemeColor(0),
        String::new(),
    ));
    let _ = app.update(Message::Apply(Component::Raffi));
    let config = RaffiConfig::parse(std::fs::read_to_string(&path).unwrap()).unwrap();
    let theme_colors = config
        .values()
        .general
        .theme_colors
        .as_ref()
        .expect("theme colors");
    assert_eq!(theme_colors.bg_base, None);
}

#[test]
fn veila_path_and_row_color_picks_reach_the_file() {
    let (mut app, path) = veila_app(
        "veila-colors",
        b"[background]\nmode = \"solid\"\ncolor = \"#102030\"\n",
    );
    let _ = app.update(Message::ColorPicked(
        ColorTarget::VeilaPath("background.color"),
        "#0a0b0c".to_owned(),
    ));
    let _ = app.update(Message::VeilaListAdd(VeilaListKind::LayeredBlobs));
    let _ = app.update(Message::ColorPicked(
        ColorTarget::VeilaRow {
            base: "background.layered.blobs",
            index: 0,
            field: "color",
        },
        "#445566".to_owned(),
    ));
    let _ = app.update(Message::Apply(Component::Veila));
    let rendered = std::fs::read_to_string(&path).expect("read applied Veila config");
    assert!(rendered.contains("\"#0a0b0c\""), "{rendered}");
    assert!(rendered.contains("\"#445566\""), "{rendered}");

    let _ = app.update(Message::ColorPicked(
        ColorTarget::VeilaPath("background.color"),
        String::new(),
    ));
    let _ = app.update(Message::Apply(Component::Veila));
    let rendered = std::fs::read_to_string(&path).expect("read cleared Veila config");
    assert!(!rendered.contains("#0a0b0c"), "{rendered}");
}
