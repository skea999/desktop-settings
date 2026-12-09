//! GUI state and CLI argument tests. Tests live outside `src/` by policy.

use std::path::PathBuf;

use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_gui::app::{
    AshellField, ButtonField, ConfirmKind, CustomModuleField, NiriEnvField, NiriField,
    NiriOutputField, WindowKind,
};
use desktop_settings_gui::{App, Args, Message, Section};

fn args() -> Args {
    Args {
        ashell_config: None,
        niri_config: None,
        lang: None,
    }
}

fn app_with(detection: Detection) -> App {
    App::for_test(args(), detection)
}

fn ashell_detected() -> Detection {
    Detection {
        ashell: Some(PathBuf::from("/bin/ashell")),
        ashell_validate: Some(PathBuf::from("/bin/ashell-validate")),
        niri: None,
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
    });

    let _ = app.update(Message::SelectComponent(Component::Ashell));

    assert_eq!(app.section(), Section::Overview);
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
    assert_eq!(parsed.lang.as_deref(), Some("it-IT"));
}

#[test]
fn explicit_language_selects_the_catalog() {
    let args = Args {
        ashell_config: None,
        niri_config: None,
        lang: Some("it-IT".to_owned()),
    };

    let app = App::for_test(args, Detection::default());

    assert_eq!(app.locale(), desktop_settings_i18n::Locale::ItIt);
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
            lang: None,
        },
        Detection {
            ashell: Some(PathBuf::from("/bin/ashell")),
            ashell_validate: Some(validator),
            niri: None,
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Ashell));

    let _ = app.update(Message::ValidateCurrent);

    let state = app.validation().expect("validation state");
    assert_eq!(state.component, Component::Ashell);
    assert!(state.result.as_ref().is_ok_and(|report| report.is_valid()));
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

fn validator() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/desktop-settings-cli/fixtures/fake-bin/ashell-validate")
}

fn ashell_app(path: PathBuf) -> App {
    App::for_test(
        Args {
            ashell_config: Some(path),
            niri_config: None,
            lang: None,
        },
        Detection {
            ashell: Some(PathBuf::from("/bin/ashell")),
            ashell_validate: Some(validator()),
            niri: None,
        },
    )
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

fn niri_app(path: PathBuf) -> App {
    App::for_test(
        Args {
            ashell_config: None,
            niri_config: Some(path),
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: Some(
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join("tests/desktop-settings-cli/fixtures/fake-bin/niri"),
            ),
        },
    )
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
    let path = temp_config("external", b"position = \"Top\"\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));
    std::fs::write(&path, b"position = \"Left\"\n").expect("external change");
    app.set_draft(Component::Ashell, b"position = \"Bottom\"\n".to_vec());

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
    let path = temp_config("ashell-field", b"position = \"Top\"\n");
    let mut app = ashell_app(path.clone());
    let _ = app.update(Message::SelectComponent(Component::Ashell));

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
    let confirm = iced::window::Id::unique();
    let _ = app.update(Message::ChildOpened(
        confirm,
        WindowKind::Confirm(ConfirmKind::ResetDefaults(Component::Ashell)),
    ));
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
        WindowKind::Confirm(ConfirmKind::DeleteCustomModule(0)),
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
