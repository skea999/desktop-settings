//! Core theming: Ashell palette snapshots, target availability, and
//! marker-protected propagation writers.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use desktop_settings_core::fs::backup::KEEP;
use desktop_settings_core::theming::{
    self, ApplyOutcome, TargetResult, ThemeApplyReport, ThemeSnapshot, ThemeSource, ThemingStatus,
    ThemingTarget,
};

#[path = "../support/temp.rs"]
mod temp;

const SIMPLE: &str = include_str!("fixtures/ashell-appearance-simple.toml");
const COMPLETE: &str = include_str!("fixtures/ashell-appearance-complete.toml");
const DEFAULTS: &str = include_str!("fixtures/ashell-defaults.toml");
const INVALID: &str = include_str!("fixtures/ashell-appearance-invalid.toml");

fn case(name: &str) -> PathBuf {
    temp::case_dir("theming", name)
}

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, contents).expect("write fixture file");
}

fn config_in(home: &Path, contents: &str) -> PathBuf {
    let config = home.join(".config/ashell/config.toml");
    write(&config, contents);
    config
}

fn result(report: &ThemeApplyReport, target: ThemingTarget) -> &TargetResult {
    report
        .results
        .iter()
        .find(|item| item.target == target)
        .expect("target reported")
}

fn available_names(status: &ThemingStatus) -> Vec<&'static str> {
    status
        .targets
        .iter()
        .filter(|target| target.available)
        .map(|target| target.target.as_str())
        .collect()
}

fn collect_files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read dir").flatten() {
            let path = entry.path();
            let file_type = entry.file_type().expect("file type");
            if file_type.is_dir() {
                walk(&path, out);
            } else if file_type.is_file()
                && !entry
                    .file_name()
                    .to_string_lossy()
                    .contains(".desktop-settings-backup-")
            {
                out.insert(path.clone(), fs::read(&path).expect("read file"));
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, &mut files);
    files
}

fn prepare_full_home(name: &str) -> (PathBuf, PathBuf) {
    let home = case(name);
    let config = config_in(&home, SIMPLE);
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
    write(
        &home.join(".config/kdeglobals"),
        "[General]\nSomeKey=keep\n\n[Icons]\nTheme=OldIcon\n",
    );
    write(
        &home.join(".config/VSCodium/User/settings.json"),
        "{\n  // keep autosave\n  \"files.autoSave\": \"afterDelay\",\n}\n",
    );
    write(
        &home.join(".config/alacritty/alacritty.toml"),
        "[window]\nopacity = 0.9\n",
    );
    write(
        &home.join(".config/kitty/kitty.conf"),
        "font_size 12\n# include desktop-settings-theme.conf\n",
    );
    write(
        &home.join(".config/foot/foot.ini"),
        "[main]\nfont = monospace\n",
    );
    write(
        &home.join(".config/galculator/galculator.conf"),
        "[general]\ndisplay_bkg_color=\"rgb(255,255,255)\"\nbutton_width=40\nmode=0\n",
    );
    write(&home.join(".config/electron-flags.conf"), "--disable-gpu\n");
    write(
        &home.join(".mozilla/firefox/profiles.ini"),
        "[Profile0]\nName=default\nPath=abc.default\nIsRelative=1\n",
    );
    write(
        &home.join(".mozilla/firefox/abc.default/user.js"),
        "user_pref(\"keep.me\", 1);\n",
    );
    (home, config)
}

fn flatpak_probe(path: &str) -> bool {
    path == "/usr/bin/flatpak"
}

#[test]
fn snapshot_simple_forms_and_derived_colors() {
    let snapshot = theming::snapshot_from_str(SIMPLE).expect("simple snapshot");
    assert_eq!(snapshot.source, ThemeSource::Ashell);
    assert_eq!(snapshot.source.as_str(), "ashell");
    assert_eq!(snapshot.name, "ashell");
    assert!(snapshot.dark);
    assert_eq!(snapshot.colors.background, "#050607");
    assert_eq!(snapshot.colors.foreground, "#f0f0f0");
    assert_eq!(snapshot.colors.primary, "#112233");
    assert_eq!(snapshot.colors.success, "#223344");
    assert_eq!(snapshot.colors.warning, "#334455");
    assert_eq!(snapshot.colors.error, "#445566");
    assert_eq!(snapshot.colors.surface, "#131415");
    assert_eq!(snapshot.colors.outline, "#4c4c4d");
    assert_eq!(snapshot.colors.secondary, "#091016");
    assert_eq!(snapshot.colors.muted, "#868787");
    assert_eq!(snapshot.fonts.ui, "Noto Sans");
    assert_eq!(snapshot.fonts.mono, "Monospace");
    assert_eq!(snapshot.fonts.weight, 600);
    assert!((snapshot.fonts.scale - 1.25).abs() < f64::EPSILON);
    assert_eq!(snapshot.corner_radius, None);
    assert_eq!(snapshot.workspace_colors, vec!["#112233", "#223344"]);
    assert_eq!(snapshot.special_workspace_colors, vec!["#aabbcc"]);
}

#[test]
fn snapshot_complete_forms_and_radius_tokens() {
    let snapshot = theming::snapshot_from_str(COMPLETE).expect("complete snapshot");
    assert!(snapshot.dark);
    assert_eq!(snapshot.colors.background, "#101010");
    assert_eq!(snapshot.colors.surface, "#202020");
    assert_eq!(snapshot.colors.outline, "#303030");
    assert_eq!(snapshot.colors.foreground, "#dddddd");
    assert_eq!(snapshot.colors.primary, "#aa0000");
    assert_eq!(snapshot.colors.secondary, "#460a0a");
    assert_eq!(snapshot.colors.muted, "#818181");
    assert_eq!(snapshot.fonts.ui, "Inter");
    assert_eq!(snapshot.fonts.weight, 700);
    assert_eq!(snapshot.corner_radius, Some(16));
    assert_eq!(snapshot.workspace_colors, vec!["#aa0000"]);
    assert_eq!(
        snapshot.special_workspace_colors,
        vec!["#00ffff", "#ff00ff"]
    );
}

#[test]
fn snapshot_defaults_mirror_ashell() {
    let snapshot = theming::snapshot_from_str(DEFAULTS).expect("defaults snapshot");
    assert_eq!(snapshot.colors.background, "#1a1b26");
    assert_eq!(snapshot.colors.surface, "#24273a");
    assert_eq!(snapshot.colors.outline, "#414868");
    assert_eq!(snapshot.colors.foreground, "#a9b1d6");
    assert_eq!(snapshot.colors.primary, "#7aa2f7");
    assert_eq!(snapshot.colors.success, "#9ece6a");
    assert_eq!(snapshot.colors.warning, "#e0af68");
    assert_eq!(snapshot.colors.error, "#f7768e");
    assert_eq!(snapshot.colors.secondary, "#3c4a6f");
    assert_eq!(snapshot.colors.muted, "#696e87");
    assert!(snapshot.dark);
    assert_eq!(snapshot.fonts.ui, "");
    assert_eq!(snapshot.fonts.weight, 400);
    assert!((snapshot.fonts.scale - 1.0).abs() < f64::EPSILON);
    assert_eq!(snapshot.corner_radius, None);
    assert_eq!(snapshot.workspace_colors, vec!["#7aa2f7", "#9ece6a"]);
    assert!(snapshot.special_workspace_colors.is_empty());
}

#[test]
fn snapshot_dark_and_light_follow_background_luminance() {
    let dark = theming::snapshot_from_str(
        "[appearance]\nbackground_color = \"#000\"\ntext_color = \"#ffffff\"\n",
    )
    .expect("dark snapshot");
    assert!(dark.dark);
    assert_eq!(dark.colors.background, "#000000");
    let light = theming::snapshot_from_str(
        "[appearance]\nbackground_color = \"#ffffff\"\ntext_color = \"#000000\"\n",
    )
    .expect("light snapshot");
    assert!(!light.dark);
    assert_eq!(light.colors.background, "#ffffff");
}

#[test]
fn snapshot_rejects_invalid_palette_and_control_labels() {
    assert!(theming::snapshot_from_str(INVALID).is_err());
    for (source, expected) in [
        ("[appearance]\nprimary_color = \"zzzzzz\"\n", "hex"),
        ("[appearance]\nfont_name = \"Bad=Font\"\n", "font_name"),
        ("[appearance]\nfont_name = \"Bad\\nFont\"\n", "font_name"),
        ("[appearance]\nfont_weight = \"heavy\"\n", "font_weight"),
        ("[appearance]\nscale_factor = 0.0\n", "scale_factor"),
        ("[appearance]\nscale_factor = 2.5\n", "scale_factor"),
        ("[appearance.bar]\nradius = \"huge\"\n", "radius"),
        (
            "[appearance]\nbackground_color = { weak = \"#ffffff\" }\n",
            "base",
        ),
        ("[appearance]\nworkspace_colors = [\"nope\"]\n", "hex"),
        ("this is not toml", "parse ashell"),
    ] {
        let error = theming::snapshot_from_str(source).expect_err("invalid snapshot rejected");
        let message = error.to_string();
        assert!(
            message.contains(expected),
            "{message} did not mention {expected}"
        );
    }
    assert!(theming::snapshot_from_str("[appearance]\nscale_factor = 1.5\n").is_ok());
}

#[test]
fn target_availability_in_temp_home() {
    let home = case("availability");
    let config = home.join(".config/ashell/config.toml");
    let missing = theming::status_in_with(&home, &config, &|_| false);
    assert!(!missing.available);
    assert_eq!(missing.source, None);
    assert!(missing.targets.is_empty());
    assert!(missing.show_minimize);

    write(&config, SIMPLE);
    let bare = theming::status_in_with(&home, &config, &|_| false);
    assert!(bare.available);
    assert_eq!(bare.source, Some(ThemeSource::Ashell));
    assert_eq!(bare.targets.len(), ThemingTarget::ALL.len());
    assert_eq!(
        available_names(&bare),
        vec!["gtk3", "gtk4", "gtk2", "environment"]
    );
    let cosmic = bare
        .targets
        .iter()
        .find(|status| status.target == ThemingTarget::Cosmic)
        .expect("cosmic row");
    assert!(!cosmic.available);
    assert!(cosmic.detail.as_deref().unwrap_or("").contains("deny.toml"));
    assert!(
        cosmic
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("cosmic-config")
    );

    for dir in [
        ".config/qt5ct",
        ".config/qt6ct",
        ".mozilla/firefox",
        ".config/VSCodium",
        ".config/alacritty",
        ".config/kitty",
        ".config/ghostty",
        ".config/foot",
        ".config/wezterm",
        ".config/cava",
        ".config/galculator",
        ".config/xdg-desktop-portal",
    ] {
        fs::create_dir_all(home.join(dir)).expect("enable target dir");
    }
    write(&home.join(".config/kdeglobals"), "[General]\n");
    write(
        &home.join(".mozilla/firefox/profiles.ini"),
        "[Profile0]\nPath=default\nIsRelative=1\n",
    );
    write(&home.join(".config/electron-flags.conf"), "");
    write(
        &home.join(".config/galculator/galculator.conf"),
        "[general]\n",
    );
    let full = theming::status_in_with(&home, &config, &flatpak_probe);
    let names = available_names(&full);
    assert_eq!(names.len(), ThemingTarget::ALL.len() - 1);
    assert!(!names.contains(&"cosmic"));
    assert!(names.contains(&"flatpak"));
    assert!(names.contains(&"portal"));

    let real = theming::status_in(&home, &config);
    assert!(real.available);
    assert_eq!(real.source, Some(ThemeSource::Ashell));
}

#[test]
fn minimize_state_reads_back_from_settings_ini() {
    let home = case("minimize-read");
    let config = home.join(".config/ashell/config.toml");
    let settings = home.join(".config/gtk-4.0/settings.ini");
    write(
        &settings,
        "[Settings]\ngtk-decoration-layout=:maximize,close\n",
    );
    assert!(!theming::status_in_with(&home, &config, &|_| false).show_minimize);
    write(
        &settings,
        "[Settings]\ngtk-decoration-layout=:minimize,maximize,close\n",
    );
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);
    let fresh = case("minimize-default");
    assert!(theming::status_in_with(&fresh, &config, &|_| false).show_minimize);
}

#[test]
fn apply_writes_all_available_targets_idempotently() {
    let (home, config) = prepare_full_home("apply-all");
    let source_before = fs::read(&config).expect("read source config");

    let report = theming::apply_in_with(&home, &config, true, &flatpak_probe).expect("apply");
    assert_eq!(report.results.len(), ThemingTarget::ALL.len());
    for target in ThemingTarget::ALL {
        let count = report
            .results
            .iter()
            .filter(|item| item.target == target)
            .count();
        assert_eq!(count, 1, "target {target:?} reported {count} times");
    }
    let written: Vec<&'static str> = report
        .results
        .iter()
        .filter(|item| item.outcome == ApplyOutcome::Written)
        .map(|item| item.target.as_str())
        .collect();
    assert_eq!(written.len(), 17, "{report:?}");
    for target in [
        ThemingTarget::Gtk3,
        ThemingTarget::Gtk4,
        ThemingTarget::Gtk2,
        ThemingTarget::Qt5,
        ThemingTarget::Qt6,
        ThemingTarget::Kde,
        ThemingTarget::Flatpak,
        ThemingTarget::Environment,
        ThemingTarget::Firefox,
        ThemingTarget::Vscodium,
        ThemingTarget::Alacritty,
        ThemingTarget::Kitty,
        ThemingTarget::Ghostty,
        ThemingTarget::Foot,
        ThemingTarget::Cava,
        ThemingTarget::Electron,
        ThemingTarget::Galculator,
    ] {
        assert_eq!(
            result(&report, target).outcome,
            ApplyOutcome::Written,
            "{target:?}: {:?}",
            result(&report, target)
        );
    }
    assert_eq!(
        result(&report, ThemingTarget::Cosmic).outcome,
        ApplyOutcome::Skipped
    );
    assert_eq!(
        result(&report, ThemingTarget::Portal).outcome,
        ApplyOutcome::Skipped
    );
    let wezterm = result(&report, ThemingTarget::Wezterm);
    assert_eq!(wezterm.outcome, ApplyOutcome::Skipped);
    assert!(
        wezterm
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("no safe merge point")
    );

    let gtk3_ini = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(gtk3_ini.contains("gtk-theme-name=Adwaita"));
    assert!(gtk3_ini.contains("gtk-font-name=Noto Sans 14"));
    assert!(gtk3_ini.contains("gtk-decoration-layout=:minimize,maximize,close"));
    let gtk3_css = read_to_string(&home.join(".config/gtk-3.0/gtk.css"));
    assert!(gtk3_css.contains("Written by desktop-settings"));
    assert!(gtk3_css.contains("@define-color window_bg_color #050607;"));
    assert!(gtk3_css.contains("/* Palette source: ashell */"));
    assert!(gtk3_css.contains("color-scheme: dark;"));
    assert!(gtk3_css.contains(".titlebar .titlebutton"));
    assert!(!gtk3_css.contains("windowcontrols > button"));
    let gtk4_css = read_to_string(&home.join(".config/gtk-4.0/gtk.css"));
    assert!(gtk4_css.contains("windowcontrols > button"));
    assert!(!gtk4_css.contains(".titlebar .titlebutton"));
    let gtk4_ini = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(gtk4_ini.contains("gtk-decoration-layout=:minimize,maximize,close"));
    let gtk2 = read_to_string(&home.join(".gtkrc-2.0"));
    assert!(gtk2.contains("Written by desktop-settings"));
    assert!(gtk2.contains("bg:#050607"));
    assert!(gtk2.contains("selected_bg:#112233"));

    let qt_scheme = read_to_string(&home.join(".config/qt5ct/colors/desktop-settings-ashell.conf"));
    assert!(qt_scheme.contains("ColorSchemeName=desktop-settings-ashell"));
    let active = qt_scheme
        .lines()
        .find(|line| line.starts_with("active_colors="))
        .expect("active colors");
    assert!(active.matches(',').count() >= 20);
    let qt_conf = read_to_string(&home.join(".config/qt5ct/qt5ct.conf"));
    assert!(qt_conf.contains("color_scheme=desktop-settings-ashell"));

    let globals = read_to_string(&home.join(".config/kdeglobals"));
    assert!(globals.contains("ColorScheme=desktop-settings-ashell"));
    assert!(globals.contains("SomeKey=keep"));
    assert!(globals.contains("ButtonsOnLeft="));
    assert!(globals.contains("ButtonsOnRight=IAX"));
    let kde_scheme =
        read_to_string(&home.join(".local/share/color-schemes/desktop-settings-ashell.colors"));
    assert!(kde_scheme.contains("[Colors:Window]"));
    assert!(kde_scheme.contains("[Colors:Selection]"));

    let flatpak = read_to_string(&home.join(".local/share/flatpak/overrides/global"));
    assert!(flatpak.contains("[Context]"));
    for mount in [
        "xdg-config/gtk-3.0:ro",
        "xdg-config/gtk-4.0:ro",
        "xdg-config/qt5ct:ro",
        "xdg-config/qt6ct:ro",
    ] {
        assert!(flatpak.contains(mount), "{flatpak}");
    }

    let environment =
        read_to_string(&home.join(".config/environment.d/95-desktop-settings-theme.conf"));
    assert!(environment.contains("QT_QPA_PLATFORMTHEME=qt6ct"));
    assert!(environment.contains("Written by desktop-settings"));

    let profile = home.join(".mozilla/firefox/abc.default");
    let user_chrome = read_to_string(&profile.join("chrome/userChrome.css"));
    assert!(user_chrome.contains("Written by desktop-settings"));
    assert!(user_chrome.contains("--in-content-page-background: #050607"));
    let user_js = read_to_string(&profile.join("user.js"));
    assert!(user_js.contains("keep.me"));
    assert!(user_js.contains("toolkit.legacyUserProfileCustomizations.stylesheets"));
    assert!(user_js.contains("ui.systemUsesDarkTheme\", 1"));
    assert!(user_js.contains("browser.theme.content-theme\", 0"));

    let vscodium = read_to_string(&home.join(".config/VSCodium/User/settings.json"));
    assert!(vscodium.contains("workbench.colorCustomizations"));
    assert!(vscodium.contains("files.autoSave"));
    assert!(vscodium.contains("\"terminal.ansiRed\": \"#445566\""));
    assert!(!vscodium.contains("workbench.colorTheme"));

    let alacritty_theme =
        read_to_string(&home.join(".config/alacritty/desktop-settings-ashell.toml"));
    assert!(alacritty_theme.contains("Written by desktop-settings"));
    assert!(alacritty_theme.contains("[colors.primary]"));
    let alacritty_config = read_to_string(&home.join(".config/alacritty/alacritty.toml"));
    assert!(alacritty_config.contains("desktop-settings-ashell.toml"));
    assert!(alacritty_config.contains("opacity = 0.9"));

    let kitty_theme = read_to_string(&home.join(".config/kitty/desktop-settings-theme.conf"));
    assert!(kitty_theme.contains("background #050607"));
    let kitty_conf = read_to_string(&home.join(".config/kitty/kitty.conf"));
    assert_eq!(
        kitty_conf
            .lines()
            .filter(|line| line.trim() == "include desktop-settings-theme.conf")
            .count(),
        1
    );
    assert!(kitty_conf.contains("# include desktop-settings-theme.conf"));
    assert!(kitty_conf.contains("font_size 12"));

    let ghostty = read_to_string(&home.join(".config/ghostty/config"));
    assert!(ghostty.contains("# desktop-settings-theme begin"));
    assert!(ghostty.contains("# desktop-settings-theme end"));
    assert!(ghostty.contains("background = #050607"));
    let foot = read_to_string(&home.join(".config/foot/foot.ini"));
    assert!(foot.contains("[colors]"));
    assert!(foot.contains("background=050607"));
    assert!(foot.contains("font = monospace"));
    let cava = read_to_string(&home.join(".config/cava/config"));
    assert!(cava.contains("[color]"));
    assert!(cava.contains("foreground='f0f0f0'"));
    let electron = read_to_string(&home.join(".config/electron-flags.conf"));
    assert_eq!(electron.matches("--gtk-version=4").count(), 1);
    assert!(electron.contains("--disable-gpu"));
    let galculator = read_to_string(&home.join(".config/galculator/galculator.conf"));
    assert!(galculator.contains("display_bkg_color=\"#050607\""));
    assert!(galculator.contains("display_result_color=\"#f0f0f0\""));
    assert!(galculator.contains("button_width=40"));

    let after_first = collect_files(&home);
    assert_eq!(
        fs::read(&config).expect("read source config"),
        source_before,
        "Ashell config must stay read-only"
    );
    let second = theming::apply_in_with(&home, &config, true, &flatpak_probe).expect("re-apply");
    assert!(
        second
            .results
            .iter()
            .all(|item| item.outcome != ApplyOutcome::Failed)
    );
    assert_eq!(
        collect_files(&home),
        after_first,
        "second apply changed files"
    );
    assert_eq!(
        fs::read(&config).expect("read source config"),
        source_before
    );
    assert!(
        !home
            .join(".config/ashell")
            .read_dir()
            .expect("read ashell dir")
            .flatten()
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-"))
    );
}

#[test]
fn backup_rotation_is_bounded() {
    let home = case("backup-rotation");
    let config = home.join(".config/ashell/config.toml");
    for step in 0..7_u8 {
        let source = format!(
            "[appearance]\nprimary_color = \"#{:02x}2233\"\n",
            0x10 + step
        );
        write(&config, &source);
        let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
        assert!(
            report
                .results
                .iter()
                .all(|item| item.outcome != ApplyOutcome::Failed)
        );
    }
    let backups = fs::read_dir(&home)
        .expect("read home")
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".gtkrc-2.0.desktop-settings-backup-")
        })
        .count();
    assert_eq!(backups, KEEP);
    let gtk2 = read_to_string(&home.join(".gtkrc-2.0"));
    assert!(gtk2.contains("#162233"));
}

#[test]
fn apply_preserves_foreign_marked_files() {
    let home = case("marker-preserve");
    let config = config_in(&home, SIMPLE);
    write(&home.join(".gtkrc-2.0"), "my custom style\n");
    write(
        &home.join(".config/gtk-3.0/settings.ini"),
        "[Settings]\nkeep-me=1\n",
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            home.join(".config/gtk-3.0/settings.ini"),
            fs::Permissions::from_mode(0o640),
        )
        .expect("set settings mode");
    }
    write(
        &home.join(".config/gtk-3.0/gtk.css"),
        "/* my custom css */\n",
    );
    write(
        &home.join(".config/foot/foot.ini"),
        "[main]\nfont=x\n\n[colors]\nbackground=old\n",
    );
    write(
        &home.join(".config/cava/config"),
        "[color]\nforeground=old\n",
    );
    let profile = home.join(".mozilla/firefox/abc.default");
    write(
        &home.join(".mozilla/firefox/profiles.ini"),
        "[Profile0]\nPath=abc.default\nIsRelative=1\n",
    );
    let custom_chrome = profile.join("chrome/userChrome.css");
    write(&custom_chrome, "/* my own chrome */\n");

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let gtk2 = result(&report, ThemingTarget::Gtk2);
    assert_eq!(gtk2.outcome, ApplyOutcome::Skipped);
    assert!(gtk2.detail.as_deref().unwrap_or("").contains("preserved"));
    assert_eq!(
        read_to_string(&home.join(".gtkrc-2.0")),
        "my custom style\n"
    );

    let foot = result(&report, ThemingTarget::Foot);
    assert_eq!(foot.outcome, ApplyOutcome::Skipped);
    assert!(foot.detail.as_deref().unwrap_or("").contains("preserved"));
    let foot_text = read_to_string(&home.join(".config/foot/foot.ini"));
    assert_eq!(foot_text, "[main]\nfont=x\n\n[colors]\nbackground=old\n");

    let cava = result(&report, ThemingTarget::Cava);
    assert_eq!(cava.outcome, ApplyOutcome::Skipped);
    assert!(cava.detail.as_deref().unwrap_or("").contains("preserved"));
    assert_eq!(
        read_to_string(&home.join(".config/cava/config")),
        "[color]\nforeground=old\n"
    );

    let gtk3 = result(&report, ThemingTarget::Gtk3);
    assert_eq!(gtk3.outcome, ApplyOutcome::Written);
    assert!(
        gtk3.detail
            .as_deref()
            .unwrap_or("")
            .contains("custom gtk.css preserved")
    );
    assert_eq!(
        read_to_string(&home.join(".config/gtk-3.0/gtk.css")),
        "/* my custom css */\n"
    );
    let settings = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(settings.contains("keep-me=1"));
    assert!(settings.contains("gtk-decoration-layout=:minimize,maximize,close"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(home.join(".config/gtk-3.0/settings.ini"))
            .expect("settings metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o640, "atomic replace must preserve file mode");
    }
    let backups = fs::read_dir(home.join(".config/gtk-3.0"))
        .expect("read gtk dir")
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-")
        })
        .count();
    assert_eq!(backups, 1, "changed target must create one rotated backup");

    let firefox = result(&report, ThemingTarget::Firefox);
    assert_eq!(firefox.outcome, ApplyOutcome::Written);
    assert!(
        firefox
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("preserved")
    );
    assert_eq!(read_to_string(&custom_chrome), "/* my own chrome */\n");
    let user_js = read_to_string(&profile.join("user.js"));
    assert!(user_js.contains("toolkit.legacyUserProfileCustomizations.stylesheets"));
}

#[test]
fn minimize_toggle_updates_gtk_and_kde() {
    let home = case("minimize-toggle");
    let config = config_in(&home, SIMPLE);
    write(&home.join(".config/kdeglobals"), "[General]\nFoo=Bar\n");

    let off = theming::apply_in_with(&home, &config, false, &|_| false).expect("apply off");
    assert_eq!(
        result(&off, ThemingTarget::Gtk3).outcome,
        ApplyOutcome::Written
    );
    let gtk3 = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(gtk3.contains("gtk-decoration-layout=:maximize,close"));
    assert!(!gtk3.contains("minimize"));
    let gtk4 = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(gtk4.contains("gtk-decoration-layout=:maximize,close"));
    let globals = read_to_string(&home.join(".config/kdeglobals"));
    assert!(globals.contains("ButtonsOnRight=AX"));
    assert!(!globals.contains("IAX"));
    assert!(!theming::status_in_with(&home, &config, &|_| false).show_minimize);

    theming::apply_in_with(&home, &config, true, &|_| false).expect("apply on");
    let gtk3 = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(gtk3.contains("gtk-decoration-layout=:minimize,maximize,close"));
    let globals = read_to_string(&home.join(".config/kdeglobals"));
    assert!(globals.contains("ButtonsOnRight=IAX"));
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);
}

#[cfg(unix)]
#[test]
fn symlink_escape_is_rejected_per_target() {
    use std::os::unix::fs::symlink;

    let root = case("symlink-escape");
    let home = root.join("home");
    let outside = root.join("outside");
    fs::create_dir_all(&home).expect("create home");
    fs::create_dir_all(outside.join("qt5ct")).expect("create outside qt5ct");
    fs::create_dir_all(outside.join("cava")).expect("create outside cava");
    let config = config_in(&home, SIMPLE);
    symlink(outside.join("qt5ct"), home.join(".config/qt5ct")).expect("symlink qt5ct");
    symlink(outside.join("cava"), home.join(".config/cava")).expect("symlink cava");

    // Firefox profiles.ini may not escape through `..` even when marked relative.
    write(
        &home.join(".mozilla/firefox/profiles.ini"),
        "[Profile0]\nPath=../outside\nIsRelative=1\n",
    );
    fs::create_dir_all(home.join(".mozilla/outside")).expect("create sibling profile dir");

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let qt5 = result(&report, ThemingTarget::Qt5);
    assert_eq!(qt5.outcome, ApplyOutcome::Failed);
    assert!(
        qt5.detail
            .as_deref()
            .unwrap_or("")
            .contains("symlinked theming path")
    );
    let cava = result(&report, ThemingTarget::Cava);
    assert_eq!(cava.outcome, ApplyOutcome::Failed);
    assert!(
        cava.detail
            .as_deref()
            .unwrap_or("")
            .contains("symlinked theming path")
    );
    let firefox = result(&report, ThemingTarget::Firefox);
    assert_eq!(firefox.outcome, ApplyOutcome::Skipped);
    assert!(
        firefox
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("no Firefox profile")
    );

    for directory in ["qt5ct", "cava"] {
        let entries: Vec<_> = fs::read_dir(outside.join(directory))
            .expect("read outside dir")
            .flatten()
            .collect();
        assert!(entries.is_empty(), "{directory} was written outside home");
    }
    assert!(!home.join(".mozilla/outside/chrome").exists());
    assert_eq!(
        result(&report, ThemingTarget::Gtk3).outcome,
        ApplyOutcome::Written
    );
}

#[test]
fn apply_missing_or_invalid_config_fails_cleanly() {
    let home = case("missing-config");
    let config = home.join(".config/ashell/config.toml");
    let error = theming::apply_in_with(&home, &config, true, &|_| false)
        .expect_err("missing config must fail");
    assert!(matches!(error, theming::ThemingError::Unavailable(_)));
    assert!(theming::snapshot_in(&config).is_err());

    let bad_home = case("invalid-config");
    let bad_config = config_in(&bad_home, INVALID);
    let error = theming::snapshot_from_str(INVALID).expect_err("invalid palette");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
    let error = theming::apply_in_with(&bad_home, &bad_config, true, &|_| false)
        .expect_err("invalid config must fail");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
    assert!(
        fs::read_dir(&bad_home)
            .expect("read bad home")
            .flatten()
            .all(|entry| entry.file_name() != ".gtkrc-2.0")
    );
}

#[test]
fn apply_reports_per_target_failure_without_clobber() {
    let home = case("target-failure");
    let config = config_in(&home, SIMPLE);
    let vscodium = home.join(".config/VSCodium/User/settings.json");
    write(&vscodium, "{\"broken\": }\n");
    let before = fs::read(&vscodium).expect("read broken json");

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let failed = result(&report, ThemingTarget::Vscodium);
    assert_eq!(failed.outcome, ApplyOutcome::Failed);
    assert!(
        failed
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("parse json settings")
    );
    assert_eq!(fs::read(&vscodium).expect("read json after"), before);
    assert_eq!(
        result(&report, ThemingTarget::Gtk3).outcome,
        ApplyOutcome::Written
    );
    let files = collect_files(&home);
    assert!(
        files
            .keys()
            .all(|path| !path.to_string_lossy().contains(".tmp")),
        "temporary write file leaked under home"
    );
}

#[test]
fn typed_snapshot_serializes_with_stable_shapes() {
    let snapshot: ThemeSnapshot = theming::snapshot_from_str(DEFAULTS).expect("snapshot");
    let value = serde_json::to_value(&snapshot).expect("serialize snapshot");
    assert_eq!(value["source"], "ashell");
    assert_eq!(value["name"], "ashell");
    assert_eq!(value["dark"], true);
    assert_eq!(value["colors"]["primary"], "#7aa2f7");
    assert_eq!(value["colors"]["muted"], "#696e87");
    assert_eq!(value["fonts"]["weight"], 400);

    let mut seen = std::collections::HashSet::new();
    for target in ThemingTarget::ALL {
        assert!(seen.insert(target.as_str()));
        assert_eq!(
            serde_json::to_string(&target).expect("serialize target"),
            format!("\"{}\"", target.as_str())
        );
    }
    assert_eq!(seen.len(), 20);
}

fn read_to_string(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}
