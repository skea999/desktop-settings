//! GUI state and CLI argument tests. Tests live outside `src/` by policy.

use std::path::PathBuf;

use desktop_settings_core::detect::{Component, Detection};
use desktop_settings_gui::app::{
    AshellField, ButtonField, ConfirmKind, CustomModuleField, GreetdField, NiriAnimationField,
    NiriAnimationKind, NiriEnvField, NiriField, NiriLayerRuleField, NiriOutputField,
    NiriRuleMatchField, NiriWindowRuleField, NiriWorkspaceField, RaffiField, RegreetField,
    StasisField, VeilaField, WebSearchField, WindowKind, page_bounds,
};
use desktop_settings_gui::{App, Args, Message, Section};
use desktop_settings_model::ashell::AshellConfig;
use desktop_settings_model::greetd::GreetdConfig;
use desktop_settings_model::niri::NiriConfig;
use desktop_settings_model::raffi::RaffiConfig;
use desktop_settings_model::regreet::RegreetConfig;
use desktop_settings_model::stasis::StasisConfig;
use desktop_settings_model::veila::VeilaConfig;

fn args() -> Args {
    Args {
        ashell_config: None,
        niri_config: None,
        greetd_config: None,
        regreet_config: None,
        veila_config: None,
        stasis_config: None,
        raffi_config: None,
        mimeapps_config: None,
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
        greetd: None,
        regreet: None,
        veila: None,
        stasis: None,
        raffi: None,
        awww: None,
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
        stasis: None,
        raffi: None,
        awww: None,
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
        greetd_config: None,
        regreet_config: None,
        veila_config: None,
        stasis_config: None,
        raffi_config: None,
        mimeapps_config: None,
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
            greetd_config: None,
            regreet_config: None,
            veila_config: None,
            stasis_config: None,
            raffi_config: None,
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: Some(PathBuf::from("/bin/ashell")),
            ashell_validate: Some(validator),
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            stasis: None,
            raffi: None,
            awww: None,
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
            mimeapps_config: None,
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
            greetd: None,
            regreet: None,
            veila: None,
            stasis: None,
            raffi: None,
            awww: None,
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
    let state = invalid_app.validation().expect("validation state");
    assert!(matches!(&state.result, Ok(report) if !report.is_valid()));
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
    assert_eq!(values.keybinds[0].actions[0].args, ["foot --server"]);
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
        b"[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n",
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: Some(PathBuf::from("/bin/greetd")),
            regreet: None,
            veila: None,
            stasis: None,
            raffi: None,
            awww: None,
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: Some(PathBuf::from("/bin/regreet")),
            veila: None,
            stasis: None,
            raffi: None,
            awww: None,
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: Some(PathBuf::from("/bin/veila")),
            stasis: None,
            raffi: None,
            awww: None,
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            stasis: Some(PathBuf::from("/bin/stasis")),
            raffi: None,
            awww: None,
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: None,
            greetd: None,
            regreet: None,
            veila: None,
            stasis: None,
            raffi: Some(PathBuf::from("/bin/raffi")),
            awww: None,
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/niri")),
            greetd: None,
            regreet: None,
            veila: None,
            stasis: None,
            raffi: None,
            awww: Some(workspace.join("tests/desktop-settings-cli/fixtures/fake-bin/awww")),
        },
    );
    let _ = app.update(Message::SelectComponent(Component::Awww));
    let _ = app.update(Message::AwwwPath(image.display().to_string()));
    let _ = app.update(Message::AwwwApply);

    let rendered = std::fs::read_to_string(&niri).unwrap();
    assert!(
        rendered.contains(&image.display().to_string()),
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            ashell: None,
            ashell_validate: None,
            niri: Some(fake.join("niri")),
            greetd: None,
            regreet: None,
            veila: None,
            stasis: None,
            raffi: None,
            awww: Some(fake.join("awww")),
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
            mimeapps_config: Some(mimeapps.clone()),
            lang: None,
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
fn advanced_pages_cover_every_row() {
    assert_eq!(page_bounds(0, 0, 50), (0, 0, 0));
    assert_eq!(page_bounds(120, 0, 50), (0, 50, 3));
    assert_eq!(page_bounds(120, 2, 50), (100, 120, 3));
    assert_eq!(page_bounds(120, 9, 50), (100, 120, 3));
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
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
            mimeapps_config: None,
            lang: None,
        },
        Detection {
            raffi: Some(PathBuf::from("/bin/raffi")),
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
            mimeapps_config: None,
            lang: None,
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
            mimeapps_config: None,
            lang: None,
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
            mimeapps_config: None,
            lang: None,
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
            mimeapps_config: None,
            lang: None,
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
    let _ = app.update(Message::NiriBool(NiriField::TouchDrag, true));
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
        NiriField::LayoutBorderOff,
        NiriField::LayoutBorderOn,
        NiriField::LayoutFocusRingOff,
        NiriField::LayoutFocusRingOn,
        NiriField::LayoutShadowOff,
        NiriField::LayoutShadowOn,
        NiriField::LayoutShadowDrawBehind,
        NiriField::LayoutTabIndicatorOff,
        NiriField::LayoutTabIndicatorOn,
        NiriField::LayoutTabIndicatorHideSingle,
        NiriField::LayoutTabIndicatorPlaceWithinColumn,
        NiriField::LayoutInsertHintOff,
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
    let parsed = NiriConfig::parse(rendered).expect("parse input extras GUI output");
    let values = parsed.values();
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
    for field in [NiriField::RecentWindowsOff, NiriField::RecentWindowsOn] {
        let _ = app.update(Message::NiriBool(field, true));
    }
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
