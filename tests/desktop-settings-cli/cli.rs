//! Black-box tests for `dsctl`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(path: &str) -> PathBuf {
    workspace().join("tests").join(path)
}

fn fake_bin() -> PathBuf {
    workspace().join("tests/desktop-settings-cli/fixtures/fake-bin")
}

fn empty_bin() -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-empty-bin");
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create empty bin");
    path
}

fn isolated_command(program: &str) -> Command {
    let mut command = Command::new(program);
    for variable in [
        "XDG_CONFIG_HOME",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_HOME",
        "XDG_DATA_DIRS",
        "VEILA_ASSET_DIR",
        "WEZTERM_CONFIG_FILE",
        "DESKTOP_SETTINGS_LANG",
        "DESKTOP_SETTINGS_MIMEAPPS_CONFIG",
        "PKEXEC_UID",
        "LC_ALL",
        "LC_MESSAGES",
        "LANG",
    ] {
        command.env_remove(variable);
    }
    command
}

fn isolated_settings_file() -> PathBuf {
    use std::sync::OnceLock;

    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-settings");
        fs::create_dir_all(&directory).expect("create cli settings dir");
        let path = directory.join(format!("isolated-missing-{}.yaml", std::process::id()));
        let _ = fs::remove_file(&path);
        path
    })
    .clone()
}

fn dsctl_command() -> Command {
    let mut command = isolated_command(env!("CARGO_BIN_EXE_dsctl"));
    command
        .arg("--settings-config")
        .arg(isolated_settings_file());
    command
}

fn run(args: &[&str]) -> Output {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    run_with_home(args, &home)
}

fn run_with_home(args: &[&str], home: &std::path::Path) -> Output {
    dsctl_command()
        .args(args)
        .env("PATH", fake_bin())
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl")
}

fn legacy_settings_file() -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::OnceLock;

    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-settings");
        fs::create_dir_all(&directory).expect("create cli settings dir");
        let path = directory.join(format!("legacy-{}.yaml", std::process::id()));
        fs::write(&path, "features:\n  legacy_awww: true\n").expect("write legacy settings");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640))
            .expect("chmod legacy settings");
        path
    })
    .clone()
}

fn run_legacy(args: &[&str]) -> Output {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    let settings = legacy_settings_file();
    isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(&settings)
        .args(args)
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl")
}

fn prefs_home(name: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(name)
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).expect("create prefs home");
    home
}

fn run_item(
    component: &str,
    kind: &str,
    action: &str,
    extra: &[&str],
    config: &std::path::Path,
) -> Output {
    let mut args = vec!["item", component, kind, action];
    args.extend_from_slice(extra);
    args.push("--config");
    args.push(config.to_str().unwrap());
    run(&args)
}

fn apply_niri_gaps(path: &std::path::Path) -> Output {
    run(&[
        "apply",
        "niri",
        "--data",
        "{\"layout_gaps\":20}",
        "--config",
        path.to_str().unwrap(),
    ])
}

fn set_position(path: &std::path::Path) -> Output {
    run(&[
        "set",
        "ashell",
        "--path",
        "position",
        "--value",
        "\"Bottom\"",
        "--config",
        path.to_str().unwrap(),
    ])
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn temp_config(name: &str, contents: &[u8]) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-config")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create temp config dir");
    let path = directory.join("config.toml");
    fs::write(&path, contents).expect("write temp config");
    path
}

fn write_niri_sibling(path: &std::path::Path, name: &str, contents: &[u8]) {
    let target = path.parent().expect("config parent").join(name);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).expect("create include dir");
    }
    fs::write(target, contents).expect("write include file");
}

fn kdl_quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn version_exits_zero() {
    let output = run(&["--version"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn detect_reports_available_binaries() {
    let output = run(&["detect"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("ashell-validate:"));
    assert!(text.contains("ashell available: available"));
    assert!(text.contains("niri available: available"));
    assert!(text.contains("veila-validate:"));
    assert!(text.contains("veila available: available"));
    assert!(text.contains("stasis-validate:"));
    assert!(text.contains("stasis available: available"));
    assert!(text.contains("greetd-validate:"));
    assert!(text.contains("greetd available: available"));
    assert!(text.contains("raffi-validate:"));
    assert!(text.contains("raffi available: available"));
}

#[test]
fn detect_honors_language() {
    let output = run(&["--lang", "it-IT", "detect"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("disponibile"));
}

#[test]
fn show_ashell_prints_typed_values() {
    let config = fixture("ashell-validate/fixtures/ashell-full.toml");
    let output = run(&["show", "ashell", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("language = \"en-US\""));
    assert!(text.contains("max_volume = 150"));
}

#[test]
fn show_niri_prints_json_values() {
    let config = fixture("desktop-settings-model/fixtures/niri-full.kdl");
    let output = run(&["show", "niri", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"layout_gaps\": 8.0"));
    assert!(
        stderr(&output).contains("Niri color fields are managed by uniform theming"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn show_raffi_reports_theming_overwrite_notice() {
    let config = temp_config("show-raffi-notice", b"general:\n  theme: dark\n");
    let output = run(&["show", "raffi", "--config", config.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"theme\": \"dark\""));
    assert!(
        stderr(&output).contains("Raffi theme fields are managed by uniform theming"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn show_veila_reports_theming_overwrite_notice() {
    let config = temp_config("show-veila-notice", b"theme = \"normandy\"\n");
    let output = run(&["show", "veila", "--config", config.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("theme = \"normandy\""));
    assert!(
        stderr(&output).contains("Veila theme fields are managed by uniform theming"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn validate_ashell_exits_zero_for_a_valid_config() {
    let config = fixture("ashell-validate/fixtures/ashell-full.toml");
    let output = run(&["validate", "ashell", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\":true"));
}

#[test]
fn validate_ashell_exits_one_for_rejection() {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-invalid.toml");
    fs::write(&path, "INVALID\n").expect("write invalid config");
    let output = run(&["validate", "ashell", "--config", path.to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\":false"));
}

#[test]
fn validate_ashell_without_a_validator_exits_two() {
    let config = fixture("ashell-validate/fixtures/ashell-full.toml");
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    let output = dsctl_command()
        .args(["validate", "ashell", "--config", config.to_str().unwrap()])
        .env("PATH", empty_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .output()
        .expect("run dsctl");

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("not found"));
}

#[test]
fn validate_niri_uses_the_detected_binary() {
    let config = fixture("desktop-settings-model/fixtures/niri-full.kdl");
    let output = run(&["validate", "niri", "--config", config.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn validate_niri_resolves_relative_nested_absolute_and_quoted_includes() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-config")
        .join(format!("niri-includes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(directory.join("nested")).expect("create nested include dir");
    fs::create_dir_all(directory.join("sp ace")).expect("create spaced include dir");
    let config = directory.join("config.kdl");
    let absolute = directory.join("absolute base.kdl");
    fs::write(&absolute, b"prefer-no-csd\n").expect("write absolute include");
    write_niri_sibling(&config, "extra.kdl", b"prefer-no-csd\n");
    write_niri_sibling(&config, "nested/outer.kdl", b"include \"inner.kdl\"\n");
    write_niri_sibling(
        &config,
        "nested/inner.kdl",
        b"environment {\n    FERALOS_TEST \"ok\"\n}\n",
    );
    write_niri_sibling(
        &config,
        "sp ace/extra \"quoted\".kdl",
        b"cursor {\n    xcursor-size 24\n}\n",
    );
    let source = format!(
        "// keep include comments\ninclude \"extra.kdl\"\ninclude \"nested/outer.kdl\"\ninclude {}\ninclude \"sp ace/extra \\\"quoted\\\".kdl\"\nlayout {{\n    gaps 8\n}}\n",
        kdl_quote(absolute.to_str().expect("absolute utf-8 path"))
    );
    fs::write(&config, &source).expect("write include config");

    let validate = run(&["validate", "niri", "--config", config.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));
    assert_eq!(fs::read_to_string(&config).expect("read config"), source);

    let draft_validate = run(&[
        "validate",
        "niri",
        "--data",
        "include \"extra.kdl\"\nlayout {\n    gaps 9\n}\n",
        "--config",
        config.to_str().unwrap(),
    ]);
    assert!(
        draft_validate.status.success(),
        "{}",
        stderr(&draft_validate)
    );

    let apply = run(&[
        "apply",
        "niri",
        "--data",
        "{\"layout_gaps\":20}",
        "--config",
        config.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    let rendered = fs::read_to_string(&config).expect("read applied config");
    assert!(rendered.contains("include \"extra.kdl\""), "{rendered}");
    assert!(rendered.contains("gaps 20"), "{rendered}");
    assert_eq!(
        fs::read_to_string(directory.join("extra.kdl")).expect("read include"),
        "prefer-no-csd\n"
    );

    fs::write(directory.join("extra.kdl"), b"draw-behind-window\n").expect("corrupt include");
    let rejected = run(&["validate", "niri", "--config", config.to_str().unwrap()]);
    assert_eq!(rejected.status.code(), Some(1), "{}", stderr(&rejected));
    let unchanged = fs::read_to_string(&config).expect("read rejected config");
    let rejected_set = run(&[
        "set",
        "niri",
        "--path",
        "layout.gaps",
        "--value",
        "30",
        "--config",
        config.to_str().unwrap(),
    ]);
    assert_eq!(
        rejected_set.status.code(),
        Some(1),
        "{}",
        stderr(&rejected_set)
    );
    assert_eq!(
        fs::read_to_string(&config).expect("read config after rejected set"),
        unchanged
    );
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn set_updates_one_field_and_keeps_comments() {
    let path = temp_config("set", b"# keep\nposition = \"Top\"\n");
    let output = set_position(&path);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read set config");
    assert!(rendered.contains("# keep"));
    assert!(rendered.contains("position = \"Bottom\""));
    assert!(
        fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-"))
    );
}

#[test]
fn reset_empties_the_config_and_keeps_a_backup() {
    let path = temp_config("reset", b"position = \"Top\"\n");
    let output = run(&["reset", "ashell", "--config", path.to_str().unwrap()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(fs::read(&path).expect("read reset config"), b"");
}

#[test]
fn set_niri_updates_a_scalar() {
    let path = temp_config("niri-set", b"layout {\n    gaps 8\n}\n");
    let output = run(&[
        "set",
        "niri",
        "--path",
        "layout.gaps",
        "--value",
        "20",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read set niri config");
    assert!(rendered.contains("gaps 20"));
}

#[test]
fn apply_replaces_values_from_json() {
    let path = temp_config("apply-json", b"layout {\n    gaps 8\n}\n");
    let output = apply_niri_gaps(&path);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read applied niri config");
    assert!(rendered.contains("gaps 20"));
}

#[test]
fn invalid_set_value_exits_two() {
    let path = temp_config("invalid-set", b"position = \"Top\"\n");
    let output = run(&[
        "set",
        "ashell",
        "--path",
        "position",
        "--value",
        "[",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn preferences_round_trip_language() {
    let home = prefs_home("cli-prefs");
    let set = run_with_home(&["preferences", "--lang", "it-IT"], &home);
    assert!(set.status.success(), "{}", stderr(&set));
    let get = run_with_home(&["preferences"], &home);
    assert_eq!(stdout(&get).trim(), "it-IT");
}

#[test]
fn about_reports_schema_and_target() {
    let output = run(&["about"]);

    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("ashell schema: 0.12.1"));
    assert!(text.contains("greetd schema: 0.10.3"));
    assert!(text.contains("veila schema: 0.6.0"));
    assert!(text.contains("stasis schema: 1.6.3"));
    assert!(text.contains("raffi schema: 0.27.0"));
    assert!(text.contains("niri target: 25.11-r2"));
}
#[test]
fn apply_ashell_custom_buttons_and_modules() {
    let path = temp_config("apply-ashell", b"[settings]\n");
    let output = run(&[
        "apply",
        "ashell",
        "--data",
        "{\"settings\":{\"CustomButton\":[{\"name\":\"Test\",\"command\":\"true\"}]}}",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read applied ashell config");
    assert!(rendered.contains("[[settings.CustomButton]]"));
    assert!(rendered.contains("name = \"Test\""));
}

#[test]
fn reset_is_rejected_for_non_ashell_configs() {
    let niri = temp_config("reset-niri", b"layout {\n    gaps 8\n}\n");
    let output = run(&["reset", "niri", "--config", niri.to_str().unwrap()]);
    assert!(!output.status.success());
    assert_eq!(
        fs::read(&niri).expect("read niri"),
        b"layout {\n    gaps 8\n}\n"
    );

    let greetd = temp_config(
        "reset-greetd",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n",
    );
    let output = run(&["reset", "greetd", "--config", greetd.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(
        fs::read_to_string(&greetd)
            .unwrap()
            .contains("default_session")
    );
}

#[test]
fn validate_accepts_draft_data_without_a_file() {
    let output = run(&["validate", "ashell", "--data", "position = \"Top\"\n"]);
    assert!(output.status.success(), "{}", stderr(&output));

    let invalid = run(&["validate", "ashell", "--data", "INVALID\n"]);
    assert_eq!(invalid.status.code(), Some(1));
}

#[test]
fn stored_preference_changes_detect_language() {
    let home = prefs_home("cli-stored-prefs");
    let set = run_with_home(&["preferences", "--lang", "it-IT"], &home);
    assert!(set.status.success());

    let detect = dsctl_command()
        .args(["detect"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("detect");
    assert!(stdout(&detect).contains("disponibile"));
}

#[test]
fn explicit_config_path_does_not_require_home_or_xdg() {
    let ashell = temp_config("explicit-config-ashell", b"position = \"Top\"\n");
    let output = dsctl_command()
        .args(["show", "ashell", "--config", ashell.to_str().unwrap()])
        .env("PATH", fake_bin())
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run show without HOME");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("position = \"Top\""));

    let output = dsctl_command()
        .args([
            "set",
            "ashell",
            "--path",
            "position",
            "--value",
            "\"Bottom\"",
            "--config",
            ashell.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run set without HOME");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&ashell)
            .expect("read ashell")
            .contains("position = \"Bottom\"")
    );

    let niri = temp_config("explicit-config-niri", b"layout {\n    gaps 8\n}\n");
    let output = dsctl_command()
        .args(["validate", "niri", "--config", niri.to_str().unwrap()])
        .env("PATH", fake_bin())
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run validate without HOME");
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn greetd_and_regreet_set_reject_unknown_paths_and_keep_existing_unknowns() {
    let greetd = temp_config(
        "set-greetd-unknown",
        b"unknown_keep = 1\n[terminal]\nvt = 1\ncustom = 2\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n",
    );
    let before = fs::read(&greetd).expect("read greetd before");
    let bad = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.vt_typo",
        "--value",
        "2",
        "--config",
        greetd.to_str().unwrap(),
    ]);
    assert_eq!(bad.status.code(), Some(2), "{}", stderr(&bad));
    assert!(
        stderr(&bad).contains("terminal.vt_typo"),
        "{}",
        stderr(&bad)
    );
    assert_eq!(fs::read(&greetd).expect("read greetd after bad"), before);
    let existing = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.custom",
        "--value",
        "3",
        "--config",
        greetd.to_str().unwrap(),
    ]);
    assert_eq!(existing.status.code(), Some(2), "{}", stderr(&existing));
    assert!(
        stderr(&existing).contains("terminal.custom"),
        "{}",
        stderr(&existing)
    );
    assert_eq!(
        fs::read(&greetd).expect("read greetd after existing"),
        before
    );
    let good = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.vt",
        "--value",
        "2",
        "--config",
        greetd.to_str().unwrap(),
    ]);
    assert!(good.status.success(), "{}", stderr(&good));
    let rendered = fs::read_to_string(&greetd).expect("read greetd after good");
    assert!(rendered.contains("unknown_keep = 1"), "{rendered}");
    assert!(rendered.contains("custom = 2"), "{rendered}");
    assert!(rendered.contains("vt = 2"), "{rendered}");

    let regreet = temp_config(
        "set-regreet-unknown",
        b"unknown_keep = 1\n[background]\npath = \"/x.png\"\nfit = \"Cover\"\ncustom = 2\n",
    );
    let before = fs::read(&regreet).expect("read regreet before");
    let bad = run(&[
        "set",
        "regreet",
        "--path",
        "background.fiit",
        "--value",
        "\"Cover\"",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert_eq!(bad.status.code(), Some(2), "{}", stderr(&bad));
    assert!(stderr(&bad).contains("background.fiit"), "{}", stderr(&bad));
    assert_eq!(fs::read(&regreet).expect("read regreet after bad"), before);
    let existing = run(&[
        "set",
        "regreet",
        "--path",
        "background.custom",
        "--value",
        "3",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert_eq!(existing.status.code(), Some(2), "{}", stderr(&existing));
    assert!(
        stderr(&existing).contains("background.custom"),
        "{}",
        stderr(&existing)
    );
    assert_eq!(
        fs::read(&regreet).expect("read regreet after existing"),
        before
    );
    let good = run(&[
        "set",
        "regreet",
        "--path",
        "background.fit",
        "--value",
        "\"Contain\"",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert!(good.status.success(), "{}", stderr(&good));
    let rendered = fs::read_to_string(&regreet).expect("read regreet after good");
    assert!(rendered.contains("unknown_keep = 1"), "{rendered}");
    assert!(rendered.contains("custom = 2"), "{rendered}");
    assert!(rendered.contains("fit = \"Contain\""), "{rendered}");
}

#[test]
fn ashell_and_nested_unknown_toml_paths_are_rejected_while_known_siblings_succeed() {
    let ashell = temp_config(
        "set-ashell-unknown-paths",
        b"unknown_keep = 1\n[settings]\nmax_volume = 100\ncustom = 2\n\n[extra]\nfoo = 1\n",
    );
    let before = fs::read(&ashell).expect("read ashell before");
    for (path, value) in [
        ("settings.unknown", "120"),
        ("settings.custom", "3"),
        ("unknown_keep", "2"),
        ("extra.foo", "2"),
    ] {
        let bad = run(&[
            "set",
            "ashell",
            "--path",
            path,
            "--value",
            value,
            "--config",
            ashell.to_str().unwrap(),
        ]);
        assert_eq!(bad.status.code(), Some(2), "{path}: {}", stderr(&bad));
        assert!(
            stderr(&bad).contains(path.split('.').next().unwrap_or(path)),
            "{path}: {}",
            stderr(&bad)
        );
        assert_eq!(
            fs::read(&ashell).expect("read ashell after bad"),
            before,
            "{path}"
        );
    }
    let good = run(&[
        "set",
        "ashell",
        "--path",
        "settings.max_volume",
        "--value",
        "150",
        "--config",
        ashell.to_str().unwrap(),
    ]);
    assert!(good.status.success(), "{}", stderr(&good));
    let rendered = fs::read_to_string(&ashell).expect("read ashell after good");
    assert!(rendered.contains("max_volume = 150"), "{rendered}");
    assert!(rendered.contains("custom = 2"), "{rendered}");
    assert!(rendered.contains("unknown_keep = 1"), "{rendered}");
    assert!(rendered.contains("foo = 1"), "{rendered}");

    let nested = temp_config(
        "set-greetd-nested-unknown",
        b"[terminal]\nvt = 1\n[terminal.custom]\nfoo = 1\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n",
    );
    let nested_before = fs::read(&nested).expect("read nested greetd before");
    let bad = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.custom.foo",
        "--value",
        "2",
        "--config",
        nested.to_str().unwrap(),
    ]);
    assert_eq!(bad.status.code(), Some(2), "{}", stderr(&bad));
    assert!(stderr(&bad).contains("terminal.custom"), "{}", stderr(&bad));
    assert_eq!(
        fs::read(&nested).expect("read nested greetd after bad"),
        nested_before
    );
    let good = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.vt",
        "--value",
        "2",
        "--config",
        nested.to_str().unwrap(),
    ]);
    assert!(good.status.success(), "{}", stderr(&good));
    let rendered = fs::read_to_string(&nested).expect("read nested greetd after good");
    assert!(rendered.contains("foo = 1"), "{rendered}");
    assert!(rendered.contains("vt = 2"), "{rendered}");
}

#[test]
fn set_reports_the_backup_path() {
    let path = temp_config("backup-output", b"position = \"Top\"\n");
    let output = set_position(&path);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("backup:"));
}

#[test]
fn unsupported_niri_set_path_exits_two() {
    let path = temp_config("unsupported-niri", b"layout {\n    gaps 8\n}\n");
    let output = run(&[
        "set",
        "niri",
        "--path",
        "outputs.0.scale",
        "--value",
        "2",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn apply_rejects_invalid_json() {
    let path = temp_config("invalid-json", b"[settings]\n");
    let output = run(&[
        "apply",
        "ashell",
        "--data",
        "{",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn overwrite_flag_applies_to_an_existing_file() {
    let path = temp_config("overwrite-flag", b"position = \"Top\"\n");
    let output = run(&[
        "set",
        "ashell",
        "--path",
        "position",
        "--value",
        "\"Bottom\"",
        "--overwrite",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(fs::read(&path).expect("read"), b"position = \"Bottom\"\n");
}

#[test]
fn about_reports_the_detected_niri_version() {
    let output = run(&["about"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("niri version: 25.11.0"));
}
#[cfg(unix)]
#[test]
fn about_ignores_failed_or_hanging_niri_version_commands() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-niri-version")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");

    let run_about = |bin: &Path| {
        dsctl_command()
            .arg("about")
            .env("PATH", bin)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl about")
    };

    let failed_bin = root.join("failed-bin");
    fs::create_dir_all(&failed_bin).expect("create failed bin");
    let failed_niri = failed_bin.join("niri");
    fs::write(
        &failed_niri,
        "#!/bin/sh\nif [ \"${1:-}\" = \"--version\" ]; then\n  printf 'niri 25.11.0\\n'\n  exit 3\nfi\nexit 0\n",
    )
    .expect("write failed niri");
    fs::set_permissions(&failed_niri, fs::Permissions::from_mode(0o755))
        .expect("chmod failed niri");
    let failed = run_about(&failed_bin);
    assert!(failed.status.success(), "{}", stderr(&failed));
    assert!(
        !stdout(&failed).contains("niri version:"),
        "{}",
        stdout(&failed)
    );

    let hanging_bin = root.join("hanging-bin");
    fs::create_dir_all(&hanging_bin).expect("create hanging bin");
    let hanging_niri = hanging_bin.join("niri");
    fs::write(
        &hanging_niri,
        "#!/bin/sh\nif [ \"${1:-}\" = \"--version\" ]; then\n  /bin/sleep 30\nfi\nexit 0\n",
    )
    .expect("write hanging niri");
    fs::set_permissions(&hanging_niri, fs::Permissions::from_mode(0o755))
        .expect("chmod hanging niri");
    let started = Instant::now();
    let hanging = run_about(&hanging_bin);
    assert!(hanging.status.success(), "{}", stderr(&hanging));
    assert!(
        !stdout(&hanging).contains("niri version:"),
        "{}",
        stdout(&hanging)
    );
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "niri --version was not bounded: {:?}",
        started.elapsed()
    );
}

#[cfg(unix)]
#[test]
fn about_does_not_probe_niri_when_the_niri_feature_is_disabled() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-about-disabled-niri")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).expect("create bin");
    let marker = root.join("niri-probe-ran");
    let niri = bin.join("niri");
    fs::write(
        &niri,
        "#!/bin/sh\nif [ \"${1:-}\" = \"--version\" ]; then\n  printf 'niri 25.11.0\\n'\n  : > \"$NIRI_PROBE_MARKER\"\nfi\nexit 0\n",
    )
    .expect("write probe niri");
    fs::set_permissions(&niri, fs::Permissions::from_mode(0o755)).expect("chmod probe niri");
    let settings = settings_fixture("niri-disabled-about", "features:\n  niri: false\n");

    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .args(["--settings-config", settings.to_str().unwrap(), "about"])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("NIRI_PROBE_MARKER", &marker)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl about with disabled niri");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        !stdout(&output).contains("niri version:"),
        "{}",
        stdout(&output)
    );
    assert!(!marker.exists(), "niri --version probe ran while disabled");
}

#[test]
fn lc_all_precedence_and_explicit_language() {
    let home = prefs_home("cli-lc-all");
    let output = dsctl_command()
        .args(["detect"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_ALL", "it_IT.UTF-8")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("detect");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("disponibile"));

    let explicit = dsctl_command()
        .args(["--lang", "en-US", "detect"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_ALL", "it_IT.UTF-8")
        .env("LC_MESSAGES", "it_IT.UTF-8")
        .env("LANG", "it_IT.UTF-8")
        .output()
        .expect("detect");
    assert!(explicit.status.success(), "{}", stderr(&explicit));
    assert!(!stdout(&explicit).contains("disponibile"));
}

#[test]
fn apps_write_rejects_an_oversized_mimeapps_file() {
    let home = prefs_home("apps-oversized-home");
    let apps = home.join(".local/share/applications");
    fs::create_dir_all(&apps).expect("create applications dir");
    fs::write(
        apps.join("firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox\nMimeType=text/html;\n",
    )
    .expect("write firefox");
    fs::File::create(home.join("mimeapps.list"))
        .expect("create mimeapps")
        .set_len(desktop_settings_core::fs::guard::MAX_CONFIG_BYTES + 1)
        .expect("extend mimeapps");

    let output = run_with_home(
        &[
            "apps",
            "set",
            "--role",
            "browser",
            "--desktop",
            "firefox.desktop",
        ],
        &home,
    );

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("larger than 1 MiB"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn desktop_settings_lang_env_is_honored() {
    let home = prefs_home("cli-env-lang");
    let output = dsctl_command()
        .args(["detect"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("DESKTOP_SETTINGS_LANG", "it-IT")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("detect");

    assert!(stdout(&output).contains("disponibile"));
}

#[test]
fn partial_ashell_apply_preserves_unmentioned_values() {
    let source =
        fs::read(fixture("ashell-validate/fixtures/ashell-full.toml")).expect("read fixture");
    let path = temp_config("partial-ashell", &source);

    let output = run(&[
        "apply",
        "ashell",
        "--data",
        "{\"language\":\"it-IT\"}",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read partial ashell");
    assert!(rendered.contains("max_volume = 150"));
    assert!(rendered.contains("language = \"it-IT\""));
    assert!(rendered.contains("[[CustomModule]]"));
}

#[test]
fn partial_niri_apply_preserves_lists() {
    let source =
        fs::read(fixture("desktop-settings-model/fixtures/niri-full.kdl")).expect("read fixture");
    let path = temp_config("partial-niri", &source);
    write_niri_sibling(&path, "extra.kdl", b"prefer-no-csd\n");

    let output = apply_niri_gaps(&path);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read partial niri");
    assert!(rendered.contains("output \"eDP-1\""));
    assert!(rendered.contains("environment"));
    assert!(rendered.contains("spawn-at-startup"));
    assert!(rendered.contains("Mod+T"));
    assert!(rendered.contains("gaps 20"));
}
#[test]
fn apply_rejects_unknown_data_keys_for_typed_components() {
    let niri = temp_config("strict-apply-niri", b"layout {\n    gaps 8\n}\n");
    for data in [
        "{\"layout_gaps\":12,\"layout_gapz\":1}",
        "{\"layout_border_active_gradient\":{\"from\":\"#000000\",\"to\":\"#ffffff\",\"boogus\":1}}",
    ] {
        let output = run(&[
            "apply",
            "niri",
            "--data",
            data,
            "--config",
            niri.to_str().unwrap(),
        ]);
        assert_eq!(output.status.code(), Some(2), "{data}: {}", stderr(&output));
        let error = stderr(&output);
        assert!(
            error.contains("gapz") || error.contains("boogus"),
            "{data}: {error}"
        );
    }
    assert!(fs::read_to_string(&niri).unwrap().contains("gaps 8"));
    let valid = apply_niri_gaps(&niri);
    assert!(valid.status.success(), "{}", stderr(&valid));
    assert!(fs::read_to_string(&niri).unwrap().contains("gaps 20"));

    let ashell = temp_config("strict-apply-ashell", b"language = \"en-US\"\n");
    let output = run(&[
        "apply",
        "ashell",
        "--data",
        "{\"appearance\":{\"font_extra\":\"Inter\"}}",
        "--config",
        ashell.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("appearance.font_extra"),
        "{}",
        stderr(&output)
    );
    assert!(
        fs::read_to_string(&ashell)
            .unwrap()
            .contains("language = \"en-US\"")
    );

    let stasis = temp_config(
        "strict-apply-stasis",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n",
    );
    let output = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"default\":{\"monitor_gamez\":false}}",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("monitor_gamez"),
        "{}",
        stderr(&output)
    );
    let output = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"profiles\":{\"gaming\":{\"bonus\":1}}}",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("bonus"), "{}", stderr(&output));
    let output = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"profiles\":{\"gaming\":{\"actions\":[{\"name\":\"startup\",\"timeout_extra\":1}]}}}",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("timeout_extra"),
        "{}",
        stderr(&output)
    );
    let valid = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"default\":{\"monitor_games\":false}}",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert!(valid.status.success(), "{}", stderr(&valid));
    assert!(
        fs::read_to_string(&stasis)
            .unwrap()
            .contains("monitor_games false")
    );

    let veila = temp_config("strict-apply-veila", b"theme = \"normandy\"\n");
    for data in [
        "{\"visuals\":{\"input\":{\"hidden_unknown\":1}}}",
        "{\"visuals\":{\"power\":{\"suspend\":{\"unknown\":1}}}}",
    ] {
        let output = run(&[
            "apply",
            "veila",
            "--data",
            data,
            "--config",
            veila.to_str().unwrap(),
        ]);
        assert_eq!(output.status.code(), Some(2), "{data}: {}", stderr(&output));
        let error = stderr(&output);
        assert!(
            error.contains("hidden_unknown") || error.contains("unknown"),
            "{data}: {error}"
        );
    }
    assert!(
        fs::read_to_string(&veila)
            .unwrap()
            .contains("theme = \"normandy\"")
    );
    let valid = run(&[
        "apply",
        "veila",
        "--data",
        "{\"visuals\":{\"input\":{\"placeholder\":\"Password\"}}}",
        "--config",
        veila.to_str().unwrap(),
    ]);
    assert!(valid.status.success(), "{}", stderr(&valid));
    assert!(
        fs::read_to_string(&veila)
            .unwrap()
            .contains("placeholder = \"Password\"")
    );
}

#[test]
fn item_update_rejects_unknown_data_keys() {
    let niri = temp_config("strict-item-niri", b"layout {\n    gaps 8\n}\n");
    let add = run_item(
        "niri",
        "outputs",
        "add",
        &["--data", "{\"name\":\"DP-1\",\"scale\":2}"],
        &niri,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let bad = run_item(
        "niri",
        "outputs",
        "update",
        &["--key", "DP-1", "--data", "{\"scale\":3,\"scael\":4}"],
        &niri,
    );
    assert_eq!(bad.status.code(), Some(2), "{}", stderr(&bad));
    assert!(stderr(&bad).contains("scael"), "{}", stderr(&bad));
    let rendered = fs::read_to_string(&niri).unwrap();
    assert!(rendered.contains("scale 2"), "{rendered}");
    assert!(!rendered.contains("scael"), "{rendered}");
    let good = run_item(
        "niri",
        "outputs",
        "update",
        &["--key", "DP-1", "--data", "{\"scale\":3}"],
        &niri,
    );
    assert!(good.status.success(), "{}", stderr(&good));
    assert!(fs::read_to_string(&niri).unwrap().contains("scale 3"));

    let ashell = temp_config("strict-item-ashell", b"# keep\n[settings]\n");
    let add = run_item(
        "ashell",
        "custom-modules",
        "add",
        &["--data", "{\"name\":\"alpha\",\"command\":\"a\"}"],
        &ashell,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let bad = run_item(
        "ashell",
        "custom-modules",
        "update",
        &["--key", "alpha", "--data", "{\"command_extra\":\"b\"}"],
        &ashell,
    );
    assert_eq!(bad.status.code(), Some(2), "{}", stderr(&bad));
    assert!(stderr(&bad).contains("command_extra"), "{}", stderr(&bad));
    assert!(
        fs::read_to_string(&ashell)
            .unwrap()
            .contains("command = \"a\"")
    );
    let good = run_item(
        "ashell",
        "custom-modules",
        "update",
        &["--key", "alpha", "--data", "{\"command\":\"b\"}"],
        &ashell,
    );
    assert!(good.status.success(), "{}", stderr(&good));
    assert!(
        fs::read_to_string(&ashell)
            .unwrap()
            .contains("command = \"b\"")
    );

    let stasis = temp_config(
        "strict-item-stasis",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n",
    );
    let bad = run_item(
        "stasis",
        "profiles",
        "update",
        &["--key", "gaming", "--data", "{\"bonus\":1}"],
        &stasis,
    );
    assert_eq!(bad.status.code(), Some(2), "{}", stderr(&bad));
    assert!(stderr(&bad).contains("bonus"), "{}", stderr(&bad));
    let good = run_item(
        "stasis",
        "profiles",
        "update",
        &["--key", "gaming", "--data", "{\"mode\":\"fresh\"}"],
        &stasis,
    );
    assert!(good.status.success(), "{}", stderr(&good));
    assert!(
        fs::read_to_string(&stasis)
            .unwrap()
            .contains("mode \"fresh\"")
    );
}

#[test]
fn apply_data_clears_and_replaces_maps_and_round_trips() {
    let stasis = temp_config(
        "apply-map-stasis",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  mode \"overlay\"\nend\n\nwork:\n  mode \"fresh\"\nend\n",
    );
    let cleared = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"profiles\":{}}",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert!(cleared.status.success(), "{}", stderr(&cleared));
    let rendered = fs::read_to_string(&stasis).expect("read cleared stasis");
    assert!(!rendered.contains("gaming:"), "{rendered}");
    assert!(!rendered.contains("work:"), "{rendered}");
    assert!(rendered.contains("monitor_games true"), "{rendered}");
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered)
        .expect("parse cleared stasis");
    assert!(config.values().profiles.is_empty());

    let replaced = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"profiles\":{\"solo\":{\"mode\":\"fresh\"}}}",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert!(replaced.status.success(), "{}", stderr(&replaced));
    let rendered = fs::read_to_string(&stasis).expect("read replaced stasis");
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered)
        .expect("parse replaced stasis");
    assert_eq!(
        config
            .values()
            .profiles
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["solo"]
    );
    let shown = run(&[
        "show",
        "stasis",
        "--json",
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert!(shown.status.success(), "{}", stderr(&shown));
    let roundtrip = run(&[
        "apply",
        "stasis",
        "--data",
        std::str::from_utf8(&shown.stdout).unwrap(),
        "--config",
        stasis.to_str().unwrap(),
    ]);
    assert!(roundtrip.status.success(), "{}", stderr(&roundtrip));

    let regreet = temp_config(
        "apply-map-regreet",
        b"[background]\npath = \"/old.jpg\"\n\n[env]\nFOO = \"bar\"\nBAZ = \"qux\"\n",
    );
    let cleared = run(&[
        "apply",
        "regreet",
        "--data",
        "{\"env\":{}}",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert!(cleared.status.success(), "{}", stderr(&cleared));
    let rendered = fs::read_to_string(&regreet).expect("read cleared regreet");
    assert!(!rendered.contains("FOO"), "{rendered}");
    assert!(!rendered.contains("BAZ"), "{rendered}");
    assert!(rendered.contains("path = \"/old.jpg\""), "{rendered}");

    let replaced = run(&[
        "apply",
        "regreet",
        "--data",
        "{\"env\":{\"ONLY\":\"1\"}}",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert!(replaced.status.success(), "{}", stderr(&replaced));
    let rendered = fs::read_to_string(&regreet).expect("read replaced regreet");
    assert!(rendered.contains("ONLY = \"1\""), "{rendered}");
    assert!(!rendered.contains("FOO"), "{rendered}");
    assert!(!rendered.contains("BAZ"), "{rendered}");
    let config =
        desktop_settings_model::regreet::RegreetConfig::parse(&rendered).expect("parse regreet");
    assert_eq!(
        config
            .values()
            .env
            .as_ref()
            .and_then(|env| env.get("ONLY"))
            .map(String::as_str),
        Some("1")
    );

    let shown = run(&[
        "show",
        "regreet",
        "--json",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert!(shown.status.success(), "{}", stderr(&shown));
    let roundtrip = run(&[
        "apply",
        "regreet",
        "--data",
        std::str::from_utf8(&shown.stdout).unwrap(),
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert!(roundtrip.status.success(), "{}", stderr(&roundtrip));
}

#[test]
fn ashell_map_fields_and_custom_module_icons_replace_wholesale() {
    let path = temp_config(
        "ashell-labels",
        b"[keyboard_layout.labels]\nus = \"English\"\nde = \"German\"\n",
    );
    let output = run(&[
        "apply",
        "ashell",
        "--data",
        "{\"keyboard_layout\":{\"labels\":{\"us\":\"US\"}}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read labels");
    assert!(rendered.contains("us = \"US\""), "{rendered}");
    assert!(!rendered.contains("German"), "{rendered}");
    assert!(!rendered.contains("de ="), "{rendered}");
    let config =
        desktop_settings_model::ashell::AshellConfig::parse(rendered).expect("parse ashell labels");
    let labels = config
        .values()
        .keyboard_layout
        .as_ref()
        .and_then(|layout| layout.labels.as_ref())
        .expect("labels map");
    assert_eq!(labels.len(), 1);
    assert_eq!(labels.get("us").map(String::as_str), Some("US"));

    let module = temp_config("ashell-module-icons", b"[settings]\n");
    let add = run_item(
        "ashell",
        "custom-modules",
        "add",
        &[
            "--data",
            "{\"name\":\"weather\",\"icons\":{\"clear\":\"sun\",\"rain\":\"drop\"}}",
        ],
        &module,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let update = run_item(
        "ashell",
        "custom-modules",
        "update",
        &[
            "--key",
            "weather",
            "--data",
            "{\"icons\":{\"clear\":\"star\"}}",
        ],
        &module,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let rendered = fs::read_to_string(&module).expect("read module icons");
    assert!(rendered.contains("clear = \"star\""), "{rendered}");
    assert!(!rendered.contains("rain"), "{rendered}");
    assert!(!rendered.contains("drop"), "{rendered}");
    let config = desktop_settings_model::ashell::AshellConfig::parse(rendered)
        .expect("parse ashell module icons");
    let icons = config
        .values()
        .custom_modules
        .as_ref()
        .and_then(|modules| modules.first())
        .and_then(|module| module.icons.as_ref())
        .expect("module icons map");
    assert_eq!(icons.len(), 1);
    assert_eq!(icons.get("clear").map(String::as_str), Some("star"));
}

#[test]
fn show_ashell_json_can_be_applied_back() {
    let source =
        fs::read(fixture("ashell-validate/fixtures/ashell-full.toml")).expect("read fixture");
    let path = temp_config("show-json", &source);
    let shown = run(&[
        "show",
        "ashell",
        "--json",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(shown.status.success(), "{}", stderr(&shown));

    let output = run(&[
        "apply",
        "ashell",
        "--data",
        std::str::from_utf8(&shown.stdout).unwrap(),
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn set_creates_a_missing_nested_config() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-new-config")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let path = root.join("nested/config.toml");

    let output = run(&[
        "set",
        "ashell",
        "--path",
        "settings.max_volume",
        "--value",
        "150",
        "--config",
        path.to_str().unwrap(),
    ]);

    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read new config");
    assert!(rendered.contains("max_volume = 150"));
}
#[test]
fn set_preserves_comments_and_edits_nested_inline_tables() {
    let ashell = temp_config(
        "set-inline-ashell",
        b"# keep header\nlanguage = \"en-US\" # language note\nappearance = { font_name = \"Inter\", custom = 1 } # inline note\n",
    );
    let output = run(&[
        "set",
        "ashell",
        "--path",
        "appearance.font_name",
        "--value",
        "\"JetBrains Mono\"",
        "--config",
        ashell.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let output = run(&[
        "set",
        "ashell",
        "--path",
        "language",
        "--value",
        "\"it-IT\"",
        "--config",
        ashell.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&ashell).expect("read ashell inline set");
    for marker in [
        "# keep header",
        "language = \"it-IT\" # language note",
        "# inline note",
        "font_name = \"JetBrains Mono\"",
        "custom = 1",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = desktop_settings_model::ashell::AshellConfig::parse(rendered)
        .expect("parse ashell inline set");
    assert_eq!(
        config
            .values()
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.font_name.as_deref()),
        Some("JetBrains Mono")
    );

    let regreet = temp_config(
        "set-inline-regreet",
        b"# keep greet\nappearance = { greeting_msg = \"Welcome\", custom = 1 } # inline note\n",
    );
    let output = run(&[
        "set",
        "regreet",
        "--path",
        "appearance.greeting_msg",
        "--value",
        "\"Hello\"",
        "--config",
        regreet.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&regreet).expect("read regreet inline set");
    for marker in [
        "# keep greet",
        "# inline note",
        "greeting_msg = \"Hello\"",
        "custom = 1",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = desktop_settings_model::regreet::RegreetConfig::parse(rendered)
        .expect("parse regreet inline set");
    assert_eq!(
        config
            .values()
            .appearance
            .as_ref()
            .and_then(|appearance| appearance.greeting_msg.as_deref()),
        Some("Hello")
    );

    let greetd = temp_config(
        "set-inline-greetd",
        b"terminal = { vt = 1, switch = true, custom = 1 } # terminal note\ndefault_session = { command = \"agreety --cmd /bin/sh\", user = \"greeter\" }\n",
    );
    let output = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.vt",
        "--value",
        "2",
        "--config",
        greetd.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&greetd).expect("read greetd inline set");
    for marker in [
        "# terminal note",
        "vt = 2",
        "switch = true",
        "custom = 1",
        "default_session = { command = \"agreety --cmd /bin/sh\", user = \"greeter\" }",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = desktop_settings_model::greetd::GreetdConfig::parse(rendered)
        .expect("parse greetd inline set");
    assert_eq!(
        config
            .values()
            .terminal
            .as_ref()
            .and_then(|terminal| terminal.vt.as_ref())
            .and_then(|vt| vt.as_integer()),
        Some(2)
    );
}

#[test]
fn item_output_add_update_delete() {
    let path = temp_config("item-output", b"layout {\n    gaps 8\n}\n");
    let add = run(&[
        "item",
        "niri",
        "outputs",
        "add",
        "--data",
        "{\"name\":\"DP-1\",\"scale\":2}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    let update = run(&[
        "item",
        "niri",
        "outputs",
        "update",
        "--key",
        "DP-1",
        "--data",
        "{\"scale\":3}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(update.status.success(), "{}", stderr(&update));
    let rendered = fs::read_to_string(&path).expect("read output item");
    assert!(rendered.contains("output \"DP-1\""));
    assert!(rendered.contains("scale 3"));
    let delete = run(&[
        "item",
        "niri",
        "outputs",
        "delete",
        "--key",
        "DP-1",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(delete.status.success(), "{}", stderr(&delete));
    assert!(!fs::read_to_string(&path).unwrap().contains("DP-1"));
}

#[test]
fn item_add_uses_key_as_identity_and_env_update_rejects_extra_keys() {
    let path = temp_config("item-key-identity", b"layout {\n    gaps 8\n}\n");
    let add_output = run_item(
        "niri",
        "outputs",
        "add",
        &["--key", "DP-1", "--data", "{\"scale\":2}"],
        &path,
    );
    assert!(add_output.status.success(), "{}", stderr(&add_output));
    let rendered = fs::read_to_string(&path).expect("read output");
    assert!(rendered.contains("output \"DP-1\""), "{rendered}");
    let add_workspace = run_item(
        "niri",
        "workspaces",
        "add",
        &["--key", "web", "--data", "{\"open_on_output\":\"DP-1\"}"],
        &path,
    );
    assert!(add_workspace.status.success(), "{}", stderr(&add_workspace));
    let config = desktop_settings_model::niri::NiriConfig::parse(
        fs::read_to_string(&path).expect("read identity config"),
    )
    .expect("parse identity config");
    assert_eq!(config.values().workspaces[0].name, "web");
    assert_eq!(config.values().outputs[0].name, "DP-1");
    let mismatch = run_item(
        "niri",
        "outputs",
        "add",
        &["--key", "DP-2", "--data", "{\"name\":\"DP-3\"}"],
        &path,
    );
    assert_eq!(mismatch.status.code(), Some(2));
    assert!(
        stderr(&mismatch).contains("does not match"),
        "{}",
        stderr(&mismatch)
    );
    let update = run_item(
        "niri",
        "outputs",
        "update",
        &["--key", "DP-1", "--data", "{\"scale\":3}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));

    let regreet = temp_config("regreet-env-extra", b"[env]\nFOO = \"bar\"\n");
    let before = fs::read(&regreet).expect("read before");
    let bad_update = run_item(
        "regreet",
        "env",
        "update",
        &[
            "--key",
            "FOO",
            "--data",
            "{\"value\":\"/bin/zsh\",\"key\":\"BAR\"}",
        ],
        &regreet,
    );
    assert_eq!(bad_update.status.code(), Some(2));
    assert!(
        stderr(&bad_update).contains("only accepts \"value\""),
        "{}",
        stderr(&bad_update)
    );
    assert_eq!(fs::read(&regreet).expect("read after bad update"), before);
    let good_update = run_item(
        "regreet",
        "env",
        "update",
        &["--key", "FOO", "--data", "{\"value\":\"/bin/zsh\"}"],
        &regreet,
    );
    assert!(good_update.status.success(), "{}", stderr(&good_update));
    assert!(
        fs::read_to_string(&regreet)
            .expect("read after good update")
            .contains("FOO = \"/bin/zsh\"")
    );
}

#[test]
fn item_environment_spawn_and_bind_add_delete() {
    let path = temp_config("item-lists", b"layout {\n    gaps 8\n}\n");
    for args in [
        vec![
            "item",
            "niri",
            "environment",
            "add",
            "--data",
            "{\"name\":\"FOO\",\"value\":\"1\"}",
        ],
        vec![
            "item",
            "niri",
            "spawn",
            "add",
            "--data",
            "{\"command\":[\"waybar\"]}",
        ],
        vec![
            "item",
            "niri",
            "binds",
            "add",
            "--data",
            "{\"key\":\"Mod+E\",\"actions\":[{\"name\":\"spawn\",\"args\":[\"foot\"]}]}",
        ],
    ] {
        let mut args = args;
        args.extend(["--config", path.to_str().unwrap()]);
        let output = run(&args);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).expect("read lists");
    assert!(rendered.contains("FOO"));
    assert!(rendered.contains("waybar"));
    assert!(rendered.contains("Mod+E"));
    for (kind, extra) in [
        ("environment", vec!["--key", "FOO"]),
        ("spawn", vec!["--index", "0"]),
        ("binds", vec!["--key", "Mod+E"]),
    ] {
        let output = run_item("niri", kind, "delete", &extra, &path);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).expect("read empty lists");
    assert!(!rendered.contains("FOO"));
    assert!(!rendered.contains("waybar"));
    assert!(!rendered.contains("Mod+E"));
}

#[test]
fn item_custom_module_and_button_crud() {
    let path = temp_config("item-ashell", b"# keep\n[settings]\n");
    for data in [
        "{\"name\":\"alpha\",\"command\":\"a\"}",
        "{\"name\":\"beta\",\"command\":\"b\"}",
    ] {
        let output = run_item("ashell", "custom-modules", "add", &["--data", data], &path);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let duplicate = run_item(
        "ashell",
        "custom-modules",
        "add",
        &["--data", "{\"name\":\"alpha\"}"],
        &path,
    );
    assert_eq!(duplicate.status.code(), Some(2));
    let update = run_item(
        "ashell",
        "custom-modules",
        "update",
        &["--key", "alpha", "--data", "{\"command\":\"c\"}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let move_output = run_item(
        "ashell",
        "custom-modules",
        "move",
        &["--key", "alpha", "--to", "1"],
        &path,
    );
    assert!(move_output.status.success(), "{}", stderr(&move_output));
    let delete = run_item(
        "ashell",
        "custom-modules",
        "delete",
        &["--key", "beta"],
        &path,
    );
    assert!(delete.status.success(), "{}", stderr(&delete));
    let missing = run_item(
        "ashell",
        "custom-modules",
        "delete",
        &["--key", "beta"],
        &path,
    );
    assert_eq!(missing.status.code(), Some(2));
    for data in [
        "{\"name\":\"One\",\"command\":\"true\"}",
        "{\"name\":\"Test\",\"command\":\"true\"}",
    ] {
        let added = run_item("ashell", "custom-buttons", "add", &["--data", data], &path);
        assert!(added.status.success(), "{}", stderr(&added));
    }
    let duplicate_button = run_item(
        "ashell",
        "custom-buttons",
        "add",
        &["--data", "{\"name\":\"Test\"}"],
        &path,
    );
    assert_eq!(duplicate_button.status.code(), Some(2));
    let update_button = run_item(
        "ashell",
        "custom-buttons",
        "update",
        &["--key", "Test", "--data", "{\"icon\":\"T\"}"],
        &path,
    );
    assert!(update_button.status.success(), "{}", stderr(&update_button));
    let move_button = run_item(
        "ashell",
        "custom-buttons",
        "move",
        &["--key", "Test", "--to", "0"],
        &path,
    );
    assert!(move_button.status.success(), "{}", stderr(&move_button));
    let delete_button = run_item(
        "ashell",
        "custom-buttons",
        "delete",
        &["--key", "One"],
        &path,
    );
    assert!(delete_button.status.success(), "{}", stderr(&delete_button));
    let wrong_component = run_item(
        "niri",
        "custom-buttons",
        "add",
        &["--data", "{\"name\":\"x\"}"],
        &path,
    );
    assert_eq!(wrong_component.status.code(), Some(2));
    let rendered = fs::read_to_string(&path).expect("read ashell items");
    assert!(rendered.contains("alpha"));
    assert!(rendered.contains("[[CustomModule]]"));
    assert!(rendered.contains("command = \"c\""));
    assert!(!rendered.contains("beta"));
    assert!(rendered.contains("[[settings.CustomButton]]"));
    assert!(rendered.contains("name = \"Test\""));
    assert!(rendered.contains("icon = \"T\""));
    assert!(!rendered.contains("name = \"One\""));
    assert!(rendered.contains("# keep"));
}

#[test]
fn item_rejects_duplicate_or_wrong_component() {
    let path = temp_config("item-errors", b"layout {\n    gaps 8\n}\n");
    let duplicate = run(&[
        "item",
        "niri",
        "outputs",
        "add",
        "--data",
        "{\"name\":\"DP-1\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(duplicate.status.success());
    let duplicate = run(&[
        "item",
        "niri",
        "outputs",
        "add",
        "--data",
        "{\"name\":\"DP-1\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(duplicate.status.code(), Some(2));
    let wrong = run(&[
        "item",
        "niri",
        "custom-modules",
        "add",
        "--data",
        "{\"name\":\"x\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(wrong.status.code(), Some(2));
}
#[test]
fn item_ashell_string_lists_crud_and_validation() {
    let kinds = [
        "notifications-blocklist",
        "tray-blocklist",
        "system-info-disk-mounts",
        "settings-indicators",
        "workspaces-names",
        "tempo-formats",
        "tempo-timezones",
        "media-player-indicator-fields",
    ];
    let niri_path = temp_config("ashell-list-wrong-component", b"layout {\n    gaps 8\n}\n");
    for kind in kinds {
        let path = temp_config(
            &format!("ashell-string-{kind}"),
            b"# keep comment\nlanguage = \"en-US\"\nunknown_key = 1\n",
        );
        for data in ["\"alpha\"", "\"beta\""] {
            let added = run_item("ashell", kind, "add", &["--data", data], &path);
            assert!(added.status.success(), "{}: {}", kind, stderr(&added));
        }
        let duplicate = run_item("ashell", kind, "add", &["--data", "\"alpha\""], &path);
        assert_eq!(duplicate.status.code(), Some(2), "{kind}");
        let missing = run_item("ashell", kind, "delete", &["--data", "\"alpha\""], &path);
        assert_eq!(missing.status.code(), Some(2), "{kind}");
        let moved = run_item(
            "ashell",
            kind,
            "move",
            &["--key", "alpha", "--to", "1"],
            &path,
        );
        assert!(moved.status.success(), "{kind}: {}", stderr(&moved));
        let updated = run_item(
            "ashell",
            kind,
            "update",
            &["--key", "alpha", "--data", "\"gamma\""],
            &path,
        );
        assert!(updated.status.success(), "{kind}: {}", stderr(&updated));
        let bounds = run_item(
            "ashell",
            kind,
            "update",
            &["--index", "7", "--data", "\"delta\""],
            &path,
        );
        assert_eq!(bounds.status.code(), Some(2), "{kind}");
        let deleted = run_item("ashell", kind, "delete", &["--key", "beta"], &path);
        assert!(deleted.status.success(), "{kind}: {}", stderr(&deleted));
        let missing = run_item("ashell", kind, "delete", &["--key", "beta"], &path);
        assert_eq!(missing.status.code(), Some(2), "{kind}");
        let wrong = run_item("niri", kind, "add", &["--data", "\"alpha\""], &niri_path);
        assert_eq!(wrong.status.code(), Some(2), "{kind}");
        let rendered = fs::read_to_string(&path).expect("read string list item");
        assert!(rendered.contains("gamma"), "{kind}: {rendered}");
        assert!(!rendered.contains("alpha"), "{kind}: {rendered}");
        assert!(!rendered.contains("beta"), "{kind}: {rendered}");
        assert!(rendered.contains("# keep comment"), "{kind}: {rendered}");
        assert!(rendered.contains("unknown_key = 1"), "{kind}: {rendered}");
    }
}

#[test]
fn item_ashell_module_lists_crud_groups_and_validation() {
    let niri_path = temp_config(
        "ashell-module-wrong-component",
        b"layout {\n    gaps 8\n}\n",
    );
    for kind in ["modules-left", "modules-center", "modules-right"] {
        let path = temp_config(
            &format!("ashell-module-{kind}"),
            b"# keep comment\nunknown_key = 1\nlanguage = \"en-US\"\n",
        );
        let added = run_item("ashell", kind, "add", &["--data", "\"Workspaces\""], &path);
        assert!(added.status.success(), "{kind}: {}", stderr(&added));
        let grouped = run_item(
            "ashell",
            kind,
            "add",
            &["--data", "[\"Tempo\",\"Privacy\"]"],
            &path,
        );
        assert!(grouped.status.success(), "{kind}: {}", stderr(&grouped));
        let duplicate = run_item("ashell", kind, "add", &["--data", "\"Workspaces\""], &path);
        assert_eq!(duplicate.status.code(), Some(2), "{kind}");
        let duplicate_group = run_item(
            "ashell",
            kind,
            "add",
            &["--data", "[\"Tempo\",\"Privacy\"]"],
            &path,
        );
        assert_eq!(duplicate_group.status.code(), Some(2), "{kind}");
        let invalid_group = run_item("ashell", kind, "add", &["--data", "[]"], &path);
        assert_eq!(invalid_group.status.code(), Some(2), "{kind}");
        let update_group = run_item(
            "ashell",
            kind,
            "update",
            &["--index", "1", "--data", "[\"Tray\",\"Settings\"]"],
            &path,
        );
        assert!(
            update_group.status.success(),
            "{kind}: {}",
            stderr(&update_group)
        );
        let moved = run_item(
            "ashell",
            kind,
            "move",
            &["--key", "Workspaces", "--to", "1"],
            &path,
        );
        assert!(moved.status.success(), "{kind}: {}", stderr(&moved));
        let updated = run_item(
            "ashell",
            kind,
            "update",
            &["--key", "Workspaces", "--data", "\"Tempo\""],
            &path,
        );
        assert!(updated.status.success(), "{kind}: {}", stderr(&updated));
        let missing = run_item("ashell", kind, "delete", &[], &path);
        assert_eq!(missing.status.code(), Some(2), "{kind}");
        let bounds = run_item(
            "ashell",
            kind,
            "move",
            &["--key", "Tempo", "--to", "5"],
            &path,
        );
        assert_eq!(bounds.status.code(), Some(2), "{kind}");
        let deleted_group = run_item("ashell", kind, "delete", &["--index", "0"], &path);
        assert!(
            deleted_group.status.success(),
            "{kind}: {}",
            stderr(&deleted_group)
        );
        let wrong = run_item(
            "niri",
            kind,
            "add",
            &["--data", "\"Workspaces\""],
            &niri_path,
        );
        assert_eq!(wrong.status.code(), Some(2), "{kind}");
        let rendered = fs::read_to_string(&path).expect("read module list item");
        assert!(rendered.contains("Tempo"), "{kind}: {rendered}");
        assert!(!rendered.contains("Workspaces"), "{kind}: {rendered}");
        assert!(!rendered.contains("Privacy"), "{kind}: {rendered}");
        assert!(!rendered.contains("Settings"), "{kind}: {rendered}");
        assert!(rendered.contains("# keep comment"), "{kind}: {rendered}");
        assert!(rendered.contains("unknown_key = 1"), "{kind}: {rendered}");
    }
}

#[test]
fn item_add_key_must_match_module_and_environment_identity() {
    let ashell = temp_config("item-module-key-match", b"# keep\n[settings]\n");
    let before = fs::read(&ashell).expect("read ashell before");
    let mismatch = run_item(
        "ashell",
        "modules-left",
        "add",
        &["--key", "clock", "--data", "\"cpu\""],
        &ashell,
    );
    assert_eq!(mismatch.status.code(), Some(2), "{}", stderr(&mismatch));
    assert!(
        stderr(&mismatch).contains("does not match"),
        "{}",
        stderr(&mismatch)
    );
    assert_eq!(fs::read(&ashell).expect("read ashell after bad"), before);
    let matched = run_item(
        "ashell",
        "modules-left",
        "add",
        &["--key", "clock", "--data", "\"clock\""],
        &ashell,
    );
    assert!(matched.status.success(), "{}", stderr(&matched));
    let key_only = run_item("ashell", "modules-left", "add", &["--key", "cpu"], &ashell);
    assert!(key_only.status.success(), "{}", stderr(&key_only));
    let rendered = fs::read_to_string(&ashell).expect("read ashell modules");
    assert!(rendered.contains("clock"), "{rendered}");
    assert!(rendered.contains("cpu"), "{rendered}");
    assert!(rendered.contains("# keep"), "{rendered}");

    let niri = temp_config("item-env-key-match", b"layout {\n    gaps 8\n}\n");
    let before = fs::read(&niri).expect("read niri before");
    let mismatch = run_item(
        "niri",
        "environment",
        "add",
        &[
            "--key",
            "FOO",
            "--data",
            "{\"name\":\"BAR\",\"value\":\"1\"}",
        ],
        &niri,
    );
    assert_eq!(mismatch.status.code(), Some(2), "{}", stderr(&mismatch));
    assert!(
        stderr(&mismatch).contains("does not match"),
        "{}",
        stderr(&mismatch)
    );
    assert_eq!(fs::read(&niri).expect("read niri after bad"), before);
    let matched = run_item(
        "niri",
        "environment",
        "add",
        &[
            "--key",
            "FOO",
            "--data",
            "{\"name\":\"FOO\",\"value\":\"1\"}",
        ],
        &niri,
    );
    assert!(matched.status.success(), "{}", stderr(&matched));
    let inferred = run_item(
        "niri",
        "environment",
        "add",
        &["--key", "BAR", "--data", "{\"value\":\"2\"}"],
        &niri,
    );
    assert!(inferred.status.success(), "{}", stderr(&inferred));
    let rendered = fs::read_to_string(&niri).expect("read niri env");
    let config =
        desktop_settings_model::niri::NiriConfig::parse(rendered).expect("parse niri environment");
    let environment = &config.values().environment;
    assert!(
        environment
            .iter()
            .any(|item| item.name == "FOO" && item.value == "1"),
        "{environment:?}"
    );
    assert!(
        environment
            .iter()
            .any(|item| item.name == "BAR" && item.value == "2"),
        "{environment:?}"
    );
}

#[test]
fn item_ashell_system_indicators_and_colors() {
    let indicators = temp_config(
        "ashell-system-indicators",
        b"# keep comment\nunknown_key = 1\nlanguage = \"en-US\"\n",
    );
    for data in ["\"Cpu\"", "{\"Disk\":\"/home\",\"Name\":\"Home\"}"] {
        let added = run_item(
            "ashell",
            "system-info-indicators",
            "add",
            &["--data", data],
            &indicators,
        );
        assert!(added.status.success(), "{}", stderr(&added));
    }
    let duplicate = run_item(
        "ashell",
        "system-info-indicators",
        "add",
        &["--data", "\"Cpu\""],
        &indicators,
    );
    assert_eq!(duplicate.status.code(), Some(2));
    let duplicate_disk = run_item(
        "ashell",
        "system-info-indicators",
        "add",
        &["--data", "{\"Disk\":\"/home\",\"Name\":\"Other\"}"],
        &indicators,
    );
    assert_eq!(duplicate_disk.status.code(), Some(2));
    let missing_disk = run_item(
        "ashell",
        "system-info-indicators",
        "add",
        &["--data", "{\"Name\":\"Missing\"}"],
        &indicators,
    );
    assert_eq!(missing_disk.status.code(), Some(2));
    let updated = run_item(
        "ashell",
        "system-info-indicators",
        "update",
        &["--key", "/home", "--data", "{\"Name\":\"Mount\"}"],
        &indicators,
    );
    assert!(updated.status.success(), "{}", stderr(&updated));
    let before_clear = fs::read(&indicators).expect("read indicators before clear");
    let string_clear = run_item(
        "ashell",
        "system-info-indicators",
        "update",
        &["--key", "Cpu", "--clear", "Name"],
        &indicators,
    );
    assert_eq!(string_clear.status.code(), Some(2));
    assert!(
        stderr(&string_clear).contains("requires an object item"),
        "{}",
        stderr(&string_clear)
    );
    assert_eq!(
        fs::read(&indicators).expect("read indicators after failed clear"),
        before_clear
    );
    let cleared = run_item(
        "ashell",
        "system-info-indicators",
        "update",
        &["--key", "/home", "--clear", "Name"],
        &indicators,
    );
    assert!(cleared.status.success(), "{}", stderr(&cleared));
    let rendered = fs::read_to_string(&indicators).expect("read cleared indicators");
    assert!(rendered.contains("/home"), "{rendered}");
    assert!(!rendered.contains("Name"), "{rendered}");
    let invalid_update = run_item(
        "ashell",
        "system-info-indicators",
        "update",
        &["--key", "/home", "--data", "{\"Disk\":\"\"}"],
        &indicators,
    );
    assert_eq!(invalid_update.status.code(), Some(2));
    let missing = run_item(
        "ashell",
        "system-info-indicators",
        "delete",
        &[],
        &indicators,
    );
    assert_eq!(missing.status.code(), Some(2));
    let moved = run_item(
        "ashell",
        "system-info-indicators",
        "move",
        &["--key", "Cpu", "--to", "1"],
        &indicators,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let deleted = run_item(
        "ashell",
        "system-info-indicators",
        "delete",
        &["--key", "/home"],
        &indicators,
    );
    assert!(deleted.status.success(), "{}", stderr(&deleted));
    let rendered = fs::read_to_string(&indicators).expect("read system indicators");
    assert!(rendered.contains("Cpu"));
    assert!(!rendered.contains("/home"));
    assert!(!rendered.contains("Mount"));
    assert!(rendered.contains("# keep comment"));
    assert!(rendered.contains("unknown_key = 1"));

    for kind in [
        "appearance-workspace-colors",
        "appearance-special-workspace-colors",
    ] {
        let path = temp_config(
            &format!("ashell-colors-{kind}"),
            b"# keep comment\nlanguage = \"en-US\"\n",
        );
        for data in ["\"#111111\"", "{\"base\":\"#222222\",\"text\":\"#ffffff\"}"] {
            let added = run_item("ashell", kind, "add", &["--data", data], &path);
            assert!(added.status.success(), "{kind}: {}", stderr(&added));
        }
        let duplicate = run_item("ashell", kind, "add", &["--data", "\"#111111\""], &path);
        assert_eq!(duplicate.status.code(), Some(2), "{kind}");
        let duplicate_base = run_item(
            "ashell",
            kind,
            "add",
            &["--data", "{\"base\":\"#222222\"}"],
            &path,
        );
        assert_eq!(duplicate_base.status.code(), Some(2), "{kind}");
        let missing_base = run_item(
            "ashell",
            kind,
            "add",
            &["--data", "{\"text\":\"#ffffff\"}"],
            &path,
        );
        assert_eq!(missing_base.status.code(), Some(2), "{kind}");
        let updated = run_item(
            "ashell",
            kind,
            "update",
            &["--key", "#111111", "--data", "\"#333333\""],
            &path,
        );
        assert!(updated.status.success(), "{kind}: {}", stderr(&updated));
        let before_clear = fs::read(&path).expect("read colors before clear");
        let string_clear = run_item(
            "ashell",
            kind,
            "update",
            &["--key", "#333333", "--clear", "text"],
            &path,
        );
        assert_eq!(string_clear.status.code(), Some(2), "{kind}");
        assert!(
            stderr(&string_clear).contains("requires an object item"),
            "{kind}: {}",
            stderr(&string_clear)
        );
        assert_eq!(
            fs::read(&path).expect("read colors after failed clear"),
            before_clear,
            "{kind}"
        );
        let cleared = run_item(
            "ashell",
            kind,
            "update",
            &["--key", "#222222", "--clear", "text"],
            &path,
        );
        assert!(cleared.status.success(), "{kind}: {}", stderr(&cleared));
        assert!(
            !fs::read_to_string(&path)
                .expect("read cleared colors")
                .contains("text"),
            "{kind}"
        );
        let moved = run_item(
            "ashell",
            kind,
            "move",
            &["--key", "#333333", "--to", "1"],
            &path,
        );
        assert!(moved.status.success(), "{kind}: {}", stderr(&moved));
        let deleted = run_item("ashell", kind, "delete", &["--key", "#222222"], &path);
        assert!(deleted.status.success(), "{kind}: {}", stderr(&deleted));
        let missing = run_item("ashell", kind, "delete", &[], &path);
        assert_eq!(missing.status.code(), Some(2), "{kind}");
        let rendered = fs::read_to_string(&path).expect("read colors");
        assert!(rendered.contains("#333333"), "{kind}: {rendered}");
        assert!(!rendered.contains("#111111"), "{kind}: {rendered}");
        assert!(!rendered.contains("#222222"), "{kind}: {rendered}");
        assert!(!rendered.contains("text ="), "{kind}: {rendered}");
        assert!(rendered.contains("# keep comment"), "{kind}: {rendered}");
    }
}

#[test]
fn item_ashell_list_aliases_work() {
    let path = temp_config("ashell-list-aliases", b"[settings]\n");
    for (kind, data) in [
        ("disk-mounts", "\"/\""),
        ("workspace-names", "\"one\""),
        ("system-indicators", "\"Cpu\""),
        ("workspace-colors", "\"#111111\""),
    ] {
        let added = run_item("ashell", kind, "add", &["--data", data], &path);
        assert!(added.status.success(), "{kind}: {}", stderr(&added));
    }
    let rendered = fs::read_to_string(&path).expect("read alias config");
    assert!(rendered.contains("\"/\""));
    assert!(rendered.contains("\"one\""));
    assert!(rendered.contains("\"Cpu\""));
    assert!(rendered.contains("\"#111111\""));
}

#[test]
fn greetd_show_set_validate_and_apply() {
    let path = temp_config(
        "greetd",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n",
    );
    let show = run(&[
        "show",
        "greetd",
        "--json",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("default_session"));

    let set = run(&[
        "set",
        "greetd",
        "--path",
        "default_session.user",
        "--value",
        "\"nobody\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));

    let validate = run(&["validate", "greetd", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));

    let apply = run(&[
        "apply",
        "greetd",
        "--data",
        "{\"default_session\":{\"command\":\"foot\"}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    let rendered = fs::read_to_string(&path).expect("read greetd");
    assert!(rendered.contains("nobody"));
    assert!(rendered.contains("foot"));
}

#[test]
fn cli_creates_missing_and_empty_greetd_regreet_raffi_configs() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-create-configs")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);

    for (name, component, data, marker) in [
        (
            "greetd",
            "greetd",
            "{\"terminal\":{\"vt\":1},\"default_session\":{\"command\":\"agreety --cmd /bin/sh\"}}",
            "default_session",
        ),
        (
            "regreet",
            "regreet",
            "{\"skip_selection\":true}",
            "skip_selection = true",
        ),
        (
            "raffi",
            "raffi",
            "{\"general\":{\"theme\":\"dark\"}}",
            "theme: dark",
        ),
    ] {
        let missing = root.join(format!("{name}-missing/nested/config"));
        fs::create_dir_all(missing.parent().unwrap()).expect("create missing config parent");
        let created = run(&[
            "apply",
            component,
            "--data",
            data,
            "--config",
            missing.to_str().unwrap(),
        ]);
        assert!(
            created.status.success(),
            "{name} missing: {}",
            stderr(&created)
        );
        let rendered = fs::read_to_string(&missing).expect("read created config");
        assert!(rendered.contains(marker), "{name}: {rendered}");
        let validate = run(&["validate", component, "--config", missing.to_str().unwrap()]);
        assert!(
            validate.status.success(),
            "{name} validate: {}",
            stderr(&validate)
        );

        let empty = temp_config(&format!("{name}-empty"), b"");
        let repaired = run(&[
            "apply",
            component,
            "--data",
            data,
            "--config",
            empty.to_str().unwrap(),
        ]);
        assert!(
            repaired.status.success(),
            "{name} empty: {}",
            stderr(&repaired)
        );
        let rendered = fs::read_to_string(&empty).expect("read repaired config");
        assert!(rendered.contains(marker), "{name} empty: {rendered}");
        let validate = run(&["validate", component, "--config", empty.to_str().unwrap()]);
        assert!(
            validate.status.success(),
            "{name} empty validate: {}",
            stderr(&validate)
        );
    }

    let raffi_set = root.join("raffi-set/missing.yaml");
    let set = run(&[
        "set",
        "raffi",
        "--path",
        "general.theme",
        "--value",
        "\"dark\"",
        "--config",
        raffi_set.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));
    assert!(
        fs::read_to_string(&raffi_set)
            .expect("read set raffi")
            .contains("theme: dark")
    );
    let validate = run(&["validate", "raffi", "--config", raffi_set.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));

    let regreet_item = root.join("regreet-item/missing.toml");
    fs::create_dir_all(regreet_item.parent().unwrap()).expect("create regreet item parent");
    let add_env = run_item(
        "regreet",
        "env",
        "add",
        &["--key", "FOO", "--data", "{\"value\":\"bar\"}"],
        &regreet_item,
    );
    assert!(add_env.status.success(), "{}", stderr(&add_env));
    assert!(fs::read_to_string(&regreet_item).unwrap().contains("FOO"));

    let raffi_item = root.join("raffi-item/missing.yaml");
    let add_search = run_item(
        "raffi",
        "web-search",
        "add",
        &[
            "--data",
            "{\"name\":\"DDG\",\"keyword\":\"ddg\",\"url\":\"https://duckduckgo.com/?q={query}\"}",
        ],
        &raffi_item,
    );
    assert!(add_search.status.success(), "{}", stderr(&add_search));
    assert!(fs::read_to_string(&raffi_item).unwrap().contains("DDG"));

    let invalid_greetd = root.join("invalid-greetd/config.toml");
    fs::create_dir_all(invalid_greetd.parent().unwrap()).expect("create invalid greetd parent");
    let invalid = run(&[
        "apply",
        "greetd",
        "--data",
        "{\"default_session\":{\"command\":\"agreety\"}}",
        "--config",
        invalid_greetd.to_str().unwrap(),
    ]);
    assert!(!invalid.status.success());
    assert!(
        !invalid_greetd.exists(),
        "invalid greetd config was written"
    );

    let invalid_regreet = root.join("invalid-regreet/config.toml");
    fs::create_dir_all(invalid_regreet.parent().unwrap()).expect("create invalid regreet parent");
    let invalid = run(&[
        "apply",
        "regreet",
        "--data",
        "{}",
        "--config",
        invalid_regreet.to_str().unwrap(),
    ]);
    assert!(!invalid.status.success());
    assert!(
        !invalid_regreet.exists(),
        "empty ReGreet config was written"
    );
}

#[test]
fn greetd_and_regreet_apply_create_missing_parents_under_writable_home() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-missing-parent-home")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create writable home");

    let greetd = home.join("new/nested/greetd/config.toml");
    let output = run_with_home(
        &[
            "apply",
            "greetd",
            "--data",
            "{\"terminal\":{\"vt\":1},\"default_session\":{\"command\":\"agreety --cmd /bin/sh\"}}",
            "--config",
            greetd.to_str().unwrap(),
        ],
        &home,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(greetd.is_file(), "greetd config was not created");
    assert!(
        fs::read_to_string(&greetd)
            .expect("read greetd")
            .contains("agreety --cmd /bin/sh")
    );

    let regreet = home.join("new/nested/regreet/regreet.toml");
    let output = run_with_home(
        &[
            "apply",
            "regreet",
            "--data",
            "{\"skip_selection\":true}",
            "--config",
            regreet.to_str().unwrap(),
        ],
        &home,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(regreet.is_file(), "regreet config was not created");
    assert!(
        fs::read_to_string(&regreet)
            .expect("read regreet")
            .contains("skip_selection = true")
    );
}

#[test]
fn hidden_privileged_apply_helper_requires_a_valid_caller_uid() {
    let path = temp_config(
        "privileged-helper",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\n",
    );
    let args = [
        "privileged-apply",
        "--component",
        "greetd",
        "--target",
        path.to_str().unwrap(),
        "--original",
        path.to_str().unwrap(),
        "--proposed",
        path.to_str().unwrap(),
    ];
    let missing = dsctl_command()
        .args(args)
        .env_remove("PKEXEC_UID")
        .output()
        .expect("run dsctl");
    let invalid = dsctl_command()
        .args(args)
        .env("PKEXEC_UID", "not-a-uid")
        .output()
        .expect("run dsctl");
    #[cfg(unix)]
    let uid = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&path).expect("metadata").uid().to_string()
    };
    #[cfg(not(unix))]
    let uid = "0".to_owned();
    let outside = dsctl_command()
        .args(args)
        .env("PKEXEC_UID", uid)
        .output()
        .expect("run dsctl");

    if desktop_settings_core::privilege::is_privileged_root() {
        assert!(!missing.status.success());
        assert!(
            stderr(&missing).contains("PKEXEC_UID is missing"),
            "{}",
            stderr(&missing)
        );
        assert!(!invalid.status.success());
        assert!(
            stderr(&invalid).contains("PKEXEC_UID is invalid"),
            "{}",
            stderr(&invalid)
        );
        assert!(!outside.status.success());
        assert!(
            stderr(&outside).contains("refusing privileged write outside"),
            "{}",
            stderr(&outside)
        );
    } else {
        for (label, output) in [
            ("missing", &missing),
            ("invalid", &invalid),
            ("outside", &outside),
        ] {
            assert!(!output.status.success(), "{label}: {}", stderr(output));
            assert!(
                stderr(output).contains("real and effective uid 0"),
                "{label}: {}",
                stderr(output)
            );
            assert!(
                !stderr(output).contains("unrecognized subcommand"),
                "{label}: {}",
                stderr(output)
            );
        }
    }
}

#[test]
fn apps_set_show_and_reset_roles_and_types() {
    let home = prefs_home("apps-home");
    let apps = home.join(".local/share/applications");
    fs::create_dir_all(&apps).expect("create applications dir");
    fs::write(
        apps.join("firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox\nMimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;\n",
    )
    .expect("write firefox");
    fs::write(
        apps.join("zathura.desktop"),
        "[Desktop Entry]\nType=Application\nName=Zathura\nMimeType=application/pdf;\n",
    )
    .expect("write zathura");

    let list = run_with_home(&["apps", "list", "--search", "fire"], &home);
    assert!(list.status.success(), "{}", stderr(&list));
    assert!(stdout(&list).contains("firefox.desktop"));

    let set = run_with_home(
        &[
            "apps",
            "set",
            "--role",
            "browser",
            "--desktop",
            "firefox.desktop",
        ],
        &home,
    );
    assert!(set.status.success(), "{}", stderr(&set));
    let path = home.join("mimeapps.list");
    let rendered = fs::read_to_string(&path).expect("read mimeapps");
    assert!(rendered.contains("text/html=firefox.desktop"));
    assert!(rendered.contains("x-scheme-handler/https=firefox.desktop"));

    let show = run_with_home(&["apps", "show", "--role", "browser"], &home);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("text/html=firefox.desktop"));

    let advanced = run_with_home(
        &[
            "apps",
            "set",
            "--type",
            "application/pdf",
            "--desktop",
            "zathura.desktop",
        ],
        &home,
    );
    assert!(advanced.status.success(), "{}", stderr(&advanced));

    let reset = run_with_home(&["apps", "reset", "--role", "browser"], &home);
    assert!(reset.status.success(), "{}", stderr(&reset));
    let rendered = fs::read_to_string(&path).expect("read mimeapps");
    assert!(!rendered.contains("text/html"));
    assert!(rendered.contains("application/pdf=zathura.desktop"));

    let missing = run_with_home(
        &[
            "apps",
            "set",
            "--type",
            "application/pdf",
            "--desktop",
            "missing.desktop",
        ],
        &home,
    );
    assert!(!missing.status.success());
}

#[cfg(unix)]
#[test]
fn apps_cli_discovers_and_sets_symlinked_flatpak_desktop_entries() {
    use std::os::unix::fs::symlink;

    let home = prefs_home("apps-flatpak-symlink");
    let export_root = home.join("flatpak/exports/share");
    let export_apps = export_root.join("applications");
    fs::create_dir_all(&export_apps).expect("create flatpak export applications");
    let target = home.join(
        "flatpak/app/net.example.Browser/current/active/export/share/applications/net.example.Browser.desktop",
    );
    fs::create_dir_all(target.parent().expect("target parent")).expect("create flatpak app dir");
    fs::write(
        &target,
        "[Desktop Entry]\nType=Application\nName=Example Browser\nMimeType=text/html;x-scheme-handler/http;\n",
    )
    .expect("write flatpak desktop entry");
    symlink(&target, export_apps.join("net.example.Browser.desktop"))
        .expect("symlink flatpak desktop entry");

    let run_cli = |args: &[&str]| {
        dsctl_command()
            .args(args)
            .env("PATH", fake_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("XDG_DATA_DIRS", &export_root)
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl apps")
    };
    let list = run_cli(&["apps", "list", "--search", "example"]);
    assert!(list.status.success(), "{}", stderr(&list));
    assert!(
        stdout(&list).contains("net.example.Browser.desktop"),
        "{}",
        stdout(&list)
    );
    let set = run_cli(&[
        "apps",
        "set",
        "--role",
        "browser",
        "--desktop",
        "net.example.Browser.desktop",
    ]);
    assert!(set.status.success(), "{}", stderr(&set));
    let mimeapps = fs::read_to_string(home.join("mimeapps.list")).expect("read mimeapps");
    assert!(
        mimeapps.contains("text/html=net.example.Browser.desktop"),
        "{mimeapps}"
    );
}

#[test]
fn apps_show_falls_back_to_system_associations() {
    let home = prefs_home("apps-system-home");
    let system = prefs_home("apps-system-dir");
    fs::write(
        system.join("mimeapps.list"),
        "[Default Applications]\ntext/html=system.desktop\n",
    )
    .expect("write system mimeapps");
    std::fs::create_dir_all(&home).expect("create home");

    let output = dsctl_command()
        .args(["apps", "show", "--role", "browser"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("XDG_CONFIG_DIRS", &system)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("text/html=system.desktop"));
}

fn awww_only_bin(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-session-bin")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create awww-only bin");
    let target = dir.join("awww");
    fs::copy(fake_bin().join("awww"), &target).expect("copy fake awww");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).expect("chmod fake awww");
    }
    dir
}

fn awww_session_home(name: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-session-home")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).expect("create awww-session home");
    home
}

fn awww_session_image(name: &str) -> (PathBuf, PathBuf) {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-session-images")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create awww-session image dir");
    let image = directory.join("wall.png");
    fs::write(&image, b"png").expect("write awww-session image");
    let log = directory.join("awww.log");
    (image, log)
}

#[test]
fn awww_session_sets_wallpaper_logs_marker_and_keeps_niri_config() {
    let home = awww_session_home("set");
    let (image, log) = awww_session_image("set");
    let bin = awww_only_bin("set");
    let niri = home.join(".config/niri/config.kdl");
    fs::create_dir_all(niri.parent().unwrap()).expect("create niri dir");
    fs::write(&niri, "spawn-at-startup \"awww\" \"img\" \"/keep.jpg\"\n")
        .expect("write niri sentinel");

    let output = dsctl_command()
        .args(["awww-session", "--image", image.to_str().unwrap()])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl awww-session");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("wallpaper set"),
        "{}",
        stdout(&output)
    );

    let canonical = fs::canonicalize(&image).expect("canonical image");
    let logged = fs::read_to_string(&log).expect("read awww log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec!["img", "--resize", "crop", "--", canonical.to_str().unwrap()]
    );
    let marker = home.join(".config/wayle/.wallpaper-seeded");
    assert!(marker.is_file(), "seed guard marker missing");
    assert_eq!(fs::read(&marker).expect("read marker"), b"");
    assert_eq!(
        fs::read_to_string(&niri).expect("read niri sentinel"),
        "spawn-at-startup \"awww\" \"img\" \"/keep.jpg\"\n"
    );

    let json_home = awww_session_home("json");
    let (json_image, json_log) = awww_session_image("json");
    let json = dsctl_command()
        .args([
            "awww-session",
            "--image",
            json_image.to_str().unwrap(),
            "--json",
        ])
        .env("PATH", &bin)
        .env("HOME", &json_home)
        .env("XDG_CONFIG_HOME", &json_home)
        .env("AWWW_LOG", &json_log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl awww-session --json");
    assert!(json.status.success(), "{}", stderr(&json));
    let value: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("parse awww-session JSON");
    let canonical = fs::canonicalize(&json_image).expect("canonical json image");
    assert_eq!(value["image"], canonical.display().to_string());
    assert_eq!(
        value["marker"],
        json_home
            .join(".config/wayle/.wallpaper-seeded")
            .display()
            .to_string()
    );
    assert_eq!(value["resize"], "crop");
    assert!(json_log.is_file(), "json run must invoke awww");
}

#[cfg(unix)]
#[test]
fn awww_session_surfaces_marker_failure_and_rejects_degenerate_home() {
    use std::os::unix::fs::symlink;

    let home = awww_session_home("marker-symlink");
    let (image, log) = awww_session_image("marker-symlink");
    let bin = awww_only_bin("marker-symlink");
    fs::create_dir_all(home.join(".config")).expect("create config dir");
    let outside = home.join("outside");
    fs::create_dir_all(&outside).expect("create outside dir");
    symlink(&outside, home.join(".config/wayle")).expect("create wayle symlink");
    let output = dsctl_command()
        .args(["awww-session", "--image", image.to_str().unwrap()])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl awww-session");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("marker could not be created"),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("symlinked"), "{}", stderr(&output));
    assert!(log.is_file(), "wallpaper command should have run");
    assert!(
        !outside.join(".wallpaper-seeded").exists(),
        "marker escaped home"
    );

    let degenerate = awww_session_home("degenerate-home");
    let (image2, log2) = awww_session_image("degenerate-home");
    let output = dsctl_command()
        .args(["awww-session", "--image", image2.to_str().unwrap()])
        .env("PATH", &bin)
        .env("HOME", "/./")
        .env("XDG_CONFIG_HOME", &degenerate)
        .env("AWWW_LOG", &log2)
        .output()
        .expect("run dsctl awww-session degenerate home");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("non-normal") || stderr(&output).contains("home"),
        "{}",
        stderr(&output)
    );
    assert!(!log2.exists(), "awww must not run with an invalid HOME");
}

#[test]
fn awww_session_rejects_missing_invalid_and_runtime_error() {
    let home = awww_session_home("errors");
    let bin = awww_only_bin("errors");
    let base = |args: &[&str]| {
        let mut command = dsctl_command();
        command
            .args(args)
            .env("PATH", &bin)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US");
        command
    };

    let missing_arg = base(&["awww-session"]).output().expect("run without image");
    assert_eq!(
        missing_arg.status.code(),
        Some(2),
        "{}",
        stderr(&missing_arg)
    );

    let missing = base(&["awww-session", "--image", "does-not-exist.png"])
        .output()
        .expect("run missing image");
    assert_eq!(missing.status.code(), Some(2), "{}", stderr(&missing));
    assert!(
        stderr(&missing).contains("cannot resolve image"),
        "{}",
        stderr(&missing)
    );
    let marker = home.join(".config/wayle/.wallpaper-seeded");
    assert!(!marker.exists(), "marker must not be created on failure");

    let (image, log) = awww_session_image("errors");
    let folder = image.parent().unwrap().join("folder");
    fs::create_dir_all(&folder).expect("create folder");
    let directory = base(&["awww-session", "--image", folder.to_str().unwrap()])
        .output()
        .expect("run directory image");
    assert_eq!(directory.status.code(), Some(2), "{}", stderr(&directory));
    assert!(
        stderr(&directory).contains("not a regular file"),
        "{}",
        stderr(&directory)
    );
    assert!(!log.exists());

    let failed = base(&["awww-session", "--image", image.to_str().unwrap()])
        .env("AWWW_LOG", &log)
        .env("AWWW_FAIL", "1")
        .output()
        .expect("run failing awww");
    assert_eq!(failed.status.code(), Some(2), "{}", stderr(&failed));
    assert!(
        stderr(&failed).contains("fake awww runtime failure"),
        "{}",
        stderr(&failed)
    );
    assert!(log.is_file(), "runtime failure still invoked fake awww");
    assert!(
        !marker.exists(),
        "marker must not be created after awww error"
    );

    let empty_bin = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-session-empty-bin")
        .join(format!("missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&empty_bin);
    fs::create_dir_all(&empty_bin).expect("create empty bin");
    let absent = dsctl_command()
        .args(["awww-session", "--image", image.to_str().unwrap()])
        .env("PATH", &empty_bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run without awww");
    assert_eq!(absent.status.code(), Some(2), "{}", stderr(&absent));
    assert!(
        stderr(&absent).contains("awww not found on PATH"),
        "{}",
        stderr(&absent)
    );
    assert!(!marker.exists());
}

#[test]
fn legacy_awww_refuses_without_opt_in() {
    let niri = temp_config(
        "awww-legacy-refusal",
        b"spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let (image, log) = awww_session_image("legacy-refusal");
    let home = awww_session_home("legacy-refusal");
    for args in [
        vec![
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ],
        vec!["awww", "--remove", "--config", niri.to_str().unwrap()],
    ] {
        let output = dsctl_command()
            .args(&args)
            .env("PATH", fake_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env("AWWW_LOG", &log)
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run legacy awww");
        assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
        let message = stderr(&output);
        assert!(message.contains("legacy_awww"), "{message}");
        assert!(message.contains("disabled"), "{message}");
        assert!(
            message.contains(&isolated_settings_file().display().to_string()),
            "{message}"
        );
    }
    assert_eq!(
        fs::read_to_string(&niri).expect("read niri"),
        "spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n"
    );
    assert!(!log.exists(), "legacy awww must not run while disabled");
}

#[test]
fn awww_session_help_lists_image_and_json() {
    let help = run(&["awww-session", "--help"]);
    assert!(help.status.success(), "{}", stderr(&help));
    let text = stdout(&help);
    assert!(text.contains("--image"), "{text}");
    assert!(text.contains("--json"), "{text}");
    assert!(text.contains("--resize"), "{text}");
    for mode in ["no", "crop", "fit", "stretch"] {
        assert!(text.contains(mode), "missing resize mode {mode}: {text}");
    }
    let legacy = run(&["awww", "--help"]);
    assert!(legacy.status.success(), "{}", stderr(&legacy));
    assert!(stdout(&legacy).contains("legacy_awww"));
    assert!(stdout(&legacy).contains("--resize"));
    let prefs = run(&["preferences", "--help"]);
    assert!(prefs.status.success(), "{}", stderr(&prefs));
    assert!(stdout(&prefs).contains("--awww-resize"));
}

#[test]
fn awww_set_changes_the_wallpaper_and_startup_entry() {
    let niri = temp_config(
        "awww-niri",
        b"spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let image_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("awww-image");
    fs::create_dir_all(&image_dir).expect("create image dir");
    let image = image_dir.join("wall.png");
    fs::write(&image, b"png").expect("write image");
    let log = image_dir.join("awww.log");
    let _ = fs::remove_file(&log);
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");

    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert!(output.status.success(), "{}", stderr(&output));

    let canonical = fs::canonicalize(&image).expect("canonical image");
    let rendered = fs::read_to_string(&niri).expect("read niri");
    assert!(rendered.contains(canonical.to_str().unwrap()), "{rendered}");
    assert!(rendered.contains("--resize"), "{rendered}");
    assert!(rendered.contains("crop"), "{rendered}");
    let logged = fs::read_to_string(&log).expect("read awww log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec!["img", "--resize", "crop", "--", canonical.to_str().unwrap()]
    );

    let removed = run_legacy(&["awww", "--remove", "--config", niri.to_str().unwrap()]);
    assert!(removed.status.success(), "{}", stderr(&removed));
    let rendered = fs::read_to_string(&niri).expect("read niri");
    assert!(!rendered.contains("awww"), "{rendered}");
}

#[test]
fn awww_canonicalizes_a_leading_hyphen_filename() {
    let niri = temp_config(
        "awww-dash-niri",
        b"spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let image_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-dash")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&image_dir);
    fs::create_dir_all(&image_dir).expect("create image dir");
    fs::write(image_dir.join("-wall.png"), b"png").expect("write image");
    let log = image_dir.join("awww.log");
    std::fs::create_dir_all(image_dir.join("home")).expect("create home");

    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .current_dir(&image_dir)
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image=-wall.png",
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", image_dir.join("home"))
        .env("XDG_CONFIG_HOME", image_dir.join("home"))
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert!(output.status.success(), "{}", stderr(&output));

    let canonical = fs::canonicalize(image_dir.join("-wall.png")).expect("canonical");
    let rendered = fs::read_to_string(&niri).expect("read niri");
    assert!(rendered.contains(canonical.to_str().unwrap()), "{rendered}");
    let logged = fs::read_to_string(&log).expect("read awww log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec!["img", "--resize", "crop", "--", canonical.to_str().unwrap()]
    );
}

#[test]
fn awww_rejects_a_non_regular_image() {
    let niri = temp_config("awww-directory", b"layout {\n}\n");
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-folder")
        .join(std::process::id().to_string());
    fs::create_dir_all(&folder).expect("create folder");

    let output = run_legacy(&[
        "awww",
        "--image",
        folder.to_str().unwrap(),
        "--config",
        niri.to_str().unwrap(),
    ]);

    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not a regular file"),
        "{}",
        stderr(&output)
    );
}

fn awww_image(name: &str) -> (PathBuf, PathBuf) {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-images")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create awww image dir");
    let image = directory.join("wall.png");
    fs::write(&image, b"png").expect("write awww image");
    let log = directory.join("awww.log");
    (image, log)
}

#[test]
fn awww_updates_runtime_when_image_is_already_in_niri_config() {
    let (image, log) = awww_image("recorded");
    let canonical = fs::canonicalize(&image).expect("canonical image");
    let source = format!(
        "spawn-at-startup \"awww\" \"img\" \"--resize\" \"crop\" \"{}\"\n",
        canonical.display()
    );
    let niri = temp_config("awww-recorded", source.as_bytes());
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        fs::read_to_string(&niri).unwrap(),
        source,
        "unchanged config must not be rewritten"
    );
    let logged = fs::read_to_string(&log).expect("runtime awww invocation");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec!["img", "--resize", "crop", "--", canonical.to_str().unwrap()]
    );
}

#[test]
fn awww_runtime_failure_reports_saved_configuration() {
    let (image, log) = awww_image("runtime-fail");
    let niri = temp_config("awww-runtime-fail", b"layout {\n}\n");
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env("AWWW_FAIL", "1")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    let message = stderr(&output);
    assert!(message.contains("config saved"), "{message}");
    assert!(message.contains("could not be updated"), "{message}");
    let canonical = fs::canonicalize(&image).expect("canonical image");
    let rendered = fs::read_to_string(&niri).expect("read persisted niri config");
    assert!(rendered.contains(canonical.to_str().unwrap()), "{rendered}");
    assert!(log.exists(), "runtime update was attempted");
}

#[test]
fn awww_validation_failure_aborts_before_runtime() {
    let (image, log) = awww_image("validation-fail");
    let source = b"draw-behind-window\nspawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n";
    let niri = temp_config("awww-validation-fail", source);
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(fs::read(&niri).unwrap(), source);
    assert!(
        !log.exists(),
        "runtime must not run after validation failure"
    );
}

#[cfg(unix)]
#[test]
fn awww_external_change_aborts_before_runtime() {
    use std::os::unix::fs::PermissionsExt;

    let (image, log) = awww_image("external-change");
    let niri = temp_config(
        "awww-external-change",
        b"spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let bin = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("awww-external-bin")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&bin);
    fs::create_dir_all(&bin).expect("create custom bin");
    let script = bin.join("niri");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nif [ \"${{1:-}}\" = \"--version\" ]; then echo 'niri 25.11.0'; exit 0; fi\n[ \"$1\" = \"validate\" ] || exit 2\n[ \"$2\" = \"-c\" ] || exit 2\nprintf 'layout {{\\n    gaps 9\\n}}\\n' > '{}'\nexit 0\n",
            niri.display()
        ),
    )
    .expect("write fake niri");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod fake niri");
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    let path = format!("{}:{}", bin.display(), fake_bin().display());
    let output = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("changed on disk"),
        "{}",
        stderr(&output)
    );
    let rendered = fs::read_to_string(&niri).expect("read externally changed config");
    assert_eq!(rendered, "layout {\n    gaps 9\n}\n");
    assert!(!log.exists(), "runtime must not run after external change");
}

#[test]
fn awww_malformed_startup_entry_keeps_img_and_appends_path() {
    let (image, _log) = awww_image("malformed-entry");
    let niri = temp_config("awww-malformed", b"spawn-at-startup \"awww\" \"img\"\n");
    let output = run_legacy(&[
        "awww",
        "--image",
        image.to_str().unwrap(),
        "--config",
        niri.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let canonical = fs::canonicalize(&image).expect("canonical image");
    let rendered = fs::read_to_string(&niri).expect("read repaired niri config");
    let config = desktop_settings_model::niri::NiriConfig::parse(rendered).expect("parse niri");
    assert_eq!(
        config.values().spawn_at_startup[0].command,
        vec![
            "awww".to_owned(),
            "img".to_owned(),
            "--resize".to_owned(),
            "crop".to_owned(),
            canonical.to_string_lossy().into_owned()
        ]
    );
}

#[test]
fn raffi_show_set_validate_and_apply() {
    let path = temp_config("raffi", b"version: 1\n\ngeneral:\n  font_size: 20\n");

    let show = run(&[
        "show",
        "raffi",
        "--json",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("general"));

    let set = run(&[
        "set",
        "raffi",
        "--path",
        "general.font_size",
        "--value",
        "24",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));

    let validate = run(&["validate", "raffi", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));

    let apply = run(&[
        "apply",
        "raffi",
        "--data",
        "{\"general\":{\"show_preview\":false,\"theme\":\"light\"}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    let rendered = fs::read_to_string(&path).expect("read Raffi");
    assert!(rendered.contains("font_size: 24"));
    assert!(rendered.contains("show_preview: false"));
    assert!(rendered.contains("theme: light"));
}

#[test]
fn stasis_show_set_validate_and_apply() {
    let path = temp_config("stasis", b"default:\n  monitor_games true\n");

    let show = run(&[
        "show",
        "stasis",
        "--json",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("monitor_games"));

    let set = run(&[
        "set",
        "stasis",
        "--path",
        "default.debounce_seconds",
        "--value",
        "10",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));

    let validate = run(&["validate", "stasis", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));

    let apply = run(&[
        "apply",
        "stasis",
        "--data",
        "{\"default\":{\"monitor_games\":false}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    let rendered = fs::read_to_string(&path).expect("read Stasis");
    assert!(rendered.contains("debounce_seconds 10"));
    assert!(rendered.contains("monitor_games false"));
}

#[test]
fn stasis_list_items_cover_every_knob() {
    let path = temp_config(
        "stasis-lists",
        b"default:\n  # keep comment\n  monitor_games true\n  inhibit_apps [\n    \"seed\"\n  ]\n\n  mystery:\n    alpha 1\n  end\nend\n",
    );

    for data in ["\"mpv\"", "\"vlc\""] {
        let add = run_item("stasis", "inhibit-apps", "add", &["--data", data], &path);
        assert!(add.status.success(), "{}", stderr(&add));
    }
    let update = run_item(
        "stasis",
        "inhibit-apps",
        "update",
        &["--key", "vlc", "--data", "\"spotify\""],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let moved = run_item(
        "stasis",
        "inhibit-apps",
        "move",
        &["--key", "spotify", "--to", "0"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let deleted = run_item("stasis", "inhibit-apps", "delete", &["--key", "mpv"], &path);
    assert!(deleted.status.success(), "{}", stderr(&deleted));
    let deleted_seed = run_item(
        "stasis",
        "inhibit-apps",
        "delete",
        &["--key", "seed"],
        &path,
    );
    assert!(deleted_seed.status.success(), "{}", stderr(&deleted_seed));

    for (kind, item) in [
        ("game-blacklist", "\"chess\""),
        ("extra-games", "\"osu\""),
        ("media-blacklist", "\"vlc\""),
        ("suspend-inhibit-apps", "\"handbrake\""),
        ("suspend-inhibit-media", "\"spotify\""),
    ] {
        let add = run_item("stasis", kind, "add", &["--data", item], &path);
        assert!(add.status.success(), "{}: {}", kind, stderr(&add));
        let delete = run_item(
            "stasis",
            kind,
            "delete",
            &["--key", item.trim_matches('"')],
            &path,
        );
        assert!(delete.status.success(), "{}: {}", kind, stderr(&delete));
    }
    let add_regex = run_item(
        "stasis",
        "game-blacklist",
        "add",
        &["--data", "\"r\\\"steam.*\\\"\""],
        &path,
    );
    assert!(add_regex.status.success(), "{}", stderr(&add_regex));

    let rendered = fs::read_to_string(&path).expect("read Stasis lists");
    assert!(rendered.contains("# keep comment"));
    assert!(rendered.contains("mystery:"));
    assert!(rendered.contains("inhibit_apps ["));
    assert!(rendered.contains("\"spotify\""));
    assert!(!rendered.contains("\"vlc\""));
    assert!(rendered.contains("r\"steam.*\""));
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered).expect("parse");
    let defaults = &config.values().default;
    assert_eq!(
        defaults.inhibit_apps.as_ref().unwrap(),
        &[desktop_settings_model::stasis::StasisPattern::Literal(
            "spotify".to_owned()
        )]
    );
    assert_eq!(
        defaults.game_blacklist.as_ref().unwrap(),
        &[desktop_settings_model::stasis::StasisPattern::Regex(
            "steam.*".to_owned()
        )]
    );
    assert_eq!(defaults.extra_games.as_deref(), Some(&[][..]));
    assert_eq!(defaults.media_blacklist.as_deref(), Some(&[][..]));
    assert_eq!(defaults.suspend_inhibit_apps.as_deref(), Some(&[][..]));
    assert_eq!(defaults.suspend_inhibit_media.as_deref(), Some(&[][..]));
}

#[test]
fn stasis_action_blocks_and_chassis_items() {
    let path = temp_config(
        "stasis-actions",
        b"default:\n  # keep comment\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"notify-send hi\"\n  end\n\n  unknown:\n    x 1\n  end\nend\n",
    );
    let add = run_item(
        "stasis",
        "action-blocks",
        "add",
        &[
            "--data",
            "{\"name\":\"early_dpms\",\"timeout\":120,\"command\":\"hyprctl dispatch dpms off\",\"resume_command\":\"hyprctl dispatch dpms on\"}",
        ],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let update = run_item(
        "stasis",
        "action-blocks",
        "update",
        &[
            "--key",
            "startup",
            "--data",
            "{\"notification\":\"Started\",\"notify_seconds_before\":5}",
        ],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let add_ac = run_item(
        "stasis",
        "ac-action-blocks",
        "add",
        &[
            "--data",
            "{\"name\":\"suspend\",\"timeout\":300,\"command\":\"systemctl suspend\"}",
        ],
        &path,
    );
    assert!(add_ac.status.success(), "{}", stderr(&add_ac));
    let add_battery = run_item(
        "stasis",
        "battery-action-blocks",
        "add",
        &[
            "--data",
            "{\"name\":\"dpms\",\"timeout\":30,\"command\":\"dpms off\"}",
        ],
        &path,
    );
    assert!(add_battery.status.success(), "{}", stderr(&add_battery));
    let update_battery = run_item(
        "stasis",
        "battery-action-blocks",
        "update",
        &[
            "--key",
            "dpms",
            "--data",
            "{\"resume_command\":\"dpms on\"}",
        ],
        &path,
    );
    assert!(
        update_battery.status.success(),
        "{}",
        stderr(&update_battery)
    );
    let delete = run_item(
        "stasis",
        "action-blocks",
        "delete",
        &["--key", "early_dpms"],
        &path,
    );
    assert!(delete.status.success(), "{}", stderr(&delete));
    let move_error = run_item(
        "stasis",
        "action-blocks",
        "move",
        &["--key", "startup", "--to", "0"],
        &path,
    );
    assert_eq!(move_error.status.code(), Some(2));

    let rendered = fs::read_to_string(&path).expect("read Stasis actions");
    assert!(rendered.contains("# keep comment"));
    assert!(rendered.contains("unknown:"));
    assert!(!rendered.contains("early_dpms"));
    assert!(rendered.contains("notification \"Started\""));
    assert!(rendered.contains("notify_seconds_before 5"));
    assert!(rendered.contains("ac:"));
    assert!(rendered.contains("battery:"));
    assert!(rendered.contains("resume_command \"dpms on\""));
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered).expect("parse");
    let defaults = &config.values().default;
    assert_eq!(defaults.actions.len(), 1);
    assert_eq!(defaults.actions[0].name, "startup");
    assert_eq!(defaults.ac.as_ref().unwrap()[0].name, "suspend");
    assert_eq!(defaults.battery.as_ref().unwrap()[0].name, "dpms");
    assert_eq!(
        defaults.battery.as_ref().unwrap()[0]
            .resume_command
            .as_deref(),
        Some("dpms on")
    );
}

#[test]
fn stasis_profiles_and_set_paths() {
    let path = temp_config(
        "stasis-profiles",
        b"default:\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\nend\n",
    );
    let add = run_item(
        "stasis",
        "profiles",
        "add",
        &[
            "--key",
            "gaming",
            "--data",
            "{\"mode\":\"overlay\",\"monitor_games\":true,\"game_blacklist\":[\"steam\"]}",
        ],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let update = run_item(
        "stasis",
        "profiles",
        "update",
        &["--key", "gaming", "--data", "{\"debounce_seconds\":10}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let set_list = run(&[
        "set",
        "stasis",
        "--path",
        "default.inhibit_apps",
        "--value",
        "[\"mpv\",\"r\\\"firefox.*\\\"\"]",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set_list.status.success(), "{}", stderr(&set_list));
    let set_action = run(&[
        "set",
        "stasis",
        "--path",
        "default.startup.timeout",
        "--value",
        "15",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set_action.status.success(), "{}", stderr(&set_action));
    let set_profile = run(&[
        "set",
        "stasis",
        "--path",
        "profiles.gaming.mode",
        "--value",
        "\"fresh\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set_profile.status.success(), "{}", stderr(&set_profile));
    let invalid = run(&[
        "set",
        "stasis",
        "--path",
        "profiles.gaming.mode",
        "--value",
        "\"sometimes\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(invalid.status.code(), Some(2));

    let rendered = fs::read_to_string(&path).expect("read Stasis profiles");
    assert!(rendered.contains("gaming:"));
    assert!(rendered.contains("mode \"fresh\""));
    assert!(rendered.contains("debounce_seconds 10"));
    assert!(rendered.contains("game_blacklist [ \"steam\" ]"));
    assert!(rendered.contains("inhibit_apps ["));
    assert!(rendered.contains("r\"firefox.*\""));
    assert!(rendered.contains("timeout 15"));
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered).expect("parse");
    assert_eq!(
        config
            .values()
            .profiles
            .get("gaming")
            .unwrap()
            .mode
            .as_deref(),
        Some("fresh")
    );
    assert_eq!(
        config.values().default.inhibit_apps.as_ref().unwrap().len(),
        2
    );

    let delete = run_item("stasis", "profiles", "delete", &["--key", "gaming"], &path);
    assert!(delete.status.success(), "{}", stderr(&delete));
    let rendered = fs::read_to_string(&path).expect("read after delete");
    assert!(!rendered.contains("gaming:"));
}

#[test]
fn veila_show_set_validate_and_apply() {
    let path = temp_config(
        "veila",
        b"theme = \"normandy\"\n\n[idle]\nenabled = false\n",
    );
    let show = run(&[
        "show",
        "veila",
        "--json",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("idle"));

    let set = run(&[
        "set",
        "veila",
        "--path",
        "idle.enabled",
        "--value",
        "true",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));

    let validate = run(&["validate", "veila", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));

    let apply = run(&[
        "apply",
        "veila",
        "--data",
        "{\"theme\":\"catppuccin\",\"idle\":{\"lock_after_seconds\":600}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    let rendered = fs::read_to_string(&path).expect("read Veila");
    assert!(rendered.contains("theme = \"catppuccin\""));
    assert!(rendered.contains("enabled = true"));
    assert!(rendered.contains("lock_after_seconds = 600"));
}

#[test]
fn veila_set_visuals_and_layered_paths_validate() {
    let path = temp_config(
        "veila-set-groups",
        b"[background]\nmode = \"layered\"\n\n[now_playing]\ninclude_players = [\"spotify\"]\n",
    );
    for (key, value) in [
        ("background.layered.base.mode", "\"radial\""),
        ("background.layered.base.color", "\"#101010\""),
        ("background.layered.base.radial.radius", "70"),
        ("visuals.input.placeholder", "\"Pass\""),
        ("visuals.input.font_size", "16"),
        ("visuals.input.halign", "\"center\""),
        ("visuals.clock.format", "\"12h\""),
        ("visuals.clock.meridiem_x", "4"),
        ("visuals.weather.icon.opacity", "70"),
        ("visuals.power.suspend.enabled", "true"),
        ("visuals.now_playing.enabled", "true"),
        ("visuals.outputs.ui_mode", "\"single\""),
        ("visuals.palette.foreground", "\"#ffffff\""),
        ("now_playing.exclude_players", "[\"mpv\"]"),
    ] {
        let output = run(&[
            "set",
            "veila",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{key}: {}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).expect("read Veila");
    for marker in [
        "base",
        "mode = \"radial\"",
        "placeholder = \"Pass\"",
        "format = \"12h\"",
        "ui_mode = \"single\"",
        "exclude_players",
    ] {
        assert!(rendered.contains(marker), "{marker}: {rendered}");
    }
    let invalid = run(&[
        "set",
        "veila",
        "--path",
        "visuals.grid.major_every",
        "--value",
        "\"many\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(invalid.status.code(), Some(2));
    let validate = run(&["validate", "veila", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));
}

#[test]
fn veila_background_outputs_and_slideshow_files_items() {
    let path = temp_config(
        "veila-background-items",
        b"[background]\nmode = \"file\"\npath = \"/old.png\"\n",
    );
    for data in [
        "{\"name\":\"eDP-1\",\"path\":\"/one.png\"}",
        "{\"name\":\"HDMI-A-1\",\"path\":\"/two.png\"}",
    ] {
        let output = run_item(
            "veila",
            "background-outputs",
            "add",
            &["--data", data],
            &path,
        );
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let update = run_item(
        "veila",
        "background-outputs",
        "update",
        &["--key", "eDP-1", "--data", "{\"path\":\"/changed.png\"}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let moved = run_item(
        "veila",
        "background-outputs",
        "move",
        &["--key", "eDP-1", "--to", "1"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let deleted = run_item(
        "veila",
        "background-outputs",
        "delete",
        &["--key", "HDMI-A-1"],
        &path,
    );
    assert!(deleted.status.success(), "{}", stderr(&deleted));
    let rendered = fs::read_to_string(&path).expect("read outputs");
    assert!(rendered.contains("eDP-1"));
    assert!(rendered.contains("/changed.png"));
    assert!(!rendered.contains("HDMI-A-1"));

    let add_file = run_item(
        "veila",
        "slideshow-files",
        "add",
        &["--data", "\"/a.png\""],
        &path,
    );
    assert!(add_file.status.success(), "{}", stderr(&add_file));
    let add_file = run_item(
        "veila",
        "slideshow-files",
        "add",
        &["--data", "\"/b.png\""],
        &path,
    );
    assert!(add_file.status.success(), "{}", stderr(&add_file));
    let update_file = run_item(
        "veila",
        "slideshow-files",
        "update",
        &["--index", "0", "--data", "\"/c.png\""],
        &path,
    );
    assert!(update_file.status.success(), "{}", stderr(&update_file));
    let move_file = run_item(
        "veila",
        "slideshow-files",
        "move",
        &["--index", "0", "--to", "1"],
        &path,
    );
    assert!(move_file.status.success(), "{}", stderr(&move_file));
    let delete_file = run_item(
        "veila",
        "slideshow-files",
        "delete",
        &["--key", "/b.png"],
        &path,
    );
    assert!(delete_file.status.success(), "{}", stderr(&delete_file));
    let rendered = fs::read_to_string(&path).expect("read slideshow");
    assert!(rendered.contains("/c.png"));
    assert!(!rendered.contains("/b.png"));
}

#[test]
fn veila_layered_blobs_items() {
    let path = temp_config("veila-blob-items", b"[background]\nmode = \"layered\"\n");
    for data in [
        "{\"color\":\"#ff0000\",\"opacity\":30,\"x\":10,\"y\":20,\"size\":40}",
        "{\"color\":\"#00ff00\",\"opacity\":50,\"x\":60,\"y\":70,\"size\":80}",
    ] {
        let output = run_item("veila", "layered-blobs", "add", &["--data", data], &path);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let update = run_item(
        "veila",
        "layered-blobs",
        "update",
        &["--index", "0", "--data", "{\"opacity\":90}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let moved = run_item(
        "veila",
        "layered-blobs",
        "move",
        &["--index", "0", "--to", "1"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let deleted = run_item("veila", "layered-blobs", "delete", &["--index", "0"], &path);
    assert!(deleted.status.success(), "{}", stderr(&deleted));
    let rendered = fs::read_to_string(&path).expect("read blobs");
    assert!(rendered.contains("[[background.layered.blobs]]"));
    assert!(rendered.contains("opacity = 90"));
    assert!(!rendered.contains("#00ff00"));
}

#[test]
fn veila_now_playing_and_visuals_list_items() {
    let path = temp_config("veila-list-items", b"[now_playing]\ninclude_players = []\n");
    let add = run_item(
        "veila",
        "now-playing-include",
        "add",
        &["--data", "\"spotify\""],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let add = run_item(
        "veila",
        "now-playing-include",
        "add",
        &["--data", "\"vlc\""],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let update = run_item(
        "veila",
        "now-playing-include",
        "update",
        &["--key", "vlc", "--data", "\"mpv\""],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let delete = run_item(
        "veila",
        "now-playing-include",
        "delete",
        &["--key", "spotify"],
        &path,
    );
    assert!(delete.status.success(), "{}", stderr(&delete));
    let add = run_item(
        "veila",
        "now-playing-exclude",
        "add",
        &["--data", "\"firefox\""],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));

    let add_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "add",
        &[
            "--data",
            "{\"name\":\"card\",\"enabled\":true,\"show_when\":\"weather\"}",
        ],
        &path,
    );
    assert!(add_backdrop.status.success(), "{}", stderr(&add_backdrop));
    let add_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "add",
        &["--data", "{\"name\":\"second\",\"mode\":\"solid\"}"],
        &path,
    );
    assert!(add_backdrop.status.success(), "{}", stderr(&add_backdrop));
    let update_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "update",
        &["--key", "card", "--data", "{\"blur_strength\":10,\"z\":2}"],
        &path,
    );
    assert!(
        update_backdrop.status.success(),
        "{}",
        stderr(&update_backdrop)
    );
    let move_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "move",
        &["--key", "card", "--to", "1"],
        &path,
    );
    assert!(move_backdrop.status.success(), "{}", stderr(&move_backdrop));

    let add_layer = run_item(
        "veila",
        "visuals-layer",
        "add",
        &[
            "--data",
            "{\"name\":\"header\",\"kind\":\"text\",\"text\":\"Hi\"}",
        ],
        &path,
    );
    assert!(add_layer.status.success(), "{}", stderr(&add_layer));
    let update_layer = run_item(
        "veila",
        "visuals-layer",
        "update",
        &["--key", "header", "--data", "{\"font_size\":20,\"z\":1}"],
        &path,
    );
    assert!(update_layer.status.success(), "{}", stderr(&update_layer));
    let delete_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "delete",
        &["--key", "second"],
        &path,
    );
    assert!(
        delete_backdrop.status.success(),
        "{}",
        stderr(&delete_backdrop)
    );

    let rendered = fs::read_to_string(&path).expect("read list config");
    assert!(rendered.contains("mpv"));
    assert!(!rendered.contains("spotify"));
    assert!(rendered.contains("firefox"));
    assert!(rendered.contains("[[visuals.backdrop]]"));
    assert!(rendered.contains("blur_strength = 10"));
    assert!(rendered.contains("[[visuals.layer]]"));
    assert!(rendered.contains("font_size = 20"));
    assert!(!rendered.contains("second"));
}

#[test]
fn regreet_show_set_validate_apply_and_env_items() {
    let path = temp_config(
        "regreet",
        b"[background]\npath = \"/old.jpg\"\n\n[env]\nFOO = \"bar\"\n",
    );
    let show = run(&[
        "show",
        "regreet",
        "--json",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("background"));

    let set = run(&[
        "set",
        "regreet",
        "--path",
        "background.fit",
        "--value",
        "\"Cover\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));

    let validate = run(&["validate", "regreet", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));

    let add = run(&[
        "item",
        "regreet",
        "env",
        "add",
        "--key",
        "SHELL",
        "--data",
        "{\"value\":\"/bin/sh\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));

    let update = run(&[
        "item",
        "regreet",
        "env",
        "update",
        "--key",
        "SHELL",
        "--data",
        "{\"value\":\"/bin/zsh\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(update.status.success(), "{}", stderr(&update));

    let apply = run(&[
        "apply",
        "regreet",
        "--data",
        "{\"skip_selection\":true}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));

    let rendered = fs::read_to_string(&path).expect("read ReGreet");
    assert!(rendered.contains("skip_selection = true"));
    assert!(rendered.contains("fit = \"Cover\""));
    assert!(rendered.contains("SHELL = \"/bin/zsh\""));

    let delete = run(&[
        "item",
        "regreet",
        "env",
        "delete",
        "--key",
        "FOO",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(delete.status.success(), "{}", stderr(&delete));
    let rendered = fs::read_to_string(&path).expect("read ReGreet");
    assert!(!rendered.contains("FOO"));
}

#[test]
fn raffi_addon_toggle_via_set() {
    let path = temp_config(
        "raffi-addon",
        b"version: 1\ngeneral:\n  theme: dark\naddons:\n  clipboard:\n    enabled: true\n    max_items: 20\n",
    );
    let output = run(&[
        "set",
        "raffi",
        "--path",
        "addons.clipboard.enabled",
        "--value",
        "false",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("enabled: false"));
    assert!(rendered.contains("max_items: 20"));
}

#[test]
fn raffi_section_comments_empty_mappings_and_flow_rejection() {
    let path = temp_config(
        "raffi-comments",
        b"version: 1\ngeneral: # General settings\n  theme: dark\n  unknown_general: 7\naddons: {} # Addons comment\nwidgets:\n  keep: 1\n",
    );
    let set_general = run(&[
        "set",
        "raffi",
        "--path",
        "general.font_size",
        "--value",
        "24",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set_general.status.success(), "{}", stderr(&set_general));
    let rendered = fs::read_to_string(&path).expect("read raffi comments");
    for marker in [
        "general: # General settings",
        "unknown_general: 7",
        "font_size: 24",
        "addons: {} # Addons comment",
        "widgets:",
        "keep: 1",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }

    let set_addon = run(&[
        "set",
        "raffi",
        "--path",
        "addons.clipboard.enabled",
        "--value",
        "true",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set_addon.status.success(), "{}", stderr(&set_addon));
    let rendered = fs::read_to_string(&path).expect("read raffi addon");
    assert!(rendered.contains("addons: # Addons comment"), "{rendered}");
    assert!(rendered.contains("clipboard:"), "{rendered}");
    assert!(rendered.contains("enabled: true"), "{rendered}");
    assert!(rendered.contains("unknown_general: 7"), "{rendered}");
    let config =
        desktop_settings_model::raffi::RaffiConfig::parse(&rendered).expect("parse raffi comments");
    assert_eq!(config.values().general.font_size, Some(24));
    assert!(desktop_settings_model::raffi::addons::addon_enabled(
        &rendered,
        "clipboard"
    ));

    let flow = temp_config("raffi-flow", b"general: { theme: dark }\n");
    let original = fs::read_to_string(&flow).unwrap();
    let show = run(&[
        "show",
        "raffi",
        "--json",
        "--config",
        flow.to_str().unwrap(),
    ]);
    assert!(!show.status.success());
    assert!(stderr(&show).contains("flow mapping"), "{}", stderr(&show));
    let validate = run(&["validate", "raffi", "--config", flow.to_str().unwrap()]);
    assert_eq!(validate.status.code(), Some(1), "{}", stderr(&validate));
    let set = run(&[
        "set",
        "raffi",
        "--path",
        "general.theme",
        "--value",
        "light",
        "--config",
        flow.to_str().unwrap(),
    ]);
    assert!(!set.status.success());
    assert!(stderr(&set).contains("flow mapping"), "{}", stderr(&set));
    assert_eq!(fs::read_to_string(&flow).unwrap(), original);
}

#[test]
fn raffi_web_search_items() {
    let path = temp_config(
        "raffi-web",
        b"general:\n  theme: dark\naddons:\n  web_searches:\n    - name: \"GitHub\"\n      keyword: \"gh\"\n      url: \"https://github.com/search?q={query}\"\n",
    );
    let add = run(&[
        "item",
        "raffi",
        "web-search",
        "add",
        "--data",
        "{\"name\":\"DDG\",\"keyword\":\"ddg\",\"url\":\"https://duckduckgo.com/?q={query}\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("DDG"));

    let update = run(&[
        "item",
        "raffi",
        "web-search",
        "update",
        "--key",
        "DDG",
        "--data",
        "{\"keyword\":\"duck\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(update.status.success(), "{}", stderr(&update));
    assert!(fs::read_to_string(&path).unwrap().contains("keyword: duck"));

    let delete = run(&[
        "item",
        "raffi",
        "web-search",
        "delete",
        "--key",
        "GitHub",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(delete.status.success(), "{}", stderr(&delete));
    assert!(!fs::read_to_string(&path).unwrap().contains("GitHub"));
}

#[test]
fn raffi_set_rejects_unknown_paths_injection_and_malformed_yaml() {
    let path = temp_config(
        "raffi-negative",
        b"version: 1\ngeneral:\n  theme: dark\n  theme_colors:\n    accent: \"#111111\"\n  preview:\n    font_size: 16\n  main_view:\n    entries: [launchers]\n",
    );
    let original = fs::read_to_string(&path).unwrap();
    for (key, value) in [
        ("general.theme_colors.unknown", "#fff"),
        ("general.preview.unknown", "1"),
        ("general.preview.colors.unknown", "#fff"),
        ("general.main_view.unknown", "[x]"),
        ("general.unknown", "x"),
        ("general.fallbacks.unknown", "[x]"),
        ("addons.unknown.enabled", "true"),
        ("addons.clipboard.disabled", "true"),
    ] {
        let output = run(&[
            "set",
            "raffi",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!output.status.success(), "accepted {key}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original, "{key}");
    }
    for bad in [
        "line\u{2028}sep",
        "para\u{2029}sep",
        "new\nline",
        "tab\tchar",
        "esc\u{1b}",
        "\"#fff\"\n  injected: true",
    ] {
        let output = run(&[
            "set",
            "raffi",
            "--path",
            "general.theme_colors.accent",
            "--value",
            bad,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!output.status.success(), "accepted {bad:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original, "{bad:?}");
    }

    let malformed = temp_config("raffi-malformed", b"general:\n  theme: [unclosed\n");
    let malformed_original = fs::read_to_string(&malformed).unwrap();
    let output = run(&[
        "set",
        "raffi",
        "--path",
        "general.theme",
        "--value",
        "light",
        "--config",
        malformed.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert_eq!(fs::read_to_string(&malformed).unwrap(), malformed_original);
}

#[test]
fn raffi_set_block_lists_reconcile_without_stale_lines() {
    let path = temp_config(
        "raffi-list-reconcile",
        b"version: 1\ngeneral:\n  theme: dark\n  fallbacks:\n    - addons.terminal\n    - addons.web_searches\n  terminal_classes:\n    - Alacritty\n  main_view:\n    entries:\n      - launchers\n      - windows\n",
    );
    let output = run(&[
        "set",
        "raffi",
        "--path",
        "general.fallbacks",
        "--value",
        "[addons.web_searches]",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("fallbacks: [addons.web_searches]"));
    assert!(!rendered.contains("- addons.terminal"), "{rendered}");
    assert!(!rendered.contains("- addons.web_searches"), "{rendered}");
    let config = desktop_settings_model::raffi::RaffiConfig::parse(&rendered).unwrap();
    assert_eq!(config.values().general.fallbacks, ["addons.web_searches"]);

    let output = run(&[
        "set",
        "raffi",
        "--path",
        "general.main_view.entries",
        "--value",
        "[clipboard]",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("entries: [clipboard]"), "{rendered}");
    assert!(!rendered.contains("- launchers"), "{rendered}");
    assert!(!rendered.contains("- windows"), "{rendered}");
    let config = desktop_settings_model::raffi::RaffiConfig::parse(&rendered).unwrap();
    assert_eq!(
        config.values().general.main_view.as_ref().unwrap().entries,
        ["clipboard"]
    );

    let four = temp_config(
        "raffi-list-four",
        b"version: 1\ngeneral:\n    theme: dark\n    fallbacks:\n        - addons.terminal\n",
    );
    let output = run(&[
        "set",
        "raffi",
        "--path",
        "general.theme",
        "--value",
        "light",
        "--config",
        four.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&four).unwrap();
    assert!(rendered.contains("    theme: light"), "{rendered}");
    assert!(rendered.contains("- addons.terminal"), "{rendered}");
    desktop_settings_model::raffi::RaffiConfig::parse(&rendered).expect("parse four-space theme");

    let output = run(&[
        "set",
        "raffi",
        "--path",
        "general.fallbacks",
        "--value",
        "[clipboard]",
        "--config",
        four.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&four).unwrap();
    assert!(
        rendered.contains("    fallbacks: [clipboard]"),
        "{rendered}"
    );
    assert!(!rendered.contains("- addons.terminal"), "{rendered}");
    desktop_settings_model::raffi::RaffiConfig::parse(&rendered)
        .expect("parse four-space fallbacks");
}

#[test]
fn niri_misc_scalars_are_settable() {
    let path = temp_config("niri-misc-cli", b"layout {\n    gaps 8\n}\n");
    for (key, value) in [
        ("overview.zoom", "0.5"),
        ("xwayland-satellite.off", "true"),
        ("clipboard.disable-primary", "true"),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("zoom 0.5"), "{rendered}");
    assert!(rendered.contains("xwayland-satellite"), "{rendered}");
    assert!(rendered.contains("disable-primary"), "{rendered}");
}

#[test]
fn niri_input_extras_are_settable() {
    let path = temp_config("niri-input", b"layout {\n    gaps 8\n}\n");
    for (key, value) in [
        ("input.disable-power-key-handling", "true"),
        ("input.workspace-auto-back-and-forth", "true"),
        ("input.mod-key", "\"Super\""),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(
        rendered.contains("disable-power-key-handling"),
        "{rendered}"
    );
    assert!(rendered.contains("mod-key \"Super\""), "{rendered}");
}

#[test]
fn niri_trackpoint_is_settable() {
    let path = temp_config("niri-trackpoint", b"layout {\n    gaps 8\n}\n");
    for (key, value) in [
        ("input.trackpoint.natural-scroll", "true"),
        ("input.trackpoint.accel-speed", "0.2"),
        ("input.trackpoint.scroll-button", "2"),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    assert!(fs::read_to_string(&path).unwrap().contains("trackpoint"));
}

#[test]
fn niri_trackball_is_settable() {
    let path = temp_config("niri-trackball", b"layout {\n    gaps 8\n}\n");
    let output = run(&[
        "set",
        "niri",
        "--path",
        "input.trackball.left-handed",
        "--value",
        "true",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(fs::read_to_string(&path).unwrap().contains("trackball"));
}

#[test]
fn niri_tablet_and_touch_are_settable() {
    let path = temp_config("niri-tablet", b"layout {\n    gaps 8\n}\n");
    for (key, value) in [
        ("input.tablet.map-to-output", "\"eDP-1\""),
        ("input.touch.map-to-output", "\"eDP-1\""),
        ("input.touch.calibration-matrix", "1,0,0,0,1,0"),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("tablet"), "{rendered}");
    assert!(rendered.contains("touch"), "{rendered}");
    assert!(
        rendered.contains("calibration-matrix 1.0 0.0 0.0 0.0 1.0 0.0"),
        "{rendered}"
    );
}

#[test]
fn niri_workspace_items() {
    let path = temp_config("niri-workspaces", b"layout {\n    gaps 8\n}\n");
    let add = run(&[
        "item",
        "niri",
        "workspaces",
        "add",
        "--data",
        "{\"name\":\"web\",\"open_on_output\":\"eDP-1\"}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("workspace \"web\"")
    );
}

#[test]
fn niri_window_rule_items() {
    let path = temp_config("niri-window-rules", b"layout {\n    gaps 8\n}\n");
    let add = run(&[
        "item",
        "niri",
        "window-rules",
        "add",
        "--data",
        "{\"app_id\":\"firefox\",\"open_floating\":true}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("window-rule"), "{rendered}");
    assert!(rendered.contains("app-id"), "{rendered}");
}

#[test]
fn niri_layer_rule_items() {
    let path = temp_config("niri-layer-rules", b"layout {\n    gaps 8\n}\n");
    let add = run(&[
        "item",
        "niri",
        "layer-rules",
        "add",
        "--data",
        "{\"namespace\":\"notifications\",\"opacity\":0.8}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    assert!(fs::read_to_string(&path).unwrap().contains("layer-rule"));
}

#[test]
fn niri_debug_flags_are_settable() {
    let path = temp_config("niri-debug", b"layout {\n    gaps 8\n}\n");
    let output = run(&[
        "set",
        "niri",
        "--path",
        "debug.enable-overlay-planes",
        "--value",
        "true",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("enable-overlay-planes")
    );
}

#[test]
fn niri_every_scalar_path_is_settable() {
    let path = temp_config("niri-all-paths", b"layout {\n    gaps 8\n}\n");
    let cases = [
        ("layout.gaps", "10"),
        ("layout.border.width", "2"),
        ("layout.focus-ring.width", "3"),
        ("layout.struts.left", "5"),
        ("layout.struts.right", "5"),
        ("layout.struts.top", "5"),
        ("layout.struts.bottom", "5"),
        ("animations.off", "true"),
        ("animations.slowdown", "2"),
        ("animations.window-open.duration-ms", "200"),
        ("animations.window-open.curve", "\"ease-out-quad\""),
        ("animations.window-close.duration-ms", "150"),
        ("animations.window-close.curve", "\"linear\""),
        ("input.keyboard.xkb.layout", "\"us\""),
        ("input.keyboard.repeat-delay", "300"),
        ("input.keyboard.repeat-rate", "30"),
        ("input.keyboard.track-layout", "\"global\""),
        ("input.keyboard.numlock", "true"),
        ("input.touchpad.tap", "true"),
        ("input.touchpad.natural-scroll", "true"),
        ("input.touchpad.dwt", "true"),
        ("input.touchpad.accel-speed", "0.2"),
        ("input.touchpad.accel-profile", "\"adaptive\""),
        ("input.mouse.accel-speed", "0.1"),
        ("input.mouse.accel-profile", "\"flat\""),
        ("input.mouse.natural-scroll", "true"),
        ("cursor.xcursor-size", "24"),
        ("cursor.xcursor-theme", "\"Adwaita\""),
        ("screenshot-path", "\"~/Pictures\""),
        ("hotkey-overlay.skip-at-startup", "true"),
        ("gestures.hot-corners", "top-left,top-right"),
        ("gestures.hot-corners.off", "false"),
        ("gestures.dnd-edge-view-scroll.trigger-width", "100"),
        ("gestures.dnd-edge-view-scroll.delay-ms", "100"),
        ("gestures.dnd-edge-view-scroll.max-speed", "3000"),
        ("gestures.dnd-edge-workspace-switch.trigger-height", "100"),
        ("gestures.dnd-edge-workspace-switch.delay-ms", "100"),
        ("gestures.dnd-edge-workspace-switch.max-speed", "3000"),
        ("clipboard.disable-primary", "true"),
        ("overview.zoom", "0.5"),
        ("overview.backdrop-color", "\"#112233\""),
        ("overview.workspace-shadow.off", "true"),
        ("overview.workspace-shadow.offset.x", "4"),
        ("overview.workspace-shadow.offset.y", "6"),
        ("overview.workspace-shadow.softness", "10"),
        ("overview.workspace-shadow.spread", "2"),
        ("overview.workspace-shadow.color", "\"#000000\""),
        ("xwayland-satellite.off", "true"),
        ("xwayland-satellite.path", "\"/usr/bin/xwayland-satellite\""),
        ("input.disable-power-key-handling", "true"),
        ("input.workspace-auto-back-and-forth", "true"),
        ("input.mod-key", "\"Super\""),
        ("input.mod-key-nested", "\"Alt\""),
        ("input.trackpoint.natural-scroll", "true"),
        ("input.trackball.left-handed", "true"),
        ("input.tablet.map-to-output", "\"eDP-1\""),
        ("input.tablet.calibration-matrix", "1,0,0,0,1,0"),
        ("input.touch.map-to-output", "\"eDP-1\""),
        ("input.touch.calibration-matrix", "1,0,0,0,1,0"),
        ("debug.enable-overlay-planes", "true"),
        ("debug.preview-render", "\"screencast\""),
        ("debug.render-drm-device", "\"/dev/dri/renderD129\""),
        ("debug.ignore-drm-device", "/dev/dri/card1,/dev/dri/card2"),
        ("debug.dbus-interfaces-in-non-session-instances", "true"),
        ("debug.wait-for-frame-completion-before-queueing", "true"),
        ("debug.disable-cursor-plane", "true"),
        ("debug.disable-direct-scanout", "true"),
        ("debug.keep-max-bpc-unchanged", "true"),
        ("debug.restrict-primary-scanout-to-matching-format", "true"),
        ("debug.force-pipewire-invalid-modifier", "true"),
        ("debug.emulate-zero-presentation-time", "true"),
        ("debug.disable-resize-throttling", "true"),
        ("debug.disable-transactions", "true"),
        ("debug.keep-laptop-panel-on-when-lid-is-closed", "true"),
        ("debug.disable-monitor-names", "true"),
        ("debug.strict-new-window-focus-policy", "true"),
        ("debug.honor-xdg-activation-with-invalid-serial", "true"),
        ("debug.deactivate-unfocused-windows", "true"),
        ("debug.skip-cursor-only-updates-during-vrr", "true"),
        ("input.trackpoint.off", "true"),
        ("input.trackpoint.accel-profile", "\"adaptive\""),
        ("input.trackpoint.scroll-method", "\"on-button-down\""),
        ("input.trackpoint.scroll-button-lock", "true"),
        ("input.trackpoint.left-handed", "true"),
        ("input.trackpoint.middle-emulation", "true"),
        ("input.trackball.off", "true"),
        ("input.trackball.natural-scroll", "true"),
        ("input.trackball.accel-speed", "0.2"),
        ("input.trackball.accel-profile", "\"adaptive\""),
        ("input.trackball.scroll-method", "\"on-button-down\""),
        ("input.trackball.scroll-button", "2"),
        ("input.trackball.scroll-button-lock", "true"),
        ("input.trackball.middle-emulation", "true"),
        ("input.tablet.off", "true"),
        ("input.tablet.left-handed", "true"),
        ("input.touch.off", "true"),
    ];
    for (key, value) in cases {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "path {key}: {}", stderr(&output));
    }
    let shown = run(&["show", "niri", "--json", "--config", path.to_str().unwrap()]);
    assert!(shown.status.success(), "{}", stderr(&shown));
    let rendered = fs::read_to_string(&path).unwrap();
    for marker in [
        "clipboard",
        "overview",
        "xwayland-satellite",
        "trackpoint",
        "trackball",
        "tablet",
        "touch",
        "debug",
        "offset x=4 y=6",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
}

#[test]
fn niri_item_commands_cover_workspaces_and_rules() {
    let path = temp_config("niri-all-items", b"layout {\n    gaps 8\n}\n");
    let add_workspace = run_item(
        "niri",
        "workspaces",
        "add",
        &["--data", "{\"name\":\"web\",\"open_on_output\":\"eDP-1\"}"],
        &path,
    );
    assert!(add_workspace.status.success(), "{}", stderr(&add_workspace));

    let rule = "{\"app_id\":\"firefox\",\"title\":\"Gmail\",\"is_active\":true,\"is_focused\":true,\"open_on_output\":\"eDP-1\",\"open_on_workspace\":\"web\",\"open_maximized\":true,\"open_maximized_to_edges\":true,\"open_fullscreen\":false,\"open_floating\":true,\"open_focused\":true,\"min_width\":400,\"min_height\":300,\"max_width\":1600,\"max_height\":900,\"border_width\":2,\"border_active_color\":\"#ff0000\",\"border_inactive_color\":\"#00ff01\",\"border_urgent_color\":\"#00ff02\",\"focus_ring_width\":3,\"focus_ring_active_color\":\"#00ff00\",\"focus_ring_inactive_color\":\"#00ff03\",\"focus_ring_urgent_color\":\"#00ff04\",\"default_column_width\":{\"fixed\":1200},\"default_window_height\":{\"proportion\":0.5},\"opacity\":0.9,\"shadow\":{\"off\":false,\"softness\":10,\"spread\":2,\"color\":\"#000000\"}}";
    let add_rule = run_item("niri", "window-rules", "add", &["--data", rule], &path);
    assert!(add_rule.status.success(), "{}", stderr(&add_rule));

    let layer = "{\"namespace\":\"notifications\",\"opacity\":0.8,\"block_out_from\":\"screen-capture\",\"geometry_corner_radius\":12,\"place_within_backdrop\":true,\"baba_is_float\":true,\"at_startup\":true,\"shadow\":{\"softness\":5}}";
    let add_layer = run_item("niri", "layer-rules", "add", &["--data", layer], &path);
    assert!(add_layer.status.success(), "{}", stderr(&add_layer));

    let rendered = fs::read_to_string(&path).unwrap();
    for marker in [
        "workspace",
        "window-rule",
        "layer-rule",
        "border",
        "focus-ring",
        "default-column-width",
        "opacity",
        "shadow",
        "is-active",
        "app-id=\"firefox\"",
        "namespace=\"notifications\"",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = desktop_settings_model::niri::NiriConfig::parse(rendered).expect("parse items");
    let rule = &config.values().window_rules[0];
    assert_eq!(rule.border_width, Some(2.0));
    assert_eq!(rule.border_active_color.as_deref(), Some("#ff0000"));
    assert_eq!(rule.border_inactive_color.as_deref(), Some("#00ff01"));
    assert_eq!(rule.border_urgent_color.as_deref(), Some("#00ff02"));
    assert_eq!(rule.focus_ring_active_color.as_deref(), Some("#00ff00"));
    assert_eq!(rule.focus_ring_inactive_color.as_deref(), Some("#00ff03"));
    assert_eq!(rule.focus_ring_urgent_color.as_deref(), Some("#00ff04"));

    let update = run_item(
        "niri",
        "window-rules",
        "update",
        &["--key", "firefox", "--data", "{\"is_urgent\":true}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let delete = run_item(
        "niri",
        "window-rules",
        "delete",
        &["--key", "firefox"],
        &path,
    );
    assert!(delete.status.success(), "{}", stderr(&delete));
    assert!(!fs::read_to_string(&path).unwrap().contains("Gmail"));
}

#[test]
fn niri_rule_items_cover_new_fields_excludes_and_shadow_offset() {
    let path = temp_config("niri-rule-extras", b"layout {\n    gaps 8\n}\n");
    let rule = r##"{"app_id":"firefox","title":"Gmail","excludes":[{"app_id":"skip","title":"popup","is_active":true,"is_focused":false,"is_active_in_column":true,"is_floating":true,"is_window_cast_target":true,"is_urgent":false,"at_startup":true}],"tab_indicator":{"active_color":"#ff0000","inactive_color":"#00ff00","urgent_color":"#0000ff"},"draw_border_with_background":true,"geometry_corner_radius":12,"clip_to_geometry":true,"baba_is_float":true,"block_out_from":"screen-capture","variable_refresh_rate":true,"default_column_display":"tabbed","default_floating_position":{"x":100,"y":-200,"relative_to":"bottom-left"},"scroll_factor":0.75,"tiled_state":true,"shadow":{"offset":{"x":4,"y":-5},"softness":8}}"##;
    let add = run_item("niri", "window-rules", "add", &["--data", rule], &path);
    assert!(add.status.success(), "{}", stderr(&add));
    let add_second = run_item(
        "niri",
        "window-rules",
        "add",
        &["--data", "{\"app_id\":\"second\",\"title\":\"Second\"}"],
        &path,
    );
    assert!(add_second.status.success(), "{}", stderr(&add_second));

    let layer = r##"{"namespace":"notifications","excludes":[{"namespace":"osd","at_startup":true}],"shadow":{"offset":{"x":3,"y":-4},"softness":5}}"##;
    let add_layer = run_item("niri", "layer-rules", "add", &["--data", layer], &path);
    assert!(add_layer.status.success(), "{}", stderr(&add_layer));

    let rendered = fs::read_to_string(&path).unwrap();
    for marker in [
        "exclude app-id=\"skip\" title=\"popup\"",
        "is-window-cast-target=true",
        "is-urgent=false",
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

    let update = run_item(
        "niri",
        "window-rules",
        "update",
        &[
            "--key",
            "firefox",
            "--data",
            "{\"excludes\":[{\"app_id\":\"skip2\"}],\"shadow\":{\"offset\":{\"x\":9,\"y\":-10}}}",
        ],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("exclude app-id=\"skip2\""), "{rendered}");
    assert!(rendered.contains("offset x=9 y=-10"), "{rendered}");
    assert!(rendered.contains("softness 8"), "{rendered}");

    let move_rule = run_item(
        "niri",
        "window-rules",
        "move",
        &["--key", "firefox", "--to", "1"],
        &path,
    );
    assert!(move_rule.status.success(), "{}", stderr(&move_rule));

    let show = run(&["show", "niri", "--json", "--config", path.to_str().unwrap()]);
    assert!(show.status.success(), "{}", stderr(&show));
    let value: serde_json::Value = serde_json::from_str(&stdout(&show)).expect("show JSON");
    let rules = value["window_rules"].as_array().expect("window_rules");
    assert_eq!(rules.len(), 2);
    let firefox = rules
        .iter()
        .find(|rule| rule["app_id"] == "firefox")
        .expect("firefox rule");
    assert_eq!(firefox["excludes"][0]["app_id"], "skip2");
    assert_eq!(firefox["shadow"]["offset"]["x"], 9.0);
    assert_eq!(firefox["tab_indicator"]["active_color"], "#ff0000");
    assert_eq!(firefox["default_column_display"], "tabbed");
    let layers = value["layer_rules"].as_array().expect("layer_rules");
    assert_eq!(layers[0]["excludes"][0]["namespace"], "osd");
    assert_eq!(layers[0]["shadow"]["offset"]["y"], -4.0);

    let update_layer = run_item(
        "niri",
        "layer-rules",
        "update",
        &[
            "--key",
            "notifications",
            "--data",
            "{\"excludes\":[{\"namespace\":\"osd2\"}],\"shadow\":{\"offset\":{\"x\":7,\"y\":8}}}",
        ],
        &path,
    );
    assert!(update_layer.status.success(), "{}", stderr(&update_layer));
    let delete_layer = run_item(
        "niri",
        "layer-rules",
        "delete",
        &["--key", "notifications"],
        &path,
    );
    assert!(delete_layer.status.success(), "{}", stderr(&delete_layer));
    let delete_rule = run_item(
        "niri",
        "window-rules",
        "delete",
        &["--key", "firefox"],
        &path,
    );
    assert!(delete_rule.status.success(), "{}", stderr(&delete_rule));
}

#[test]
fn niri_rule_exclude_items_are_per_item() {
    let path = temp_config("niri-excludes", b"layout {\n    gaps 8\n}\n");
    let add_rule = run_item(
        "niri",
        "window-rules",
        "add",
        &[
            "--data",
            "{\"app_id\":\"firefox\",\"excludes\":[{\"title\":\"A\"},{\"title\":\"B\"}]}",
        ],
        &path,
    );
    assert!(add_rule.status.success(), "{}", stderr(&add_rule));
    let add = run_item(
        "niri",
        "window-excludes",
        "add",
        &["--rule", "firefox", "--data", "{\"title\":\"C\"}"],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let update = run_item(
        "niri",
        "window-excludes",
        "update",
        &[
            "--rule",
            "firefox",
            "--index",
            "1",
            "--data",
            "{\"title\":\"B2\"}",
        ],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let move_item = run_item(
        "niri",
        "window-excludes",
        "move",
        &["--rule", "firefox", "--index", "0", "--to", "2"],
        &path,
    );
    assert!(move_item.status.success(), "{}", stderr(&move_item));
    let delete = run_item(
        "niri",
        "window-excludes",
        "delete",
        &["--rule", "firefox", "--index", "0"],
        &path,
    );
    assert!(delete.status.success(), "{}", stderr(&delete));
    let shown = run(&["show", "niri", "--json", "--config", path.to_str().unwrap()]);
    assert!(shown.status.success(), "{}", stderr(&shown));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("exclude title=\"C\""), "{rendered}");
    assert!(rendered.contains("exclude title=\"A\""), "{rendered}");
}

#[test]
fn niri_new_scalar_paths_set_parsed_values() {
    use desktop_settings_model::niri::NiriConfig;

    let path = temp_config("niri-new-paths", b"layout {\n    gaps 8\n}\n");
    let cases = [
        ("layout.border.off", "true"),
        ("layout.border.active-color", "\"#ff0000\""),
        ("layout.border.inactive-color", "\"#00ff00\""),
        ("layout.border.urgent-color", "\"#0000ff\""),
        ("layout.focus-ring.on", "true"),
        ("layout.focus-ring.active-color", "\"#ff0001\""),
        ("layout.focus-ring.inactive-color", "\"#00ff01\""),
        ("layout.focus-ring.urgent-color", "\"#0000ff01\""),
        ("layout.shadow.on", "true"),
        ("layout.shadow.offset.x", "3"),
        ("layout.shadow.offset.y", "4"),
        ("layout.shadow.softness", "12"),
        ("layout.shadow.spread", "2"),
        ("layout.shadow.draw-behind-window", "true"),
        ("layout.shadow.color", "\"#00000080\""),
        ("layout.shadow.inactive-color", "\"#00000040\""),
        ("layout.tab-indicator.off", "true"),
        ("layout.tab-indicator.hide-when-single-tab", "true"),
        ("layout.tab-indicator.place-within-column", "true"),
        ("layout.tab-indicator.gap", "6"),
        ("layout.tab-indicator.width", "4"),
        ("layout.tab-indicator.length.total-proportion", "0.75"),
        ("layout.tab-indicator.position", "\"right\""),
        ("layout.tab-indicator.gaps-between-tabs", "3"),
        ("layout.tab-indicator.corner-radius", "8"),
        ("layout.tab-indicator.active-color", "\"#aa0000\""),
        ("layout.tab-indicator.inactive-color", "\"#00aa00\""),
        ("layout.tab-indicator.urgent-color", "\"#0000aa\""),
        ("layout.insert-hint.on", "true"),
        ("layout.insert-hint.color", "\"#ffcc0080\""),
        ("layout.preset-column-widths", "proportion 0.5, fixed 1920"),
        ("layout.default-column-width", "fixed:1200"),
        ("layout.preset-window-heights", "proportion 0.25"),
        ("layout.center-focused-column", "\"on-overflow\""),
        ("layout.always-center-single-column", "true"),
        ("layout.empty-workspace-above-first", "true"),
        ("layout.default-column-display", "\"tabbed\""),
        ("layout.background-color", "\"#003300\""),
        ("animations.workspace-switch.off", "true"),
        ("animations.workspace-switch.duration-ms", "120"),
        ("animations.workspace-switch.curve", "\"linear\""),
        ("animations.horizontal-view-movement.off", "true"),
        ("animations.horizontal-view-movement.duration-ms", "121"),
        ("animations.horizontal-view-movement.curve", "\"linear\""),
        ("animations.window-movement.off", "true"),
        ("animations.window-movement.duration-ms", "122"),
        ("animations.window-movement.curve", "\"linear\""),
        ("animations.window-resize.off", "true"),
        ("animations.window-resize.duration-ms", "123"),
        ("animations.window-resize.curve", "\"linear\""),
        ("animations.config-notification-open-close.off", "true"),
        (
            "animations.config-notification-open-close.duration-ms",
            "124",
        ),
        (
            "animations.config-notification-open-close.curve",
            "\"linear\"",
        ),
        ("animations.exit-confirmation-open-close.off", "true"),
        ("animations.exit-confirmation-open-close.duration-ms", "125"),
        (
            "animations.exit-confirmation-open-close.curve",
            "\"linear\"",
        ),
        ("animations.screenshot-ui-open.off", "true"),
        ("animations.screenshot-ui-open.duration-ms", "126"),
        ("animations.screenshot-ui-open.curve", "\"linear\""),
        ("animations.overview-open-close.off", "true"),
        ("animations.overview-open-close.duration-ms", "127"),
        ("animations.overview-open-close.curve", "\"linear\""),
        ("animations.recent-windows-close.off", "true"),
        ("animations.recent-windows-close.duration-ms", "128"),
        ("animations.recent-windows-close.curve", "\"linear\""),
        ("input.touchpad.off", "true"),
        ("input.touchpad.drag", "true"),
        ("input.touchpad.drag-lock", "true"),
        ("input.touchpad.dwtp", "true"),
        ("input.touchpad.click-method", "\"clickfinger\""),
        ("input.touchpad.scroll-method", "\"edge\""),
        ("input.touchpad.scroll-button", "273"),
        ("input.touchpad.scroll-button-lock", "true"),
        ("input.touchpad.tap-button-map", "\"left-middle-right\""),
        ("input.touchpad.left-handed", "true"),
        ("input.touchpad.disabled-on-external-mouse", "true"),
        ("input.touchpad.middle-emulation", "true"),
        ("input.touchpad.scroll-factor", "1.25"),
        ("input.touch.map-to-output", "\"eDP-1\""),
        ("input.touch.calibration-matrix", "1,0,0,0,1,0"),
        ("input.mouse.off", "true"),
        ("input.mouse.scroll-method", "\"on-button-down\""),
        ("input.mouse.scroll-button", "274"),
        ("input.mouse.scroll-button-lock", "true"),
        ("input.mouse.left-handed", "true"),
        ("input.mouse.middle-emulation", "true"),
        ("input.mouse.scroll-factor", "0.75"),
        ("input.focus-follows-mouse", "true"),
        ("input.focus-follows-mouse.max-scroll-amount", "\"0%\""),
        ("input.warp-mouse-to-focus", "true"),
        ("input.warp-mouse-to-focus.mode", "\"center-xy\""),
        ("input.keyboard.xkb.rules", "\"evdev\""),
        ("input.keyboard.xkb.model", "\"pc105\""),
        ("input.keyboard.xkb.variant", "\"colemak\""),
        ("input.keyboard.xkb.options", "\"compose:ralt\""),
        ("input.keyboard.xkb.file", "\"~/.config/keymap.xkb\""),
        ("cursor.hide-when-typing", "true"),
        ("cursor.hide-after-inactive-ms", "1500"),
        ("hotkey-overlay.hide-not-bound", "true"),
        ("xwayland-satellite.on", "true"),
        ("overview.workspace-shadow.on", "true"),
        ("switch-events.lid-open", "notify-send open"),
        ("switch-events.lid-close", "notify-send close"),
        ("switch-events.tablet-mode-on", "true"),
        ("switch-events.tablet-mode-off", "false"),
        ("recent-windows.off", "true"),
        ("recent-windows.debounce-ms", "500"),
        ("recent-windows.open-delay-ms", "100"),
        ("recent-windows.highlight.active-color", "\"#999999ff\""),
        ("recent-windows.highlight.urgent-color", "\"#ff9999ff\""),
        ("recent-windows.highlight.padding", "20"),
        ("recent-windows.highlight.corner-radius", "8"),
        ("recent-windows.previews.max-height", "360"),
        ("recent-windows.previews.max-scale", "0.4"),
    ];
    for (key, value) in cases {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "path {key}: {}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).expect("read niri new paths");
    assert!(rendered.contains("draw-behind-window true"), "{rendered}");
    assert!(rendered.contains("drag true"), "{rendered}");
    let config = NiriConfig::parse(rendered).expect("parse niri new paths");
    let values = config.values();
    assert_eq!(
        values.layout_border_active_color.as_deref(),
        Some("#ff0000")
    );
    assert_eq!(values.layout_shadow_draw_behind_window, Some(true));
    assert_eq!(values.touchpad_drag, Some(true));
    assert_eq!(values.input_touch.map_to_output.as_deref(), Some("eDP-1"));
    assert_eq!(
        values.input_touch.calibration_matrix,
        Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0])
    );
    assert_eq!(values.layout_shadow_offset_x, Some(3.0));
    assert_eq!(values.layout_shadow_offset_y, Some(4.0));
    assert_eq!(
        values.layout_tab_indicator_position.as_deref(),
        Some("right")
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
        values.layout_center_focused_column.as_deref(),
        Some("on-overflow")
    );
    assert_eq!(values.animations_workspace_switch.duration_ms, Some(120));
    assert_eq!(
        values.animations_recent_windows_close.curve.as_deref(),
        Some("linear")
    );
    assert_eq!(values.touchpad_click_method.as_deref(), Some("clickfinger"));
    assert_eq!(values.mouse_scroll_button, Some(274));
    assert_eq!(values.input_focus_follows_mouse, Some(true));
    assert_eq!(
        values
            .input_focus_follows_mouse_max_scroll_amount
            .as_deref(),
        Some("0%")
    );
    assert_eq!(
        values.input_warp_mouse_to_focus_mode.as_deref(),
        Some("center-xy")
    );
    assert_eq!(values.keyboard_xkb_options.as_deref(), Some("compose:ralt"));
    assert_eq!(values.cursor_hide_when_typing, Some(true));
    assert_eq!(values.cursor_hide_after_inactive_ms, Some(1500));
    assert_eq!(values.hotkey_overlay_hide_not_bound, Some(true));
    assert_eq!(values.xwayland_satellite_on, Some(true));
    assert_eq!(
        values
            .overview_workspace_shadow
            .as_ref()
            .and_then(|shadow| shadow.on),
        Some(true)
    );
    assert_eq!(
        values.switch_events.lid_open,
        Some(vec!["notify-send".to_owned(), "open".to_owned()])
    );
    assert_eq!(values.recent_windows_debounce_ms, Some(500));
    assert_eq!(values.recent_windows_previews_max_scale, Some(0.4));
}

#[test]
fn niri_rule_move_reorders_and_duplicate_flag_variants_use_index() {
    use desktop_settings_model::niri::NiriConfig;

    let path = temp_config("niri-rule-move", b"layout {\n    gaps 8\n}\n");
    for data in [
        "{\"app_id\":\"firefox\",\"title\":\"Gmail\",\"is_floating\":true,\"opacity\":0.9}",
        "{\"app_id\":\"firefox\",\"title\":\"Gmail\",\"is_floating\":false,\"opacity\":0.5}",
    ] {
        let add = run_item("niri", "window-rules", "add", &["--data", data], &path);
        assert!(add.status.success(), "{}", stderr(&add));
    }
    let ambiguous = run_item(
        "niri",
        "window-rules",
        "update",
        &["--key", "firefox", "--data", "{\"opacity\":0.1}"],
        &path,
    );
    assert!(!ambiguous.status.success());
    let update = run_item(
        "niri",
        "window-rules",
        "update",
        &["--index", "1", "--data", "{\"opacity\":0.4}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse rules");
    assert_eq!(config.values().window_rules.len(), 2);
    assert_eq!(config.values().window_rules[0].opacity, Some(0.9));
    assert_eq!(config.values().window_rules[1].opacity, Some(0.4));

    let delete = run_item("niri", "window-rules", "delete", &["--index", "0"], &path);
    assert!(delete.status.success(), "{}", stderr(&delete));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse deleted");
    assert_eq!(config.values().window_rules.len(), 1);
    assert_eq!(config.values().window_rules[0].is_floating, Some(false));
    assert_eq!(config.values().window_rules[0].opacity, Some(0.4));

    for data in [
        "{\"namespace\":\"notifications\",\"at_startup\":true,\"opacity\":0.8}",
        "{\"namespace\":\"notifications\",\"at_startup\":false,\"opacity\":0.4}",
    ] {
        let add = run_item("niri", "layer-rules", "add", &["--data", data], &path);
        assert!(add.status.success(), "{}", stderr(&add));
    }
    let update = run_item(
        "niri",
        "layer-rules",
        "update",
        &["--index", "1", "--data", "{\"opacity\":0.3}"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let delete = run_item("niri", "layer-rules", "delete", &["--index", "0"], &path);
    assert!(delete.status.success(), "{}", stderr(&delete));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse layer");
    assert_eq!(config.values().layer_rules.len(), 1);
    assert_eq!(config.values().layer_rules[0].at_startup, Some(false));
    assert_eq!(config.values().layer_rules[0].opacity, Some(0.3));

    let source = r#"window-rule {
    match app-id="alpha"
    opacity 0.9
}
window-rule {
    match app-id="beta"
    opacity 0.8
}
layer-rule {
    match namespace="bar"
    opacity 0.7
}
layer-rule {
    match namespace="notifications"
    opacity 0.6
}
"#;
    let path = temp_config("niri-rule-move-order", source.as_bytes());
    let moved = run_item(
        "niri",
        "window-rules",
        "move",
        &["--key", "alpha", "--to", "1"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let moved = run_item(
        "niri",
        "layer-rules",
        "move",
        &["--key", "notifications", "--to", "0"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let rendered = fs::read_to_string(&path).unwrap();
    let config = NiriConfig::parse(&rendered[..]).expect("parse moved rules");
    assert_eq!(
        config
            .values()
            .window_rules
            .iter()
            .map(|rule| rule.app_id.as_deref())
            .collect::<Vec<_>>(),
        [Some("beta"), Some("alpha")]
    );
    assert_eq!(
        config
            .values()
            .layer_rules
            .iter()
            .map(|rule| rule.namespace.as_deref())
            .collect::<Vec<_>>(),
        [Some("notifications"), Some("bar")]
    );
    assert!(
        rendered.find("app-id=\"beta\"").unwrap() < rendered.find("app-id=\"alpha\"").unwrap(),
        "{rendered}"
    );
    assert!(
        rendered.find("namespace=\"notifications\"").unwrap()
            < rendered.find("namespace=\"bar\"").unwrap(),
        "{rendered}"
    );
}

#[test]
fn niri_output_extra_item_json_round_trips() {
    use desktop_settings_model::niri::NiriConfig;

    let path = temp_config("niri-output-extra", b"layout {\n    gaps 8\n}\n");
    let add = run_item(
        "niri",
        "outputs",
        "add",
        &[
            "--data",
            "{\"name\":\"eDP-1\",\"off\":true,\"focus_at_startup\":true,\"background_color\":\"#003300\",\"backdrop_color\":\"#001100\",\"hot_corners\":{\"off\":false,\"corners\":[\"bottom-left\"]},\"modeline\":[\"173\",\"1920\",\"2048\",\"2248\",\"2576\",\"1080\",\"1083\",\"1088\",\"1120\",\"-hsync\",\"+vsync\"]}",
        ],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse output");
    let output = &config.values().outputs[0];
    assert_eq!(output.off, Some(true));
    assert_eq!(output.focus_at_startup, Some(true));
    assert_eq!(output.background_color.as_deref(), Some("#003300"));
    assert_eq!(output.backdrop_color.as_deref(), Some("#001100"));
    assert_eq!(
        output.hot_corners.as_ref().unwrap().corners,
        ["bottom-left"]
    );
    assert_eq!(output.modeline.as_ref().unwrap().len(), 11);
}

#[test]
fn niri_rule_excludes_require_rule_index_for_same_name_variants() {
    use desktop_settings_model::niri::NiriConfig;

    let source = r#"window-rule {
    match app-id="firefox" is-floating=true
    opacity 0.9
}
window-rule {
    match app-id="firefox" is-floating=false
    opacity 0.5
}
layer-rule {
    match namespace="notifications" at-startup=true
    opacity 0.8
}
layer-rule {
    match namespace="notifications" at-startup=false
    opacity 0.4
}
"#;
    let path = temp_config("niri-exclude-ambiguity", source.as_bytes());
    let ambiguous = run_item(
        "niri",
        "window-excludes",
        "add",
        &["--rule", "firefox", "--data", "{\"title\":\"A\"}"],
        &path,
    );
    assert!(!ambiguous.status.success());
    assert!(stderr(&ambiguous).contains("ambiguous"));
    let add = run_item(
        "niri",
        "window-excludes",
        "add",
        &["--rule-index", "1", "--data", "{\"title\":\"A\"}"],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));

    let ambiguous = run_item(
        "niri",
        "layer-excludes",
        "add",
        &[
            "--rule",
            "notifications",
            "--data",
            "{\"namespace\":\"osd\"}",
        ],
        &path,
    );
    assert!(!ambiguous.status.success());
    let add_layer = run_item(
        "niri",
        "layer-excludes",
        "add",
        &["--rule-index", "0", "--data", "{\"namespace\":\"osd\"}"],
        &path,
    );
    assert!(add_layer.status.success(), "{}", stderr(&add_layer));

    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse excludes");
    let values = config.values();
    assert!(values.window_rules[0].excludes.is_empty());
    assert_eq!(
        values.window_rules[1].excludes[0].title.as_deref(),
        Some("A")
    );
    assert_eq!(
        values.layer_rules[0].excludes[0].namespace.as_deref(),
        Some("osd")
    );
    assert!(values.layer_rules[1].excludes.is_empty());
}

#[test]
fn niri_per_item_arrays_cover_presets_switch_events_outputs_and_calibration() {
    use desktop_settings_model::niri::NiriConfig;

    let source = r#"layout {
    gaps 8
}
output "eDP-1" {
    modeline 173.0 1920 2048 2248 2576 1080 1083 1088 1120 "-hsync" "+vsync"
    hot-corners {
        top-left
    }
}
input {
    tablet {
    }
    touch {
    }
}
"#;
    let path = temp_config("niri-new-arrays", source.as_bytes());
    type Case<'a> = (
        &'a str,
        &'a str,
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        Option<&'a str>,
    );
    let cases: [Case; 21] = [
        (
            "layout-preset-column-widths",
            "add",
            "\"proportion 0.5\"",
            None,
            None,
            None,
        ),
        (
            "layout-preset-column-widths",
            "add",
            "\"fixed 1200\"",
            None,
            None,
            None,
        ),
        (
            "layout-preset-column-widths",
            "update",
            "\"fixed 1600\"",
            Some("1"),
            None,
            None,
        ),
        (
            "layout-preset-column-widths",
            "move",
            "",
            Some("0"),
            Some("1"),
            None,
        ),
        (
            "layout-preset-column-widths",
            "delete",
            "",
            Some("0"),
            None,
            None,
        ),
        (
            "layout-preset-window-heights",
            "add",
            "\"proportion 0.25\"",
            None,
            None,
            None,
        ),
        (
            "layout-preset-window-heights",
            "delete",
            "",
            Some("0"),
            None,
            None,
        ),
        (
            "switch-lid-open",
            "add",
            "\"notify-send\"",
            None,
            None,
            None,
        ),
        ("switch-lid-open", "add", "\"open\"", None, None, None),
        (
            "switch-lid-open",
            "update",
            "\"close\"",
            Some("1"),
            None,
            None,
        ),
        ("switch-lid-open", "move", "", Some("0"), Some("1"), None),
        ("switch-lid-open", "delete", "", Some("0"), None, None),
        (
            "output-hot-corners",
            "add",
            "\"bottom-right\"",
            None,
            None,
            Some("eDP-1"),
        ),
        (
            "output-hot-corners",
            "update",
            "\"top-right\"",
            Some("0"),
            None,
            Some("eDP-1"),
        ),
        (
            "output-hot-corners",
            "move",
            "",
            Some("0"),
            Some("1"),
            Some("eDP-1"),
        ),
        (
            "output-hot-corners",
            "delete",
            "",
            Some("0"),
            None,
            Some("eDP-1"),
        ),
        (
            "output-modeline",
            "update",
            "\"1600\"",
            Some("1"),
            None,
            Some("eDP-1"),
        ),
        (
            "output-modeline",
            "move",
            "",
            Some("1"),
            Some("1"),
            Some("eDP-1"),
        ),
        (
            "tablet-calibration-matrix",
            "add",
            "[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]",
            None,
            None,
            None,
        ),
        (
            "tablet-calibration-matrix",
            "update",
            "0.5",
            Some("1"),
            None,
            None,
        ),
        (
            "tablet-calibration-matrix",
            "move",
            "",
            Some("0"),
            Some("1"),
            None,
        ),
    ];
    for (kind, action, data, index, to, key) in cases {
        let mut args = Vec::new();
        if let Some(key) = key {
            args.extend(["--key", key]);
        }
        if let Some(index) = index {
            args.extend(["--index", index]);
        }
        if let Some(to) = to {
            args.extend(["--to", to]);
        }
        if !data.is_empty() {
            args.extend(["--data", data]);
        }
        let output = run_item("niri", kind, action, &args, &path);
        assert!(
            output.status.success(),
            "{kind} {action}: {}",
            stderr(&output)
        );
    }
    let output = run_item(
        "niri",
        "touch-calibration-matrix",
        "add",
        &["--data", "[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]"],
        &path,
    );
    assert!(output.status.success(), "{}", stderr(&output));

    let set = run(&[
        "set",
        "niri",
        "--path",
        "switch-events.lid-close",
        "--value",
        "notify-send \"hello world\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));

    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse arrays");
    let values = config.values();
    assert_eq!(
        values.layout_preset_column_widths,
        Some(vec!["proportion 0.5".to_owned()])
    );
    assert_eq!(values.layout_preset_window_heights, None);
    assert_eq!(
        values.switch_events.lid_open,
        Some(vec!["notify-send".to_owned()])
    );
    assert_eq!(
        values.switch_events.lid_close,
        Some(vec!["notify-send".to_owned(), "hello world".to_owned()])
    );
    let output = &values.outputs[0];
    assert_eq!(output.hot_corners.as_ref().unwrap().corners, ["top-right"]);
    let modeline = output.modeline.as_ref().unwrap();
    assert_eq!(modeline[0], "173");
    assert_eq!(modeline[1], "1600");
    assert_eq!(modeline[2], "2048");
    assert_eq!(
        values.input_tablet.calibration_matrix,
        Some(vec![0.5, 1.0, 0.0, 0.0, 1.0, 0.0])
    );
    assert_eq!(
        values.input_touch.calibration_matrix,
        Some(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0])
    );
}

#[test]
fn niri_switch_event_items_cover_lid_close_and_tablet_modes() {
    use desktop_settings_model::niri::NiriConfig;

    let source = b"switch-events {\n    lid-open {\n        spawn \"echo\" \"open\"\n    }\n}\n";
    for (kind, kdl_name) in [
        ("switch-lid-close", "lid-close"),
        ("switch-tablet-mode-on", "tablet-mode-on"),
        ("switch-tablet-mode-off", "tablet-mode-off"),
    ] {
        let path = temp_config(&format!("niri-{kind}"), source);
        let check = |expected: Option<&[&str]>, path: &Path| {
            let config =
                NiriConfig::parse(fs::read_to_string(path).expect("read switch event config"))
                    .expect("parse switch event config");
            let events = &config.values().switch_events;
            assert_eq!(
                events.lid_open,
                Some(vec!["echo".to_owned(), "open".to_owned()]),
                "{kind}: sibling changed"
            );
            let actual = match kind {
                "switch-lid-close" => &events.lid_close,
                "switch-tablet-mode-on" => &events.tablet_mode_on,
                "switch-tablet-mode-off" => &events.tablet_mode_off,
                _ => unreachable!(),
            };
            let expected = expected.map(|items| {
                items
                    .iter()
                    .map(|item| (*item).to_owned())
                    .collect::<Vec<_>>()
            });
            assert_eq!(actual, &expected, "{kind}");
            let other = match kind {
                "switch-lid-close" => (&events.tablet_mode_on, &events.tablet_mode_off),
                "switch-tablet-mode-on" => (&events.lid_close, &events.tablet_mode_off),
                "switch-tablet-mode-off" => (&events.lid_close, &events.tablet_mode_on),
                _ => unreachable!(),
            };
            assert!(other.0.is_none(), "{kind}");
            assert!(other.1.is_none(), "{kind}");
        };

        let add_cmd = run_item("niri", kind, "add", &["--data", "\"cmd\""], &path);
        assert!(add_cmd.status.success(), "{kind}: {}", stderr(&add_cmd));
        let add_arg = run_item("niri", kind, "add", &["--data", "\"arg\""], &path);
        assert!(add_arg.status.success(), "{kind}: {}", stderr(&add_arg));
        check(Some(&["cmd", "arg"]), &path);
        let rendered = fs::read_to_string(&path).expect("read after add");
        assert!(rendered.contains(kdl_name), "{kind}: {rendered}");

        let update = run_item(
            "niri",
            kind,
            "update",
            &["--index", "1", "--data", "\"changed\""],
            &path,
        );
        assert!(update.status.success(), "{kind}: {}", stderr(&update));
        check(Some(&["cmd", "changed"]), &path);

        let moved = run_item("niri", kind, "move", &["--index", "0", "--to", "1"], &path);
        assert!(moved.status.success(), "{kind}: {}", stderr(&moved));
        check(Some(&["changed", "cmd"]), &path);

        let delete_first = run_item("niri", kind, "delete", &["--index", "0"], &path);
        assert!(
            delete_first.status.success(),
            "{kind}: {}",
            stderr(&delete_first)
        );
        check(Some(&["cmd"]), &path);
        let delete_last = run_item("niri", kind, "delete", &["--index", "0"], &path);
        assert!(
            delete_last.status.success(),
            "{kind}: {}",
            stderr(&delete_last)
        );
        check(None, &path);
        let rendered = fs::read_to_string(&path).expect("read after delete");
        assert!(!rendered.contains(kdl_name), "{kind}: {rendered}");
    }
}

#[test]
fn niri_cli_rejects_invalid_new_values_and_missing_match() {
    let path = temp_config("niri-invalid-new", b"layout {\n    gaps 8\n}\n");
    for (key, value) in [
        ("layout.tab-indicator.length.total-proportion", "NaN"),
        ("layout.tab-indicator.length.total-proportion", "2.0"),
        ("layout.preset-column-widths", "fixed 1.5"),
        ("layout.preset-column-widths", "proportion inf"),
        ("animations.window-open.curve", "\"cubic-bezier\""),
        ("screenshot-path", "\"bad\u{7}path\""),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!output.status.success(), "accepted {key}={value}");
    }
    let missing_match = run_item(
        "niri",
        "window-rules",
        "add",
        &["--data", "{\"opacity\":0.5}"],
        &path,
    );
    assert!(!missing_match.status.success());
    let missing_namespace = run_item(
        "niri",
        "layer-rules",
        "add",
        &["--data", "{\"opacity\":0.5}"],
        &path,
    );
    assert!(!missing_namespace.status.success());
}

#[test]
fn niri_validate_accepts_rendered_new_schema_config() {
    let path = temp_config(
        "niri-real-validate",
        b"layout {\n    gaps 8\n}\nwindow-rule {\n    match app-id=\"firefox\"\n}\n",
    );
    for (key, value) in [
        ("layout.shadow.draw-behind-window", "false"),
        ("input.touchpad.drag", "true"),
        ("layout.border.active-color", "\"#ff0000\""),
        ("layout.focus-ring.inactive-color", "\"#00ff00\""),
        ("input.touch.map-to-output", "\"eDP-1\""),
        ("input.touch.calibration-matrix", "1,0,0,0,1,0"),
    ] {
        let set = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(set.status.success(), "{key}: {}", stderr(&set));
    }
    let add = run_item(
        "niri",
        "window-rules",
        "update",
        &[
            "--key",
            "firefox",
            "--data",
            "{\"border_width\":2,\"border_active_color\":\"#ff0000\",\"focus_ring_width\":3,\"focus_ring_active_color\":\"#abcdef\"}",
        ],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let validate = run(&["validate", "niri", "--config", path.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));
}

#[test]
fn apps_rejects_invalid_mime_type() {
    let home = prefs_home("apps-mime-validation");
    let apps = home.join(".local/share/applications");
    fs::create_dir_all(&apps).expect("create apps");
    fs::write(
        apps.join("firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox\nMimeType=text/html;\n",
    )
    .unwrap();
    for bad in [
        "text/html\n[Added Associations]",
        "text/html=evil",
        "noslash",
    ] {
        let output = run_with_home(
            &["apps", "set", "--type", bad, "--desktop", "firefox.desktop"],
            &home,
        );
        assert!(!output.status.success(), "accepted {bad:?}");
    }
}

#[test]
fn raffi_runs_every_general_setting_from_cli() {
    let path = temp_config(
        "raffi-all-general",
        b"general:\n  theme: dark\n  theme_colors:\n    accent: \"#111111\"\n",
    );
    for (key, value) in [
        ("general.ui_type", "native"),
        ("general.default_script_shell", "bash"),
        ("general.no_icons", "true"),
        ("general.blur", "false"),
        ("general.renderer", "gpu"),
        ("general.main_view_chips", "keyword"),
        ("general.clipboard_history", "cliphist"),
        ("general.show_tips", "false"),
        ("general.vim_mode", "true"),
        (
            "general.fallbacks",
            "[addons.terminal, addons.web_searches]",
        ),
        ("general.terminal_classes", "[Alacritty, kitty]"),
        ("general.main_view.entries", "[launchers, windows]"),
        ("general.main_view.exclude", "[clipboard]"),
    ] {
        let output = run(&[
            "set",
            "raffi",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{key}: {}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).unwrap();
    for marker in ["ui_type", "terminal_classes", "main_view", "fallbacks"] {
        assert!(rendered.contains(marker), "{marker}: {rendered}");
    }
}

#[test]
fn veila_set_validates_typed_paths_ranges_and_control_chars() {
    use desktop_settings_model::veila::VeilaConfig;

    let path = temp_config("veila-typed-set", b"theme = \"normandy\"\n");
    for (key, value) in [
        ("visuals.grid.major_every", "4"),
        ("visuals.input.font_size", "16"),
        ("idle.lock_after_seconds", "600"),
    ] {
        let output = run(&[
            "set",
            "veila",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{key}: {}", stderr(&output));
    }
    let invalid = [
        ("unknown.path", "1"),
        ("visuals.input.unknown", "1"),
        ("visuals.grid.major_every", "300"),
        ("visuals.input.width", "70000"),
        ("visuals.input.x", "40000"),
        ("idle.lock_after_seconds", "nan"),
        ("theme", "\"bad\u{7}theme\""),
        ("idle.enabled", "\"yes\""),
    ];
    for (key, value) in invalid {
        let output = run(&[
            "set",
            "veila",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert_eq!(output.status.code(), Some(2), "accepted {key}={value}");
    }
    let values = VeilaConfig::parse(fs::read_to_string(&path).unwrap())
        .expect("parse Veila")
        .into_values();
    assert_eq!(values.theme.as_deref(), Some("normandy"));
    assert_eq!(
        values
            .visuals
            .as_ref()
            .and_then(|visuals| visuals.grid.as_ref())
            .and_then(|grid| grid.major_every),
        Some(4)
    );
    assert_eq!(
        values
            .idle
            .as_ref()
            .and_then(|idle| idle.lock_after_seconds),
        Some(600)
    );
}

#[test]
fn veila_colors_and_closed_enums_validate_in_cli() {
    use desktop_settings_model::veila::{Color, VeilaConfig};

    let path = temp_config(
        "veila-colors-enums",
        b"# keep\n[background]\nmode = \"solid\"\n\n[[visuals.backdrop]]\nname = \"card\"\n\n[[visuals.layer]]\nname = \"header\"\n",
    );
    for (key, value) in [
        ("background.color", "[24, 30, 42]"),
        ("background.tint", "[10, 20, 30, 180]"),
        ("background.gradient.top_left", "[1, 2, 3]"),
        ("background.radial.edge", "\"rgba(1, 2, 3, 0.5)\""),
        ("background.layered.base.color", "[ 200, 100, 50 ]"),
        ("visuals.input.background_color", "[1, 2, 3]"),
        ("visuals.input.border_color", "\"rgb(1, 2, 3)\""),
        ("visuals.palette.foreground", "\"#01020304\""),
        ("visuals.palette.muted", "[4, 5, 6]"),
    ] {
        let output = run(&[
            "set",
            "veila",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{key}: {}", stderr(&output));
    }
    let rendered = fs::read_to_string(&path).expect("read Veila colors");
    for marker in [
        "color = [24, 30, 42]",
        "tint = [10, 20, 30, 180]",
        "top_left = [1, 2, 3]",
        "edge = \"rgba(1, 2, 3, 0.5)\"",
        "color = [200, 100, 50]",
        "foreground = \"#01020304\"",
        "muted = [4, 5, 6]",
        "# keep",
    ] {
        assert!(rendered.contains(marker), "{marker}: {rendered}");
    }
    let values = VeilaConfig::parse(&rendered)
        .expect("parse Veila colors")
        .into_values();
    let background = values.background.as_ref().expect("background");
    assert_eq!(background.color, Some(Color::Array(vec![24, 30, 42])));
    assert_eq!(background.tint, Some(Color::Array(vec![10, 20, 30, 180])));
    assert_eq!(
        background.gradient.as_ref().unwrap().top_left,
        Some(Color::Array(vec![1, 2, 3]))
    );
    assert_eq!(
        background.radial.as_ref().unwrap().edge,
        Some(Color::String("rgba(1, 2, 3, 0.5)".to_owned()))
    );
    assert_eq!(
        background
            .layered
            .as_ref()
            .unwrap()
            .base
            .as_ref()
            .unwrap()
            .color,
        Some(Color::Array(vec![200, 100, 50]))
    );
    let visuals = values.visuals.as_ref().expect("visuals");
    assert_eq!(
        visuals.input.as_ref().unwrap().background_color,
        Some(Color::Array(vec![1, 2, 3]))
    );
    assert_eq!(
        visuals.input.as_ref().unwrap().border_color,
        Some(Color::String("rgb(1, 2, 3)".to_owned()))
    );
    assert_eq!(
        visuals.palette.as_ref().unwrap().foreground,
        Some(Color::String("#01020304".to_owned()))
    );
    assert_eq!(
        visuals.palette.as_ref().unwrap().muted,
        Some(Color::Array(vec![4, 5, 6]))
    );

    let enum_sets: &[(&str, &[&str])] = &[
        (
            "background.mode",
            &["bundled", "file", "gradient", "layered", "radial", "solid"],
        ),
        (
            "background.scaling",
            &["fill", "fit", "center", "tile", "stretch"],
        ),
        ("background.slideshow.order", &["sequence", "random"]),
        ("background.slideshow.mode", &["timed", "lock_only"]),
        (
            "background.layered.base.mode",
            &["gradient", "radial", "solid"],
        ),
        ("weather.unit", &["celsius", "fahrenheit"]),
        ("visuals.input.reveal_mode", &["input", "full"]),
        ("visuals.input.font_style", &["normal", "italic"]),
        ("visuals.input.halign", &["center", "left", "right"]),
        ("visuals.input.valign", &["top", "center", "bottom"]),
        ("visuals.username.font_style", &["normal", "italic"]),
        ("visuals.clock.font_style", &["normal", "italic"]),
        ("visuals.clock.style", &["standard", "stacked"]),
        ("visuals.clock.format", &["24h", "12h"]),
        (
            "visuals.date.format",
            &[
                "long",
                "iso",
                "dmy-dots",
                "ymd-dots",
                "mdy-slash",
                "dmy-slash",
                "short",
            ],
        ),
        ("visuals.date.font_style", &["normal", "italic"]),
        ("visuals.reveal.mode", &["shown", "hidden"]),
        ("visuals.reveal.font_style", &["normal", "italic"]),
        ("visuals.status.mode", &["inline", "external", "hidden"]),
        (
            "visuals.weather.temperature.font_style",
            &["normal", "italic"],
        ),
        ("visuals.weather.location.font_style", &["normal", "italic"]),
        (
            "visuals.now_playing.artist.font_style",
            &["normal", "italic"],
        ),
        (
            "visuals.now_playing.title.font_style",
            &["normal", "italic"],
        ),
        ("visuals.outputs.ui_mode", &["all", "single"]),
    ];
    for (key, accepted) in enum_sets {
        for value in *accepted {
            let quoted = format!("\"{value}\"");
            let output = run(&[
                "set",
                "veila",
                "--path",
                key,
                "--value",
                &quoted,
                "--config",
                path.to_str().unwrap(),
            ]);
            assert!(
                output.status.success(),
                "{key}={value}: {}",
                stderr(&output)
            );
        }
        let invalid = run(&[
            "set",
            "veila",
            "--path",
            key,
            "--value",
            "\"bogus\"",
            "--config",
            path.to_str().unwrap(),
        ]);
        assert_eq!(invalid.status.code(), Some(2), "accepted invalid {key}");
    }

    for (key, value) in [
        ("background.color", "\"#12345\""),
        ("background.color", "\"#GGGGGG\""),
        ("background.color", "\"rgb(256, 0, 0)\""),
        ("background.color", "\"rgba(1, 2, 3, nan)\""),
        ("background.color", "[1, 2]"),
        ("background.color", "[1, 2, 256]"),
        ("background.color", "[1, 2, 3, 4, 5]"),
        ("background.tint", "\"#1234567\""),
        ("visuals.palette.foreground", "[1.0, 2, 3]"),
    ] {
        let output = run(&[
            "set",
            "veila",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "accepted invalid {key}={value}"
        );
    }

    for (data, expected_success) in [
        ("{\"mode\":\"solid\",\"show_when\":\"weather\"}", true),
        ("{\"show_when\":\"bogus\"}", false),
        ("{\"mode\":\"blurred\"}", false),
        ("{\"halign\":\"middle\"}", false),
        ("{\"valign\":\"bottomless\"}", false),
    ] {
        let output = run_item(
            "veila",
            "visuals-backdrop",
            "update",
            &["--key", "card", "--data", data],
            &path,
        );
        assert_eq!(
            output.status.success(),
            expected_success,
            "{data}: {}",
            stderr(&output)
        );
    }
    for (data, expected_success) in [
        ("{\"kind\":\"icon\",\"font_style\":\"italic\"}", true),
        ("{\"kind\":\"shape\"}", false),
        ("{\"font_style\":\"bold\"}", false),
        ("{\"halign\":\"middle\"}", false),
        ("{\"valign\":\"bottomless\"}", false),
    ] {
        let output = run_item(
            "veila",
            "visuals-layer",
            "update",
            &["--key", "header", "--data", data],
            &path,
        );
        assert_eq!(
            output.status.success(),
            expected_success,
            "{data}: {}",
            stderr(&output)
        );
    }
    let blob = run_item(
        "veila",
        "layered-blobs",
        "add",
        &["--data", "{\"color\":[24,30,42]}"],
        &path,
    );
    assert!(blob.status.success(), "{}", stderr(&blob));
    let rendered = fs::read_to_string(&path).expect("read Veila after items");
    assert!(rendered.contains("color = [24, 30, 42]"), "{rendered}");
    let values = VeilaConfig::parse(&rendered)
        .expect("parse Veila after items")
        .into_values();
    assert_eq!(
        values
            .background
            .as_ref()
            .unwrap()
            .layered
            .as_ref()
            .unwrap()
            .blobs[0]
            .color,
        Some(Color::Array(vec![24, 30, 42]))
    );

    let apply_bad_enum = run(&[
        "apply",
        "veila",
        "--data",
        "{\"background\":{\"mode\":\"bogus\"}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(apply_bad_enum.status.code(), Some(2));
    let apply_bad_color = run(&[
        "apply",
        "veila",
        "--data",
        "{\"background\":{\"color\":\"#12345\"}}",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(apply_bad_color.status.code(), Some(2));

    let invalid_color_path = temp_config(
        "veila-invalid-color-read",
        b"[background]\ncolor = \"#12345\" # INVALID\n",
    );
    let invalid_color = run(&[
        "validate",
        "veila",
        "--config",
        invalid_color_path.to_str().unwrap(),
    ]);
    assert!(
        !invalid_color.status.success(),
        "accepted invalid color read"
    );
    let invalid_enum_path = temp_config(
        "veila-invalid-enum-read",
        b"[background]\nmode = \"bogus\" # INVALID\n",
    );
    let invalid_enum = run(&[
        "validate",
        "veila",
        "--config",
        invalid_enum_path.to_str().unwrap(),
    ]);
    assert!(!invalid_enum.status.success(), "accepted invalid enum read");
}

#[test]
fn veila_named_list_adds_require_identity_and_blobs_stay_indexed() {
    let path = temp_config("veila-named-add", b"[background]\nmode = \"file\"\n");
    for (kind, data) in [
        ("background-outputs", "{\"path\":\"/x.png\"}"),
        ("background-outputs", "{\"name\":\"\",\"path\":\"/x.png\"}"),
    ] {
        let output = run_item("veila", kind, "add", &["--data", data], &path);
        assert_eq!(output.status.code(), Some(2), "accepted {kind} {data}");
    }
    let output = run_item(
        "veila",
        "background-outputs",
        "add",
        &["--data", "{\"name\":\"eDP-1\",\"path\":\"/x.png\"}"],
        &path,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let output = run_item(
        "veila",
        "background-outputs",
        "update",
        &["--key", "eDP-1", "--data", "{\"name\":\"\"}"],
        &path,
    );
    assert_eq!(output.status.code(), Some(2));
    let output = run_item(
        "veila",
        "layered-blobs",
        "add",
        &["--data", "{\"color\":\"#ffffff\"}"],
        &path,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let output = run_item(
        "veila",
        "visuals-backdrop",
        "add",
        &["--data", "{\"name\":\"card\",\"enabled\":true}"],
        &path,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let unnamed_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "add",
        &["--data", "{\"enabled\":true}"],
        &path,
    );
    assert!(
        unnamed_backdrop.status.success(),
        "{}",
        stderr(&unnamed_backdrop)
    );
    let update_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "update",
        &["--index", "1", "--data", "{\"blur_strength\":12}"],
        &path,
    );
    assert!(
        update_backdrop.status.success(),
        "{}",
        stderr(&update_backdrop)
    );
    let output = run_item(
        "veila",
        "visuals-layer",
        "add",
        &["--data", "{\"name\":\"header\",\"kind\":\"icon\"}"],
        &path,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let unnamed_layer = run_item(
        "veila",
        "visuals-layer",
        "add",
        &["--data", "{\"kind\":\"icon\",\"z\":3}"],
        &path,
    );
    assert!(unnamed_layer.status.success(), "{}", stderr(&unnamed_layer));
    let update_layer = run_item(
        "veila",
        "visuals-layer",
        "update",
        &["--index", "1", "--data", "{\"font_size\":22}"],
        &path,
    );
    assert!(update_layer.status.success(), "{}", stderr(&update_layer));
    let rendered = fs::read_to_string(&path).expect("read unnamed rows");
    assert!(rendered.contains("blur_strength = 12"), "{rendered}");
    assert!(rendered.contains("font_size = 22"), "{rendered}");
    let delete_backdrop = run_item(
        "veila",
        "visuals-backdrop",
        "delete",
        &["--index", "1"],
        &path,
    );
    assert!(
        delete_backdrop.status.success(),
        "{}",
        stderr(&delete_backdrop)
    );
    let delete_layer = run_item("veila", "visuals-layer", "delete", &["--index", "1"], &path);
    assert!(delete_layer.status.success(), "{}", stderr(&delete_layer));
    let rendered = fs::read_to_string(&path).expect("read after unnamed delete");
    assert_eq!(rendered.matches("[[visuals.backdrop]]").count(), 1);
    assert_eq!(rendered.matches("[[visuals.layer]]").count(), 1);
    assert!(!rendered.contains("blur_strength = 12"), "{rendered}");
    assert!(!rendered.contains("font_size = 22"), "{rendered}");
}

#[test]
fn niri_calibration_matrix_items_require_six_finite_values() {
    let path = temp_config(
        "niri-calibration-items",
        b"input {\n    tablet {\n    }\n    touch {\n    }\n}\n",
    );
    for kind in ["tablet-calibration-matrix", "touch-calibration-matrix"] {
        let single = run_item("niri", kind, "add", &["--data", "1.0"], &path);
        assert_eq!(
            single.status.code(),
            Some(2),
            "{kind} accepted single value"
        );
        let array = run_item(
            "niri",
            kind,
            "add",
            &["--data", "[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]"],
            &path,
        );
        assert!(array.status.success(), "{}", stderr(&array));
    }
    let invalid_number = run_item(
        "niri",
        "touch-calibration-matrix",
        "add",
        &["--data", "NaN"],
        &path,
    );
    assert_eq!(invalid_number.status.code(), Some(2));
    let update = run_item(
        "niri",
        "tablet-calibration-matrix",
        "update",
        &["--index", "1", "--data", "0.5"],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let moved = run_item(
        "niri",
        "tablet-calibration-matrix",
        "move",
        &["--index", "0", "--to", "1"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let delete = run_item(
        "niri",
        "tablet-calibration-matrix",
        "delete",
        &["--index", "0"],
        &path,
    );
    assert_eq!(delete.status.code(), Some(2));
}

#[test]
fn niri_gradients_springs_cubic_shader_and_output_mode_cli() {
    use desktop_settings_model::niri::NiriConfig;

    let source = b"layout {\n    gaps 8\n}\nanimations {\n    off\n}\noutput \"eDP-1\" {\n}\n";
    let path = temp_config("niri-deferred-cli", source);
    let cases = [
        ("layout.border.active-gradient.from", "\"#ff0000\""),
        ("layout.border.active-gradient.to", "\"#0000ff\""),
        ("layout.border.active-gradient.angle", "90"),
        (
            "layout.border.active-gradient.relative-to",
            "\"workspace-view\"",
        ),
        ("layout.border.active-gradient.in", "\"oklch longer hue\""),
        ("layout.focus-ring.inactive-gradient.from", "\"#111111\""),
        ("layout.focus-ring.inactive-gradient.to", "\"#222222\""),
        ("layout.tab-indicator.active-gradient.from", "\"#123456\""),
        ("layout.tab-indicator.active-gradient.to", "\"#abcdef\""),
        (
            "layout.insert-hint.gradient",
            "from=\"#ff0000\" to=\"#00ff00\" in=\"oklab\"",
        ),
        ("animations.workspace-switch.spring.damping-ratio", "0.8"),
        ("animations.workspace-switch.spring.stiffness", "900"),
        ("animations.workspace-switch.spring.epsilon", "0.001"),
        ("animations.window-open.spring.damping-ratio", "0.6"),
        ("animations.window-open.spring.stiffness", "700"),
        ("animations.window-open.spring.epsilon", "0.002"),
        ("animations.window-open.custom-shader", "\"open.glsl\""),
        (
            "animations.window-close.curve",
            "\"cubic-bezier\" 0.1 0.2 0.3 1.0",
        ),
        ("animations.window-resize.custom-shader", "\"resize.glsl\""),
        ("animations.on", "true"),
    ];
    for (key, value) in cases {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "path {key}: {}", stderr(&output));
    }
    let mode = run_item(
        "niri",
        "outputs",
        "update",
        &[
            "--key",
            "eDP-1",
            "--data",
            "{\"mode\":\"1920x1080@100\",\"mode_custom\":true}",
        ],
        &path,
    );
    assert!(mode.status.success(), "{}", stderr(&mode));

    let rendered = fs::read_to_string(&path).expect("read deferred cli");
    assert!(
        rendered.contains("mode custom=true \"1920x1080@100\""),
        "{rendered}"
    );
    assert!(rendered.contains("curve \"cubic-bezier\""), "{rendered}");
    assert!(rendered.contains("    on\n"), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse deferred cli");
    let values = config.values();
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
    assert_eq!(values.animations_on, Some(true));
    assert_eq!(values.animations_off, None);
    let spring = values
        .animations_workspace_switch
        .spring
        .as_ref()
        .expect("workspace spring");
    assert_eq!(spring.damping_ratio, Some(0.8));
    assert_eq!(spring.stiffness, Some(900));
    assert_eq!(spring.epsilon, Some(0.001));
    assert_eq!(
        values.animations_window_open_custom_shader.as_deref(),
        Some("open.glsl")
    );
    assert_eq!(
        values.animations_window_close_curve.as_deref(),
        Some("cubic-bezier 0.1 0.2 0.3 1")
    );
    assert_eq!(
        values.animations_window_resize.custom_shader.as_deref(),
        Some("resize.glsl")
    );
    assert_eq!(values.outputs[0].mode.as_deref(), Some("1920x1080@100"));
    assert_eq!(values.outputs[0].mode_custom, Some(true));
}

#[test]
fn niri_cli_rejects_invalid_deferred_values_and_fixes_modeline_shape() {
    use desktop_settings_model::niri::NiriConfig;

    let source = b"layout {\n    gaps 8\n}\noutput \"eDP-1\" {\n}\n";
    let path = temp_config("niri-deferred-invalid", source);
    for (key, value) in [
        ("layout.border.active-gradient.in", "\"srgb shorter hue\""),
        ("layout.border.active-gradient.relative-to", "\"edge\""),
        ("layout.border.active-gradient.angle", "40000"),
        ("animations.window-open.spring.damping-ratio", "0.05"),
        ("animations.window-open.spring.stiffness", "0"),
        ("animations.window-open.spring.epsilon", "0.2"),
        ("animations.window-open.curve", "\"cubic-bezier\""),
        (
            "animations.window-open.curve",
            "\"cubic-bezier\" 1.5 0.2 0.3 1.0",
        ),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!output.status.success(), "accepted {key}={value}");
    }
    let invalid_mode = run_item(
        "niri",
        "outputs",
        "update",
        &[
            "--key",
            "eDP-1",
            "--data",
            "{\"mode\":\"1920x1080\",\"mode_custom\":true}",
        ],
        &path,
    );
    assert!(!invalid_mode.status.success());
    let single = run_item(
        "niri",
        "output-modeline",
        "add",
        &["--key", "eDP-1", "--data", "\"173\""],
        &path,
    );
    assert!(!single.status.success());
    assert!(stderr(&single).contains("11"));
    let add = run_item(
        "niri",
        "output-modeline",
        "add",
        &[
            "--key",
            "eDP-1",
            "--data",
            "[\"173\",\"1920\",\"2048\",\"2248\",\"2576\",\"1080\",\"1083\",\"1088\",\"1120\",\"-hsync\",\"+vsync\"]",
        ],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let delete = run_item(
        "niri",
        "output-modeline",
        "delete",
        &["--key", "eDP-1", "--index", "0"],
        &path,
    );
    assert!(!delete.status.success());
    assert!(stderr(&delete).contains("fixed 11-argument"));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse valid config");
    assert_eq!(
        config.values().outputs[0].modeline.as_ref().unwrap().len(),
        11
    );
    assert_eq!(config.values().outputs[0].mode_custom, None);

    let spring_source = b"layout {\n    gaps 8\n}\nanimations {\n    window-open {\n        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001\n    }\n}\n";
    let spring_path = temp_config("niri-spring-conflict", spring_source);
    let conflict = run(&[
        "set",
        "niri",
        "--path",
        "animations.window-open.curve",
        "--value",
        "\"linear\"",
        "--config",
        spring_path.to_str().unwrap(),
    ]);
    assert!(!conflict.status.success());
}

#[test]
fn niri_cli_window_rule_gradients_round_trip() {
    use desktop_settings_model::niri::NiriConfig;

    let source = b"layout {\n    gaps 8\n}\nwindow-rule {\n    match app-id=\"firefox\"\n    opacity 0.9\n}\n";
    let path = temp_config("niri-rule-gradients", source);
    let update = run_item(
        "niri",
        "window-rules",
        "update",
        &[
            "--key",
            "firefox",
            "--data",
            "{\"border_active_gradient\":{\"from\":\"#000000\",\"to\":\"#ffffff\",\"angle\":90,\"relative_to\":\"window\",\"in\":\"srgb-linear\"},\"tab_indicator\":{\"urgent_gradient\":{\"from\":\"#111111\",\"to\":\"#222222\",\"in\":\"oklch longer hue\"}}}",
        ],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let rendered = fs::read_to_string(&path).expect("read rule gradients");
    assert!(
        rendered.contains("active-gradient from=\"#000000\" to=\"#ffffff\" angle=90"),
        "{rendered}"
    );
    assert!(rendered.contains("in=\"oklch longer hue\""), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse rule gradients");
    let rule = &config.values().window_rules[0];
    assert_eq!(
        rule.border_active_gradient
            .as_ref()
            .and_then(|gradient| gradient.in_.as_deref()),
        Some("srgb-linear")
    );
    assert_eq!(
        rule.tab_indicator
            .as_ref()
            .and_then(|tab| tab.urgent_gradient.as_ref())
            .and_then(|gradient| gradient.in_.as_deref()),
        Some("oklch longer hue")
    );
    let invalid = run_item(
        "niri",
        "window-rules",
        "update",
        &[
            "--key",
            "firefox",
            "--data",
            "{\"border_inactive_gradient\":{\"from\":\"#000000\"}}",
        ],
        &path,
    );
    assert!(!invalid.status.success());
}

#[test]
fn niri_cli_clears_spring_and_switches_to_easing() {
    use desktop_settings_model::niri::NiriConfig;

    let source = b"animations {\n    workspace-switch {\n        spring damping-ratio=1.0 stiffness=1000 epsilon=0.0001\n    }\n    window-open {\n        spring damping-ratio=0.6 stiffness=900 epsilon=0.001\n    }\n}\n";
    let path = temp_config("niri-clear-spring-cli", source);
    let mixed = run(&[
        "set",
        "niri",
        "--path",
        "animations.window-open.curve",
        "--value",
        "\"linear\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(!mixed.status.success(), "mixed spring and easing must fail");
    let clear = run(&[
        "set",
        "niri",
        "--path",
        "animations.workspace-switch.spring",
        "--value",
        "",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(clear.status.success(), "{}", stderr(&clear));
    for (key, value) in [
        ("animations.workspace-switch.curve", "\"linear\""),
        ("animations.workspace-switch.duration-ms", "120"),
        ("animations.window-open.spring", "none"),
        ("animations.window-open.curve", "\"ease-out-quad\""),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{key}: {}", stderr(&output));
    }
    let invalid = run(&[
        "set",
        "niri",
        "--path",
        "animations.window-open.spring",
        "--value",
        "\"keep\"",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(!invalid.status.success());
    let rendered = fs::read_to_string(&path).expect("read cleared spring config");
    assert!(!rendered.contains("spring"), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse cleared spring config");
    let values = config.values();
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
fn niri_cli_modeline_string_uses_shell_quoting() {
    use desktop_settings_model::niri::NiriConfig;

    let path = temp_config("niri-modeline-quote-cli", b"output \"eDP-1\" {\n}\n");
    let add = run_item(
        "niri",
        "output-modeline",
        "add",
        &[
            "--key",
            "eDP-1",
            "--data",
            r#""173 1920 2048 2248 2576 1080 1083 1088 1120 \"-hsync\" +vsync""#,
        ],
        &path,
    );
    assert!(add.status.success(), "{}", stderr(&add));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap())
        .expect("parse quoted modeline output");
    let modeline = config.values().outputs[0]
        .modeline
        .as_ref()
        .expect("modeline");
    assert_eq!(modeline.len(), 11);
    assert_eq!(modeline[9], "-hsync");
    assert_eq!(modeline[10], "+vsync");
}

#[test]
fn niri_item_update_existing_gradient_and_output_uses_canonical_keys() {
    use desktop_settings_model::niri::NiriConfig;

    let source = "output \"eDP-1\" {\n    mode \"1920x1080@100\"\n}\nwindow-rule {\n    match app-id=\"firefox\"\n    border {\n        active-gradient from=\"#000000\" to=\"#ffffff\" in=\"srgb\" angle=90\n    }\n}\n";
    let path = temp_config("niri-item-canonical-update", source.as_bytes());
    let gradient = run_item(
        "niri",
        "window-rules",
        "update",
        &[
            "--key",
            "firefox",
            "--data",
            "{\"border_active_gradient\":{\"in\":\"oklab\"}}",
        ],
        &path,
    );
    assert!(gradient.status.success(), "{}", stderr(&gradient));
    let output = run_item(
        "niri",
        "outputs",
        "update",
        &["--key", "eDP-1", "--data", "{\"mode_custom\":true}"],
        &path,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let rendered = fs::read_to_string(&path).expect("read canonical update");
    assert!(
        rendered.contains("mode custom=true \"1920x1080@100\""),
        "{rendered}"
    );
    let config = NiriConfig::parse(&rendered).expect("parse canonical update");
    let values = config.values();
    let rule = &values.window_rules[0];
    let gradient = rule
        .border_active_gradient
        .as_ref()
        .expect("existing gradient");
    assert_eq!(gradient.from.as_deref(), Some("#000000"));
    assert_eq!(gradient.to.as_deref(), Some("#ffffff"));
    assert_eq!(gradient.angle, Some(90));
    assert_eq!(gradient.in_.as_deref(), Some("oklab"));
    assert_eq!(values.outputs[0].mode_custom, Some(true));
}

#[test]
fn stasis_profile_rename_preserves_body_comments_and_unknowns() {
    let path = temp_config(
        "stasis-profile-rename",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  # keep gaming comment\n  mode \"overlay\"\n  unknown_key \"keep me\"\n  mystery:\n    alpha 1\n  end\n  monitor_games true\nend\n\nwork:\n  mode \"fresh\"\nend\n",
    );
    let rename = run_item(
        "stasis",
        "profiles",
        "rename",
        &["--key", "gaming", "--data", "\"travel\""],
        &path,
    );
    assert!(rename.status.success(), "{}", stderr(&rename));
    let rendered = fs::read_to_string(&path).expect("read renamed profile");
    assert!(rendered.contains("travel:"));
    assert!(!rendered.contains("gaming:"));
    assert_eq!(rendered.matches("travel:").count(), 1);
    assert!(rendered.contains("# keep gaming comment"));
    assert!(rendered.contains("unknown_key \"keep me\""));
    assert!(rendered.contains("mystery:"));
    assert!(rendered.contains("alpha 1"));
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered).expect("parse");
    let travel = config
        .values()
        .profiles
        .get("travel")
        .expect("travel profile");
    assert_eq!(travel.mode.as_deref(), Some("overlay"));
    assert_eq!(travel.values.monitor_games, Some(true));
    assert!(config.values().profiles.contains_key("work"));

    let before = fs::read(&path).expect("read before errors");
    let invalid = run_item(
        "stasis",
        "profiles",
        "rename",
        &["--key", "travel", "--data", "\"bad name\""],
        &path,
    );
    assert_eq!(invalid.status.code(), Some(2));
    assert!(stderr(&invalid).contains("invalid Stasis profile name"));
    assert_eq!(fs::read(&path).expect("read after invalid"), before);
    let duplicate = run_item(
        "stasis",
        "profiles",
        "rename",
        &["--key", "travel", "--data", "\"work\""],
        &path,
    );
    assert_eq!(duplicate.status.code(), Some(2));
    assert!(stderr(&duplicate).contains("work already exists"));
    assert_eq!(fs::read(&path).expect("read after duplicate"), before);
    let ghost = run_item(
        "stasis",
        "profiles",
        "rename",
        &["--key", "ghost", "--data", "\"ghost\""],
        &path,
    );
    assert_eq!(ghost.status.code(), Some(2));
    assert!(
        stderr(&ghost).contains("ghost not found"),
        "{}",
        stderr(&ghost)
    );
    assert_eq!(fs::read(&path).expect("read after ghost rename"), before);
}

#[test]
fn stasis_profile_add_without_data_defaults_to_overlay_and_blocks_collisions() {
    let path = temp_config(
        "stasis-profile-add",
        b"default:\n  monitor_games true\nend\n\nextra:\n  alpha 1\nend\n",
    );
    let add = run_item("stasis", "profiles", "add", &["--key", "quick"], &path);
    assert!(add.status.success(), "{}", stderr(&add));
    let config = desktop_settings_model::stasis::StasisConfig::parse(
        fs::read_to_string(&path).expect("read added profile"),
    )
    .expect("parse added profile");
    assert_eq!(
        config
            .values()
            .profiles
            .get("quick")
            .expect("quick profile")
            .mode
            .as_deref(),
        Some("overlay")
    );

    let before = fs::read(&path).expect("read before collision");
    let collide_add = run_item("stasis", "profiles", "add", &["--key", "extra"], &path);
    assert_eq!(collide_add.status.code(), Some(2));
    assert!(stderr(&collide_add).contains("top-level block extra already exists"));
    assert_eq!(fs::read(&path).expect("read after add collision"), before);

    let collide_rename = run_item(
        "stasis",
        "profiles",
        "rename",
        &["--key", "quick", "--data", "\"extra\""],
        &path,
    );
    assert_eq!(collide_rename.status.code(), Some(2));
    assert!(stderr(&collide_rename).contains("top-level block extra already exists"));
    assert_eq!(
        fs::read(&path).expect("read after rename collision"),
        before
    );
    let rendered = fs::read_to_string(&path).expect("read collision file");
    assert_eq!(rendered.matches("extra:").count(), 1);
}

#[test]
fn stasis_profile_scoped_lists_actions_and_chassis_items() {
    let path = temp_config(
        "stasis-profile-items",
        b"default:\n  monitor_games true\nend\n\ngaming:\n  # keep profile comment\n  mode \"overlay\"\n  unknown_key \"keep me\"\nend\n",
    );
    for (kind, item) in [
        ("game-blacklist", "\"chess\""),
        ("extra-games", "\"osu\""),
        ("media-blacklist", "\"vlc\""),
        ("inhibit-apps", "\"mpv\""),
        ("inhibit-apps", "\"vlc\""),
        ("suspend-inhibit-apps", "\"handbrake\""),
        ("suspend-inhibit-media", "\"spotify\""),
    ] {
        let add = run_item(
            "stasis",
            kind,
            "add",
            &["--profile", "gaming", "--data", item],
            &path,
        );
        assert!(add.status.success(), "{kind}: {}", stderr(&add));
    }
    let update = run_item(
        "stasis",
        "inhibit-apps",
        "update",
        &[
            "--profile",
            "gaming",
            "--key",
            "vlc",
            "--data",
            "\"spotify\"",
        ],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let moved = run_item(
        "stasis",
        "inhibit-apps",
        "move",
        &["--profile", "gaming", "--key", "spotify", "--to", "0"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let deleted = run_item(
        "stasis",
        "inhibit-apps",
        "delete",
        &["--profile", "gaming", "--key", "mpv"],
        &path,
    );
    assert!(deleted.status.success(), "{}", stderr(&deleted));

    for (kind, data) in [
        (
            "action-blocks",
            "{\"name\":\"early_dpms\",\"timeout\":120,\"command\":\"dpms off\"}",
        ),
        (
            "ac-action-blocks",
            "{\"name\":\"suspend\",\"timeout\":300,\"command\":\"systemctl suspend\"}",
        ),
        (
            "battery-action-blocks",
            "{\"name\":\"dpms\",\"timeout\":30,\"command\":\"dpms off\"}",
        ),
    ] {
        let add = run_item(
            "stasis",
            kind,
            "add",
            &["--profile", "gaming", "--data", data],
            &path,
        );
        assert!(add.status.success(), "{kind}: {}", stderr(&add));
    }
    let action_update = run_item(
        "stasis",
        "action-blocks",
        "update",
        &[
            "--profile",
            "gaming",
            "--key",
            "early_dpms",
            "--data",
            "{\"resume_command\":\"dpms on\"}",
        ],
        &path,
    );
    assert!(action_update.status.success(), "{}", stderr(&action_update));
    let action_delete = run_item(
        "stasis",
        "action-blocks",
        "delete",
        &["--profile", "gaming", "--key", "early_dpms"],
        &path,
    );
    assert!(action_delete.status.success(), "{}", stderr(&action_delete));
    let profile_set = run(&[
        "set",
        "stasis",
        "--path",
        "profiles.gaming.debounce_seconds",
        "--value",
        "12",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(profile_set.status.success(), "{}", stderr(&profile_set));
    let profile_chassis_set = run(&[
        "set",
        "stasis",
        "--path",
        "profiles.gaming.ac.suspend.timeout",
        "--value",
        "600",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(
        profile_chassis_set.status.success(),
        "{}",
        stderr(&profile_chassis_set)
    );

    let rendered = fs::read_to_string(&path).expect("read profile items");
    assert!(rendered.contains("# keep profile comment"));
    assert!(rendered.contains("unknown_key \"keep me\""));
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered).expect("parse");
    assert_eq!(config.values().default.inhibit_apps, None);
    assert!(config.values().default.actions.is_empty());
    let gaming = config
        .values()
        .profiles
        .get("gaming")
        .expect("gaming profile");
    assert_eq!(
        gaming.values.game_blacklist,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("chess".to_owned())
        ])
    );
    assert_eq!(
        gaming.values.extra_games,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("osu".to_owned())
        ])
    );
    assert_eq!(
        gaming.values.media_blacklist,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("vlc".to_owned())
        ])
    );
    assert_eq!(
        gaming.values.inhibit_apps,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("spotify".to_owned())
        ])
    );
    assert_eq!(
        gaming.values.suspend_inhibit_apps,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("handbrake".to_owned())
        ])
    );
    assert_eq!(
        gaming.values.suspend_inhibit_media,
        Some(vec![
            desktop_settings_model::stasis::StasisPattern::Literal("spotify".to_owned())
        ])
    );
    assert_eq!(gaming.values.debounce_seconds, Some(12));
    assert!(gaming.values.actions.is_empty());
    let ac = gaming.values.ac.as_ref().expect("profile ac");
    assert_eq!(ac[0].name, "suspend");
    assert_eq!(ac[0].timeout, Some(600));
    let battery = gaming.values.battery.as_ref().expect("profile battery");
    assert_eq!(battery[0].name, "dpms");
    assert_eq!(battery[0].timeout, Some(30));
}

#[test]
fn niri_bind_typed_args_survive_json_and_other_bind_edits() {
    use desktop_settings_model::niri::{NiriBindArg, NiriConfig};

    let source = b"include \"extra.kdl\"\nbinds {\n    Mod+W {\n        focus-workspace 2\n    }\n    Mod+F {\n        toggle-window-floating false\n    }\n    Mod+Q {\n        close-window\n    }\n}\n";
    let path = temp_config("niri-typed-binds", source);
    write_niri_sibling(&path, "extra.kdl", b"");
    for (key, data) in [
        (
            "Mod+W",
            "{\"actions\":[{\"name\":\"focus-workspace\",\"args\":[3]}]}",
        ),
        (
            "Mod+F",
            "{\"actions\":[{\"name\":\"toggle-window-floating\",\"args\":[true]}]}",
        ),
    ] {
        let typed = run_item(
            "niri",
            "binds",
            "update",
            &["--key", key, "--data", data],
            &path,
        );
        assert!(typed.status.success(), "{key}: {}", stderr(&typed));
    }
    let other = run_item(
        "niri",
        "binds",
        "update",
        &[
            "--key",
            "Mod+Q",
            "--data",
            "{\"actions\":[{\"name\":\"spawn\",\"args\":[\"foot\"]}]}",
        ],
        &path,
    );
    assert!(other.status.success(), "{}", stderr(&other));
    let rendered = fs::read_to_string(&path).expect("read typed binds");
    assert!(rendered.contains("focus-workspace 3"), "{rendered}");
    assert!(
        rendered.contains("toggle-window-floating true"),
        "{rendered}"
    );
    assert!(!rendered.contains("focus-workspace \"3\""), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse typed binds");
    let binds = &config.values().keybinds;
    assert_eq!(binds[0].actions[0].args, [NiriBindArg::Integer(3)]);
    assert_eq!(binds[1].actions[0].args, [NiriBindArg::Bool(true)]);
}

#[test]
fn niri_item_move_reorders_kdl_outputs_environment_and_workspaces() {
    use desktop_settings_model::niri::NiriConfig;

    let source = r#"output "eDP-1" {
    scale 1
}
cursor {
    xcursor-size 24
}
output "HDMI-A-1" {
    scale 2
}

workspace "web"
workspace "code"

environment {
    B "2"
    A "1"
}
"#;
    let path = temp_config("niri-move-lists", source.as_bytes());
    for (kind, args) in [
        ("outputs", vec!["--key", "eDP-1", "--to", "1"]),
        ("environment", vec!["--key", "A", "--to", "0"]),
        ("workspaces", vec!["--key", "code", "--to", "0"]),
    ] {
        let moved = run_item("niri", kind, "move", &args, &path);
        assert!(moved.status.success(), "{kind}: {}", stderr(&moved));
    }
    let rendered = fs::read_to_string(&path).expect("read moved lists");
    let config = NiriConfig::parse(&rendered).expect("parse moved lists");
    let values = config.values();
    assert_eq!(
        values
            .outputs
            .iter()
            .map(|output| output.name.as_str())
            .collect::<Vec<_>>(),
        ["HDMI-A-1", "eDP-1"]
    );
    assert_eq!(
        values
            .environment
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["A", "B"]
    );
    assert_eq!(
        values
            .workspaces
            .iter()
            .map(|workspace| workspace.name.as_str())
            .collect::<Vec<_>>(),
        ["code", "web"]
    );
    let position = |needle: &str| rendered.find(needle).expect(needle);
    assert!(position("output \"HDMI-A-1\"") < position("cursor {"));
    assert!(position("cursor {") < position("output \"eDP-1\""));
    assert!(position("A \"1\"") < position("B \"2\""));
    assert!(position("workspace \"code\"") < position("workspace \"web\""));
}

#[test]
fn niri_edge_gesture_cli_sets_all_four_fields() {
    use desktop_settings_model::niri::NiriConfig;

    let path = temp_config(
        "niri-edge-all",
        b"include \"edge.kdl\"\nlayout {\n    gaps 8\n}\n",
    );
    write_niri_sibling(&path, "edge.kdl", b"");
    for (key, value) in [
        ("gestures.dnd-edge-view-scroll.trigger-width", "31"),
        ("gestures.dnd-edge-view-scroll.trigger-height", "32"),
        ("gestures.dnd-edge-workspace-switch.trigger-width", "33"),
        ("gestures.dnd-edge-workspace-switch.trigger-height", "34"),
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{key}: {}", stderr(&output));
    }
    let config =
        NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse edge gestures");
    let gestures = &config.values().gestures;
    assert_eq!(gestures.dnd_edge_view_scroll.trigger_width, Some(31.0));
    assert_eq!(gestures.dnd_edge_view_scroll.trigger_height, Some(32.0));
    assert_eq!(gestures.dnd_edge_workspace_switch.trigger_width, Some(33.0));
    assert_eq!(
        gestures.dnd_edge_workspace_switch.trigger_height,
        Some(34.0)
    );
}

#[test]
fn niri_output_and_workspace_layout_overrides_scalar_and_item_parity() {
    use desktop_settings_model::niri::NiriConfig;

    let source = r#"// keep top comment
output "eDP-1" {
    // keep output comment
    layout {
        // keep layout comment
        gaps 8
    }
}
output "HDMI-A-1" {
    layout {
        // untouched override comment
        gaps 24
    }
}
workspace "web" {
    // keep workspace comment
    layout {
        gaps 10
    }
}
workspace "code"
"#;
    let path = temp_config("niri-layout-overrides", source.as_bytes());
    let se = |key: &str, value: &str| {
        let output = run(&[
            "set",
            "niri",
            "--path",
            key,
            "--value",
            value,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "path {key}: {}", stderr(&output));
    };
    let output_prefix = "outputs.eDP-1.layout.";
    for (suffix, value) in [
        ("gaps", "12"),
        ("border.off", "true"),
        ("border.on", "false"),
        ("border.width", "2"),
        ("border.active-color", "\"#112233\""),
        ("border.inactive-color", "\"#223344\""),
        ("border.urgent-color", "\"#334455\""),
        ("border.active-gradient.from", "\"#000000\""),
        ("border.active-gradient.to", "\"#ffffff\""),
        ("border.active-gradient.angle", "90"),
        ("border.active-gradient.relative-to", "\"window\""),
        ("border.active-gradient.in", "\"oklab\""),
        (
            "border.inactive-gradient",
            "from=\"#000000\" to=\"#ffffff\" angle=45",
        ),
        (
            "border.urgent-gradient",
            "from=\"#000000\" to=\"#ffffff\" relative-to=\"workspace-view\"",
        ),
        ("focus-ring.off", "true"),
        ("focus-ring.on", "false"),
        ("focus-ring.width", "3"),
        ("focus-ring.active-color", "\"#445566\""),
        ("focus-ring.inactive-color", "\"#556677\""),
        ("focus-ring.urgent-color", "\"#667788\""),
        (
            "focus-ring.active-gradient",
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        (
            "focus-ring.inactive-gradient",
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        (
            "focus-ring.urgent-gradient",
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        ("shadow.off", "false"),
        ("shadow.on", "true"),
        ("shadow.offset.x", "4"),
        ("shadow.offset.y", "-5"),
        ("shadow.softness", "8"),
        ("shadow.spread", "2"),
        ("shadow.draw-behind-window", "true"),
        ("shadow.color", "\"#00000080\""),
        ("shadow.inactive-color", "\"#00000040\""),
        ("tab-indicator.off", "false"),
        ("tab-indicator.on", "true"),
        ("tab-indicator.hide-when-single-tab", "true"),
        ("tab-indicator.place-within-column", "true"),
        ("tab-indicator.gap", "4"),
        ("tab-indicator.width", "2"),
        ("tab-indicator.length.total-proportion", "0.75"),
        ("tab-indicator.position", "\"right\""),
        ("tab-indicator.gaps-between-tabs", "3"),
        ("tab-indicator.corner-radius", "8"),
        ("tab-indicator.active-color", "\"#aa0000\""),
        ("tab-indicator.inactive-color", "\"#00aa00\""),
        ("tab-indicator.urgent-color", "\"#0000aa\""),
        (
            "tab-indicator.active-gradient",
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        (
            "tab-indicator.inactive-gradient",
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        (
            "tab-indicator.urgent-gradient",
            "from=\"#000000\" to=\"#ffffff\"",
        ),
        ("insert-hint.off", "false"),
        ("insert-hint.on", "true"),
        ("insert-hint.color", "\"#ffcc0080\""),
        ("insert-hint.gradient", "from=\"#000000\" to=\"#ffffff\""),
        ("preset-column-widths", "proportion 0.5,fixed 1920"),
        ("default-column-width", "\"fixed:1200\""),
        ("preset-window-heights", "proportion 0.25"),
        ("center-focused-column", "\"on-overflow\""),
        ("always-center-single-column", "true"),
        ("empty-workspace-above-first", "true"),
        ("default-column-display", "\"tabbed\""),
        ("background-color", "\"#003300\""),
        ("struts.left", "10"),
        ("struts.right", "12"),
        ("struts.top", "14"),
        ("struts.bottom", "16"),
    ] {
        se(&format!("{output_prefix}{suffix}"), value);
    }
    let workspace_prefix = "workspaces.web.layout.";
    for (suffix, value) in [
        ("gaps", "20"),
        ("border.width", "5"),
        ("border.active-color", "\"#123456\""),
        ("focus-ring.width", "6"),
        ("shadow.softness", "9"),
        ("tab-indicator.gap", "7"),
        ("preset-column-widths", "proportion 0.5"),
        ("default-column-width", "\"proportion:0.5\""),
        ("center-focused-column", "\"always\""),
        ("always-center-single-column", "true"),
        ("default-column-display", "\"normal\""),
        ("background-color", "\"#010203\""),
        ("struts.top", "22"),
    ] {
        se(&format!("{workspace_prefix}{suffix}"), value);
    }

    let rendered = fs::read_to_string(&path).expect("read layout overrides");
    for marker in [
        "// keep top comment",
        "// keep output comment",
        "// keep layout comment",
        "// untouched override comment",
        "// keep workspace comment",
        "gaps 24",
    ] {
        assert!(rendered.contains(marker), "missing {marker}: {rendered}");
    }
    let config = NiriConfig::parse(&rendered).expect("parse layout overrides");
    let values = config.values();
    let output = &values.outputs[0];
    let layout = output.layout.as_ref().expect("output layout");
    assert_eq!(layout.gaps, Some(12.0));
    let border = layout.border.as_ref().expect("output border");
    assert_eq!(border.off, Some(true));
    assert_eq!(border.width, Some(2.0));
    assert_eq!(border.active_color.as_deref(), Some("#112233"));
    let gradient = border
        .active_gradient
        .as_ref()
        .expect("output active gradient");
    assert_eq!(gradient.from.as_deref(), Some("#000000"));
    assert_eq!(gradient.to.as_deref(), Some("#ffffff"));
    assert_eq!(gradient.angle, Some(90));
    assert_eq!(gradient.relative_to.as_deref(), Some("window"));
    assert_eq!(gradient.in_.as_deref(), Some("oklab"));
    assert!(border.inactive_gradient.is_some());
    assert!(border.urgent_gradient.is_some());
    let focus = layout.focus_ring.as_ref().expect("output focus ring");
    assert_eq!(focus.width, Some(3.0));
    assert_eq!(focus.active_color.as_deref(), Some("#445566"));
    let shadow = layout.shadow.as_ref().expect("output shadow");
    assert_eq!(shadow.on, Some(true));
    assert_eq!(
        shadow.offset.as_ref().and_then(|offset| offset.x),
        Some(4.0)
    );
    assert_eq!(
        shadow.offset.as_ref().and_then(|offset| offset.y),
        Some(-5.0)
    );
    assert_eq!(shadow.draw_behind_window, Some(true));
    let tab = layout.tab_indicator.as_ref().expect("output tab indicator");
    assert_eq!(tab.length_total_proportion, Some(0.75));
    assert_eq!(tab.position.as_deref(), Some("right"));
    assert!(tab.urgent_gradient.is_some());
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
        layout.struts.as_ref().and_then(|struts| struts.bottom),
        Some(16.0)
    );
    assert_eq!(layout.background_color.as_deref(), Some("#003300"));
    assert_eq!(layout.empty_workspace_above_first, Some(true));

    let workspace = &values.workspaces[0];
    let workspace_layout = workspace.layout.as_ref().expect("workspace layout");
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
    assert_eq!(values.outputs[1].layout.as_ref().unwrap().gaps, Some(24.0));

    let update = run_item(
        "niri",
        "outputs",
        "update",
        &[
            "--key",
            "eDP-1",
            "--data",
            "{\"layout\":{\"gaps\":33,\"border\":{\"width\":7}}}",
        ],
        &path,
    );
    assert!(update.status.success(), "{}", stderr(&update));
    let workspace_update = run_item(
        "niri",
        "workspaces",
        "update",
        &[
            "--key",
            "web",
            "--data",
            "{\"layout\":{\"gaps\":44,\"shared\":null}}",
        ],
        &path,
    );
    assert!(
        !workspace_update.status.success(),
        "unknown layout field must fail"
    );
    let workspace_update = run_item(
        "niri",
        "workspaces",
        "update",
        &["--key", "web", "--data", "{\"layout\":{\"gaps\":44}}"],
        &path,
    );
    assert!(
        workspace_update.status.success(),
        "{}",
        stderr(&workspace_update)
    );
    let after_item = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse item");
    assert_eq!(
        after_item.values().outputs[0].layout.as_ref().unwrap().gaps,
        Some(33.0)
    );
    assert_eq!(
        after_item.values().outputs[0]
            .layout
            .as_ref()
            .unwrap()
            .border
            .as_ref()
            .unwrap()
            .width,
        Some(7.0)
    );
    assert_eq!(
        after_item.values().workspaces[0]
            .layout
            .as_ref()
            .unwrap()
            .gaps,
        Some(44.0)
    );

    for bad_path in [
        "workspaces.web.layout.insert-hint.off",
        "workspaces.web.layout.insert-hint.color",
        "workspaces.web.layout.insert-hint.gradient.from",
        "workspaces.web.layout.empty-workspace-above-first",
    ] {
        let output = run(&[
            "set",
            "niri",
            "--path",
            bad_path,
            "--value",
            "true",
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!output.status.success(), "{bad_path} must be rejected");
        assert!(stderr(&output).contains("workspace layout does not allow"));
    }
    for data in [
        "{\"layout\":{\"insert_hint\":{\"off\":true}}}",
        "{\"layout\":{\"empty_workspace_above_first\":true}}",
    ] {
        let output = run_item(
            "niri",
            "workspaces",
            "update",
            &["--key", "web", "--data", data],
            &path,
        );
        assert!(!output.status.success(), "{data} must be rejected");
    }
    let output_forbidden = run_item(
        "niri",
        "outputs",
        "update",
        &[
            "--key",
            "eDP-1",
            "--data",
            "{\"layout\":{\"insert_hint\":{\"on\":true}}}",
        ],
        &path,
    );
    assert!(
        output_forbidden.status.success(),
        "{}",
        stderr(&output_forbidden)
    );

    let moved = run_item(
        "niri",
        "outputs",
        "move",
        &["--key", "eDP-1", "--to", "1"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let workspace_moved = run_item(
        "niri",
        "workspaces",
        "move",
        &["--key", "web", "--to", "1"],
        &path,
    );
    assert!(
        workspace_moved.status.success(),
        "{}",
        stderr(&workspace_moved)
    );
    let moved_config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse moved");
    assert_eq!(
        moved_config
            .values()
            .outputs
            .iter()
            .map(|output| output.name.as_str())
            .collect::<Vec<_>>(),
        ["HDMI-A-1", "eDP-1"]
    );
    let moved_output = moved_config
        .values()
        .outputs
        .iter()
        .find(|output| output.name == "eDP-1")
        .expect("moved output");
    assert_eq!(moved_output.layout.as_ref().unwrap().gaps, Some(33.0));
    assert_eq!(
        moved_config
            .values()
            .workspaces
            .iter()
            .map(|workspace| workspace.name.as_str())
            .collect::<Vec<_>>(),
        ["code", "web"]
    );
    let moved_workspace = moved_config
        .values()
        .workspaces
        .iter()
        .find(|workspace| workspace.name == "web")
        .expect("moved workspace");
    assert_eq!(moved_workspace.layout.as_ref().unwrap().gaps, Some(44.0));
}

#[test]
fn niri_recent_window_binds_items_round_trip_move_and_validate() {
    use desktop_settings_model::niri::{
        NiriConfig, NiriRecentWindowAction, NiriRecentWindowFilter, NiriRecentWindowScope,
    };

    let source = r##"include "extra.kdl"
recent-windows {
    // keep recent comment
    off
    debounce-ms 500
    highlight {
        active-color "#999999ff"
        padding 20
        corner-radius 8
    }
    previews {
        max-height 360
        max-scale 0.4
    }
}
"##;
    let path = temp_config("niri-recent-binds", source.as_bytes());
    write_niri_sibling(&path, "extra.kdl", b"");
    let added = run_item(
        "niri",
        "recent-windows-binds",
        "add",
        &[
            "--data",
            r#"{"key":"Alt+Tab","action":"next-window","scope":"output","filter":"app-id","allow_inhibiting":false,"hotkey_overlay_title":"Switch"}"#,
        ],
        &path,
    );
    assert!(added.status.success(), "{}", stderr(&added));
    let added_alias = run_item(
        "niri",
        "recent-binds",
        "add",
        &[
            "--data",
            r#"{"key":"Alt+Shift+Tab","action":"previous-window","hotkey_overlay_title":null}"#,
        ],
        &path,
    );
    assert!(added_alias.status.success(), "{}", stderr(&added_alias));

    let rendered = fs::read_to_string(&path).expect("read recent binds");
    assert!(rendered.contains("// keep recent comment"), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse recent binds");
    let values = config.values();
    assert_eq!(values.recent_windows_off, Some(true));
    assert_eq!(values.recent_windows_debounce_ms, Some(500));
    assert_eq!(
        values.recent_windows_highlight_active_color.as_deref(),
        Some("#999999ff")
    );
    assert_eq!(values.recent_windows_highlight_padding, Some(20.0));
    assert_eq!(values.recent_windows_highlight_corner_radius, Some(8.0));
    assert_eq!(values.recent_windows_previews_max_height, Some(360.0));
    assert_eq!(values.recent_windows_previews_max_scale, Some(0.4));
    let binds = values.recent_windows_binds.as_ref().expect("binds");
    assert_eq!(binds.len(), 2);
    assert_eq!(binds[0].key, "Alt+Tab");
    assert_eq!(binds[0].action, NiriRecentWindowAction::NextWindow);
    assert_eq!(binds[0].scope, Some(NiriRecentWindowScope::Output));
    assert_eq!(binds[0].filter, NiriRecentWindowFilter::AppId);
    assert!(!binds[0].allow_inhibiting);
    assert_eq!(
        binds[0].hotkey_overlay_title,
        Some(Some("Switch".to_owned()))
    );
    assert_eq!(binds[1].action, NiriRecentWindowAction::PreviousWindow);
    assert_eq!(binds[1].hotkey_overlay_title, Some(None));

    let updated = run_item(
        "niri",
        "recent-windows-binds",
        "update",
        &[
            "--key",
            "Alt+Shift+Tab",
            "--data",
            r#"{"key":"Mod+grave","action":"next-window","scope":"workspace","filter":"all","allow_inhibiting":false,"hotkey_overlay_title":"Back"}"#,
        ],
        &path,
    );
    assert!(updated.status.success(), "{}", stderr(&updated));
    let moved = run_item(
        "niri",
        "recent-windows-binds",
        "move",
        &["--key", "Mod+grave", "--to", "0"],
        &path,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
    let config = NiriConfig::parse(fs::read_to_string(&path).unwrap()).expect("parse moved binds");
    let binds = config.values().recent_windows_binds.as_ref().unwrap();
    assert_eq!(
        binds
            .iter()
            .map(|bind| bind.key.as_str())
            .collect::<Vec<_>>(),
        ["Mod+grave", "Alt+Tab"]
    );
    assert_eq!(binds[0].scope, Some(NiriRecentWindowScope::Workspace));
    assert_eq!(binds[0].filter, NiriRecentWindowFilter::All);
    assert!(!binds[0].allow_inhibiting);
    assert_eq!(binds[0].hotkey_overlay_title, Some(Some("Back".to_owned())));

    for (data, expected) in [
        (r#"{"key":"alt+tab","action":"next-window"}"#, "duplicate"),
        (r#"{"key":"Tab","action":"next-window"}"#, "modifier"),
        (
            r#"{"key":"Mod+MouseLeft","action":"next-window"}"#,
            "keyboard key",
        ),
        (r#"{"key":"Alt+Q","action":"next"}"#, "action"),
        (
            r#"{"key":"Alt+Q","action":"next-window","scope":"screen"}"#,
            "scope",
        ),
        (
            r#"{"key":"Alt+Q","action":"next-window","filter":"other"}"#,
            "filter",
        ),
        (
            r#"{"key":"Alt+Q","action":"next-window","repeat":false}"#,
            "repeat",
        ),
        (
            r#"{"key":"Alt+Q","action":"next-window","cooldown_ms":150}"#,
            "cooldown_ms",
        ),
        (
            r#"{"key":"Alt+Q","action":"next-window","allow_when_locked":true}"#,
            "allow_when_locked",
        ),
    ] {
        let rejected = run_item(
            "niri",
            "recent-windows-binds",
            "add",
            &["--data", data],
            &path,
        );
        assert!(!rejected.status.success(), "{data} must be rejected");
        let message = stderr(&rejected);
        assert!(
            message.contains(expected)
                || message.contains("unknown key")
                || message.contains("invalid"),
            "unexpected error for {data}: {message}"
        );
    }
    let scalar_rejected = run(&[
        "set",
        "niri",
        "--path",
        "recent-windows.binds",
        "--value",
        "[]",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert!(!scalar_rejected.status.success());

    let first_delete = run_item(
        "niri",
        "recent-windows-binds",
        "delete",
        &["--key", "Mod+grave"],
        &path,
    );
    assert!(first_delete.status.success(), "{}", stderr(&first_delete));
    let second_delete = run_item(
        "niri",
        "recent-windows-binds",
        "delete",
        &["--key", "Alt+Tab"],
        &path,
    );
    assert!(second_delete.status.success(), "{}", stderr(&second_delete));
    let rendered = fs::read_to_string(&path).expect("read empty binds");
    assert!(rendered.contains("binds"), "{rendered}");
    let config = NiriConfig::parse(&rendered).expect("parse empty binds");
    assert_eq!(config.values().recent_windows_binds, Some(Vec::new()));
}

#[test]
fn niri_recent_window_bind_title_three_states() {
    let source = r#"recent-windows {
    binds {
        Alt+Tab hotkey-overlay-title="Switch" {
            next-window
        }
    }
}
"#;
    let path = temp_config("niri-title-states", source.as_bytes());

    let cleared = run_item(
        "niri",
        "recent-windows-binds",
        "update",
        &["--key", "Alt+Tab", "--clear", "hotkey_overlay_title"],
        &path,
    );
    assert!(cleared.status.success(), "{}", stderr(&cleared));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(!rendered.contains("hotkey-overlay-title"), "{rendered}");
    let config = desktop_settings_model::niri::NiriConfig::parse(&rendered).unwrap();
    let bind = &config.values().recent_windows_binds.as_ref().unwrap()[0];
    assert_eq!(bind.hotkey_overlay_title, None);

    let explicit_null = run_item(
        "niri",
        "recent-windows-binds",
        "update",
        &[
            "--key",
            "Alt+Tab",
            "--data",
            "{\"hotkey_overlay_title\":null}",
        ],
        &path,
    );
    assert!(explicit_null.status.success(), "{}", stderr(&explicit_null));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(rendered.contains("hotkey-overlay-title=null"), "{rendered}");
    let config = desktop_settings_model::niri::NiriConfig::parse(&rendered).unwrap();
    let bind = &config.values().recent_windows_binds.as_ref().unwrap()[0];
    assert_eq!(bind.hotkey_overlay_title, Some(None));

    let titled = run_item(
        "niri",
        "recent-windows-binds",
        "update",
        &[
            "--key",
            "Alt+Tab",
            "--data",
            "{\"hotkey_overlay_title\":\"Cycle\"}",
        ],
        &path,
    );
    assert!(titled.status.success(), "{}", stderr(&titled));
    let rendered = fs::read_to_string(&path).unwrap();
    assert!(
        rendered.contains("hotkey-overlay-title=\"Cycle\""),
        "{rendered}"
    );
    let config = desktop_settings_model::niri::NiriConfig::parse(&rendered).unwrap();
    let bind = &config.values().recent_windows_binds.as_ref().unwrap()[0];
    assert_eq!(bind.hotkey_overlay_title, Some(Some("Cycle".to_owned())));

    let before = fs::read(&path).unwrap();
    let missing = run_item(
        "niri",
        "recent-windows-binds",
        "update",
        &["--key", "Alt+Tab", "--clear", "missing_key"],
        &path,
    );
    assert!(!missing.status.success());
    assert_eq!(fs::read(&path).unwrap(), before);

    let add_clear = run_item(
        "niri",
        "recent-windows-binds",
        "add",
        &[
            "--data",
            "{\"key\":\"Alt+Q\",\"action\":\"next-window\"}",
            "--clear",
            "hotkey_overlay_title",
        ],
        &path,
    );
    assert!(!add_clear.status.success());
}

#[cfg(unix)]
#[test]
fn installed_helper_name_rejects_every_non_privileged_command() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-helper-gate")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create helper dir");
    let helper = root.join("desktop-settings-privileged");
    fs::copy(env!("CARGO_BIN_EXE_dsctl"), &helper).expect("copy helper binary");
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).expect("chmod helper");

    let target = root.join("config.toml");
    let original = b"position = \"Top\"\n";
    fs::write(&target, original).expect("write target");
    let missing = root.join("missing.toml");
    let image = root.join("wallpaper.png");
    fs::write(&image, b"png").expect("write image");
    let original_path = root.join("original.tmp");
    fs::write(&original_path, original).expect("write original");
    let proposed = root.join("proposed.tmp");
    fs::write(&proposed, b"position = \"Bottom\"\n").expect("write proposed");

    let target_text = target.to_str().unwrap().to_owned();
    let missing_text = missing.to_str().unwrap().to_owned();
    let image_text = image.to_str().unwrap().to_owned();
    let cases = vec![
        vec![
            "set".to_owned(),
            "ashell".to_owned(),
            "--path".to_owned(),
            "position".to_owned(),
            "--value".to_owned(),
            "\"Bottom\"".to_owned(),
            "--config".to_owned(),
            target_text.clone(),
        ],
        vec![
            "apply".to_owned(),
            "stasis".to_owned(),
            "--data".to_owned(),
            "{}".to_owned(),
            "--config".to_owned(),
            target_text.clone(),
        ],
        vec![
            "reset".to_owned(),
            "ashell".to_owned(),
            "--config".to_owned(),
            target_text.clone(),
        ],
        vec![
            "awww".to_owned(),
            "--image".to_owned(),
            image_text,
            "--config".to_owned(),
            target_text.clone(),
        ],
        vec![
            "validate".to_owned(),
            "greetd".to_owned(),
            "--config".to_owned(),
            target_text.clone(),
        ],
        vec![
            "set".to_owned(),
            "ashell".to_owned(),
            "--path".to_owned(),
            "position".to_owned(),
            "--value".to_owned(),
            "\"Bottom\"".to_owned(),
            "--config".to_owned(),
            missing_text,
        ],
        vec!["--help".to_owned()],
        vec!["--version".to_owned()],
    ];
    for args in cases {
        let output = Command::new(&helper)
            .args(&args)
            .output()
            .expect("run helper binary");
        assert!(!output.status.success(), "{args:?}");
        assert!(
            stderr(&output).contains("only accepts the exact privileged-apply command"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&target).expect("read target"), original.as_slice());
    assert!(!missing.exists(), "rejected helper must not create target");

    let valid = Command::new(&helper)
        .args([
            "privileged-apply",
            "--component",
            "greetd",
            "--target",
            target_text.as_str(),
            "--original",
            original_path.to_str().unwrap(),
            "--proposed",
            proposed.to_str().unwrap(),
        ])
        .env_remove("PKEXEC_UID")
        .output()
        .expect("run helper privileged-apply");
    assert!(!valid.status.success());
    let error = stderr(&valid);
    assert!(
        error.contains("real and effective uid 0") || error.contains("PKEXEC_UID"),
        "{error}"
    );
    assert!(!error.contains("only accepts the exact privileged-apply command"));
}

#[test]
fn greetd_and_regreet_strict_validation_rejects_invalid_configs() {
    for (name, content, needle) in [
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
        let path = temp_config(&format!("greetd-strict-{name}"), content);
        let validate = run(&["validate", "greetd", "--config", path.to_str().unwrap()]);
        assert_eq!(
            validate.status.code(),
            Some(1),
            "{name}: {}",
            stderr(&validate)
        );
        assert!(
            stderr(&validate).contains(needle),
            "{name}: {}",
            stderr(&validate)
        );
        let before = fs::read(&path).expect("read before");
        let apply = run(&[
            "apply",
            "greetd",
            "--data",
            "{\"default_session\":{\"command\":\"other\"}}",
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!apply.status.success(), "{name}: {}", stderr(&apply));
        assert_eq!(fs::read(&path).expect("read after"), before);
    }

    let valid = temp_config(
        "greetd-strict-valid",
        b"[terminal]\nvt = \"next\"\n[default_session]\ncommand = \"agreety\"\n",
    );
    let validate = run(&["validate", "greetd", "--config", valid.to_str().unwrap()]);
    assert!(validate.status.success(), "{}", stderr(&validate));
    let before = fs::read(&valid).expect("read valid");
    let set = run(&[
        "set",
        "greetd",
        "--path",
        "terminal.vt",
        "--value",
        "\"bogus\"",
        "--config",
        valid.to_str().unwrap(),
    ]);
    assert_eq!(set.status.code(), Some(1), "{}", stderr(&set));
    assert_eq!(fs::read(&valid).expect("read unchanged"), before);

    let regreet = temp_config("regreet-strict-empty", b"");
    let validate = run(&["validate", "regreet", "--config", regreet.to_str().unwrap()]);
    assert_eq!(validate.status.code(), Some(1));
    assert!(
        stderr(&validate).contains("managed settings"),
        "{}",
        stderr(&validate)
    );
    let invalid_fit = temp_config("regreet-strict-fit", b"[background]\nfit = \"Stretch\"\n");
    let validate = run(&[
        "validate",
        "regreet",
        "--config",
        invalid_fit.to_str().unwrap(),
    ]);
    assert_eq!(validate.status.code(), Some(1));
    assert!(
        stderr(&validate).contains("background.fit"),
        "{}",
        stderr(&validate)
    );
}

fn theming_case(name: &str) -> (PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("theming-cli")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create theming home");
    let config = home.join(".config/ashell/config.toml");
    fs::create_dir_all(config.parent().unwrap()).expect("create ashell config dir");
    fs::copy(
        fixture("desktop-settings-core/fixtures/ashell-appearance-simple.toml"),
        &config,
    )
    .expect("copy theming fixture");
    for dir in [
        ".config/qt5ct",
        ".config/qt6ct",
        ".config/VSCodium/User",
        ".config/alacritty",
        ".config/kitty",
        ".config/ghostty",
        ".config/foot",
        ".config/wezterm",
        ".config/cava",
        ".config/galculator",
        ".config/xdg-desktop-portal",
        ".mozilla/firefox/abc.default",
    ] {
        fs::create_dir_all(home.join(dir)).expect("create target dir");
    }
    fs::write(home.join(".config/kdeglobals"), "[General]\nKeep=1\n").expect("write kdeglobals");
    fs::write(
        home.join(".config/VSCodium/User/settings.json"),
        "{\n  // keep\n  \"files.autoSave\": \"afterDelay\",\n}\n",
    )
    .expect("write vscodium settings");
    fs::write(
        home.join(".config/alacritty/alacritty.toml"),
        "[window]\nopacity = 0.9\n",
    )
    .expect("write alacritty");
    fs::write(home.join(".config/kitty/kitty.conf"), "font_size 12\n").expect("write kitty");
    fs::write(
        home.join(".config/foot/foot.ini"),
        "[main]\nfont = monospace\n",
    )
    .expect("write foot");
    fs::write(
        home.join(".config/galculator/galculator.conf"),
        "[general]\nmode=0\n",
    )
    .expect("write galculator");
    fs::write(home.join(".config/electron-flags.conf"), "--disable-gpu\n")
        .expect("write electron flags");
    fs::write(
        home.join(".mozilla/firefox/profiles.ini"),
        "[Profile0]\nName=default\nPath=abc.default\nIsRelative=1\n",
    )
    .expect("write firefox profiles");
    (home, config)
}

fn run_theming(args: &[&str], home: &std::path::Path) -> Output {
    dsctl_command()
        .args(args)
        .env("PATH", fake_bin())
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl theming")
}

fn json_output(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("parse JSON output")
}

#[test]
fn xdg_roots_outside_home_receive_cli_theming_writes() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-xdg-outside-home")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    let config_home = root.join("xdg-config");
    let data_home = root.join("xdg-data");
    fs::create_dir_all(&home).expect("create home");
    for dir in [
        "ashell",
        "qt5ct",
        "qt6ct",
        "VSCodium/User",
        "alacritty",
        "kitty",
        "ghostty",
        "foot",
        "wezterm",
        "cava",
        "galculator",
        "xdg-desktop-portal",
    ] {
        fs::create_dir_all(config_home.join(dir)).expect("create xdg config dir");
    }
    for dir in ["color-schemes", "konsole"] {
        fs::create_dir_all(data_home.join(dir)).expect("create xdg data dir");
    }
    let config = config_home.join("ashell/config.toml");
    fs::copy(
        fixture("desktop-settings-core/fixtures/ashell-appearance-simple.toml"),
        &config,
    )
    .expect("copy theming fixture");
    fs::write(config_home.join("VSCodium/User/settings.json"), "{}\n")
        .expect("write vscodium settings");

    let output = dsctl_command()
        .args([
            "theming",
            "apply",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_DATA_HOME", &data_home)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl theming with outside xdg roots");
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        config_home.join("gtk-3.0/settings.ini").is_file(),
        "gtk config not written under XDG_CONFIG_HOME"
    );
    assert!(
        config_home.join("wezterm/wezterm.lua").is_file(),
        "wezterm config not written under XDG_CONFIG_HOME"
    );
    assert!(
        data_home
            .join("color-schemes/desktop-settings-ashell.colors")
            .is_file(),
        "KDE color scheme not written under XDG_DATA_HOME"
    );
    assert!(
        data_home
            .join("konsole/desktop-settings.colorscheme")
            .is_file(),
        "Konsole scheme not written under XDG_DATA_HOME"
    );
    assert!(
        !home.join(".config").exists(),
        "theming wrote under HOME/.config instead of XDG_CONFIG_HOME"
    );
    assert!(
        !home.join(".local/share").exists(),
        "theming wrote under HOME/.local/share instead of XDG_DATA_HOME"
    );
}

#[test]
fn theming_bare_home_generates_system_targets_and_skips_apps() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("theming-cli-bare")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    let config = home.join(".config/ashell/config.toml");
    fs::create_dir_all(config.parent().unwrap()).expect("create ashell config dir");
    fs::copy(
        fixture("desktop-settings-core/fixtures/ashell-appearance-simple.toml"),
        &config,
    )
    .expect("copy theming fixture");

    let status_output = run_theming(
        &[
            "theming",
            "status",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ],
        &home,
    );
    assert!(status_output.status.success(), "{}", stderr(&status_output));
    let status = json_output(&status_output);
    let targets = status["targets"].as_array().expect("targets array");
    for target in [
        "qt5",
        "qt6",
        "kde",
        "flatpak",
        "cosmic",
        "environment",
        "portal",
    ] {
        let row = targets
            .iter()
            .find(|row| row["target"] == target)
            .expect("system target row");
        assert_eq!(row["available"], true, "{target}");
    }
    let app_row = targets
        .iter()
        .find(|row| row["target"] == "vscodium")
        .expect("app target row");
    assert_eq!(app_row["available"], false);

    let apply_output = run_theming(
        &[
            "theming",
            "apply",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ],
        &home,
    );
    assert!(apply_output.status.success(), "{}", stderr(&apply_output));
    let report = json_output(&apply_output);
    let results = report["results"].as_array().expect("results array");
    let outcome = |target: &str| {
        results
            .iter()
            .find(|row| row["target"] == target)
            .expect("result row")["outcome"]
            .as_str()
            .expect("outcome string")
            .to_owned()
    };
    for target in [
        "gtk3",
        "gtk4",
        "gtk2",
        "qt5",
        "qt6",
        "kde",
        "flatpak",
        "cosmic",
        "environment",
    ] {
        assert_eq!(outcome(target), "written", "{target}");
    }
    assert_eq!(outcome("raffi"), "written");
    assert_eq!(outcome("veila"), "written");
    assert_eq!(outcome("portal"), "skipped");
    for target in [
        "firefox",
        "vscodium",
        "alacritty",
        "kitty",
        "wezterm",
        "libreoffice",
    ] {
        assert_eq!(outcome(target), "skipped", "{target}");
    }
    for rel in [
        ".gtkrc-2.0",
        ".config/qt5ct/qt5ct.conf",
        ".config/qt6ct/qt6ct.conf",
        ".config/kdeglobals",
        ".config/konsolerc",
        ".config/environment.d/95-desktop-settings-theme.conf",
        ".config/niri/config.kdl",
        ".config/raffi/raffi.yaml",
        ".config/veila/config.toml",
        ".local/share/flatpak/overrides/global",
    ] {
        assert!(home.join(rel).is_file(), "missing generated default {rel}");
    }
    assert!(!home.join(".config/VSCodium").exists());
    assert!(!home.join(".config/wezterm/wezterm.lua").exists());
    assert!(!home.join(".config/libreoffice").exists());
}

#[cfg(unix)]
#[test]
fn theming_niri_requires_niri_on_path_in_cli() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("theming-cli-no-niri")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).expect("create bin dir");
    for name in ["ashell", "ashell-validate"] {
        let source = fixture(&format!("desktop-settings-cli/fixtures/fake-bin/{name}"));
        let target = bin.join(name);
        fs::copy(source, &target).expect("copy fake tool");
        let mut permissions = fs::metadata(&target).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&target, permissions).expect("chmod fake tool");
    }
    let config = home.join(".config/ashell/config.toml");
    fs::create_dir_all(config.parent().unwrap()).expect("create ashell config dir");
    fs::copy(
        fixture("desktop-settings-core/fixtures/ashell-appearance-simple.toml"),
        &config,
    )
    .expect("copy theming fixture");
    let niri_path = home.join(".config/niri/config.kdl");
    let original_niri = "layout {\n    gaps 8\n}\n";
    fs::create_dir_all(niri_path.parent().unwrap()).expect("create niri config dir");
    fs::write(&niri_path, original_niri).expect("write niri config");

    let run_no_niri = |args: &[&str]| {
        dsctl_command()
            .args(args)
            .env("PATH", &bin)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl without niri")
    };
    let status = run_no_niri(&[
        "theming",
        "status",
        "--json",
        "--config",
        config.to_str().unwrap(),
    ]);
    assert!(status.status.success(), "{}", stderr(&status));
    let status = json_output(&status);
    let niri = status["targets"]
        .as_array()
        .expect("targets")
        .iter()
        .find(|row| row["target"] == "niri")
        .expect("niri target row");
    assert_eq!(niri["available"], false, "{niri}");
    assert!(
        niri["detail"]
            .as_str()
            .unwrap_or("")
            .contains("niri not found on PATH"),
        "{niri}"
    );

    let apply = run_no_niri(&[
        "theming",
        "apply",
        "--json",
        "--config",
        config.to_str().unwrap(),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    let report = json_output(&apply);
    let niri = report["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|row| row["target"] == "niri")
        .expect("niri result row");
    assert_eq!(niri["outcome"], "skipped", "{niri}");
    assert_eq!(
        fs::read_to_string(&niri_path).expect("read niri config"),
        original_niri
    );
}

#[test]
fn theming_status_json_reports_availability_targets_and_toggle() {
    let (home, config) = theming_case("status-json");
    let output = run_theming(
        &[
            "theming",
            "status",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ],
        &home,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let value = json_output(&output);
    assert_eq!(value["available"], true);
    assert_eq!(value["source"], "ashell");
    assert_eq!(value["show_minimize"], true);
    let targets = value["targets"].as_array().expect("targets array");
    assert_eq!(targets.len(), 26);
    let gtk3 = targets
        .iter()
        .find(|target| target["target"] == "gtk3")
        .expect("gtk3 target");
    assert_eq!(gtk3["available"], true);
    let cosmic = targets
        .iter()
        .find(|target| target["target"] == "cosmic")
        .expect("cosmic target");
    assert_eq!(cosmic["available"], true);
    let wezterm = targets
        .iter()
        .find(|target| target["target"] == "wezterm")
        .expect("wezterm target");
    assert_eq!(wezterm["available"], true);
    let niri = targets
        .iter()
        .find(|target| target["target"] == "niri")
        .expect("niri target");
    assert_eq!(niri["available"], true);
    assert!(
        niri["detail"]
            .as_str()
            .unwrap_or("")
            .contains("overwritten by theming apply"),
        "{niri}"
    );
    let raffi = targets
        .iter()
        .find(|target| target["target"] == "raffi")
        .expect("raffi target");
    assert_eq!(raffi["available"], true);
    assert!(
        raffi["detail"]
            .as_str()
            .unwrap_or("")
            .contains("overwritten by theming apply"),
        "{raffi}"
    );
    let veila = targets
        .iter()
        .find(|target| target["target"] == "veila")
        .expect("veila target");
    assert_eq!(veila["available"], true);
    assert!(
        veila["detail"]
            .as_str()
            .unwrap_or("")
            .contains("overwritten by theming apply"),
        "{veila}"
    );

    let default_output = run_theming(&["theming", "status", "--json"], &home);
    assert!(
        default_output.status.success(),
        "{}",
        stderr(&default_output)
    );
    assert_eq!(json_output(&default_output)["available"], true);

    let human = run_theming(&["theming", "status"], &home);
    assert!(human.status.success(), "{}", stderr(&human));
    let text = stdout(&human);
    assert!(text.contains("available: true"), "{text}");
    assert!(text.contains("show_minimize: true"), "{text}");
    assert!(text.contains("gtk3: available"), "{text}");
}

#[test]
fn theming_show_json_reports_palette_fonts_dark_and_targets() {
    let (home, config) = theming_case("show-json");
    let output = run_theming(
        &[
            "theming",
            "show",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ],
        &home,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let value = json_output(&output);
    assert_eq!(value["source"], "ashell");
    assert_eq!(value["name"], "ashell");
    assert_eq!(value["dark"], true);
    assert_eq!(value["colors"]["primary"], "#112233");
    assert_eq!(value["colors"]["foreground"], "#f0f0f0");
    assert_eq!(value["colors"]["error"], "#445566");
    assert_eq!(value["fonts"]["ui"], "Noto Sans");
    assert_eq!(value["fonts"]["weight"], 600);
    assert_eq!(value["show_minimize"], true);
    let targets = value["targets"].as_array().expect("targets array");
    assert!(
        targets
            .iter()
            .any(|target| target["target"] == "gtk3" && target["available"] == true)
    );

    let human = run_theming(
        &["theming", "show", "--config", config.to_str().unwrap()],
        &home,
    );
    assert!(human.status.success(), "{}", stderr(&human));
    let text = stdout(&human);
    assert!(text.contains("primary: #112233"), "{text}");
    assert!(text.contains("font_ui: Noto Sans"), "{text}");
    assert!(text.contains("dark: true"), "{text}");
}

#[test]
fn theming_apply_writes_targets_under_home_and_reports_results() {
    let (home, config) = theming_case("apply-results");
    let before = fs::read(&config).expect("read config before");
    let output = run_theming(
        &[
            "theming",
            "apply",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ],
        &home,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let value = json_output(&output);
    let results = value["results"].as_array().expect("results array");
    assert_eq!(results.len(), 26);
    let outcome = |name: &str| {
        results
            .iter()
            .find(|result| result["target"] == name)
            .and_then(|result| result["outcome"].as_str())
            .unwrap_or("missing")
    };
    assert_eq!(outcome("gtk3"), "written");
    assert_eq!(outcome("gtk4"), "written");
    assert_eq!(outcome("gtk2"), "written");
    assert_eq!(outcome("qt5"), "written");
    assert_eq!(outcome("qt6"), "written");
    assert_eq!(outcome("kde"), "written");
    assert_eq!(outcome("environment"), "written");
    assert_eq!(outcome("vscodium"), "written");
    assert_eq!(outcome("cosmic"), "written");
    assert_eq!(outcome("wezterm"), "written");
    let written = results
        .iter()
        .filter(|result| result["outcome"] == "written")
        .count();
    assert_eq!(written, 22, "{value}");

    for file in [
        ".config/gtk-3.0/settings.ini",
        ".config/gtk-3.0/gtk.css",
        ".config/gtk-4.0/settings.ini",
        ".config/gtk-4.0/gtk.css",
        ".gtkrc-2.0",
        ".config/qt5ct/colors/desktop-settings-ashell.conf",
        ".config/qt6ct/colors/desktop-settings-ashell.conf",
        ".local/share/color-schemes/desktop-settings-ashell.colors",
        ".config/environment.d/95-desktop-settings-theme.conf",
        ".config/VSCodium/User/settings.json",
        ".config/cosmic/com.system76.CosmicTheme.Dark/v2/background",
        ".config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark",
        ".config/raffi/raffi.yaml",
        ".config/veila/config.toml",
        ".config/wezterm/wezterm.lua",
    ] {
        assert!(home.join(file).is_file(), "missing {file}");
    }
    let gtk3_css = fs::read_to_string(home.join(".config/gtk-3.0/gtk.css")).expect("read gtk3 css");
    assert!(gtk3_css.contains("#112233"), "{gtk3_css}");
    let gtk3_ini =
        fs::read_to_string(home.join(".config/gtk-3.0/settings.ini")).expect("read gtk3 ini");
    assert!(
        gtk3_ini.contains("gtk-font-name=Noto Sans 14"),
        "{gtk3_ini}"
    );
    let qt5_conf =
        fs::read_to_string(home.join(".config/qt5ct/qt5ct.conf")).expect("read qt5ct conf");
    assert!(
        qt5_conf.contains("general=\"Noto Sans,14,-1,5,63,0,0,0,0,0\""),
        "{qt5_conf}"
    );
    let raffi =
        fs::read_to_string(home.join(".config/raffi/raffi.yaml")).expect("read raffi config");
    assert!(raffi.contains("font_family: \"Noto Sans\""), "{raffi}");
    assert!(raffi.contains("text_main: \"#f0f0f0\""), "{raffi}");
    assert!(raffi.contains("text_muted: \"#868787\""), "{raffi}");
    assert!(raffi.contains("selection_bg: \"#13171b\""), "{raffi}");
    assert!(raffi.contains("bg: \"#090a0b\""), "{raffi}");
    let veila =
        fs::read_to_string(home.join(".config/veila/config.toml")).expect("read veila config");
    assert!(veila.contains("font_weight = 600"), "{veila}");
    assert_eq!(fs::read(&config).expect("read config after"), before);

    let human = run_theming(
        &["theming", "apply", "--config", config.to_str().unwrap()],
        &home,
    );
    assert!(human.status.success(), "{}", stderr(&human));
    let text = stdout(&human);
    assert!(text.contains("gtk3: written"), "{text}");
    assert!(text.contains("cosmic: written"), "{text}");
    assert!(text.contains("wezterm: written"), "{text}");
    assert!(
        text.contains("Niri color fields are managed by uniform theming"),
        "{text}"
    );
    assert!(
        text.contains("Raffi theme fields are managed by uniform theming"),
        "{text}"
    );
    assert!(
        text.contains("Veila theme fields are managed by uniform theming"),
        "{text}"
    );
}

#[test]
fn theming_apply_show_minimize_toggle_changes_decorations() {
    let (home, config) = theming_case("minimize");
    let config_arg = config.to_str().unwrap();

    let on = run_theming(
        &[
            "theming",
            "apply",
            "--config",
            config_arg,
            "--show-minimize",
            "true",
        ],
        &home,
    );
    assert!(on.status.success(), "{}", stderr(&on));
    let gtk3 = home.join(".config/gtk-3.0/settings.ini");
    let kde = home.join(".config/kdeglobals");
    assert!(
        fs::read_to_string(&gtk3)
            .expect("read gtk3")
            .contains("gtk-decoration-layout=:minimize,maximize,close")
    );
    assert!(
        fs::read_to_string(&kde)
            .expect("read kde")
            .contains("ButtonsOnRight=IAX")
    );
    let status = run_theming(
        &["theming", "status", "--json", "--config", config_arg],
        &home,
    );
    assert_eq!(json_output(&status)["show_minimize"], true);

    let off = run_theming(
        &[
            "theming",
            "apply",
            "--config",
            config_arg,
            "--show-minimize",
            "false",
        ],
        &home,
    );
    assert!(off.status.success(), "{}", stderr(&off));
    let gtk3_text = fs::read_to_string(&gtk3).expect("read gtk3 off");
    assert!(
        gtk3_text.contains("gtk-decoration-layout=:maximize,close"),
        "{gtk3_text}"
    );
    assert!(!gtk3_text.contains(":minimize"));
    let kde_text = fs::read_to_string(&kde).expect("read kde off");
    assert!(kde_text.contains("ButtonsOnRight=AX"), "{kde_text}");
    assert!(kde_text.contains("ButtonsOnLeft=\n"), "{kde_text}");
    let status = run_theming(
        &["theming", "status", "--json", "--config", config_arg],
        &home,
    );
    assert_eq!(json_output(&status)["show_minimize"], false);

    let preserved = run_theming(&["theming", "apply", "--config", config_arg], &home);
    assert!(preserved.status.success(), "{}", stderr(&preserved));
    let status = run_theming(
        &["theming", "status", "--json", "--config", config_arg],
        &home,
    );
    assert_eq!(json_output(&status)["show_minimize"], false);
    let gtk3_preserved = fs::read_to_string(&gtk3).expect("read gtk3 preserved");
    assert!(
        gtk3_preserved.contains("gtk-decoration-layout=:maximize,close"),
        "{gtk3_preserved}"
    );
    assert!(!gtk3_preserved.contains(":minimize"));

    let alias_on = run_theming(
        &[
            "theming",
            "apply",
            "--config",
            config_arg,
            "--show-minimize",
            "true",
        ],
        &home,
    );
    assert!(alias_on.status.success(), "{}", stderr(&alias_on));
    let alias_off = run_theming(
        &["theming", "apply", "--config", config_arg, "--no-minimize"],
        &home,
    );
    assert!(alias_off.status.success(), "{}", stderr(&alias_off));
    assert!(
        fs::read_to_string(&gtk3)
            .expect("read gtk3 alias")
            .contains("gtk-decoration-layout=:maximize,close")
    );
}

#[test]
fn theming_apply_uses_gnome_color_scheme_gsetting() {
    use std::os::unix::fs::PermissionsExt;

    let (home, config) = theming_case("color-scheme");
    let root = home.parent().unwrap().to_path_buf();
    let bin = root.join("gsettings-bin");
    fs::create_dir_all(&bin).expect("create fake gsettings dir");
    let log = root.join("gsettings.log");
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{}\"\n",
        log.display()
    );
    let gsettings = bin.join("gsettings");
    fs::write(&gsettings, script).expect("write fake gsettings");
    fs::set_permissions(&gsettings, fs::Permissions::from_mode(0o755)).expect("chmod gsettings");
    let path = format!("{}:{}", bin.display(), fake_bin().display());
    let config_arg = config.to_str().unwrap();

    let dark = dsctl_command()
        .args(["theming", "apply", "--config", config_arg, "--json"])
        .env("PATH", &path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dark apply");
    assert!(dark.status.success(), "{}", stderr(&dark));
    let json = json_output(&dark);
    assert!(
        json["color_scheme"]
            .as_str()
            .unwrap_or("")
            .contains("set to prefer-dark"),
        "{json}"
    );
    let calls = fs::read_to_string(&log).expect("read gsettings log");
    assert!(
        calls.contains("set org.gnome.desktop.interface color-scheme prefer-dark"),
        "{calls}"
    );

    fs::remove_file(&log).expect("clear gsettings log");
    let light_config = fs::read_to_string(&config)
        .expect("read config")
        .replace("#050607", "#f7f7f7")
        .replace("#f0f0f0", "#111111");
    fs::write(&config, light_config).expect("write light config");
    let light = dsctl_command()
        .args(["theming", "apply", "--config", config_arg, "--json"])
        .env("PATH", &path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run light apply");
    assert!(light.status.success(), "{}", stderr(&light));
    let json = json_output(&light);
    assert!(
        json["color_scheme"]
            .as_str()
            .unwrap_or("")
            .contains("set to default"),
        "{json}"
    );
    let calls = fs::read_to_string(&log).expect("read gsettings log");
    assert!(
        calls.contains("set org.gnome.desktop.interface color-scheme default"),
        "{calls}"
    );
}

#[test]
fn theming_invalid_colors_and_missing_config_exit_two() {
    let (home, config) = theming_case("invalid");
    fs::write(&config, "[appearance]\nprimary_color = \"zzzzzz\"\n")
        .expect("write invalid palette");
    for args in [
        vec!["theming", "show", "--config", config.to_str().unwrap()],
        vec!["theming", "apply", "--config", config.to_str().unwrap()],
    ] {
        let output = run_theming(&args, &home);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{}: {}",
            args[1],
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("hex") || stderr(&output).contains("invalid"),
            "{}",
            stderr(&output)
        );
    }
    assert!(!home.join(".config/gtk-3.0/settings.ini").exists());

    let missing = home.join(".config/ashell/missing.toml");
    let status = run_theming(
        &[
            "theming",
            "status",
            "--json",
            "--config",
            missing.to_str().unwrap(),
        ],
        &home,
    );
    assert!(status.status.success(), "{}", stderr(&status));
    let value = json_output(&status);
    assert_eq!(value["available"], false);
    assert!(value["targets"].as_array().expect("targets").is_empty());
    let show = run_theming(
        &["theming", "show", "--config", missing.to_str().unwrap()],
        &home,
    );
    assert_eq!(show.status.code(), Some(2));
    assert!(stderr(&show).contains("not found"), "{}", stderr(&show));
    let apply = run_theming(
        &["theming", "apply", "--config", missing.to_str().unwrap()],
        &home,
    );
    assert_eq!(apply.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn theming_target_failure_exits_one_and_never_writes_outside_home() {
    use std::os::unix::fs::symlink;

    let (home, config) = theming_case("symlink-failure");
    let root = home.parent().expect("root");
    let outside = root.join("outside");
    fs::create_dir_all(outside.join("cava")).expect("create outside cava");
    fs::remove_dir_all(home.join(".config/cava")).expect("remove cava dir");
    symlink(outside.join("cava"), home.join(".config/cava")).expect("symlink cava");
    let output = run_theming(
        &[
            "theming",
            "apply",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ],
        &home,
    );
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let value = json_output(&output);
    let cava = value["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|result| result["target"] == "cava")
        .expect("cava result");
    assert_eq!(cava["outcome"], "failed");
    assert!(
        cava["detail"]
            .as_str()
            .unwrap_or("")
            .contains("symlinked theming path"),
        "{cava}"
    );
    let outside_entries: Vec<_> = fs::read_dir(outside.join("cava"))
        .expect("read outside cava")
        .flatten()
        .collect();
    assert!(outside_entries.is_empty(), "wrote outside home");
    assert!(home.join(".config/gtk-3.0/settings.ini").is_file());
    assert!(stderr(&output).contains("1 theming target(s) failed"));
}

#[test]
fn theming_wezterm_config_file_env_is_preserved() {
    let (home, config) = theming_case("wezterm-env");
    let custom = home.join("my-wezterm.lua");
    fs::write(&custom, "return {}\n").expect("write custom wezterm config");
    let output = dsctl_command()
        .args([
            "theming",
            "apply",
            "--json",
            "--config",
            config.to_str().unwrap(),
        ])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("WEZTERM_CONFIG_FILE", &custom)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl theming with WEZTERM_CONFIG_FILE");
    assert!(output.status.success(), "{}", stderr(&output));
    let value = json_output(&output);
    let wezterm = value["results"]
        .as_array()
        .expect("results")
        .iter()
        .find(|result| result["target"] == "wezterm")
        .expect("wezterm result");
    assert_eq!(wezterm["outcome"], "skipped", "{wezterm}");
    assert!(
        wezterm["detail"]
            .as_str()
            .unwrap_or("")
            .contains(custom.to_str().unwrap()),
        "{wezterm}"
    );
    assert!(!home.join(".config/wezterm/wezterm.lua").exists());
    assert_eq!(
        fs::read_to_string(&custom).expect("read custom wezterm config"),
        "return {}\n"
    );
}

#[cfg(unix)]
#[test]
fn show_and_theming_fail_closed_without_component_or_validator() {
    use std::os::unix::fs::PermissionsExt;

    let (home, config) = theming_case("fail-closed");
    let root = home.parent().expect("theming root");
    let partial = root.join("partial-bin");
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(&partial).expect("create partial bin");
    let ashell = partial.join("ashell");
    fs::copy(fake_bin().join("ashell"), &ashell).expect("copy fake ashell");
    fs::set_permissions(&ashell, fs::Permissions::from_mode(0o755)).expect("chmod ashell");

    for args in [
        vec!["theming", "status", "--config", config.to_str().unwrap()],
        vec!["theming", "show", "--config", config.to_str().unwrap()],
        vec!["theming", "apply", "--config", config.to_str().unwrap()],
        vec!["show", "ashell", "--config", config.to_str().unwrap()],
    ] {
        let output = dsctl_command()
            .args(&args)
            .env("PATH", &partial)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl fail-closed");
        assert_eq!(
            output.status.code(),
            Some(2),
            "{}: {}",
            args.join(" "),
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("ashell-validate not found on PATH"),
            "{}: {}",
            args.join(" "),
            stderr(&output)
        );
    }

    let missing_niri = dsctl_command()
        .args([
            "show",
            "niri",
            "--config",
            fixture("desktop-settings-model/fixtures/feralos-niri-config.kdl")
                .to_str()
                .unwrap(),
        ])
        .env("PATH", empty_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .output()
        .expect("run dsctl show niri");
    assert_eq!(missing_niri.status.code(), Some(2));
    assert!(
        stderr(&missing_niri).contains("niri not found on PATH"),
        "{}",
        stderr(&missing_niri)
    );

    let partial_veila = root.join("partial-veila");
    let _ = fs::remove_dir_all(&partial_veila);
    fs::create_dir_all(&partial_veila).expect("create partial veila bin");
    let veila = partial_veila.join("veila");
    fs::copy(fake_bin().join("veila"), &veila).expect("copy fake veila");
    fs::set_permissions(&veila, fs::Permissions::from_mode(0o755)).expect("chmod veila");
    let show_veila = dsctl_command()
        .args([
            "show",
            "veila",
            "--config",
            fixture("veila-validate/fixtures/valid-minimal.toml")
                .to_str()
                .unwrap(),
        ])
        .env("PATH", &partial_veila)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .output()
        .expect("run dsctl show veila");
    assert_eq!(show_veila.status.code(), Some(2));
    assert!(
        stderr(&show_veila).contains("veila-validate not found on PATH"),
        "{}",
        stderr(&show_veila)
    );

    let partial_stasis = root.join("partial-stasis");
    let _ = fs::remove_dir_all(&partial_stasis);
    fs::create_dir_all(&partial_stasis).expect("create partial stasis bin");
    let stasis = partial_stasis.join("stasis");
    fs::copy(fake_bin().join("stasis"), &stasis).expect("copy fake stasis");
    fs::set_permissions(&stasis, fs::Permissions::from_mode(0o755)).expect("chmod stasis");
    let show_stasis = dsctl_command()
        .args([
            "show",
            "stasis",
            "--config",
            fixture("stasis-validate/fixtures/valid-minimal.rune")
                .to_str()
                .unwrap(),
        ])
        .env("PATH", &partial_stasis)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .output()
        .expect("run dsctl show stasis");
    assert_eq!(show_stasis.status.code(), Some(2));
    assert!(
        stderr(&show_stasis).contains("stasis-validate not found on PATH"),
        "{}",
        stderr(&show_stasis)
    );
}

#[cfg(unix)]
#[test]
fn show_item_and_theming_fail_closed_when_component_is_missing_with_validator_present() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-missing-component-validator")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let make_bin = |name: &str, files: &[&str]| -> PathBuf {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create validator-only bin");
        for file in files {
            let destination = directory.join(file);
            fs::copy(fake_bin().join(file), &destination).expect("copy fake validator");
            fs::set_permissions(&destination, fs::Permissions::from_mode(0o755))
                .expect("chmod fake validator");
        }
        directory
    };
    let run_path = |args: &[&str], path: &Path| -> Output {
        dsctl_command()
            .args(args)
            .env("PATH", path)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl with validator only")
    };

    let ashell_bin = make_bin("only-ashell-validate", &["ashell-validate"]);
    let ashell = temp_config("missing-component-ashell", b"position = \"Top\"\n");
    let ashell_arg = ashell.to_str().unwrap();
    for args in [
        vec!["show", "ashell", "--config", ashell_arg],
        vec![
            "item",
            "ashell",
            "custom-modules",
            "add",
            "--data",
            "{\"name\":\"x\"}",
            "--config",
            ashell_arg,
        ],
        vec!["theming", "status", "--config", ashell_arg],
        vec!["theming", "show", "--config", ashell_arg],
        vec!["theming", "apply", "--config", ashell_arg],
    ] {
        let output = run_path(&args, &ashell_bin);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("ashell not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }

    let veila_bin = make_bin("only-veila-validate", &["veila-validate"]);
    let veila = temp_config("missing-component-veila", b"theme = \"normandy\"\n");
    let veila_arg = veila.to_str().unwrap();
    for args in [
        vec!["show", "veila", "--config", veila_arg],
        vec![
            "item",
            "veila",
            "background-outputs",
            "add",
            "--data",
            "{\"name\":\"eDP-1\",\"path\":\"/x.png\"}",
            "--config",
            veila_arg,
        ],
    ] {
        let output = run_path(&args, &veila_bin);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("veila not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }

    let stasis_bin = make_bin("only-stasis-validate", &["stasis-validate"]);
    let stasis = temp_config(
        "missing-component-stasis",
        b"default:\n  monitor_games true\nend\n",
    );
    let stasis_arg = stasis.to_str().unwrap();
    for args in [
        vec!["show", "stasis", "--config", stasis_arg],
        vec![
            "item",
            "stasis",
            "game-blacklist",
            "add",
            "--data",
            "\"chess\"",
            "--config",
            stasis_arg,
        ],
    ] {
        let output = run_path(&args, &stasis_bin);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("stasis not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

#[cfg(unix)]
#[test]
fn mutating_and_validation_commands_fail_closed_without_component_or_validator() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-fail-closed-commands")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fail-closed root");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create fail-closed home");

    let make_bin = |name: &str, files: &[&str]| -> PathBuf {
        let directory = root.join(name);
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).expect("create partial bin");
        for file in files {
            let destination = directory.join(file);
            fs::copy(fake_bin().join(file), &destination).expect("copy fake binary");
            fs::set_permissions(&destination, fs::Permissions::from_mode(0o755))
                .expect("chmod fake binary");
        }
        directory
    };
    let run_path = |args: &[&str], path: &Path| -> Output {
        dsctl_command()
            .args(args)
            .env("PATH", path)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl fail-closed command")
    };

    let ashell = temp_config("fail-closed-ashell", b"position = \"Top\"\n");
    let ashell_arg = ashell.to_str().unwrap();
    let ashell_before = fs::read(&ashell).expect("read ashell");
    let only_ashell = make_bin("only-ashell", &["ashell"]);
    for args in [
        vec!["validate", "ashell", "--config", ashell_arg],
        vec![
            "set",
            "ashell",
            "--path",
            "position",
            "--value",
            "\"Bottom\"",
            "--config",
            ashell_arg,
        ],
        vec![
            "item",
            "ashell",
            "custom-modules",
            "add",
            "--data",
            "{\"name\":\"x\"}",
            "--config",
            ashell_arg,
        ],
        vec![
            "apply",
            "ashell",
            "--data",
            "{\"position\":\"Bottom\"}",
            "--config",
            ashell_arg,
        ],
        vec!["reset", "ashell", "--config", ashell_arg],
    ] {
        let output = run_path(&args, &only_ashell);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        assert!(
            stderr(&output).contains("ashell-validate not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&ashell).expect("read ashell after"), ashell_before);
    let only_ashell_validator = make_bin("only-ashell-validate", &["ashell-validate"]);
    for args in [
        vec!["validate", "ashell", "--config", ashell_arg],
        vec![
            "set",
            "ashell",
            "--path",
            "position",
            "--value",
            "\"Bottom\"",
            "--config",
            ashell_arg,
        ],
        vec![
            "apply",
            "ashell",
            "--data",
            "{\"position\":\"Bottom\"}",
            "--config",
            ashell_arg,
        ],
        vec!["reset", "ashell", "--config", ashell_arg],
    ] {
        let output = run_path(&args, &only_ashell_validator);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("ashell not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }

    let empty = make_bin("empty", &[]);
    let niri = temp_config("fail-closed-niri", b"layout {\n    gaps 8\n}\n");
    let niri_arg = niri.to_str().unwrap();
    let niri_before = fs::read(&niri).expect("read niri");
    for args in [
        vec!["validate", "niri", "--config", niri_arg],
        vec![
            "set",
            "niri",
            "--path",
            "layout.gaps",
            "--value",
            "20",
            "--config",
            niri_arg,
        ],
        vec![
            "item",
            "niri",
            "outputs",
            "add",
            "--data",
            "{\"name\":\"DP-1\"}",
            "--config",
            niri_arg,
        ],
        vec![
            "apply",
            "niri",
            "--data",
            "{\"layout_gaps\":20}",
            "--config",
            niri_arg,
        ],
    ] {
        let output = run_path(&args, &empty);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("niri not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&niri).expect("read niri after"), niri_before);

    let veila = temp_config("fail-closed-veila", b"theme = \"normandy\"\n");
    let veila_arg = veila.to_str().unwrap();
    let veila_before = fs::read(&veila).expect("read veila");
    let only_veila = make_bin("only-veila", &["veila"]);
    for args in [
        vec!["validate", "veila", "--config", veila_arg],
        vec![
            "set",
            "veila",
            "--path",
            "theme",
            "--value",
            "\"catppuccin\"",
            "--config",
            veila_arg,
        ],
        vec![
            "item",
            "veila",
            "background-outputs",
            "add",
            "--data",
            "{\"name\":\"eDP-1\",\"path\":\"/x.png\"}",
            "--config",
            veila_arg,
        ],
        vec![
            "apply",
            "veila",
            "--data",
            "{\"theme\":\"catppuccin\"}",
            "--config",
            veila_arg,
        ],
    ] {
        let output = run_path(&args, &only_veila);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("veila-validate not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&veila).expect("read veila after"), veila_before);
    let only_veila_validator = make_bin("only-veila-validate", &["veila-validate"]);
    for args in [
        vec!["validate", "veila", "--config", veila_arg],
        vec![
            "set",
            "veila",
            "--path",
            "theme",
            "--value",
            "\"catppuccin\"",
            "--config",
            veila_arg,
        ],
        vec![
            "apply",
            "veila",
            "--data",
            "{\"theme\":\"catppuccin\"}",
            "--config",
            veila_arg,
        ],
    ] {
        let output = run_path(&args, &only_veila_validator);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("veila not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }

    let stasis = temp_config(
        "fail-closed-stasis",
        b"default:\n  monitor_games true\nend\n",
    );
    let stasis_arg = stasis.to_str().unwrap();
    let stasis_before = fs::read(&stasis).expect("read stasis");
    let only_stasis = make_bin("only-stasis", &["stasis"]);
    for args in [
        vec!["validate", "stasis", "--config", stasis_arg],
        vec![
            "set",
            "stasis",
            "--path",
            "default.monitor_games",
            "--value",
            "false",
            "--config",
            stasis_arg,
        ],
        vec![
            "item",
            "stasis",
            "game-blacklist",
            "add",
            "--data",
            "\"chess\"",
            "--config",
            stasis_arg,
        ],
        vec![
            "apply",
            "stasis",
            "--data",
            "{\"default\":{\"monitor_games\":false}}",
            "--config",
            stasis_arg,
        ],
    ] {
        let output = run_path(&args, &only_stasis);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("stasis-validate not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&stasis).expect("read stasis after"), stasis_before);
    let only_stasis_validator = make_bin("only-stasis-validate", &["stasis-validate"]);
    for args in [
        vec!["validate", "stasis", "--config", stasis_arg],
        vec![
            "set",
            "stasis",
            "--path",
            "default.monitor_games",
            "--value",
            "false",
            "--config",
            stasis_arg,
        ],
        vec![
            "apply",
            "stasis",
            "--data",
            "{\"default\":{\"monitor_games\":false}}",
            "--config",
            stasis_arg,
        ],
    ] {
        let output = run_path(&args, &only_stasis_validator);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("stasis not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }

    let greetd = temp_config(
        "fail-closed-greetd",
        b"[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\n",
    );
    let greetd_arg = greetd.to_str().unwrap();
    let greetd_before = fs::read(&greetd).expect("read greetd");
    for args in [
        vec!["show", "greetd", "--config", greetd_arg],
        vec!["validate", "greetd", "--config", greetd_arg],
        vec![
            "set",
            "greetd",
            "--path",
            "default_session.user",
            "--value",
            "\"nobody\"",
            "--config",
            greetd_arg,
        ],
        vec![
            "apply",
            "greetd",
            "--data",
            "{\"default_session\":{\"user\":\"nobody\"}}",
            "--config",
            greetd_arg,
        ],
    ] {
        let output = run_path(&args, &empty);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("greetd not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&greetd).expect("read greetd after"), greetd_before);

    let regreet = temp_config("fail-closed-regreet", b"[env]\nFOO = \"bar\"\n");
    let regreet_arg = regreet.to_str().unwrap();
    let regreet_before = fs::read(&regreet).expect("read regreet");
    for args in [
        vec!["show", "regreet", "--config", regreet_arg],
        vec!["validate", "regreet", "--config", regreet_arg],
        vec![
            "set",
            "regreet",
            "--path",
            "background.fit",
            "--value",
            "\"Cover\"",
            "--config",
            regreet_arg,
        ],
        vec![
            "item",
            "regreet",
            "env",
            "add",
            "--key",
            "SHELL",
            "--data",
            "{\"value\":\"/bin/sh\"}",
            "--config",
            regreet_arg,
        ],
        vec![
            "apply",
            "regreet",
            "--data",
            "{\"skip_selection\":true}",
            "--config",
            regreet_arg,
        ],
    ] {
        let output = run_path(&args, &empty);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("regreet not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(
        fs::read(&regreet).expect("read regreet after"),
        regreet_before
    );

    let raffi = temp_config("fail-closed-raffi", b"general:\n  theme: dark\n");
    let raffi_arg = raffi.to_str().unwrap();
    let raffi_before = fs::read(&raffi).expect("read raffi");
    for args in [
        vec!["show", "raffi", "--config", raffi_arg],
        vec!["validate", "raffi", "--config", raffi_arg],
        vec![
            "set",
            "raffi",
            "--path",
            "general.theme",
            "--value",
            "\"light\"",
            "--config",
            raffi_arg,
        ],
        vec![
            "item",
            "raffi",
            "web-search",
            "add",
            "--data",
            "{\"name\":\"DDG\",\"keyword\":\"ddg\",\"url\":\"https://duckduckgo.com/?q={query}\"}",
            "--config",
            raffi_arg,
        ],
        vec![
            "apply",
            "raffi",
            "--data",
            "{\"general\":{\"theme\":\"light\"}}",
            "--config",
            raffi_arg,
        ],
    ] {
        let output = run_path(&args, &empty);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("raffi not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&raffi).expect("read raffi after"), raffi_before);
}

#[cfg(unix)]
#[test]
fn greetd_requires_validator_in_addition_to_binary() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-greetd-validator-gate")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create greetd gate root");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let make_bin = |name: &str, files: &[&str]| -> PathBuf {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create partial bin");
        for file in files {
            let destination = directory.join(file);
            fs::copy(fake_bin().join(file), &destination).expect("copy fake binary");
            fs::set_permissions(&destination, fs::Permissions::from_mode(0o755))
                .expect("chmod fake binary");
        }
        directory
    };
    let run_path = |args: &[&str], path: &Path| -> Output {
        dsctl_command()
            .args(args)
            .env("PATH", path)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl with partial greetd PATH")
    };
    let greetd = fixture("greetd-validate/fixtures/valid-minimal.toml");
    let greetd_arg = greetd.to_str().expect("utf8");
    let before = fs::read(&greetd).expect("read greetd");

    let only_greetd = make_bin("only-greetd", &["greetd"]);
    for args in [
        vec!["show", "greetd", "--config", greetd_arg],
        vec!["validate", "greetd", "--config", greetd_arg],
        vec![
            "set",
            "greetd",
            "--path",
            "terminal.vt",
            "--value",
            "2",
            "--config",
            greetd_arg,
        ],
        vec![
            "apply",
            "greetd",
            "--data",
            "{\"default_session\":{\"command\":\"other\"}}",
            "--config",
            greetd_arg,
        ],
    ] {
        let output = run_path(&args, &only_greetd);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("greetd-validate not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&greetd).expect("read greetd after"), before);

    let only_validator = make_bin("only-greetd-validate", &["greetd-validate"]);
    for args in [
        vec!["show", "greetd", "--config", greetd_arg],
        vec!["validate", "greetd", "--config", greetd_arg],
    ] {
        let output = run_path(&args, &only_validator);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("greetd not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
}

#[cfg(unix)]
#[test]
fn raffi_requires_validator_in_addition_to_binary() {
    use std::os::unix::fs::PermissionsExt;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-raffi-validator-gate")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create raffi gate root");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let make_bin = |name: &str, files: &[&str]| -> PathBuf {
        let directory = root.join(name);
        fs::create_dir_all(&directory).expect("create partial bin");
        for file in files {
            let destination = directory.join(file);
            fs::copy(fake_bin().join(file), &destination).expect("copy fake binary");
            fs::set_permissions(&destination, fs::Permissions::from_mode(0o755))
                .expect("chmod fake binary");
        }
        directory
    };
    let run_path = |args: &[&str], path: &Path| -> Output {
        dsctl_command()
            .args(args)
            .env("PATH", path)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl with partial raffi PATH")
    };
    let raffi = temp_config("raffi-validator-gate", b"general:\n  theme: dark\n");
    let raffi_arg = raffi.to_str().unwrap();
    let before = fs::read(&raffi).expect("read raffi");

    let only_raffi = make_bin("only-raffi", &["raffi"]);
    for args in [
        vec!["show", "raffi", "--config", raffi_arg],
        vec!["validate", "raffi", "--config", raffi_arg],
        vec![
            "set",
            "raffi",
            "--path",
            "general.theme",
            "--value",
            "\"light\"",
            "--config",
            raffi_arg,
        ],
        vec![
            "apply",
            "raffi",
            "--data",
            "{\"general\":{\"theme\":\"light\"}}",
            "--config",
            raffi_arg,
        ],
    ] {
        let output = run_path(&args, &only_raffi);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("raffi-validate not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&raffi).expect("read raffi after"), before);

    let only_validator = make_bin("only-raffi-validate", &["raffi-validate"]);
    for args in [
        vec!["show", "raffi", "--config", raffi_arg],
        vec!["validate", "raffi", "--config", raffi_arg],
        vec![
            "set",
            "raffi",
            "--path",
            "general.theme",
            "--value",
            "\"light\"",
            "--config",
            raffi_arg,
        ],
        vec![
            "apply",
            "raffi",
            "--data",
            "{\"general\":{\"theme\":\"light\"}}",
            "--config",
            raffi_arg,
        ],
    ] {
        let output = run_path(&args, &only_validator);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            stderr(&output).contains("raffi not found on PATH"),
            "{args:?}: {}",
            stderr(&output)
        );
    }
    assert_eq!(fs::read(&raffi).expect("read raffi after"), before);
}

#[test]
fn theming_commands_expose_cli_gui_parity_and_reject_root_home() {
    let help = run(&["theming", "--help"]);
    assert!(help.status.success(), "{}", stderr(&help));
    let text = stdout(&help);
    for expected in ["status", "show", "apply"] {
        assert!(text.contains(expected), "missing {expected}:\n{text}");
    }
    let apply_help = run(&["theming", "apply", "--help"]);
    assert!(apply_help.status.success(), "{}", stderr(&apply_help));
    let apply_text = stdout(&apply_help);
    for expected in ["--show-minimize", "--no-minimize", "--json", "--config"] {
        assert!(
            apply_text.contains(expected),
            "missing {expected}:\n{apply_text}"
        );
    }

    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("theming-root-home")
        .join(std::process::id().to_string());
    fs::create_dir_all(&home).expect("create root-home config dir");
    let output = dsctl_command()
        .args(["theming", "status", "--json"])
        .env("PATH", fake_bin())
        .env("HOME", "/")
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl with root home");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("/"), "{}", stderr(&output));
}

#[test]
fn stasis_rejects_injected_reserved_duplicate_and_empty_actions_and_profiles() {
    let path = temp_config(
        "stasis-injection",
        b"default:\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\nend\n",
    );
    let before = fs::read(&path).expect("read before");
    for data in [
        "{\"name\":\"ac\",\"timeout\":1}",
        "{\"name\":\"battery\",\"timeout\":1}",
        "{\"name\":\"end\",\"timeout\":1}",
        "{\"name\":\"bad:name\",\"timeout\":1}",
        "{\"name\":\"bad\\nname\",\"timeout\":1}",
        "{\"name\":\"custom\"}",
    ] {
        let output = run_item("stasis", "action-blocks", "add", &["--data", data], &path);
        assert_eq!(output.status.code(), Some(2), "{data}: {}", stderr(&output));
        assert_eq!(fs::read(&path).expect("read after"), before, "{data}");
    }
    for kind in ["ac-action-blocks", "battery-action-blocks"] {
        let output = run_item(
            "stasis",
            kind,
            "add",
            &["--data", "{\"name\":\"end\",\"timeout\":1}"],
            &path,
        );
        assert_eq!(output.status.code(), Some(2), "{kind}: {}", stderr(&output));
        assert_eq!(fs::read(&path).expect("read after"), before, "{kind}");
    }
    let regex_data = serde_json::json!({
        "default": { "game_blacklist": [format!("r\"abc\\\"")] }
    })
    .to_string();
    for data in [
        "{\"default\":{\"actions\":[{\"name\":\"one\",\"timeout\":1},{\"name\":\"one\",\"timeout\":2}]}}".to_owned(),
        "{\"default\":{\"actions\":[{\"name\":\"custom\"}]}}".to_owned(),
        "{\"profiles\":{\"ghost\":{}}}".to_owned(),
        "{\"profiles\":{\"ac\":{\"mode\":\"overlay\"}}}".to_owned(),
        regex_data,
    ] {
        let output = run(&[
            "apply",
            "stasis",
            "--data",
            &data,
            "--config",
            path.to_str().unwrap(),
        ]);
        assert!(!output.status.success(), "{data}: {}", stderr(&output));
        assert_eq!(fs::read(&path).expect("read after"), before, "{data}");
    }
    let reserved_set = run(&[
        "set",
        "stasis",
        "--path",
        "default.ac.ac.timeout",
        "--value",
        "1",
        "--config",
        path.to_str().unwrap(),
    ]);
    assert_eq!(reserved_set.status.code(), Some(2));
    assert_eq!(fs::read(&path).expect("read after"), before);

    let add_empty = run_item(
        "stasis",
        "profiles",
        "add",
        &["--key", "quick", "--data", "{}"],
        &path,
    );
    assert!(add_empty.status.success(), "{}", stderr(&add_empty));
    let rendered = fs::read_to_string(&path).expect("read added profile");
    let config = desktop_settings_model::stasis::StasisConfig::parse(&rendered)
        .expect("parse added profile");
    assert_eq!(
        config
            .values()
            .profiles
            .get("quick")
            .expect("quick profile")
            .mode
            .as_deref(),
        Some("overlay")
    );
    let before_rename = fs::read(&path).expect("read before rename");
    for data in [
        "\"ac\"",
        "\"battery\"",
        "\"end\"",
        "\"bad:name\"",
        "\"bad\\nname\"",
    ] {
        let output = run_item(
            "stasis",
            "profiles",
            "rename",
            &["--key", "quick", "--data", data],
            &path,
        );
        assert!(!output.status.success(), "{data}: {}", stderr(&output));
        assert_eq!(
            fs::read(&path).expect("read after rename"),
            before_rename,
            "{data}"
        );
    }
}

fn built_validator(name: &str) -> PathBuf {
    let exe = std::env::current_exe().expect("current test binary");
    let directory = exe
        .parent()
        .expect("test binary directory")
        .parent()
        .expect("target profile directory")
        .to_path_buf();
    let validator = directory.join(name);
    assert!(
        validator.is_file(),
        "built validator missing: {}",
        validator.display()
    );
    validator
}

fn run_with_path(args: &[&str], path: &str) -> Output {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-real-validator-home");
    fs::create_dir_all(&home).expect("create home");
    dsctl_command()
        .args(args)
        .env("PATH", path)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl")
}

#[test]
fn validate_veila_uses_the_fake_validator() {
    let config = fixture("veila-validate/fixtures/valid-full.toml");
    let valid = run(&["validate", "veila", "--config", config.to_str().unwrap()]);
    assert!(valid.status.success(), "{}", stderr(&valid));
    assert!(stdout(&valid).contains("\"valid\":true"));

    let invalid = temp_config("veila-invalid", b"# INVALID\ntheme = \"default\"\n");
    let rejected = run(&["validate", "veila", "--config", invalid.to_str().unwrap()]);
    assert_eq!(rejected.status.code(), Some(1));
    assert!(stdout(&rejected).contains("\"valid\":false"));
    let show_rejected = run(&["show", "veila", "--config", invalid.to_str().unwrap()]);
    assert_eq!(
        show_rejected.status.code(),
        Some(1),
        "{}",
        stderr(&show_rejected)
    );
}

#[test]
fn validate_stasis_uses_the_fake_validator() {
    let config = fixture("stasis-validate/fixtures/feralos-stasis.rune");
    let valid = run(&["validate", "stasis", "--config", config.to_str().unwrap()]);
    assert!(valid.status.success(), "{}", stderr(&valid));
    assert!(stdout(&valid).contains("\"valid\":true"));

    let invalid = temp_config("stasis-invalid", b"default:\n  # INVALID\nend\n");
    let rejected = run(&["validate", "stasis", "--config", invalid.to_str().unwrap()]);
    assert_eq!(rejected.status.code(), Some(1));
    assert!(stdout(&rejected).contains("\"valid\":false"));
    let show_rejected = run(&["show", "stasis", "--config", invalid.to_str().unwrap()]);
    assert_eq!(
        show_rejected.status.code(),
        Some(1),
        "{}",
        stderr(&show_rejected)
    );
}

#[test]
fn validate_greetd_veila_stasis_and_raffi_without_validators_exit_two() {
    let greetd = fixture("greetd-validate/fixtures/valid-minimal.toml");
    let veila = fixture("veila-validate/fixtures/valid-minimal.toml");
    let stasis = fixture("stasis-validate/fixtures/valid-minimal.rune");
    let raffi = fixture("raffi-validate/fixtures/valid-minimal.yaml");
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    for (component, path) in [
        ("greetd", greetd),
        ("veila", veila),
        ("stasis", stasis),
        ("raffi", raffi),
    ] {
        let output = dsctl_command()
            .args(["validate", component, "--config", path.to_str().unwrap()])
            .env("PATH", empty_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .output()
            .expect("run dsctl");
        assert_eq!(output.status.code(), Some(2), "{component}");
        assert!(stderr(&output).contains("not found"), "{component}");
        let shown = dsctl_command()
            .args(["show", component, "--config", path.to_str().unwrap()])
            .env("PATH", empty_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .output()
            .expect("run dsctl");
        assert_eq!(shown.status.code(), Some(2), "{component} show");
        assert!(stderr(&shown).contains("not found"), "{component} show");
    }
}

#[test]
fn real_veila_validator_drives_validate_and_set_rejection() {
    let validator = built_validator("veila-validate");
    let target = validator.parent().expect("validator directory");
    let path_env = format!("{}:{}", target.display(), fake_bin().display());

    let valid = fixture("veila-validate/fixtures/valid-full.toml");
    let output = run_with_path(
        &["validate", "veila", "--config", valid.to_str().unwrap()],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));

    let invalid = fixture("veila-validate/fixtures/invalid-color.toml");
    let output = run_with_path(
        &["validate", "veila", "--config", invalid.to_str().unwrap()],
        &path_env,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\": false"));

    let path = temp_config(
        "real-veila-set",
        b"[idle]\nenabled = true\nlock_after_seconds = 300\n",
    );
    let before = fs::read(&path).expect("read before");
    let output = run_with_path(
        &[
            "set",
            "veila",
            "--path",
            "idle.lock_after_seconds",
            "--value",
            "1",
            "--config",
            path.to_str().unwrap(),
        ],
        &path_env,
    );
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(fs::read(&path).expect("read after"), before);
}

#[test]
fn real_stasis_validator_drives_validate_and_apply() {
    let validator = built_validator("stasis-validate");
    let target = validator.parent().expect("validator directory");
    let path_env = format!("{}:{}", target.display(), fake_bin().display());

    let valid = fixture("stasis-validate/fixtures/feralos-stasis.rune");
    let output = run_with_path(
        &["validate", "stasis", "--config", valid.to_str().unwrap()],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));

    let invalid = fixture("stasis-validate/fixtures/invalid-unknown-key.rune");
    let output = run_with_path(
        &["validate", "stasis", "--config", invalid.to_str().unwrap()],
        &path_env,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\": false"));

    let path = temp_config(
        "real-stasis-apply",
        b"default:\n  debounce_seconds 5\nend\n",
    );
    let output = run_with_path(
        &[
            "apply",
            "stasis",
            "--data",
            "{\"default\":{\"debounce_seconds\":10}}",
            "--config",
            path.to_str().unwrap(),
        ],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&path)
            .expect("read applied stasis")
            .contains("debounce_seconds 10")
    );
}

#[test]
fn real_greetd_validator_drives_validate_and_apply() {
    let validator = built_validator("greetd-validate");
    let target = validator.parent().expect("validator directory");
    let path_env = format!("{}:{}", target.display(), fake_bin().display());

    let valid = fixture("greetd-validate/fixtures/valid-full.toml");
    let output = run_with_path(
        &["validate", "greetd", "--config", valid.to_str().unwrap()],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));

    let invalid = fixture("greetd-validate/fixtures/invalid-vt-keyword.toml");
    let output = run_with_path(
        &["validate", "greetd", "--config", invalid.to_str().unwrap()],
        &path_env,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\": false"));

    let path = temp_config(
        "real-greetd-apply",
        b"[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"\n",
    );
    let output = run_with_path(
        &[
            "apply",
            "greetd",
            "--data",
            "{\"default_session\":{\"command\":\"sway\"}}",
            "--config",
            path.to_str().unwrap(),
        ],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&path)
            .expect("read applied greetd")
            .contains("command = \"sway\"")
    );
}

#[test]
fn real_raffi_validator_drives_validate_and_apply() {
    let validator = built_validator("raffi-validate");
    let target = validator.parent().expect("validator directory");
    let path_env = format!("{}:{}", target.display(), fake_bin().display());

    let valid = fixture("raffi-validate/fixtures/valid-full.yaml");
    let output = run_with_path(
        &["validate", "raffi", "--config", valid.to_str().unwrap()],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("\"valid\": true"));

    let invalid = fixture("raffi-validate/fixtures/invalid-enum.yaml");
    let output = run_with_path(
        &["validate", "raffi", "--config", invalid.to_str().unwrap()],
        &path_env,
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("\"valid\": false"));

    let path = temp_config("real-raffi-apply", b"version: 1\ngeneral:\n  theme: dark\n");
    let output = run_with_path(
        &[
            "apply",
            "raffi",
            "--data",
            "{\"general\":{\"theme\":\"light\"}}",
            "--config",
            path.to_str().unwrap(),
        ],
        &path_env,
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        fs::read_to_string(&path)
            .expect("read applied raffi")
            .contains("theme: light")
    );
}

#[test]
fn settings_default_path_uses_user_config_home() {
    use std::os::unix::fs::PermissionsExt;

    let home = prefs_home("cli-settings-default");
    let expected = home.join("desktop-settings/config.yaml");
    let set = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .args(["settings", "set", "legacy_awww", "true"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl settings set with default home path");
    assert!(set.status.success(), "{}", stderr(&set));
    assert_eq!(
        fs::metadata(&expected)
            .expect("created feature config")
            .permissions()
            .mode()
            & 0o777,
        0o644
    );
    assert!(
        fs::read_to_string(&expected)
            .expect("read created feature config")
            .contains("legacy_awww: true")
    );

    let show = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .args(["settings", "show", "--json"])
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl settings show with default home path");
    assert!(show.status.success(), "{}", stderr(&show));
    let value: serde_json::Value =
        serde_json::from_slice(&show.stdout).expect("settings JSON with default home path");
    assert_eq!(value["path"], expected.display().to_string());
    assert_eq!(value["features"]["legacy_awww"], true);
}

fn settings_fixture(name: &str, source: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-settings")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create settings fixture dir");
    let path = directory.join("config.yaml");
    if !source.is_empty() {
        fs::write(&path, source).expect("write settings fixture");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640))
            .expect("chmod settings fixture");
    }
    path
}

fn run_settings(settings: &Path, args: &[&str]) -> Output {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-home");
    fs::create_dir_all(&home).expect("create home");
    let mut command = isolated_command(env!("CARGO_BIN_EXE_dsctl"));
    command
        .arg("--settings-config")
        .arg(settings)
        .args(args)
        .env("PATH", fake_bin())
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US");
    command.output().expect("run dsctl with settings")
}

#[test]
fn settings_show_and_set_preserve_unknown_content_and_create_0644() {
    use std::os::unix::fs::PermissionsExt;

    let missing = settings_fixture("defaults-missing", "");
    let show = run_settings(&missing, &["settings", "show", "--json"]);
    assert!(show.status.success(), "{}", stderr(&show));
    let value: serde_json::Value = serde_json::from_slice(&show.stdout).expect("settings JSON");
    assert_eq!(value["path"], missing.display().to_string());
    let features = value["features"].as_object().expect("features object");
    assert_eq!(features.len(), 12);
    assert_eq!(features["ashell"], true);
    assert_eq!(features["awww_session"], true);
    assert_eq!(features["legacy_awww"], false);
    assert_eq!(features["theming"], true);
    assert_eq!(features["applications"], true);
    assert_eq!(features["log_notify"], true);

    let created = run_settings(&missing, &["settings", "set", "legacy_awww", "true"]);
    assert!(created.status.success(), "{}", stderr(&created));
    assert_eq!(
        fs::metadata(&missing).unwrap().permissions().mode() & 0o777,
        0o644
    );
    assert!(
        fs::read_to_string(&missing)
            .expect("read created config")
            .contains("legacy_awww: true")
    );

    let source = "# keep headline\ncustom:\n  nested: 1\nfeatures:\n  ashell: true # keep\n  niri: true\n  unknown_feature: yes\n";
    let path = settings_fixture("preserve", source);
    let set = run_settings(&path, &["settings", "set", "niri", "false"]);
    assert!(set.status.success(), "{}", stderr(&set));
    let rendered = fs::read_to_string(&path).expect("read settings");
    assert!(rendered.contains("# keep headline\n"), "{rendered}");
    assert!(rendered.contains("custom:\n  nested: 1\n"), "{rendered}");
    assert!(rendered.contains("ashell: true # keep\n"), "{rendered}");
    assert!(rendered.contains("niri: false\n"), "{rendered}");
    assert!(rendered.contains("unknown_feature: yes\n"), "{rendered}");

    let plain = run_settings(&path, &["settings", "show"]);
    assert!(plain.status.success(), "{}", stderr(&plain));
    let text = stdout(&plain);
    assert!(
        text.contains(&format!("path: {}", path.display())),
        "{text}"
    );
    assert!(text.contains("niri: false"), "{text}");
    assert!(text.contains("legacy_awww: false"), "{text}");

    let before = fs::read(&path).expect("read before invalid");
    let unknown = run_settings(&path, &["settings", "set", "bogus", "true"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(
        stderr(&unknown).contains("unknown feature"),
        "{}",
        stderr(&unknown)
    );
    let bad_bool = run_settings(&path, &["settings", "set", "niri", "maybe"]);
    assert_eq!(bad_bool.status.code(), Some(2));
    assert!(
        stderr(&bad_bool).contains("true or false"),
        "{}",
        stderr(&bad_bool)
    );
    assert_eq!(fs::read(&path).expect("read after invalid"), before);
}

#[test]
fn settings_invalid_yaml_reports_error_and_refuses_writes() {
    let path = settings_fixture("invalid", "features:\n  ashell: nope\n");
    let before = fs::read(&path).expect("read invalid");
    let show = run_settings(&path, &["settings", "show"]);
    assert_eq!(show.status.code(), Some(2));
    let message = stderr(&show);
    assert!(message.contains("invalid feature config"), "{message}");
    assert!(message.contains("ashell"), "{message}");
    let set = run_settings(&path, &["settings", "set", "ashell", "false"]);
    assert_eq!(set.status.code(), Some(2));
    assert!(stderr(&set).contains("invalid feature config"));
    assert_eq!(fs::read(&path).expect("read unchanged"), before);

    let detect = run_settings(&path, &["detect"]);
    assert!(detect.status.success(), "{}", stderr(&detect));
    assert!(
        stderr(&detect).contains("invalid feature config"),
        "{}",
        stderr(&detect)
    );
}

#[test]
fn settings_feature_flags_gate_cli_operations_and_detect_availability() {
    let settings = settings_fixture(
        "gating",
        "features:\n  ashell: false\n  niri: false\n  theming: false\n  applications: false\n  awww_session: false\n  legacy_awww: false\n",
    );
    let ashell_config = temp_config("settings-ashell", b"position = \"Top\"\n");
    let output = run_settings(&settings, &["detect"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("ashell:"), "{text}");
    assert!(text.contains("ashell available: disabled"), "{text}");
    assert!(text.contains("niri available: disabled"), "{text}");
    assert!(text.contains("awww-session available: disabled"), "{text}");

    for args in [
        vec![
            "show",
            "ashell",
            "--config",
            ashell_config.to_str().unwrap(),
        ],
        vec![
            "validate",
            "ashell",
            "--config",
            ashell_config.to_str().unwrap(),
        ],
        vec![
            "set",
            "ashell",
            "--path",
            "position",
            "--value",
            "\"Bottom\"",
            "--config",
            ashell_config.to_str().unwrap(),
        ],
        vec![
            "apply",
            "ashell",
            "--data",
            "{\"position\":\"Bottom\"}",
            "--config",
            ashell_config.to_str().unwrap(),
        ],
        vec![
            "reset",
            "ashell",
            "--config",
            ashell_config.to_str().unwrap(),
        ],
        vec!["theming", "status"],
        vec!["apps", "list"],
        vec!["awww-session", "--image", "/missing.png"],
    ] {
        let refused = run_settings(&settings, &args);
        assert_eq!(
            refused.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&refused)
        );
        let message = stderr(&refused);
        assert!(message.contains("disabled"), "{args:?}: {message}");
    }
    assert_eq!(
        fs::read(&ashell_config).expect("read ashell config"),
        b"position = \"Top\"\n"
    );

    let enable = run_settings(&settings, &["settings", "set", "ashell", "true"]);
    assert!(enable.status.success(), "{}", stderr(&enable));
    let show = run_settings(
        &settings,
        &[
            "show",
            "ashell",
            "--config",
            ashell_config.to_str().unwrap(),
        ],
    );
    assert!(show.status.success(), "{}", stderr(&show));
    let detect = run_settings(&settings, &["detect"]);
    assert!(stdout(&detect).contains("ashell available: available"));
}

#[test]
fn invalid_system_config_is_reported_before_feature_gates() {
    let settings = settings_fixture("invalid-gates", "features:\n  ashell: nope\n");
    let ashell = temp_config("invalid-gates-ashell", b"position = \"Top\"\n");
    let niri = temp_config("invalid-gates-niri", b"layout {\n    gaps 8\n}\n");
    let ashell_arg = ashell.to_str().unwrap();
    let niri_arg = niri.to_str().unwrap();
    let ashell_before = fs::read(&ashell).expect("read ashell before");
    let niri_before = fs::read(&niri).expect("read niri before");
    let cases: Vec<Vec<&str>> = vec![
        vec!["show", "ashell", "--config", ashell_arg],
        vec!["validate", "ashell", "--config", ashell_arg],
        vec![
            "set",
            "ashell",
            "--path",
            "position",
            "--value",
            "\"Bottom\"",
            "--config",
            ashell_arg,
        ],
        vec![
            "item",
            "ashell",
            "modules-left",
            "add",
            "--data",
            "[\"clock\"]",
            "--config",
            ashell_arg,
        ],
        vec![
            "apply",
            "ashell",
            "--data",
            "{\"position\":\"Bottom\"}",
            "--config",
            ashell_arg,
        ],
        vec!["reset", "ashell", "--config", ashell_arg],
        vec!["theming", "status"],
        vec!["theming", "show"],
        vec!["theming", "apply"],
        vec!["apps", "list"],
        vec!["awww", "--remove", "--config", niri_arg],
        vec!["awww-session", "--image", "/missing.png"],
    ];
    for args in &cases {
        let output = run_settings(&settings, args.as_slice());
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            stderr(&output)
        );
        let message = stderr(&output);
        assert!(
            message.contains("invalid feature config"),
            "{args:?}: {message}"
        );
        assert!(!message.contains("is false"), "{args:?}: {message}");
        assert!(!message.contains(" is disabled"), "{args:?}: {message}");
    }
    assert_eq!(fs::read(&ashell).expect("read ashell after"), ashell_before);
    assert_eq!(fs::read(&niri).expect("read niri after"), niri_before);
}

fn split_doc_shell_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = input.chars();
    while let Some(character) = chars.next() {
        match character {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '\\' if in_double => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

#[test]
fn documented_set_examples_execute() {
    let docs_dir = workspace().join("docs/cli");
    let mut docs: Vec<PathBuf> = fs::read_dir(&docs_dir)
        .expect("read docs/cli")
        .map(|entry| entry.expect("doc entry").path())
        .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some("md"))
        .collect();
    docs.sort();
    let mut executed = 0;
    for doc in docs {
        let text = fs::read_to_string(&doc).expect("read doc");
        for (line_number, command) in fenced_bash_commands(&text) {
            let Some(rest) = command.strip_prefix("dsctl set ") else {
                continue;
            };
            if command.contains('<') {
                continue;
            }
            let words = split_doc_shell_words(rest);
            assert!(
                words.len() >= 5,
                "{}:{}: {command}",
                doc.display(),
                line_number
            );
            let component = words[0].as_str();
            let baseline: &[u8] = match component {
                "ashell" => &b"position = \"Top\"\n"[..],
                "niri" => &b"layout {\n    gaps 8\n}\n"[..],
                "veila" => &b"theme = \"normandy\"\n"[..],
                "stasis" => {
                    &b"default:\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\nend\n"[..]
                }
                "raffi" => &b"version: 1\ngeneral:\n  theme: dark\n"[..],
                other => panic!(
                    "unexpected component {other} in {}:{}",
                    doc.display(),
                    line_number
                ),
            };
            let path = temp_config(&format!("documented-set-{executed}"), baseline);
            let config = path.to_str().unwrap();
            let mut args = vec!["set"];
            args.extend(words.iter().map(String::as_str));
            args.push("--config");
            args.push(config);
            let output = run(&args);
            assert!(
                output.status.success(),
                "{}:{} `{}`: {}",
                doc.display(),
                line_number,
                command,
                stderr(&output)
            );
            executed += 1;
        }
    }
    assert!(
        executed >= 20,
        "expected documented set examples, ran {executed}"
    );
}

#[test]
fn documented_item_keyed_move_and_add_without_identity() {
    let path = temp_config("item-doc-keyed", b"layout {\n    gaps 8\n}\n");
    for (key, data) in [("DP-1", "{\"scale\":2}"), ("DP-2", "{\"scale\":1}")] {
        let added = run_item(
            "niri",
            "outputs",
            "add",
            &["--key", key, "--data", data],
            &path,
        );
        assert!(added.status.success(), "{key}: {}", stderr(&added));
    }
    let rendered = fs::read_to_string(&path).expect("read keyed outputs");
    assert!(rendered.contains("output \"DP-1\""), "{rendered}");
    assert!(rendered.contains("output \"DP-2\""), "{rendered}");

    let moved = run_item(
        "niri",
        "outputs",
        "move",
        &["--key", "DP-1", "--to", "1"],
        &path,
    );
    assert!(
        moved.status.success(),
        "keyed move without --index: {}",
        stderr(&moved)
    );
    let rendered = fs::read_to_string(&path).expect("read moved outputs");
    let config =
        desktop_settings_model::niri::NiriConfig::parse(rendered).expect("parse moved outputs");
    assert_eq!(
        config
            .values()
            .outputs
            .iter()
            .map(|output| output.name.as_str())
            .collect::<Vec<_>>(),
        ["DP-2", "DP-1"]
    );

    let ashell = temp_config("item-doc-key", b"[settings]\n");
    let added = run_item(
        "ashell",
        "custom-modules",
        "add",
        &["--key", "alpha", "--data", "{\"command\":\"a\"}"],
        &ashell,
    );
    assert!(added.status.success(), "{}", stderr(&added));
    let rendered = fs::read_to_string(&ashell).expect("read custom modules");
    assert!(rendered.contains("name = \"alpha\""), "{rendered}");

    let indexed = temp_config("item-doc-indexed", b"layout {\n    gaps 8\n}\n");
    for command in ["waybar", "foot"] {
        let data = format!("{{\"command\":[\"{command}\"]}}");
        let added = run_item("niri", "spawn", "add", &["--data", &data], &indexed);
        assert!(added.status.success(), "{command}: {}", stderr(&added));
    }
    let missing_index = run_item("niri", "spawn", "move", &["--to", "0"], &indexed);
    assert_eq!(missing_index.status.code(), Some(2));
    assert!(
        stderr(&missing_index).contains("needs --index"),
        "{}",
        stderr(&missing_index)
    );
    let moved = run_item(
        "niri",
        "spawn",
        "move",
        &["--index", "0", "--to", "1"],
        &indexed,
    );
    assert!(moved.status.success(), "{}", stderr(&moved));
}

fn write_cli_gtk4_appearance_at(config: &Path, layout: &str) {
    let write = |relative: &str, contents: &str| {
        let path = config.join(relative);
        fs::create_dir_all(path.parent().expect("gtk4 parent")).expect("create gtk4 dir");
        fs::write(&path, contents).expect("write gtk4 file");
    };
    write(
        "gtk-4.0/settings.ini",
        &format!(
            "[Settings]\ngtk-theme-name=Adwaita-dark\ngtk-font-name=Noto Sans 11\ngtk-application-prefer-dark-theme=true\ngtk-decoration-layout={layout}\n"
        ),
    );
    write(
        "gtk-4.0/gtk.css",
        "\
@define-color theme_bg_color #0a0b0c;
@define-color theme_fg_color #eeeeee;
@define-color theme_selected_bg_color #ff0000;
@define-color accent_bg_color #ff0000;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color destructive_bg_color #0000ff;
@define-color error_bg_color #0000ff;
@define-color window_bg_color #0a0b0c;
@define-color window_fg_color #eeeeee;
@define-color headerbar_bg_color #0a0b0c;
@define-color headerbar_fg_color #eeeeee;
color-scheme: dark;
",
    );
}

fn write_cli_gtk4_appearance(home: &Path, layout: &str) {
    write_cli_gtk4_appearance_at(&home.join(".config"), layout);
}

#[test]
fn theming_status_and_show_report_gtk4_system_appearance() {
    let (home, config) = theming_case("system-appearance");
    write_cli_gtk4_appearance(&home, "close:minimize,maximize");
    let settings_path = home.join(".config/gtk-4.0/settings.ini");
    let css_path = home.join(".config/gtk-4.0/gtk.css");
    let settings_before = fs::read(&settings_path).expect("read settings before");
    let css_before = fs::read(&css_path).expect("read gtk.css before");
    let config_arg = config.to_str().unwrap();

    for command in ["status", "show"] {
        let output = run_theming(
            &["theming", command, "--json", "--config", config_arg],
            &home,
        );
        assert!(output.status.success(), "{command}: {}", stderr(&output));
        let value = json_output(&output);
        let appearance = &value["system_appearance"];
        assert_eq!(appearance["source"], "gtk4");
        assert_eq!(appearance["present"], true);
        assert_eq!(appearance["dark"], true);
        assert_eq!(
            appearance["button_layout"]["left"],
            serde_json::json!(["close"])
        );
        assert_eq!(
            appearance["button_layout"]["right"],
            serde_json::json!(["minimize", "maximize"])
        );
        let colors = &appearance["colors"];
        assert_eq!(colors["background"], "#0a0b0c");
        assert_eq!(colors["foreground"], "#eeeeee");
        assert_eq!(colors["primary"], "#ff0000");
        assert_eq!(colors["success"], "#00ff00");
        assert_eq!(colors["warning"], "#ffff00");
        assert_eq!(colors["error"], "#0000ff");
        assert_eq!(appearance["theme_name"], "Adwaita-dark");
        assert_eq!(appearance["font_name"], "Noto Sans 11");

        let human = run_theming(&["theming", command, "--config", config_arg], &home);
        assert!(human.status.success(), "{command}: {}", stderr(&human));
        let text = stdout(&human);
        for expected in [
            "source: gtk4",
            "present: true",
            "dark: true",
            "button_layout_left: close",
            "button_layout_right: minimize, maximize",
            "theme_name: Adwaita-dark",
            "font_name: Noto Sans 11",
            "background: #0a0b0c",
            "foreground: #eeeeee",
            "primary: #ff0000",
            "success: #00ff00",
            "warning: #ffff00",
            "error: #0000ff",
        ] {
            assert!(
                text.contains(expected),
                "{command} missing {expected}: {text}"
            );
        }
    }
    assert_eq!(
        fs::read(&settings_path).expect("read settings after"),
        settings_before,
        "theming status/show modified GTK4 settings.ini"
    );
    assert_eq!(
        fs::read(&css_path).expect("read gtk.css after"),
        css_before,
        "theming status/show modified GTK4 gtk.css"
    );
}

#[test]
fn theming_system_appearance_falls_back_when_gtk4_files_missing() {
    let (home, config) = theming_case("system-appearance-missing");
    let config_arg = config.to_str().unwrap();
    let write = |relative: &str, contents: &str| {
        let path = home.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(&path, contents).expect("write fixture");
    };
    write(
        ".config/gtk-3.0/settings.ini",
        "[Settings]\ngtk-decoration-layout=close:minimize\n",
    );
    write(".config/kdeglobals", "[WM]\nButtonsOnRight=AX\n");
    write(
        ".config/cosmic/com.system76.CosmicComp/v1/decoration_preference",
        "ServerSide\n",
    );
    write(
        ".config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark",
        "true\n",
    );
    write(
        ".config/cosmic/com.system76.CosmicTheme.Dark/v2/background",
        "(\n    base: \"#0a0b0cff\",\n    on: \"#eeeeeeff\",\n)\n",
    );
    write(
        ".config/cosmic/com.system76.CosmicTheme.Dark/v2/accent",
        "(\n    base: \"#ff0000ff\",\n)\n",
    );
    assert!(!home.join(".config/gtk-4.0").exists());

    for command in ["status", "show"] {
        let output = run_theming(
            &["theming", command, "--json", "--config", config_arg],
            &home,
        );
        assert!(output.status.success(), "{command}: {}", stderr(&output));
        let value = json_output(&output);
        let appearance = &value["system_appearance"];
        assert_eq!(appearance["source"], "gtk4");
        assert_eq!(appearance["present"], false);
        assert_eq!(appearance["dark"], false);
        assert_eq!(appearance["button_layout"]["left"], serde_json::json!([]));
        assert_eq!(
            appearance["button_layout"]["right"],
            serde_json::json!(["minimize", "maximize", "close"])
        );
        assert!(appearance["colors"].is_null());
        assert!(appearance["theme_name"].is_null());
        assert!(appearance["font_name"].is_null());
        assert!(
            appearance.get("cosmic_theme").is_none(),
            "COSMIC theme leaked into system_appearance: {appearance}"
        );
        assert!(
            appearance.get("decoration_preference").is_none(),
            "COSMIC decoration preference leaked into system_appearance: {appearance}"
        );

        let human = run_theming(&["theming", command, "--config", config_arg], &home);
        assert!(human.status.success(), "{command}: {}", stderr(&human));
        let text = stdout(&human);
        for expected in [
            "source: gtk4",
            "present: false",
            "dark: false",
            "button_layout_right: minimize, maximize, close",
            "theme_name: none",
            "font_name: none",
            "colors: unavailable",
        ] {
            assert!(
                text.contains(expected),
                "{command} missing {expected}: {text}"
            );
        }
    }
    assert!(
        !home.join(".config/gtk-4.0").exists(),
        "read-only status/show created GTK4 files"
    );
}

#[test]
fn theming_apply_does_not_generate_or_modify_decoration_preference() {
    let (home, config) = theming_case("decoration-preference-input");
    let preference = home.join(".config/cosmic/com.system76.CosmicComp/v1/decoration_preference");
    fs::create_dir_all(preference.parent().expect("preference parent"))
        .expect("create cosmic comp dir");
    fs::write(&preference, "ServerSide\n").expect("write decoration preference");
    let config_arg = config.to_str().unwrap();
    let apply = run_theming(&["theming", "apply", "--config", config_arg], &home);
    assert!(apply.status.success(), "{}", stderr(&apply));
    assert_eq!(
        fs::read_to_string(&preference).expect("read preference after apply"),
        "ServerSide\n"
    );
    let status = run_theming(
        &["theming", "status", "--json", "--config", config_arg],
        &home,
    );
    assert!(status.status.success(), "{}", stderr(&status));
    let appearance = &json_output(&status)["system_appearance"];
    assert_eq!(appearance["source"], "gtk4");
    assert!(appearance.get("decoration_preference").is_none());

    let (missing_home, missing_config) = theming_case("decoration-preference-absent");
    let apply_missing = run_theming(
        &[
            "theming",
            "apply",
            "--config",
            missing_config.to_str().unwrap(),
        ],
        &missing_home,
    );
    assert!(apply_missing.status.success(), "{}", stderr(&apply_missing));
    assert!(
        !missing_home
            .join(".config/cosmic/com.system76.CosmicComp/v1/decoration_preference")
            .exists(),
        "theming apply must not generate decoration_preference"
    );
}

#[test]
fn validate_missing_config_file_exits_two_for_all_components() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-missing-validate")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create missing validate dir");

    for component in [
        "ashell", "niri", "greetd", "regreet", "veila", "stasis", "raffi",
    ] {
        let path = root.join(format!("{component}.missing"));
        let _ = fs::remove_file(&path);
        let path_text = path.to_str().expect("missing path UTF-8");
        let output = run(&["validate", component, "--config", path_text]);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{component}: {}",
            stderr(&output)
        );
        let message = stderr(&output);
        assert!(message.contains("does not exist"), "{component}: {message}");
        assert!(message.contains(path_text), "{component}: {message}");
        assert!(
            stdout(&output).trim().is_empty(),
            "{component} ran validator for missing file: {}",
            stdout(&output)
        );
    }
}

#[cfg(unix)]
fn runtime_failing_validator_bin(name: &str, component: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-runtime-validator")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create runtime validator bin");
    let binary = directory.join(component);
    fs::copy(fake_bin().join(component), &binary).expect("copy fake component binary");
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).expect("chmod component");
    let validator_name = format!("{component}-validate");
    let validator = directory.join(&validator_name);
    fs::write(
        &validator,
        format!("#!/bin/sh\nprintf 'fake {validator_name} runtime failure\\n' >&2\nexit 2\n"),
    )
    .expect("write runtime failing validator");
    fs::set_permissions(&validator, fs::Permissions::from_mode(0o755))
        .expect("chmod failing validator");
    directory
}

#[cfg(unix)]
#[test]
fn validator_runtime_exit_two_is_runtime_error_across_show_validate_apply() {
    for (component, fixture_path) in [
        (
            "veila",
            fixture("veila-validate/fixtures/valid-minimal.toml"),
        ),
        (
            "stasis",
            fixture("stasis-validate/fixtures/valid-minimal.rune"),
        ),
    ] {
        let bin = runtime_failing_validator_bin(component, component);
        let contents = fs::read(&fixture_path).expect("read validator fixture");
        let config = temp_config(&format!("runtime-{component}"), &contents);
        let original = fs::read(&config).expect("read config before runtime error");
        let config_arg = config.to_str().expect("config path UTF-8");
        let path_env = bin.to_str().expect("bin path UTF-8");

        let validate = run_with_path(&["validate", component, "--config", config_arg], path_env);
        assert_eq!(
            validate.status.code(),
            Some(2),
            "{component} validate: {}",
            stderr(&validate)
        );
        assert!(
            stderr(&validate).contains("runtime failure"),
            "{component} validate report: {}",
            stderr(&validate)
        );
        assert!(
            stderr(&validate).contains("validator exited with status 2"),
            "{component} validate error: {}",
            stderr(&validate)
        );

        let show = run_with_path(&["show", component, "--config", config_arg], path_env);
        assert_eq!(
            show.status.code(),
            Some(2),
            "{component} show: {}",
            stderr(&show)
        );
        assert!(
            stderr(&show).contains("runtime failure"),
            "{component} show report: {}",
            stderr(&show)
        );
        assert!(
            stderr(&show).contains("validator exited with status 2"),
            "{component} show error: {}",
            stderr(&show)
        );

        let apply = run_with_path(
            &["apply", component, "--data", "{}", "--config", config_arg],
            path_env,
        );
        assert_eq!(
            apply.status.code(),
            Some(2),
            "{component} apply: {}",
            stderr(&apply)
        );
        assert!(
            stderr(&apply).contains("runtime failure"),
            "{component} apply report: {}",
            stderr(&apply)
        );
        assert!(
            stderr(&apply).contains("validator exited with status 2"),
            "{component} apply error: {}",
            stderr(&apply)
        );
        assert_eq!(
            fs::read(&config).expect("read config after runtime error"),
            original,
            "{component} wrote config after validator runtime error"
        );
    }
}

#[test]
fn niri_window_rule_key_matches_app_id_or_title_and_add_preserves_title_identity() {
    use desktop_settings_model::niri::NiriConfig;

    let path = temp_config("niri-window-rule-key-title", b"layout {\n    gaps 8\n}\n");
    let add_title = run_item(
        "niri",
        "window-rules",
        "add",
        &[
            "--key",
            "Gmail",
            "--data",
            "{\"title\":\"Gmail\",\"open_floating\":true}",
        ],
        &path,
    );
    assert!(add_title.status.success(), "{}", stderr(&add_title));
    let config = NiriConfig::parse(fs::read_to_string(&path).expect("read window rule"))
        .expect("parse window rule");
    let title_rule = config
        .values()
        .window_rules
        .iter()
        .find(|rule| rule.title.as_deref() == Some("Gmail"))
        .expect("title rule");
    assert_eq!(title_rule.app_id, None);
    assert_eq!(title_rule.open_floating, Some(true));

    let add_app = run_item(
        "niri",
        "window-rules",
        "add",
        &[
            "--key",
            "firefox",
            "--data",
            "{\"app_id\":\"firefox\",\"title\":\"Browser\",\"open_floating\":false}",
        ],
        &path,
    );
    assert!(add_app.status.success(), "{}", stderr(&add_app));
    let config = NiriConfig::parse(fs::read_to_string(&path).expect("read app rule"))
        .expect("parse app rule");
    let app_rule = config
        .values()
        .window_rules
        .iter()
        .find(|rule| rule.app_id.as_deref() == Some("firefox"))
        .expect("app-id rule");
    assert_eq!(app_rule.title.as_deref(), Some("Browser"));

    let update_title = run_item(
        "niri",
        "window-rules",
        "update",
        &["--key", "Gmail", "--data", "{\"open_floating\":false}"],
        &path,
    );
    assert!(update_title.status.success(), "{}", stderr(&update_title));
    let config = NiriConfig::parse(fs::read_to_string(&path).expect("read updated rule"))
        .expect("parse updated rule");
    let title_rule = config
        .values()
        .window_rules
        .iter()
        .find(|rule| rule.title.as_deref() == Some("Gmail"))
        .expect("updated title rule");
    assert_eq!(title_rule.open_floating, Some(false));

    let before_mismatch = fs::read(&path).expect("read before mismatch");
    let mismatch = run_item(
        "niri",
        "window-rules",
        "add",
        &[
            "--key",
            "Other",
            "--data",
            "{\"app_id\":\"one\",\"title\":\"two\"}",
        ],
        &path,
    );
    assert_eq!(mismatch.status.code(), Some(2));
    assert!(
        stderr(&mismatch).contains("does not match"),
        "{}",
        stderr(&mismatch)
    );
    assert_eq!(
        fs::read(&path).expect("read after mismatch"),
        before_mismatch
    );

    let add_ambiguous = run_item(
        "niri",
        "window-rules",
        "add",
        &[
            "--key",
            "Gmail",
            "--data",
            "{\"app_id\":\"Gmail\",\"title\":\"Other\"}",
        ],
        &path,
    );
    assert!(add_ambiguous.status.success(), "{}", stderr(&add_ambiguous));
    let before_ambiguous = fs::read(&path).expect("read before ambiguous update");
    let ambiguous = run_item(
        "niri",
        "window-rules",
        "update",
        &["--key", "Gmail", "--data", "{\"open_floating\":true}"],
        &path,
    );
    assert_eq!(ambiguous.status.code(), Some(2));
    let message = stderr(&ambiguous);
    assert!(message.contains("ambiguous"), "{message}");
    assert!(message.contains("--index"), "{message}");
    assert_eq!(
        fs::read(&path).expect("read after ambiguous update"),
        before_ambiguous
    );

    let indexed = run_item(
        "niri",
        "window-rules",
        "update",
        &["--index", "2", "--data", "{\"open_floating\":true}"],
        &path,
    );
    assert!(indexed.status.success(), "{}", stderr(&indexed));
    let config = NiriConfig::parse(fs::read_to_string(&path).expect("read indexed rule"))
        .expect("parse indexed rule");
    assert_eq!(config.values().window_rules[2].open_floating, Some(true));
}

#[test]
fn niri_rule_excludes_reject_duplicate_normalized_identities() {
    let source = r#"layout {
    gaps 8
}
window-rule {
    match app-id="firefox"
}
layer-rule {
    match namespace="notifications"
}
"#;
    let path = temp_config("niri-exclude-duplicates", source.as_bytes());
    let first_window = run_item(
        "niri",
        "window-excludes",
        "add",
        &[
            "--rule",
            "firefox",
            "--data",
            "{\"app_id\":\"popup\",\"title\":\"A\"}",
        ],
        &path,
    );
    assert!(first_window.status.success(), "{}", stderr(&first_window));
    let before_window_duplicate = fs::read(&path).expect("read before window duplicate");
    let window_duplicate = run_item(
        "niri",
        "window-excludes",
        "add",
        &[
            "--rule",
            "firefox",
            "--data",
            "{\"title\":\"A\",\"app_id\":\"popup\",\"is_active\":null}",
        ],
        &path,
    );
    assert_eq!(window_duplicate.status.code(), Some(2));
    assert!(
        stderr(&window_duplicate).contains("already exists"),
        "{}",
        stderr(&window_duplicate)
    );
    assert_eq!(
        fs::read(&path).expect("read after window duplicate"),
        before_window_duplicate
    );
    let second_window = run_item(
        "niri",
        "window-excludes",
        "add",
        &["--rule", "firefox", "--data", "{\"title\":\"B\"}"],
        &path,
    );
    assert!(second_window.status.success(), "{}", stderr(&second_window));
    let before_window_update = fs::read(&path).expect("read before window update");
    let window_update_duplicate = run_item(
        "niri",
        "window-excludes",
        "update",
        &[
            "--rule",
            "firefox",
            "--index",
            "1",
            "--data",
            "{\"app_id\":\"popup\",\"title\":\"A\"}",
        ],
        &path,
    );
    assert_eq!(window_update_duplicate.status.code(), Some(2));
    assert!(
        stderr(&window_update_duplicate).contains("already exists"),
        "{}",
        stderr(&window_update_duplicate)
    );
    assert_eq!(
        fs::read(&path).expect("read after window update"),
        before_window_update
    );

    let first_layer = run_item(
        "niri",
        "layer-excludes",
        "add",
        &[
            "--rule",
            "notifications",
            "--data",
            "{\"namespace\":\"osd\",\"at_startup\":true}",
        ],
        &path,
    );
    assert!(first_layer.status.success(), "{}", stderr(&first_layer));
    let before_layer_duplicate = fs::read(&path).expect("read before layer duplicate");
    let layer_duplicate = run_item(
        "niri",
        "layer-excludes",
        "add",
        &[
            "--rule",
            "notifications",
            "--data",
            "{\"at_startup\":true,\"namespace\":\"osd\",\"title\":null}",
        ],
        &path,
    );
    assert_eq!(layer_duplicate.status.code(), Some(2));
    assert!(
        stderr(&layer_duplicate).contains("already exists"),
        "{}",
        stderr(&layer_duplicate)
    );
    assert_eq!(
        fs::read(&path).expect("read after layer duplicate"),
        before_layer_duplicate
    );
    let second_layer = run_item(
        "niri",
        "layer-excludes",
        "add",
        &[
            "--rule",
            "notifications",
            "--data",
            "{\"namespace\":\"other\"}",
        ],
        &path,
    );
    assert!(second_layer.status.success(), "{}", stderr(&second_layer));
    let before_layer_update = fs::read(&path).expect("read before layer update");
    let layer_update_duplicate = run_item(
        "niri",
        "layer-excludes",
        "update",
        &[
            "--rule",
            "notifications",
            "--index",
            "1",
            "--data",
            "{\"namespace\":\"osd\",\"at_startup\":true}",
        ],
        &path,
    );
    assert_eq!(layer_update_duplicate.status.code(), Some(2));
    assert!(
        stderr(&layer_update_duplicate).contains("already exists"),
        "{}",
        stderr(&layer_update_duplicate)
    );
    assert_eq!(
        fs::read(&path).expect("read after layer update"),
        before_layer_update
    );
}

#[test]
fn apps_mimeapps_config_path_option_and_env_isolate_from_xdg() {
    let home = prefs_home("apps-mimeapps-option-home");
    let config_home = prefs_home("apps-mimeapps-option-xdg-config");
    let empty_dirs = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("apps-mimeapps-option-empty-dirs")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&empty_dirs);
    fs::create_dir_all(empty_dirs.join("config")).expect("create empty config dirs");
    fs::create_dir_all(empty_dirs.join("data")).expect("create empty data dirs");
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("apps-mimeapps-option")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let explicit = root.join("custom/mimeapps.list");
    fs::create_dir_all(explicit.parent().expect("explicit mimeapps parent"))
        .expect("create explicit mimeapps dir");

    let applications = home.join(".local/share/applications");
    fs::create_dir_all(&applications).expect("create applications dir");
    fs::write(
        applications.join("firefox.desktop"),
        "[Desktop Entry]\nType=Application\nName=Firefox\nMimeType=text/html;x-scheme-handler/http;x-scheme-handler/https;\n",
    )
    .expect("write firefox desktop entry");

    let run_apps = |args: &[&str], env_path: Option<&Path>| -> Output {
        let mut command = dsctl_command();
        command
            .args(args)
            .env("PATH", fake_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &config_home)
            .env("XDG_CONFIG_DIRS", empty_dirs.join("config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("XDG_DATA_DIRS", empty_dirs.join("data"))
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US");
        if let Some(path) = env_path {
            command.env("DESKTOP_SETTINGS_MIMEAPPS_CONFIG", path);
        }
        command.output().expect("run dsctl apps")
    };

    let explicit_arg = explicit.to_str().expect("explicit mimeapps path UTF-8");
    let set = run_apps(
        &[
            "--mimeapps-config",
            explicit_arg,
            "apps",
            "set",
            "--role",
            "browser",
            "--desktop",
            "firefox.desktop",
        ],
        None,
    );
    assert!(set.status.success(), "{}", stderr(&set));
    let rendered = fs::read_to_string(&explicit).expect("read explicit mimeapps");
    assert!(rendered.contains("text/html=firefox.desktop"), "{rendered}");
    assert!(
        !config_home.join("mimeapps.list").exists(),
        "explicit --mimeapps-config still wrote XDG mimeapps.list"
    );

    let show = run_apps(&["apps", "show", "--type", "text/html"], Some(&explicit));
    assert!(show.status.success(), "{}", stderr(&show));
    assert_eq!(stdout(&show).trim(), "firefox.desktop");

    let reset = run_apps(&["apps", "reset", "--type", "text/html"], Some(&explicit));
    assert!(reset.status.success(), "{}", stderr(&reset));
    let rendered = fs::read_to_string(&explicit).expect("read reset mimeapps");
    assert!(
        !rendered.contains("text/html=firefox.desktop"),
        "{rendered}"
    );
    assert!(
        !config_home.join("mimeapps.list").exists(),
        "env mimeapps path still wrote XDG mimeapps.list"
    );
    assert!(
        !home.join(".config").exists(),
        "apps wrote under HOME/.config instead of explicit mimeapps path"
    );
}

#[test]
fn theming_system_appearance_reads_xdg_config_home_outside_home_without_home_writes() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("theming-appearance-xdg-outside-home")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    let home = root.join("home");
    let config_home = root.join("xdg-config");
    let data_home = root.join("xdg-data");
    fs::create_dir_all(&home).expect("create home");
    fs::create_dir_all(&config_home).expect("create xdg config home");
    fs::create_dir_all(&data_home).expect("create xdg data home");
    write_cli_gtk4_appearance_at(&config_home, "close:maximize");
    let config = config_home.join("ashell/config.toml");
    fs::create_dir_all(config.parent().expect("ashell config parent")).expect("create ashell dir");
    fs::copy(
        fixture("desktop-settings-core/fixtures/ashell-appearance-simple.toml"),
        &config,
    )
    .expect("copy ashell appearance fixture");
    let settings_path = config_home.join("gtk-4.0/settings.ini");
    let css_path = config_home.join("gtk-4.0/gtk.css");
    let settings_before = fs::read(&settings_path).expect("read xdg settings before");
    let css_before = fs::read(&css_path).expect("read xdg gtk.css before");

    for command in ["status", "show"] {
        let output = dsctl_command()
            .args([
                "theming",
                command,
                "--json",
                "--config",
                config.to_str().expect("ashell config path UTF-8"),
            ])
            .env("PATH", fake_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &config_home)
            .env("XDG_DATA_HOME", &data_home)
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl theming with XDG roots outside HOME");
        assert!(output.status.success(), "{command}: {}", stderr(&output));
        let value = json_output(&output);
        assert_eq!(
            value["show_minimize"], false,
            "GTK4 layout without minimize must set show_minimize false"
        );
        let appearance = &value["system_appearance"];
        assert_eq!(appearance["source"], "gtk4");
        assert_eq!(appearance["present"], true);
        assert_eq!(appearance["dark"], true);
        assert_eq!(
            appearance["button_layout"]["left"],
            serde_json::json!(["close"])
        );
        assert_eq!(
            appearance["button_layout"]["right"],
            serde_json::json!(["maximize"])
        );
        assert_eq!(appearance["colors"]["background"], "#0a0b0c");
        assert_eq!(appearance["theme_name"], "Adwaita-dark");
        assert_eq!(appearance["font_name"], "Noto Sans 11");
    }
    assert_eq!(
        fs::read_dir(&home).expect("read home").count(),
        0,
        "read-only system appearance wrote under HOME"
    );
    assert_eq!(
        fs::read(&settings_path).expect("read xdg settings after"),
        settings_before,
        "read-only system appearance modified XDG GTK4 settings.ini"
    );
    assert_eq!(
        fs::read(&css_path).expect("read xdg gtk.css after"),
        css_before,
        "read-only system appearance modified XDG GTK4 gtk.css"
    );
}

fn fenced_bash_commands(text: &str) -> Vec<(usize, String)> {
    let mut commands = Vec::new();
    let mut in_bash = false;
    let mut current = String::new();
    let mut start_line = 0usize;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if !in_bash {
            if matches!(trimmed, "```bash" | "```sh") {
                in_bash = true;
                current.clear();
            }
            continue;
        }
        if trimmed == "```" {
            if !current.trim().is_empty() {
                commands.push((start_line, current.trim().to_owned()));
                current.clear();
            }
            in_bash = false;
            continue;
        }
        if current.is_empty() {
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            start_line = index + 1;
        }
        if let Some(continuation) = trimmed.strip_suffix('\\') {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(continuation.trim_end());
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(trimmed);
            commands.push((start_line, current.trim().to_owned()));
            current.clear();
        }
    }
    commands
}

#[test]
fn fenced_bash_parser_joins_backslash_continuations() {
    let parsed = fenced_bash_commands(
        "```bash\n# comment\ndsctl set ashell \\\n  --path position \\\n  --value '\"Top\"'\ndsctl detect\n```\n",
    );
    assert_eq!(
        parsed,
        vec![
            (
                3,
                "dsctl set ashell --path position --value '\"Top\"'".to_owned()
            ),
            (6, "dsctl detect".to_owned()),
        ]
    );
}

fn documented_command<'a>(
    commands: &'a [(usize, String)],
    file: &str,
    expected: &str,
) -> (usize, &'a str) {
    commands
        .iter()
        .find(|(_, command)| command == expected)
        .map(|(line, command)| (*line, command.as_str()))
        .unwrap_or_else(|| panic!("{file} is missing documented command: {expected}"))
}

fn run_documented_item(file: &str, line: usize, command: &str, config: &Path) -> Output {
    let rest = command
        .strip_prefix("dsctl ")
        .unwrap_or_else(|| panic!("{file}:{line}: not a dsctl command: {command}"));
    let words = split_doc_shell_words(rest);
    let mut args: Vec<&str> = words.iter().map(String::as_str).collect();
    args.push("--config");
    args.push(config.to_str().expect("documented config path UTF-8"));
    let output = run(&args);
    assert!(
        output.status.success(),
        "{file}:{line} `{command}`: {}",
        stderr(&output)
    );
    output
}

#[test]
fn documented_item_examples_execute_on_fixtures() {
    let docs = workspace().join("docs/cli");
    let items_text = fs::read_to_string(docs.join("items.md")).expect("read items docs");
    let workflows_text =
        fs::read_to_string(docs.join("workflows.md")).expect("read workflows docs");
    let items = fenced_bash_commands(&items_text);
    let workflows = fenced_bash_commands(&workflows_text);

    let mut executed = 0usize;

    // Each component fixture stays explicit and sequential so documented
    // examples run against real state.
    let niri = temp_config(
        "doc-item-niri",
        b"layout {\n    gaps 8\n}\ninput {\n    tablet {\n    }\n    touch {\n    }\n}\nwindow-rule {\n    match app-id=\"firefox\"\n}\nlayer-rule {\n    match namespace=\"notifications\"\n}\n",
    );
    let ashell = temp_config("doc-item-ashell", b"# keep\n[settings]\n");
    let veila_background = temp_config(
        "doc-item-veila-background",
        b"[background]\nmode = \"file\"\npath = \"/old.png\"\n",
    );
    let veila_visuals = temp_config(
        "doc-item-veila-visuals",
        b"[now_playing]\ninclude_players = []\n",
    );
    let regreet = temp_config("doc-item-regreet", b"[env]\nFOO = \"bar\"\n");
    let stasis = temp_config(
        "doc-item-stasis",
        b"default:\n  monitor_games true\n\n  startup:\n    timeout 0\n    command \"true\"\n  end\nend\n",
    );
    let raffi = temp_config(
        "doc-item-raffi",
        b"version: 1\ngeneral:\n  theme: dark\naddons:\n  web_searches:\n    - name: \"GitHub\"\n      keyword: \"gh\"\n      url: \"https://github.com/search?q={query}\"\n",
    );

    let niri_examples = [
        "dsctl item niri outputs add --data '{\"name\":\"DP-1\",\"scale\":2}'",
        "dsctl item niri outputs update --key DP-1 --data '{\"scale\":3}'",
        "dsctl item niri outputs move --key DP-1 --to 0",
        "dsctl item niri outputs delete --key DP-1",
        "dsctl item niri binds add --key Mod+E --data '{\"key\":\"Mod+E\",\"actions\":[{\"name\":\"spawn\",\"args\":[\"foot\"]}]}'",
        "dsctl item niri environment add --data '{\"name\":\"FOO\",\"value\":\"1\"}'",
        "dsctl item niri spawn add --data '{\"command\":[\"waybar\"]}'",
        "dsctl item niri spawn delete --index 0",
        "dsctl item niri window-excludes add --rule firefox --data '{\"title\":\"C\"}'",
        "dsctl item niri layer-excludes add --rule-index 0 --data '{\"namespace\":\"osd\"}'",
        "dsctl item niri switch-lid-open add --data '\"notify-send\"'",
        "dsctl item niri tablet-calibration-matrix add --data '[1.0,0.0,0.0,0.0,1.0,0.0]'",
    ];
    for expected in niri_examples {
        let (line, command) = documented_command(&items, "items.md", expected);
        run_documented_item("items.md", line, command, &niri);
        executed += 1;
    }
    let niri_workflow = temp_config("doc-item-niri-workflows", b"layout {\n    gaps 8\n}\n");
    let (line, command) = documented_command(
        &workflows,
        "workflows.md",
        "dsctl item niri binds add --key Mod+E --data '{\"key\":\"Mod+E\",\"actions\":[{\"name\":\"spawn\",\"args\":[\"foot\"]}]}'",
    );
    run_documented_item("workflows.md", line, command, &niri_workflow);
    executed += 1;

    let ashell_examples = [
        "dsctl item ashell custom-modules add --data '{\"name\":\"alpha\",\"command\":\"a\"}'",
        "dsctl item ashell modules-left add --data '[\"Tempo\",\"Privacy\"]'",
        "dsctl item ashell modules-left add --key clock --data '\"clock\"'",
        "dsctl item ashell appearance-workspace-colors add --data '\"#111111\"'",
        "dsctl item ashell system-info-indicators add --data '{\"Disk\":\"/home\",\"Name\":\"Mount\"}'",
    ];
    for expected in ashell_examples {
        let (line, command) = documented_command(&items, "items.md", expected);
        run_documented_item("items.md", line, command, &ashell);
        executed += 1;
    }

    for (expected, config) in [
        (
            "dsctl item veila background-outputs add --data '{\"name\":\"eDP-1\",\"path\":\"/wallpaper.png\"}'",
            &veila_background,
        ),
        (
            "dsctl item veila visuals-backdrop add --data '{\"enabled\":true,\"mode\":\"blur\"}'",
            &veila_visuals,
        ),
    ] {
        let (line, command) = documented_command(&items, "items.md", expected);
        run_documented_item("items.md", line, command, config);
        executed += 1;
    }
    let (line, command) = documented_command(
        &items,
        "items.md",
        "dsctl item veila visuals-backdrop update --index 0 --data '{\"enabled\":false}'",
    );
    run_documented_item("items.md", line, command, &veila_visuals);
    executed += 1;

    let (line, command) = documented_command(
        &workflows,
        "workflows.md",
        "dsctl item regreet env add --key SHELL --data '{\"value\":\"/bin/zsh\"}'",
    );
    run_documented_item("workflows.md", line, command, &regreet);
    executed += 1;

    let stasis_cases = [
        "dsctl item stasis game-blacklist add --data '\"chess\"'",
        "dsctl item stasis action-blocks update --key startup --data '{\"notification\":\"Started\",\"notify_seconds_before\":5}'",
        "dsctl item stasis profiles add --key gaming --data '{\"mode\":\"fresh\"}'",
        "dsctl item stasis profiles rename --key gaming --data '\"competitive\"'",
        "dsctl item stasis profiles delete --key competitive",
    ];
    for expected in stasis_cases {
        let (line, command) = documented_command(&items, "items.md", expected);
        run_documented_item("items.md", line, command, &stasis);
        executed += 1;
    }
    let (line, command) = documented_command(
        &workflows,
        "workflows.md",
        "dsctl item stasis action-blocks add --data '{\"name\":\"early_dpms\",\"timeout\":120,\"command\":\"systemctl suspend\"}'",
    );
    run_documented_item("workflows.md", line, command, &stasis);
    executed += 1;

    let (line, command) = documented_command(
        &workflows,
        "workflows.md",
        "dsctl item raffi web-search add --data '{\"name\":\"DDG\",\"keyword\":\"ddg\",\"url\":\"https://duckduckgo.com/?q={query}\"}'",
    );
    run_documented_item("workflows.md", line, command, &raffi);
    executed += 1;

    assert!(
        executed >= 25,
        "expected documented item examples, ran {executed}"
    );
}

#[test]
fn log_notify_cli_copy_validate_set_item_and_apply() {
    let home = prefs_home("log-notify-cli");
    let system = home.join("system-log-notify.toml");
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
cooldown_secs = 0
queue_capacity = 10
enabled = true
"#;
    fs::write(&system, system_text).expect("write system config");
    let user = home.join("log-notify/log-notify.toml");
    let run_home = |args: &[&str]| -> Output {
        dsctl_command()
            .args(args)
            .env("PATH", fake_bin())
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .env_remove("LC_ALL")
            .env("LC_MESSAGES", "en-US")
            .env("LANG", "en-US")
            .output()
            .expect("run dsctl")
    };

    let copy = run_home(&[
        "copy-system-config",
        "log-notify",
        "--system-config",
        system.to_str().expect("system path"),
    ]);
    assert!(copy.status.success(), "{}", stderr(&copy));
    assert_eq!(
        fs::read_to_string(&user).expect("read copied config"),
        system_text
    );
    let copy_again = run_home(&[
        "copy-system-config",
        "log-notify",
        "--system-config",
        system.to_str().expect("system path"),
    ]);
    assert!(!copy_again.status.success());
    assert!(stderr(&copy_again).contains("already exists"));

    let show = run_home(&[
        "show",
        "log-notify",
        "--config",
        user.to_str().expect("user path"),
        "--json",
    ]);
    assert!(show.status.success(), "{}", stderr(&show));
    assert!(stdout(&show).contains("\"line_cap_bytes\": 4096"));
    assert!(stdout(&show).contains("\"/var/log/app.log\""));

    let set = run_home(&[
        "set",
        "log-notify",
        "--path",
        "general.line_cap_bytes",
        "--value",
        "2048",
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(set.status.success(), "{}", stderr(&set));
    assert!(
        fs::read_to_string(&user)
            .unwrap()
            .contains("line_cap_bytes = 2048")
    );

    let set_rotation = run_home(&[
        "set",
        "log-notify",
        "--path",
        "general.dropped_log_max_bytes",
        "--value",
        "0",
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(set_rotation.status.success(), "{}", stderr(&set_rotation));
    let set_backups = run_home(&[
        "set",
        "log-notify",
        "--path",
        "general.dropped_log_backups",
        "--value",
        "5",
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(set_backups.status.success(), "{}", stderr(&set_backups));
    let after_rotation = fs::read_to_string(&user).expect("read rotation keys");
    assert!(after_rotation.contains("dropped_log_max_bytes = 0"));
    assert!(after_rotation.contains("dropped_log_backups = 5"));

    let add = run_home(&[
        "item",
        "log-notify",
        "sources",
        "add",
        "--data",
        r#"{"path":"/var/log/second.log","pattern":"WARN","summary":"warn"}"#,
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    let after_add = fs::read_to_string(&user).expect("read after item add");
    assert!(after_add.contains("/var/log/second.log"));

    let update = run_home(&[
        "item",
        "log-notify",
        "sources",
        "update",
        "--key",
        "/var/log/second.log",
        "--data",
        r#"{"pattern":"WARN+","summary":"warn updated"}"#,
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(update.status.success(), "{}", stderr(&update));
    let after_update = fs::read_to_string(&user).expect("read after item update");
    assert!(after_update.contains("WARN+"));
    assert!(after_update.contains("warn updated"));

    let move_item = run_home(&[
        "item",
        "log-notify",
        "sources",
        "move",
        "--index",
        "1",
        "--to",
        "0",
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(move_item.status.success(), "{}", stderr(&move_item));
    let after_move = fs::read_to_string(&user).expect("read after item move");
    let first = after_move
        .find("/var/log/second.log")
        .expect("second source moved first");
    let second = after_move
        .find("/var/log/app.log")
        .expect("original source moved second");
    assert!(first < second, "move must reorder the source list");

    let delete = run_home(&[
        "item",
        "log-notify",
        "sources",
        "delete",
        "--key",
        "/var/log/second.log",
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(delete.status.success(), "{}", stderr(&delete));
    assert!(
        !fs::read_to_string(&user)
            .unwrap()
            .contains("/var/log/second.log")
    );

    let invalid = run_home(&[
        "validate",
        "log-notify",
        "--data",
        "[[source]]\npath = \"rel.log\"\npattern = \"INVALID\"\nsummary = \"bad\"\n",
    ]);
    assert_eq!(invalid.status.code(), Some(1), "{}", stderr(&invalid));

    let apply = run_home(&[
        "apply",
        "log-notify",
        "--data",
        r#"{"general":{"line_cap_bytes":1024}}"#,
        "--config",
        user.to_str().expect("user path"),
    ]);
    assert!(apply.status.success(), "{}", stderr(&apply));
    assert!(
        fs::read_to_string(&user)
            .unwrap()
            .contains("line_cap_bytes = 1024")
    );
}

#[test]
fn awww_resize_preference_persists_and_reaches_both_wallpaper_flows() {
    let home = prefs_home("awww-resize");
    let preferences = home.join("desktop-settings/preferences.toml");
    let (image, log) = awww_image("awww-resize");
    let canonical = fs::canonicalize(&image).expect("canonical resize image");
    let bin = fake_bin();

    let set_preferences = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .args(["preferences", "--lang", "it-IT", "--awww-resize", "fit"])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run dsctl preferences");
    assert!(
        set_preferences.status.success(),
        "{}",
        stderr(&set_preferences)
    );
    assert_eq!(stdout(&set_preferences).trim(), "it-IT");
    let saved = fs::read_to_string(&preferences).expect("read preferences");
    assert!(saved.contains("language = \"it-IT\""), "{saved}");
    assert!(saved.contains("awww_resize = \"fit\""), "{saved}");

    let session = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(isolated_settings_file())
        .args(["awww-session", "--image", image.to_str().unwrap(), "--json"])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run persisted awww-session");
    assert!(session.status.success(), "{}", stderr(&session));
    let value: serde_json::Value =
        serde_json::from_slice(&session.stdout).expect("parse session JSON");
    assert_eq!(value["resize"], "fit");
    let logged = fs::read_to_string(&log).expect("read session awww log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec!["img", "--resize", "fit", "--", canonical.to_str().unwrap()]
    );

    let niri = temp_config(
        "awww-resize-legacy",
        b"spawn-at-startup \"awww\" \"img\" \"/old.jpg\"\n",
    );
    let _ = fs::remove_file(&log);
    let legacy = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run persisted legacy awww");
    assert!(legacy.status.success(), "{}", stderr(&legacy));
    let config =
        desktop_settings_model::niri::NiriConfig::parse(fs::read_to_string(&niri).unwrap())
            .expect("parse resized niri config");
    assert_eq!(
        config.values().spawn_at_startup[0].command,
        vec![
            "awww".to_owned(),
            "img".to_owned(),
            "--resize".to_owned(),
            "fit".to_owned(),
            canonical.to_string_lossy().into_owned(),
        ]
    );
    let logged = fs::read_to_string(&log).expect("read legacy awww log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec!["img", "--resize", "fit", "--", canonical.to_str().unwrap()]
    );

    let _ = fs::remove_file(&log);
    let override_session = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(isolated_settings_file())
        .args([
            "awww-session",
            "--image",
            image.to_str().unwrap(),
            "--resize",
            "stretch",
        ])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run stretch awww-session");
    assert!(
        override_session.status.success(),
        "{}",
        stderr(&override_session)
    );
    let logged = fs::read_to_string(&log).expect("read stretch log");
    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(
        lines,
        vec![
            "img",
            "--resize",
            "stretch",
            "--",
            canonical.to_str().unwrap()
        ]
    );
    let saved = fs::read_to_string(&preferences).expect("read updated preferences");
    assert!(saved.contains("awww_resize = \"stretch\""), "{saved}");
    assert!(saved.contains("language = \"it-IT\""), "{saved}");

    let _ = fs::remove_file(&log);
    let override_legacy = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .arg("--settings-config")
        .arg(legacy_settings_file())
        .args([
            "awww",
            "--image",
            image.to_str().unwrap(),
            "--resize",
            "no",
            "--config",
            niri.to_str().unwrap(),
        ])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("AWWW_LOG", &log)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run no-resize legacy awww");
    assert!(
        override_legacy.status.success(),
        "{}",
        stderr(&override_legacy)
    );
    let config =
        desktop_settings_model::niri::NiriConfig::parse(fs::read_to_string(&niri).unwrap())
            .expect("parse no-resize niri config");
    assert_eq!(
        config.values().spawn_at_startup[0].command,
        vec![
            "awww".to_owned(),
            "img".to_owned(),
            "--resize".to_owned(),
            "no".to_owned(),
            canonical.to_string_lossy().into_owned(),
        ]
    );
    let saved = fs::read_to_string(&preferences).expect("read final preferences");
    assert!(saved.contains("awww_resize = \"no\""), "{saved}");

    let invalid = isolated_command(env!("CARGO_BIN_EXE_dsctl"))
        .args([
            "awww-session",
            "--image",
            image.to_str().unwrap(),
            "--resize",
            "shrink",
        ])
        .env("PATH", &bin)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "en-US")
        .env("LANG", "en-US")
        .output()
        .expect("run invalid resize");
    assert_eq!(invalid.status.code(), Some(2), "{}", stderr(&invalid));
    let saved = fs::read_to_string(&preferences).expect("read unchanged preferences");
    assert!(saved.contains("awww_resize = \"no\""), "{saved}");
}

#[test]
fn theming_apply_window_control_toggles_and_cosmic_icons() {
    let (home, config) = theming_case("window-controls");
    let config_arg = config.to_str().unwrap();
    let apply = run_theming(
        &[
            "theming",
            "apply",
            "--config",
            config_arg,
            "--show-minimize",
            "false",
            "--show-maximize",
            "true",
            "--no-close",
        ],
        &home,
    );
    assert!(apply.status.success(), "{}", stderr(&apply));
    let gtk4 =
        fs::read_to_string(home.join(".config/gtk-4.0/settings.ini")).expect("read gtk4 settings");
    assert!(gtk4.contains("gtk-decoration-layout=:maximize"), "{gtk4}");
    assert!(
        gtk4.contains("gtk-icon-theme-name=desktop-settings-cosmic"),
        "{gtk4}"
    );
    let kde = fs::read_to_string(home.join(".config/kdeglobals")).expect("read kdeglobals");
    assert!(kde.contains("ButtonsOnRight=A\n"), "{kde}");
    assert!(kde.contains("Theme=desktop-settings-cosmic"), "{kde}");
    let icon_dir = home.join(".local/share/icons/desktop-settings-cosmic");
    let index = fs::read_to_string(icon_dir.join("index.theme")).expect("read icon theme");
    assert!(index.contains("Inherits="), "{index}");
    for name in [
        "window-minimize-symbolic.svg",
        "window-maximize-symbolic.svg",
        "window-restore-symbolic.svg",
        "window-close-symbolic.svg",
        "window-close.svg",
    ] {
        assert!(
            icon_dir.join("scalable/actions").join(name).is_file(),
            "missing icon {name}"
        );
        assert!(
            icon_dir.join("actions/16").join(name).is_file(),
            "missing legacy icon {name}"
        );
    }
    let status = run_theming(
        &["theming", "status", "--json", "--config", config_arg],
        &home,
    );
    let value = json_output(&status);
    assert_eq!(value["show_minimize"], false);
    assert_eq!(value["show_maximize"], true);
    assert_eq!(value["show_close"], false);
    let shown = run_theming(
        &["theming", "show", "--json", "--config", config_arg],
        &home,
    );
    let shown = json_output(&shown);
    assert_eq!(shown["show_minimize"], false);
    assert_eq!(shown["show_maximize"], true);
    assert_eq!(shown["show_close"], false);
    let environment =
        fs::read_to_string(home.join(".config/environment.d/95-desktop-settings-theme.conf"))
            .expect("read environment");
    assert!(
        environment.contains("ICON_THEME=desktop-settings-cosmic"),
        "{environment}"
    );
    let flatpak =
        fs::read_to_string(home.join(".local/share/flatpak/overrides/global")).expect("flatpak");
    assert!(flatpak.contains("xdg-data/icons:ro"), "{flatpak}");
    let qt = fs::read_to_string(home.join(".config/qt5ct/qt5ct.conf")).expect("read qt5ct config");
    assert!(qt.contains("icon=desktop-settings-cosmic"), "{qt}");
}
