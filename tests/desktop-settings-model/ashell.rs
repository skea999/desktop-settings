//! Ashell model reading and lossless apply.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use desktop_settings_model::Error;
use desktop_settings_model::ashell::{
    AshellConfig, AshellValues, CustomButton, CustomModule, Settings, apply::apply,
};

const FULL: &str = include_str!("../ashell-validate/fixtures/ashell-full.toml");
const FERALOS: &str = include_str!("../ashell-validate/fixtures/feralos-config.toml");

fn parsed() -> AshellConfig {
    AshellConfig::parse(FULL).expect("parse fixture")
}

fn rename_second_module_and_swap(source: &str) -> (AshellValues, String) {
    let config = AshellConfig::parse(source).expect("parse rename modules");
    let mut values = config.values().clone();
    let modules = values.custom_modules.as_mut().expect("modules");
    modules[1].name = Some("c".to_owned());
    modules[1].command = Some("run-c".to_owned());
    modules.swap(0, 1);
    let rendered = apply(&config, &values).expect("rename and reorder modules");
    (values, rendered)
}

fn validator() -> PathBuf {
    let executable = std::env::current_exe().expect("test executable path");
    let profile = executable
        .parent()
        .and_then(|path| path.parent())
        .expect("cargo profile directory");
    let candidate = profile.join("ashell-validate");
    assert!(
        candidate.is_file(),
        "ashell-validate binary missing at {}",
        candidate.display()
    );
    candidate
}

#[test]
fn reads_the_full_config() {
    let config = parsed();
    let values = config.values();

    let sections = [
        values.logging.is_some(),
        values.modules.is_some(),
        values.updates.is_some(),
        values.workspaces.is_some(),
        values.window_title.is_some(),
        values.keyboard_layout.is_some(),
        values.system_info.is_some(),
        values.notifications.is_some(),
        values.tray.is_some(),
        values.tempo.is_some(),
        values.settings.is_some(),
        values.appearance.is_some(),
        values.media_player.is_some(),
        values.animations.is_some(),
        values.osd.is_some(),
    ];
    assert!(
        sections.iter().all(|present| *present),
        "full fixture must populate every section"
    );
    assert!(
        values
            .custom_modules
            .as_ref()
            .is_some_and(|modules| !modules.is_empty())
    );
    assert_eq!(values.language.as_deref(), Some("en-US"));
    assert_eq!(values.region.as_deref(), Some("it-IT"));
    assert_eq!(values.position.as_deref(), Some("Bottom"));
    assert_eq!(values.layer.as_deref(), Some("Overlay"));
    assert_eq!(values.enable_esc_key, Some(true));
    assert_eq!(
        values
            .logging
            .as_ref()
            .and_then(|value| value.level.as_deref()),
        Some("debug")
    );
    assert_eq!(values.custom_modules.as_ref().map(Vec::len), Some(1));
    assert_eq!(
        values.custom_modules.as_ref().unwrap()[0].kind.as_deref(),
        Some("Text")
    );
    assert_eq!(values.workspaces.as_ref().unwrap().max_workspaces, Some(10));
    assert_eq!(values.system_info.as_ref().unwrap().interval, Some(10));
    assert_eq!(
        values.notifications.as_ref().unwrap().toast_timeout,
        Some(4000)
    );
    assert_eq!(values.settings.as_ref().unwrap().max_volume, Some(150));
    assert_eq!(
        values
            .settings
            .as_ref()
            .unwrap()
            .custom_buttons
            .as_ref()
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        values.appearance.as_ref().unwrap().blur.as_deref(),
        Some("always")
    );
    assert_eq!(
        values.media_player.as_ref().unwrap().visualizer_framerate,
        Some(60)
    );
    assert_eq!(values.osd.as_ref().unwrap().timeout, Some(2000));
}

#[test]
fn unchanged_apply_is_byte_identical() {
    let config = parsed();

    let rendered = apply(&config, config.values()).expect("apply unchanged");

    assert_eq!(rendered, FULL);
}

#[test]
fn feralos_shipped_config_reads_and_applies_unchanged() {
    let config = AshellConfig::parse(FERALOS).expect("parse FeralOS config");
    let values = config.values();

    assert_eq!(values.position.as_deref(), Some("Bottom"));
    assert_eq!(
        values
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.font_name.as_deref()),
        Some("Noto Sans")
    );
    let bar = values
        .appearance
        .as_ref()
        .and_then(|appearance| appearance.bar.as_ref())
        .expect("appearance.bar");
    assert_eq!(bar.surface.as_deref(), Some("solid"));
    assert_eq!(
        bar.radius.as_ref(),
        Some(&toml::Value::String("lg".to_owned()))
    );
    assert_eq!(
        values
            .settings
            .as_ref()
            .and_then(|settings| settings.lock_cmd.as_deref()),
        Some("veila lock")
    );
    assert_eq!(values.custom_modules.as_ref().map(Vec::len), Some(1));

    let rendered = apply(&config, values).expect("apply unchanged");
    assert_eq!(rendered, FERALOS);
}

#[test]
fn changing_scalars_preserves_comments_and_unknown_keys() {
    let source = r#"# keep this comment
language = "en-US"
unknown_key = { nested = [1, 2, 3] }

[settings]
max_volume = 100 # inline note
volume_step = 5
"#;
    let config = AshellConfig::parse(source).expect("parse source");
    let mut values = config.values().clone();
    values.language = Some("it-IT".to_owned());
    values.settings = Some(Settings {
        max_volume: Some(150),
        ..values.settings.clone().unwrap_or_default()
    });

    let rendered = apply(&config, &values).expect("apply changes");

    assert!(rendered.contains("# keep this comment"));
    assert!(rendered.contains("unknown_key = { nested = [1, 2, 3] }"));
    assert!(
        rendered.contains("max_volume = 150 # inline note"),
        "rendered:\n{rendered}"
    );
    assert!(rendered.contains("volume_step = 5"));
    let reparsed = AshellConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().language.as_deref(), Some("it-IT"));
    assert_eq!(
        reparsed.values().settings.as_ref().unwrap().max_volume,
        Some(150)
    );
}

#[test]
fn missing_sections_are_inserted() {
    let config = AshellConfig::parse("").expect("parse empty");
    let values = AshellValues {
        language: Some("it-IT".to_owned()),
        settings: Some(Settings {
            max_volume: Some(120),
            ..Settings::default()
        }),
        ..AshellValues::default()
    };

    let rendered = apply(&config, &values).expect("apply into empty");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse inserted config");

    assert_eq!(reparsed.values(), &values);
}

#[test]
fn removed_known_key_is_removed_but_unknown_stays() {
    let source = "language = \"en-US\"\nunknown = 1\n";
    let config = AshellConfig::parse(source).expect("parse source");
    let mut values = config.values().clone();
    values.language = None;

    let rendered = apply(&config, &values).expect("remove language");

    assert!(!rendered.contains("language"));
    assert!(rendered.contains("unknown = 1"));
}

#[test]
fn invalid_toml_is_an_error() {
    let error = AshellConfig::parse("settings = [\n").expect_err("invalid TOML");

    assert!(matches!(error, Error::Invalid(_)));
}

#[test]
fn validator_accepts_the_rendered_full_config() {
    let config = parsed();
    let mut values = config.values().clone();
    values.language = Some("it-IT".to_owned());
    let rendered = apply(&config, &values).expect("apply change");

    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ashell-sync.toml");
    fs::write(&path, &rendered).expect("write rendered config");
    let output = Command::new(validator())
        .arg(&path)
        .arg("--json")
        .output()
        .expect("run ashell-validate");

    assert!(
        output.status.success(),
        "validator rejected the model output: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("\"valid\": true"),
        "unexpected report: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let reparsed = AshellConfig::parse(&rendered).expect("reparse");
    assert_eq!(reparsed.values().language.as_deref(), Some("it-IT"));
}
#[test]
fn every_typed_field_survives_serialize_and_apply() {
    let values = parsed().values().clone();
    let serialized = toml::to_string(&values).expect("serialize values");
    let reparsed = AshellConfig::parse(serialized).expect("reparse values");
    assert_eq!(reparsed.values(), &values);

    let empty = AshellConfig::parse("").expect("parse empty");
    let rendered = apply(&empty, &values).expect("apply values into empty");
    let reparsed = AshellConfig::parse(rendered).expect("reparse applied values");
    assert_eq!(reparsed.values(), &values);
}

#[test]
fn custom_buttons_round_trip() {
    let config = AshellConfig::parse("[settings]\n").expect("parse settings");
    let mut values = config.values().clone();
    values.settings = Some(Settings {
        custom_buttons: Some(vec![CustomButton {
            name: Some("Test".to_owned()),
            command: Some("true".to_owned()),
            ..CustomButton::default()
        }]),
        ..Settings::default()
    });

    let serialized = toml::to_string(&values).expect("serialize values");
    let rendered = apply(&config, &values).expect("apply buttons");

    assert!(
        rendered.contains("[[settings.CustomButton]]"),
        "serialized:\n{serialized}\nrendered:\n{rendered}"
    );
    assert!(rendered.contains("name = \"Test\""));
    let reparsed = AshellConfig::parse(&rendered).expect("reparse buttons");
    assert_eq!(
        reparsed
            .values()
            .settings
            .as_ref()
            .unwrap()
            .custom_buttons
            .as_ref()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn custom_module_reorder_updates_array_of_tables_in_place() {
    let source = "# head\n[[CustomModule]]\n# a comment\nname = \"a\"\ncustom = 1\n[[CustomModule]]\n# b comment\nname = \"b\"\n";
    let config = AshellConfig::parse(source).expect("parse modules");
    let mut values = config.values().clone();
    values.custom_modules.as_mut().unwrap().swap(0, 1);
    let rendered = apply(&config, &values).expect("reorder modules");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse");
    let names: Vec<_> = reparsed
        .values()
        .custom_modules
        .as_ref()
        .unwrap()
        .iter()
        .map(|module| module.name.clone())
        .collect();
    assert_eq!(names, vec![Some("b".to_owned()), Some("a".to_owned())]);
    assert!(rendered.contains("# a comment"));
    assert!(rendered.contains("# b comment"));
    assert!(rendered.contains("custom = 1"));
}

#[test]
fn large_reordered_array_of_tables_preserves_comments_and_unknown_keys() {
    let count = 96;
    let mut source = String::from("# top\n");
    for index in 0..count {
        source.push_str(&format!(
            "[[CustomModule]]\n# comment {index}\nname = \"m{index}\"\nkeep_{index} = {index}\n"
        ));
    }
    let config = AshellConfig::parse(source).expect("parse large modules");
    let mut values = config.values().clone();
    let modules = values.custom_modules.as_mut().expect("modules");
    modules.reverse();
    let removed = modules.remove(10).name;
    modules[0].command = Some("changed".to_owned());
    modules.push(CustomModule {
        name: Some("added".to_owned()),
        command: Some("true".to_owned()),
        ..CustomModule::default()
    });
    let rendered = apply(&config, &values).expect("apply large reordered modules");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse large modules");
    assert_eq!(reparsed.values(), &values);
    for index in 0..count {
        let name = format!("m{index}");
        if removed.as_deref() == Some(name.as_str()) {
            continue;
        }
        for marker in [
            format!("# comment {index}"),
            format!("keep_{index} = {index}"),
        ] {
            assert!(rendered.contains(&marker), "missing {marker}:\n{rendered}");
        }
    }
    assert!(rendered.contains("name = \"added\""), "{rendered}");
    assert!(rendered.contains("command = \"changed\""), "{rendered}");
}

#[test]
fn list_edits_preserve_comments_and_unknown_keys() {
    let source = r##"# top comment
unknown_root = { keep = true }

[modules]
# left comment
left = ["Workspaces"] # inline left
center = []
right = []
unknown_modules = "keep"

[workspaces]
workspace_names = ["one"]
unknown_workspaces = 1

[system_info]
indicators = ["Cpu"]
unknown_system = true

[system_info.disk]
mounts = ["/"]
unknown_disk = 2

[notifications]
blocklist = ["^old$"]
unknown_notifications = "keep"

[tray]
blocklist = ["^tray$"]
unknown_tray = true

[tempo]
formats = ["%H:%M"]
timezones = ["UTC"]
unknown_tempo = "keep"

[media_player]
indicator_fields = ["Artist"]
unknown_media = true

[settings]
indicators = ["Audio"]
unknown_settings = "keep"

[appearance]
workspace_colors = ["#111111"]
special_workspace_colors = []
unknown_appearance = "keep"
"##;
    let config = AshellConfig::parse(source).expect("parse preservation config");
    let mut values = config.values().clone();
    let modules = values.modules.as_mut().expect("modules");
    for side in [&mut modules.left, &mut modules.center, &mut modules.right] {
        if let Some(toml::Value::Array(items)) = side {
            items.push(toml::Value::String("Tempo".to_owned()));
        }
    }
    values
        .workspaces
        .as_mut()
        .and_then(|workspaces| workspaces.workspace_names.as_mut())
        .expect("workspace names")
        .push("two".to_owned());
    let system_info = values.system_info.as_mut().expect("system info");
    if let Some(toml::Value::Array(items)) = &mut system_info.indicators {
        items.push(toml::Value::String("Memory".to_owned()));
    }
    system_info
        .disk
        .as_mut()
        .and_then(|disk| disk.mounts.as_mut())
        .expect("disk mounts")
        .push("/home".to_owned());
    values
        .notifications
        .as_mut()
        .and_then(|notifications| notifications.blocklist.as_mut())
        .expect("notifications blocklist")
        .push("^new$".to_owned());
    values
        .tray
        .as_mut()
        .and_then(|tray| tray.blocklist.as_mut())
        .expect("tray blocklist")
        .push("^steam$".to_owned());
    let tempo = values.tempo.as_mut().expect("tempo");
    tempo
        .formats
        .as_mut()
        .expect("tempo formats")
        .push("%Y".to_owned());
    tempo
        .timezones
        .as_mut()
        .expect("tempo timezones")
        .push("Europe/Rome".to_owned());
    values
        .media_player
        .as_mut()
        .and_then(|media| media.indicator_fields.as_mut())
        .expect("media fields")
        .push("Title".to_owned());
    let settings = values.settings.as_mut().expect("settings");
    if let Some(toml::Value::Array(items)) = &mut settings.indicators {
        items.push(toml::Value::String("Network".to_owned()));
    }
    let appearance = values.appearance.as_mut().expect("appearance");
    appearance
        .workspace_colors
        .as_mut()
        .expect("workspace colors")
        .push(toml::Value::String("#222222".to_owned()));
    appearance
        .special_workspace_colors
        .as_mut()
        .expect("special workspace colors")
        .push(toml::Value::String("#333333".to_owned()));

    let rendered = apply(&config, &values).expect("apply list edits");
    for marker in [
        "# top comment",
        "# left comment",
        "inline left",
        "unknown_root = { keep = true }",
        "unknown_modules = \"keep\"",
        "unknown_workspaces = 1",
        "unknown_system = true",
        "unknown_disk = 2",
        "unknown_notifications = \"keep\"",
        "unknown_tray = true",
        "unknown_tempo = \"keep\"",
        "unknown_media = true",
        "unknown_settings = \"keep\"",
        "unknown_appearance = \"keep\"",
    ] {
        assert!(rendered.contains(marker), "missing {marker}:\n{rendered}");
    }
    let reparsed = AshellConfig::parse(&rendered).expect("reparse list config");
    let values = reparsed.values();
    assert_eq!(
        values.settings.as_ref().unwrap().indicators.as_ref(),
        Some(&toml::Value::Array(vec![
            toml::Value::String("Audio".to_owned()),
            toml::Value::String("Network".to_owned()),
        ]))
    );
    assert_eq!(
        values.notifications.as_ref().unwrap().blocklist.as_deref(),
        Some(&["^old$".to_owned(), "^new$".to_owned()][..])
    );
    assert_eq!(
        values
            .system_info
            .as_ref()
            .unwrap()
            .disk
            .as_ref()
            .unwrap()
            .mounts
            .as_deref(),
        Some(&["/".to_owned(), "/home".to_owned()][..])
    );
    assert_eq!(
        values
            .appearance
            .as_ref()
            .unwrap()
            .workspace_colors
            .as_deref(),
        Some(
            &[
                toml::Value::String("#111111".to_owned()),
                toml::Value::String("#222222".to_owned())
            ][..]
        )
    );
}

#[test]
fn inline_table_edit_merges_managed_key_and_keeps_unknowns_and_comment() {
    let source = "# keep\nappearance = { font_name = \"Inter\", custom = 1 } # inline note\n";
    let config = AshellConfig::parse(source).expect("parse inline appearance");
    let mut values = config.values().clone();
    values.appearance.as_mut().expect("appearance").font_name = Some("JetBrains Mono".to_owned());

    let rendered = apply(&config, &values).expect("apply inline appearance");

    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(
        rendered.contains("font_name = \"JetBrains Mono\""),
        "{rendered}"
    );
    assert!(rendered.contains("custom = 1"), "{rendered}");
    assert!(rendered.contains("# inline note"), "{rendered}");
    assert!(!rendered.contains("\"Inter\""), "{rendered}");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse inline appearance");
    assert_eq!(
        reparsed
            .values()
            .appearance
            .as_ref()
            .unwrap()
            .font_name
            .as_deref(),
        Some("JetBrains Mono")
    );
}

#[test]
fn inline_array_of_tables_edit_preserves_unknown_keys_comments_and_formatting() {
    let source = "# keep module comment\nCustomModule = [{ name = \"a\", command = \"old\", custom = 1 }] # keep inline note\n";
    let config = AshellConfig::parse(source).expect("parse inline modules");
    assert_eq!(
        config.values().custom_modules.as_ref().map(Vec::len),
        Some(1)
    );
    let mut values = config.values().clone();
    values.custom_modules.as_mut().expect("modules")[0].command = Some("new".to_owned());
    let rendered = apply(&config, &values).expect("apply inline modules");
    assert!(rendered.contains("# keep module comment"), "{rendered}");
    assert!(rendered.contains("# keep inline note"), "{rendered}");
    assert!(rendered.contains("custom = 1"), "{rendered}");
    assert!(rendered.contains("command = \"new\""), "{rendered}");
    assert!(!rendered.contains("command = \"old\""), "{rendered}");
    assert!(rendered.contains("CustomModule = ["), "{rendered}");
    assert!(!rendered.contains("[[CustomModule]]"), "{rendered}");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse inline modules");
    assert_eq!(reparsed.values().custom_modules, values.custom_modules);
}

#[test]
fn inline_array_rename_reorder_preserves_old_entry_unknown_keys() {
    let source = "# keep inline module comment\nCustomModule = [{ name = \"a\", command = \"run-a\", custom_a = 1 }, { name = \"b\", command = \"run-b\", custom_b = 2 }] # keep inline note\n";
    let (values, rendered) = rename_second_module_and_swap(source);
    for marker in [
        "name = \"c\"",
        "name = \"a\"",
        "run-c",
        "custom_a = 1",
        "custom_b = 2",
        "# keep inline module comment",
        "# keep inline note",
    ] {
        assert!(rendered.contains(marker), "missing {marker}:\n{rendered}");
    }
    assert!(rendered.contains("CustomModule = ["), "{rendered}");
    assert!(!rendered.contains("[[CustomModule]]"), "{rendered}");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse renamed inline modules");
    assert_eq!(reparsed.values().custom_modules, values.custom_modules);
}

#[test]
fn array_of_tables_rename_preserves_entry_comments_and_unknown_keys() {
    let source = r#"# head
[[CustomModule]]
# keep old module comment
name = "old"
command = "run"
custom = 1
"#;
    let config = AshellConfig::parse(source).expect("parse module rename");
    let mut values = config.values().clone();
    let module = &mut values.custom_modules.as_mut().expect("modules")[0];
    module.name = Some("new".to_owned());
    module.command = Some("updated".to_owned());
    let rendered = apply(&config, &values).expect("rename module");
    assert!(rendered.contains("name = \"new\""), "{rendered}");
    assert!(!rendered.contains("name = \"old\""), "{rendered}");
    assert!(rendered.contains("# keep old module comment"), "{rendered}");
    assert!(rendered.contains("custom = 1"), "{rendered}");
    assert!(rendered.contains("command = \"updated\""), "{rendered}");
    let reparsed = AshellConfig::parse(&rendered).expect("reparse renamed module");
    assert_eq!(reparsed.values().custom_modules, values.custom_modules);
}

#[test]
fn array_of_tables_rename_reorder_preserves_old_entry_comments_and_unknown_keys() {
    let source = r#"# head
[[CustomModule]]
# keep a comment
name = "a"
command = "run-a"
custom_a = 1

[[CustomModule]]
# keep b comment
name = "b"
command = "run-b"
custom_b = 2
"#;
    let (values, rendered) = rename_second_module_and_swap(source);
    for marker in [
        "# keep a comment",
        "# keep b comment",
        "name = \"c\"",
        "name = \"a\"",
        "command = \"run-c\"",
        "command = \"run-a\"",
        "custom_a = 1",
        "custom_b = 2",
    ] {
        assert!(rendered.contains(marker), "missing {marker}:\n{rendered}");
    }
    assert!(!rendered.contains("name = \"b\""), "{rendered}");
    assert!(!rendered.contains("run-b"), "{rendered}");
    let b_comment = rendered.find("# keep b comment").expect("b comment");
    let c_name = rendered.find("name = \"c\"").expect("c name");
    let a_comment = rendered.find("# keep a comment").expect("a comment");
    let a_name = rendered.find("name = \"a\"").expect("a name");
    assert!(
        b_comment < c_name && c_name < a_comment && a_comment < a_name,
        "{rendered}"
    );
    let reparsed = AshellConfig::parse(&rendered).expect("reparse rename reorder modules");
    assert_eq!(reparsed.values().custom_modules, values.custom_modules);
}
