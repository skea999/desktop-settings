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

const REQUIRED_GTK_TOKENS: &[&str] = &[
    "accent_color",
    "accent_bg_color",
    "accent_fg_color",
    "destructive_color",
    "destructive_bg_color",
    "destructive_fg_color",
    "success_color",
    "success_bg_color",
    "success_fg_color",
    "warning_color",
    "warning_bg_color",
    "warning_fg_color",
    "error_color",
    "error_bg_color",
    "error_fg_color",
    "window_bg_color",
    "window_fg_color",
    "view_bg_color",
    "view_fg_color",
    "headerbar_bg_color",
    "headerbar_fg_color",
    "headerbar_border_color",
    "headerbar_backdrop_color",
    "headerbar_shade_color",
    "headerbar_darker_shade_color",
    "sidebar_bg_color",
    "sidebar_fg_color",
    "sidebar_backdrop_color",
    "sidebar_shade_color",
    "sidebar_border_color",
    "secondary_sidebar_bg_color",
    "secondary_sidebar_fg_color",
    "secondary_sidebar_backdrop_color",
    "secondary_sidebar_shade_color",
    "secondary_sidebar_border_color",
    "card_bg_color",
    "card_fg_color",
    "card_shade_color",
    "dialog_bg_color",
    "dialog_fg_color",
    "popover_bg_color",
    "popover_fg_color",
    "popover_shade_color",
    "thumbnail_bg_color",
    "thumbnail_fg_color",
    "overview_bg_color",
    "overview_fg_color",
    "shade_color",
    "scrollbar_outline_color",
    "theme_bg_color",
    "theme_fg_color",
    "theme_base_color",
    "theme_text_color",
    "theme_selected_bg_color",
    "theme_selected_fg_color",
    "theme_unfocused_bg_color",
    "theme_unfocused_fg_color",
    "theme_unfocused_base_color",
    "theme_unfocused_text_color",
    "theme_unfocused_selected_bg_color",
    "theme_unfocused_selected_fg_color",
    "borders",
    "unfocused_borders",
    "insensitive_bg_color",
    "insensitive_fg_color",
    "insensitive_base_color",
    "unfocused_insensitive_color",
    "content_view_bg",
    "text_view_bg",
    "panel_bg_color",
    "panel_fg_color",
    "link_color",
    "link_visited_color",
    "wm_bg_a",
    "wm_bg_b",
    "wm_border",
    "wm_borders_edge",
    "wm_title",
    "wm_unfocused_title",
    "wm_unfocused_border",
    "wm_highlight",
    "wm_shadow",
    "wm_button_hover_color_a",
    "wm_button_hover_color_b",
    "wm_button_active_color_a",
    "wm_button_active_color_b",
    "wm_button_active_color_c",
];

fn assert_complete_gtk_palette(css: &str) {
    assert!(!css.contains("@import"), "{css}");
    for token in REQUIRED_GTK_TOKENS {
        let needle = format!("@define-color {token} ");
        assert_eq!(css.matches(&needle).count(), 1, "missing {token}:\n{css}");
    }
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
        ".config/libreoffice/4/user",
        ".config/wayle",
        ".config/DankMaterialShell",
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
        &home.join(".config/wayle/config.toml"),
        "[bar]\nlocation = \"bottom\"\n\n[styling]\ntheme-provider = \"matugen\"\nrounding = \"lg\"\n",
    );
    write(
        &home.join(".config/DankMaterialShell/settings.json"),
        "{\n  // keep settings comment\n  \"configVersion\": 1,\n  \"currentThemeName\": \"green\",\n}\n",
    );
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

fn system_probe(path: &str) -> bool {
    matches!(
        path,
        "/usr/bin/flatpak" | "/usr/bin/qt6ct" | "niri" | "raffi" | "veila" | "wayle" | "dms"
    )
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
        vec![
            "gtk3",
            "gtk4",
            "gtk2",
            "qt5",
            "qt6",
            "kde",
            "flatpak",
            "cosmic",
            "environment",
            "portal"
        ]
    );
    let cosmic = bare
        .targets
        .iter()
        .find(|status| status.target == ThemingTarget::Cosmic)
        .expect("cosmic row");
    assert!(cosmic.available);
    assert!(
        cosmic
            .detail
            .as_deref()
            .unwrap_or("")
            .contains(".config/cosmic")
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
        ".config/libreoffice/4/user",
        ".config/wayle",
        ".config/DankMaterialShell",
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
    let full = theming::status_in_with(&home, &config, &system_probe);
    let names = available_names(&full);
    assert_eq!(names.len(), ThemingTarget::ALL.len());
    assert!(names.contains(&"cosmic"));
    assert!(names.contains(&"flatpak"));
    assert!(names.contains(&"portal"));
    assert!(names.contains(&"libreoffice"));

    let real = theming::status_in(&home, &config);
    assert!(real.available);
    assert_eq!(real.source, Some(ThemeSource::Ashell));
}

#[test]
fn system_targets_apply_without_apps_while_app_targets_stay_presence_gated() {
    let home = case("system-defaults");
    let config = config_in(&home, SIMPLE);
    let niri_probe = |path: &str| path == "niri";
    let status = theming::status_in_with(&home, &config, &niri_probe);
    let names = available_names(&status);
    for target in [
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
    ] {
        assert!(
            names.contains(&target),
            "missing system target {target}: {names:?}"
        );
    }
    for app_target in [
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
        "wayle",
        "dms",
    ] {
        let row = status
            .targets
            .iter()
            .find(|row| row.target.as_str() == app_target)
            .expect("app status row");
        assert!(!row.available, "{app_target} should stay presence-gated");
    }

    let report = theming::apply_in_with(&home, &config, true, &niri_probe).expect("apply");
    for target in [
        ThemingTarget::Gtk3,
        ThemingTarget::Gtk4,
        ThemingTarget::Gtk2,
        ThemingTarget::Qt5,
        ThemingTarget::Qt6,
        ThemingTarget::Kde,
        ThemingTarget::Flatpak,
        ThemingTarget::Cosmic,
        ThemingTarget::Niri,
        ThemingTarget::Environment,
    ] {
        assert_eq!(
            result(&report, target).outcome,
            ApplyOutcome::Written,
            "{target:?}"
        );
    }
    assert_eq!(
        result(&report, ThemingTarget::Portal).outcome,
        ApplyOutcome::Skipped
    );
    for app_target in [
        ThemingTarget::Firefox,
        ThemingTarget::Vscodium,
        ThemingTarget::Alacritty,
        ThemingTarget::Kitty,
        ThemingTarget::Ghostty,
        ThemingTarget::Foot,
        ThemingTarget::Wezterm,
        ThemingTarget::Cava,
        ThemingTarget::Electron,
        ThemingTarget::Galculator,
        ThemingTarget::Libreoffice,
        ThemingTarget::Raffi,
        ThemingTarget::Veila,
        ThemingTarget::Wayle,
        ThemingTarget::Dms,
    ] {
        assert_eq!(
            result(&report, app_target).outcome,
            ApplyOutcome::Skipped,
            "{app_target:?}"
        );
    }

    for rel in [
        ".gtkrc-2.0",
        ".config/gtk-3.0/settings.ini",
        ".config/gtk-4.0/settings.ini",
        ".config/qt5ct/qt5ct.conf",
        ".config/qt6ct/qt6ct.conf",
        ".config/kdeglobals",
        ".config/konsolerc",
        ".config/environment.d/95-desktop-settings-theme.conf",
        ".config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark",
        ".config/niri/config.kdl",
        ".local/share/color-schemes/desktop-settings-ashell.colors",
        ".local/share/konsole/desktop-settings.colorscheme",
        ".local/share/flatpak/overrides/global",
    ] {
        assert!(home.join(rel).is_file(), "missing generated default {rel}");
    }
    for app_dir in [
        ".config/VSCodium",
        ".config/alacritty",
        ".config/kitty",
        ".config/ghostty",
        ".config/foot",
        ".config/wezterm",
        ".config/cava",
        ".config/electron-flags.conf",
        ".config/galculator",
        ".config/libreoffice",
        ".config/obs-studio",
        ".config/raffi",
        ".config/veila",
        ".mozilla",
    ] {
        assert!(
            !home.join(app_dir).exists(),
            "app target generated files without presence: {app_dir}"
        );
    }
}

#[test]
fn niri_color_writer_merges_palette_preserves_structure_and_is_idempotent() {
    let home = case("niri-theme");
    let config = config_in(&home, SIMPLE);
    let niri_path = home.join(".config/niri/config.kdl");
    let original = r##"// keep comment
include "/usr/share/feralos/wayle/niri/base.kdl"
input {
    keyboard {
        xkb {
            layout "us"
        }
    }
}
binds {
    Mod+T { spawn "foot"; }
}
layout {
    gaps 16
    border {
        width 2
        active-gradient from="#ff0000" to="#00ff00" angle=90
    }
}
output "DP-1" {
    background-color "#abcdef"
}
"##;
    write(&niri_path, original);

    let niri_probe = |path: &str| path == "niri";
    let status = theming::status_in_with(&home, &config, &niri_probe);
    let niri = status
        .targets
        .iter()
        .find(|row| row.target == ThemingTarget::Niri)
        .expect("niri status row");
    assert!(niri.available);
    assert!(
        niri.detail
            .as_deref()
            .unwrap_or("")
            .contains(".config/niri/config.kdl")
    );

    let report = theming::apply_in_with(&home, &config, true, &niri_probe).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Niri).outcome,
        ApplyOutcome::Written
    );
    let text = read_to_string(&niri_path);
    for needle in [
        "// keep comment",
        "include \"/usr/share/feralos/wayle/niri/base.kdl\"",
        "layout \"us\"",
        "spawn \"foot\"",
        "gaps 16",
        "active-gradient from=\"#112233\" to=\"#495662\" angle=90",
        "background-color \"#050607\"",
        "backdrop-color \"#030404\"",
        "color \"#02020280\"",
        "color \"#01010154\"",
        "color \"#11223380\"",
    ] {
        assert!(text.contains(needle), "missing {needle}:\n{text}");
    }
    assert!(
        !text.contains("#abcdef"),
        "output color must be themed: {text}"
    );
    let parsed = desktop_settings_model::niri::NiriConfig::parse(text.clone())
        .expect("parse themed niri config");
    let values = parsed.values();
    assert_eq!(values.layout_background_color.as_deref(), Some("#050607"));
    assert_eq!(
        values.layout_border_active_color.as_deref(),
        Some("#112233")
    );
    assert_eq!(
        values.layout_border_inactive_color.as_deref(),
        Some("#4c4c4d")
    );
    assert_eq!(
        values.layout_border_urgent_color.as_deref(),
        Some("#445566")
    );
    let active_border = values
        .layout_border_active_gradient
        .as_ref()
        .expect("active border gradient preserved");
    assert_eq!(active_border.from.as_deref(), Some("#112233"));
    assert_eq!(active_border.to.as_deref(), Some("#495662"));
    assert_eq!(active_border.angle, Some(90));
    assert_eq!(
        values.layout_focus_ring_active_color.as_deref(),
        Some("#112233")
    );
    assert_eq!(
        values.layout_focus_ring_inactive_color.as_deref(),
        Some("#4c4c4d")
    );
    assert_eq!(
        values.layout_focus_ring_urgent_color.as_deref(),
        Some("#445566")
    );
    assert_eq!(
        values.layout_tab_indicator_active_color.as_deref(),
        Some("#112233")
    );
    assert_eq!(
        values.layout_tab_indicator_inactive_color.as_deref(),
        Some("#4c4c4d")
    );
    assert_eq!(
        values.layout_tab_indicator_urgent_color.as_deref(),
        Some("#445566")
    );
    assert_eq!(
        values.layout_insert_hint_color.as_deref(),
        Some("#11223380")
    );
    assert_eq!(values.layout_shadow_color.as_deref(), Some("#02020280"));
    assert_eq!(
        values.layout_shadow_inactive_color.as_deref(),
        Some("#01010154")
    );
    assert_eq!(values.overview_backdrop_color.as_deref(), Some("#030404"));
    assert_eq!(
        values
            .overview_workspace_shadow
            .as_ref()
            .and_then(|shadow| shadow.color.as_deref()),
        Some("#02020280")
    );
    assert_eq!(
        values.recent_windows_highlight_active_color.as_deref(),
        Some("#112233")
    );
    assert_eq!(
        values.recent_windows_highlight_urgent_color.as_deref(),
        Some("#445566")
    );
    assert_eq!(
        values.outputs[0].background_color.as_deref(),
        Some("#050607")
    );

    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &niri_probe).expect("re-apply");
    assert_eq!(
        collect_files(&home),
        first,
        "second niri apply changed files"
    );

    let invalid = case("niri-invalid");
    let invalid_config = config_in(&invalid, SIMPLE);
    let invalid_path = invalid.join(".config/niri/config.kdl");
    write(&invalid_path, "layout {\n");
    let report = theming::apply_in_with(&invalid, &invalid_config, true, &niri_probe)
        .expect("apply with invalid niri");
    let niri = result(&report, ThemingTarget::Niri);
    assert_eq!(niri.outcome, ApplyOutcome::Failed, "{niri:?}");
    assert!(
        niri.detail.as_deref().unwrap_or("").contains("niri"),
        "{niri:?}"
    );
    assert_eq!(read_to_string(&invalid_path), "layout {\n");
}

#[test]
fn niri_theme_writer_maps_override_colors_gradients_and_light_alpha() {
    let home = case("niri-theme-overrides");
    let config = config_in(&home, SIMPLE);
    let niri_path = home.join(".config/niri/config.kdl");
    let original = r##"// keep overrides
output "eDP-1" {
    background-color "#111111"
    backdrop-color "#222222"
    layout {
        background-color "#333333"
        border {
            active-color "#444444"
            active-gradient from="#101010" to="#202020" angle=45
        }
    }
}
workspace "web" {
    open-on-output "eDP-1"
    layout {
        background-color "#555555"
        focus-ring {
            urgent-color "#666666"
        }
    }
}
window-rule {
    match app-id="demo"
    border {
        active-color "#777777"
        active-gradient from="#303030" to="#404040" angle=30
    }
    focus-ring {
        urgent-color "#888888"
    }
    tab-indicator {
        active-color "#999999"
        active-gradient from="#505050" to="#606060" angle=60
    }
    shadow {
        color "#aaaaaa"
    }
}
layer-rule {
    match namespace="notifications"
    shadow {
        color "#bbbbbb"
    }
}
"##;
    write(&niri_path, original);
    let niri_probe = |path: &str| path == "niri";
    theming::apply_in_with(&home, &config, true, &niri_probe).expect("apply overrides");
    let text = read_to_string(&niri_path);
    let parsed = desktop_settings_model::niri::NiriConfig::parse(text.clone())
        .expect("parse override theme");
    let values = parsed.values();
    let output = &values.outputs[0];
    assert_eq!(output.background_color.as_deref(), Some("#050607"));
    assert_eq!(output.backdrop_color.as_deref(), Some("#030404"));
    let output_layout = output.layout.as_ref().expect("output layout preserved");
    assert_eq!(output_layout.background_color.as_deref(), Some("#050607"));
    let output_border = output_layout.border.as_ref().expect("output border");
    assert_eq!(output_border.active_color.as_deref(), Some("#112233"));
    let output_border_gradient = output_border
        .active_gradient
        .as_ref()
        .expect("output border gradient");
    assert_eq!(output_border_gradient.from.as_deref(), Some("#112233"));
    assert_eq!(output_border_gradient.to.as_deref(), Some("#495662"));
    assert_eq!(output_border_gradient.angle, Some(45));

    let workspace = &values.workspaces[0];
    assert_eq!(workspace.open_on_output.as_deref(), Some("eDP-1"));
    let workspace_layout = workspace.layout.as_ref().expect("workspace layout");
    assert_eq!(
        workspace_layout.background_color.as_deref(),
        Some("#050607")
    );
    assert_eq!(
        workspace_layout
            .focus_ring
            .as_ref()
            .and_then(|ring| ring.urgent_color.as_deref()),
        Some("#445566")
    );

    let rule = &values.window_rules[0];
    assert_eq!(rule.border_active_color.as_deref(), Some("#112233"));
    let rule_border_gradient = rule
        .border_active_gradient
        .as_ref()
        .expect("window-rule border gradient");
    assert_eq!(rule_border_gradient.from.as_deref(), Some("#112233"));
    assert_eq!(rule_border_gradient.to.as_deref(), Some("#495662"));
    assert_eq!(rule_border_gradient.angle, Some(30));
    assert_eq!(rule.focus_ring_urgent_color.as_deref(), Some("#445566"));
    let rule_tab = rule.tab_indicator.as_ref().expect("window-rule tab");
    assert_eq!(rule_tab.active_color.as_deref(), Some("#112233"));
    let rule_tab_gradient = rule_tab
        .active_gradient
        .as_ref()
        .expect("window-rule tab gradient");
    assert_eq!(rule_tab_gradient.from.as_deref(), Some("#112233"));
    assert_eq!(rule_tab_gradient.to.as_deref(), Some("#495662"));
    assert_eq!(rule_tab_gradient.angle, Some(60));
    assert_eq!(
        rule.shadow
            .as_ref()
            .and_then(|shadow| shadow.color.as_deref()),
        Some("#02020280")
    );
    assert_eq!(
        values.layer_rules[0]
            .shadow
            .as_ref()
            .and_then(|shadow| shadow.color.as_deref()),
        Some("#02020280")
    );

    let light_home = case("niri-theme-light");
    let light_config = config_in(
        &light_home,
        "[appearance]\nbackground_color = \"#faf4ed\"\ntext_color = \"#464261\"\nprimary_color = \"#795e9e\"\nwarning_color = \"#ea9d34\"\ndanger_color = \"#b4637a\"\n",
    );
    let light_probe = |path: &str| path == "niri";
    theming::apply_in_with(&light_home, &light_config, true, &light_probe).expect("light apply");
    let light_text = read_to_string(&light_home.join(".config/niri/config.kdl"));
    let light = desktop_settings_model::niri::NiriConfig::parse(light_text)
        .expect("parse light niri theme");
    let light_values = light.values();
    assert_eq!(
        light_values.layout_background_color.as_deref(),
        Some("#faf4ed")
    );
    assert_eq!(
        light_values.layout_border_active_color.as_deref(),
        Some("#795e9e")
    );
    assert_eq!(
        light_values.layout_border_urgent_color.as_deref(),
        Some("#b4637a")
    );
    assert!(
        light_values
            .layout_shadow_color
            .as_deref()
            .is_some_and(|color| color.ends_with("55")),
        "{:?}",
        light_values.layout_shadow_color
    );
    assert!(
        light_values
            .layout_shadow_inactive_color
            .as_deref()
            .is_some_and(|color| color.ends_with("38")),
        "{:?}",
        light_values.layout_shadow_inactive_color
    );
}

#[test]
fn niri_target_is_skipped_when_niri_is_not_present() {
    let home = case("niri-absent");
    let config = config_in(&home, SIMPLE);
    let niri_path = home.join(".config/niri/config.kdl");
    let original = "layout {\n    gaps 8\n}\n";
    write(&niri_path, original);

    let status = theming::status_in_with(&home, &config, &|_| false);
    let niri = status
        .targets
        .iter()
        .find(|row| row.target == ThemingTarget::Niri)
        .expect("niri status row");
    assert!(!niri.available);
    assert!(
        niri.detail
            .as_deref()
            .unwrap_or("")
            .contains("niri not found on PATH"),
        "{niri:?}"
    );

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let niri = result(&report, ThemingTarget::Niri);
    assert_eq!(niri.outcome, ApplyOutcome::Skipped, "{niri:?}");
    assert!(
        niri.detail
            .as_deref()
            .unwrap_or("")
            .contains("niri not found on PATH"),
        "{niri:?}"
    );
    assert_eq!(read_to_string(&niri_path), original);

    let missing = case("niri-absent-missing-config");
    let missing_config = config_in(&missing, SIMPLE);
    let report =
        theming::apply_in_with(&missing, &missing_config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Niri).outcome,
        ApplyOutcome::Skipped
    );
    assert!(!missing.join(".config/niri/config.kdl").exists());
}

#[test]
fn raffi_theme_writer_merges_palette_preserves_yaml_and_is_idempotent() {
    let home = case("raffi-theme");
    let config = config_in(&home, SIMPLE);
    let raffi_path = home.join(".config/raffi/raffi.yaml");
    let original = r##"# keep comment
general:
    font_size: 16
    theme: light
    theme_colors:
        bg_base: "#000000"
    preview:
        font_size: 12
addons:
    color:
        enabled: true
"##;
    write(&raffi_path, original);

    // Existing raffi config is presence even without a PATH probe.
    let status = theming::status_in_with(&home, &config, &|_| false);
    let raffi = status
        .targets
        .iter()
        .find(|row| row.target == ThemingTarget::Raffi)
        .expect("raffi status row");
    assert!(raffi.available);
    assert!(
        raffi
            .detail
            .as_deref()
            .unwrap_or("")
            .contains(".config/raffi/raffi.yaml")
    );

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Raffi).outcome,
        ApplyOutcome::Written
    );
    let text = read_to_string(&raffi_path);
    for needle in [
        "# keep comment",
        "font_size: 14",
        "font_family: \"Noto Sans\"",
        "mono_font_family: Monospace",
        "theme: dark",
        "bg_base: \"#050607\"",
        "bg_input: \"#131415\"",
        "accent: \"#112233\"",
        "accent_hover:",
        "text_main: \"#f0f0f0\"",
        "text_muted: \"#868787\"",
        "selection_bg: \"#13171b\"",
        "border: \"#4c4c4d\"",
        "bg: \"#090a0b\"",
        "bg_block: \"#131415\"",
        "enabled: true",
    ] {
        assert!(text.contains(needle), "missing {needle}:\n{text}");
    }
    assert_eq!(text.matches("font_size: 14").count(), 1, "{text}");
    assert_eq!(text.matches("font_size: 11").count(), 1, "{text}");
    let parsed = desktop_settings_model::raffi::RaffiConfig::parse(text.clone())
        .expect("parse themed raffi config");
    let general = &parsed.values().general;
    assert_eq!(general.theme.as_deref(), Some("dark"));
    let theme_colors = general.theme_colors.as_ref().expect("theme colors");
    assert_eq!(theme_colors.bg_base.as_deref(), Some("#050607"));
    assert_eq!(theme_colors.bg_input.as_deref(), Some("#131415"));
    assert_eq!(theme_colors.accent.as_deref(), Some("#112233"));
    assert_eq!(theme_colors.accent_hover.as_deref(), Some("#3e4b59"));
    assert_eq!(theme_colors.text_main.as_deref(), Some("#f0f0f0"));
    assert_eq!(theme_colors.text_muted.as_deref(), Some("#868787"));
    assert_eq!(theme_colors.selection_bg.as_deref(), Some("#13171b"));
    assert_eq!(theme_colors.border.as_deref(), Some("#4c4c4d"));
    let preview = general.preview.as_ref().expect("preview");
    assert_eq!(preview.font_family.as_deref(), Some("Noto Sans"));
    assert_eq!(preview.font_size, Some(11));
    assert_eq!(preview.mono_font_family.as_deref(), Some("Monospace"));
    let preview_colors = preview.colors.as_ref().expect("preview colors");
    assert_eq!(preview_colors.bg.as_deref(), Some("#090a0b"));
    assert_eq!(preview_colors.bg_block.as_deref(), Some("#131415"));
    assert_eq!(preview_colors.text_main.as_deref(), Some("#f0f0f0"));
    assert_eq!(preview_colors.text_muted.as_deref(), Some("#868787"));
    assert_eq!(preview_colors.accent.as_deref(), Some("#112233"));
    assert_eq!(preview_colors.border.as_deref(), Some("#4c4c4d"));
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(
        collect_files(&home),
        first,
        "second raffi apply changed files"
    );

    let absent = case("raffi-absent");
    let absent_config = config_in(&absent, SIMPLE);
    let status = theming::status_in_with(&absent, &absent_config, &|_| false);
    let raffi = status
        .targets
        .iter()
        .find(|row| row.target == ThemingTarget::Raffi)
        .expect("raffi status row");
    assert!(!raffi.available);
    assert!(
        raffi
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("Raffi not detected"),
        "{raffi:?}"
    );
    let report = theming::apply_in_with(&absent, &absent_config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Raffi).outcome,
        ApplyOutcome::Skipped
    );
    assert!(!absent.join(".config/raffi/raffi.yaml").exists());

    let path_present = case("raffi-path-present");
    let path_config = config_in(&path_present, SIMPLE);
    let report = theming::apply_in_with(&path_present, &path_config, true, &|path| path == "raffi")
        .expect("apply with raffi on PATH");
    assert_eq!(
        result(&report, ThemingTarget::Raffi).outcome,
        ApplyOutcome::Written
    );
    let created = read_to_string(&path_present.join(".config/raffi/raffi.yaml"));
    assert!(created.contains("theme: dark"), "{created}");
    assert!(created.contains("bg_base: \"#050607\""), "{created}");
    assert!(created.contains("font_family: \"Noto Sans\""), "{created}");
    assert!(created.contains("font_size: 14"), "{created}");
}

#[test]
fn raffi_theme_writer_maps_light_palette_text_and_preview_fonts() {
    let home = case("raffi-light");
    let config = config_in(
        &home,
        "[appearance]\nbackground_color = \"#faf4ed\"\ntext_color = \"#464261\"\nprimary_color = \"#795e9e\"\nfont_name = \"Inter\"\nscale_factor = 1.0\n",
    );
    let report =
        theming::apply_in_with(&home, &config, true, &|path| path == "raffi").expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Raffi).outcome,
        ApplyOutcome::Written
    );
    let text = read_to_string(&home.join(".config/raffi/raffi.yaml"));
    let parsed =
        desktop_settings_model::raffi::RaffiConfig::parse(text.clone()).expect("parse light raffi");
    let general = &parsed.values().general;
    assert_eq!(general.theme.as_deref(), Some("light"));
    let colors = general.theme_colors.as_ref().expect("theme colors");
    assert_eq!(colors.bg_base.as_deref(), Some("#faf4ed"));
    assert!(colors.bg_input.is_some());
    assert_eq!(colors.accent.as_deref(), Some("#795e9e"));
    assert_eq!(colors.text_main.as_deref(), Some("#464261"));
    assert!(
        colors.selection_bg.as_deref() != Some("#795e9e"),
        "selection background must remain distinct from accent: {text}"
    );
    let preview = general.preview.as_ref().expect("preview");
    assert_eq!(preview.font_family.as_deref(), Some("Inter"));
    assert_eq!(preview.font_size, Some(9));
    let preview_colors = preview.colors.as_ref().expect("preview colors");
    assert_eq!(preview_colors.text_main.as_deref(), Some("#464261"));
    assert_eq!(
        preview_colors.text_muted.as_deref(),
        colors.text_muted.as_deref()
    );
    assert_eq!(preview_colors.accent.as_deref(), Some("#795e9e"));
}

#[test]
fn veila_theme_writer_merges_palette_preserves_toml_and_is_idempotent() {
    let home = case("veila-theme");
    let config = config_in(&home, SIMPLE);
    let veila_path = home.join(".config/veila/config.toml");
    let original = r##"# keep comment
theme = "normandy"

[lock]
auto_reload_config = true
acquire_timeout_seconds = 5

[visuals.input]
placeholder = "Password"
border_width = 1

[visuals.grid]
enabled = false
cell_size = 32
unknown_grid_key = "keep"
"##;
    write(&veila_path, original);

    let status = theming::status_in_with(&home, &config, &|_| false);
    let veila = status
        .targets
        .iter()
        .find(|row| row.target == ThemingTarget::Veila)
        .expect("veila status row");
    assert!(veila.available);
    assert!(
        veila
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("overwritten by theming apply")
    );

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Veila).outcome,
        ApplyOutcome::Written
    );
    let text = read_to_string(&veila_path);
    for needle in [
        "# keep comment",
        "theme = \"normandy\"",
        "auto_reload_config = true",
        "acquire_timeout_seconds = 5",
        "placeholder = \"Password\"",
        "border_width = 1",
        "enabled = false",
        "cell_size = 32",
        "unknown_grid_key = \"keep\"",
        "color = \"#050607\"",
        "foreground = \"#f0f0f0\"",
        "muted = \"#868787\"",
        "pending = \"#334455\"",
        "rejected = \"#445566\"",
        "background_color = \"#131415\"",
        "border_color = \"#4c4c4d\"",
        "mask_color = \"#f0f0f0\"",
        "font_family = \"Noto Sans\"",
        "pending_color = \"#334455\"",
        "rejected_color = \"#445566\"",
        "major_color = \"#112233\"",
    ] {
        assert!(text.contains(needle), "missing {needle}:\n{text}");
    }
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(
        collect_files(&home),
        first,
        "second veila apply changed files"
    );

    let absent = case("veila-absent");
    let absent_config = config_in(&absent, SIMPLE);
    let status = theming::status_in_with(&absent, &absent_config, &|_| false);
    let veila = status
        .targets
        .iter()
        .find(|row| row.target == ThemingTarget::Veila)
        .expect("veila status row");
    assert!(!veila.available);
    assert!(
        veila
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("Veila not detected"),
        "{veila:?}"
    );
    let report = theming::apply_in_with(&absent, &absent_config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Veila).outcome,
        ApplyOutcome::Skipped
    );
    assert!(!absent.join(".config/veila/config.toml").exists());

    let path_present = case("veila-path-present");
    let path_config = config_in(&path_present, SIMPLE);
    let report = theming::apply_in_with(&path_present, &path_config, true, &|path| path == "veila")
        .expect("apply with veila on PATH");
    assert_eq!(
        result(&report, ThemingTarget::Veila).outcome,
        ApplyOutcome::Written
    );
    let created = read_to_string(&path_present.join(".config/veila/config.toml"));
    assert!(created.contains("foreground = \"#f0f0f0\""), "{created}");
    assert!(created.contains("color = \"#050607\""), "{created}");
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

    let report = theming::apply_in_with(&home, &config, true, &system_probe).expect("apply");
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
    assert_eq!(written.len(), 25, "{report:?}");
    for target in [
        ThemingTarget::Gtk3,
        ThemingTarget::Gtk4,
        ThemingTarget::Gtk2,
        ThemingTarget::Qt5,
        ThemingTarget::Qt6,
        ThemingTarget::Kde,
        ThemingTarget::Flatpak,
        ThemingTarget::Cosmic,
        ThemingTarget::Niri,
        ThemingTarget::Environment,
        ThemingTarget::Firefox,
        ThemingTarget::Vscodium,
        ThemingTarget::Alacritty,
        ThemingTarget::Kitty,
        ThemingTarget::Ghostty,
        ThemingTarget::Foot,
        ThemingTarget::Wezterm,
        ThemingTarget::Cava,
        ThemingTarget::Electron,
        ThemingTarget::Galculator,
        ThemingTarget::Libreoffice,
        ThemingTarget::Raffi,
        ThemingTarget::Veila,
        ThemingTarget::Wayle,
        ThemingTarget::Dms,
    ] {
        assert_eq!(
            result(&report, target).outcome,
            ApplyOutcome::Written,
            "{target:?}: {:?}",
            result(&report, target)
        );
    }
    assert_eq!(
        result(&report, ThemingTarget::Portal).outcome,
        ApplyOutcome::Skipped
    );
    let wezterm = read_to_string(&home.join(".config/wezterm/wezterm.lua"));
    assert!(wezterm.contains("-- Written by desktop-settings"));
    assert!(wezterm.contains("background = '#050607'"));
    let cosmic_mode =
        read_to_string(&home.join(".config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"));
    assert_eq!(cosmic_mode, "true");
    let cosmic_dark =
        read_to_string(&home.join(".config/cosmic/com.system76.CosmicTheme.Dark/v2/is_dark"));
    assert_eq!(cosmic_dark, "true");
    let cosmic_light =
        read_to_string(&home.join(".config/cosmic/com.system76.CosmicTheme.Light/v2/is_dark"));
    assert_eq!(cosmic_light, "false");

    let gtk3_ini = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(gtk3_ini.contains("gtk-theme-name=Adwaita"));
    assert!(gtk3_ini.contains("gtk-font-name=Noto Sans 14"));
    assert!(gtk3_ini.contains("gtk-application-prefer-dark-theme=true"));
    assert!(gtk3_ini.contains("gtk-decoration-layout=:minimize,maximize,close"));
    assert!(gtk3_ini.contains("gtk-icon-theme-name=desktop-settings-cosmic"));
    let gtk3_css = read_to_string(&home.join(".config/gtk-3.0/gtk.css"));
    assert!(gtk3_css.contains("Written by desktop-settings"));
    assert!(gtk3_css.contains("@define-color window_bg_color #050607;"));
    assert!(gtk3_css.contains("/* Palette source: ashell */"));
    assert!(!gtk3_css.contains("color-scheme:"));
    assert_complete_gtk_palette(&gtk3_css);
    assert!(gtk3_css.contains("@define-color accent_color #112233;"));
    assert!(gtk3_css.contains("headerbar, headerbar.titlebar, .titlebar {"));
    assert!(gtk3_css.contains("background-color: @headerbar_bg_color;"));
    assert!(gtk3_css.contains(".titlebar .titlebutton"));
    assert!(!gtk3_css.contains("windowcontrols > button"));
    let gtk4_css = read_to_string(&home.join(".config/gtk-4.0/gtk.css"));
    assert_complete_gtk_palette(&gtk4_css);
    assert!(gtk4_css.contains("windowcontrols > button"));
    assert!(!gtk4_css.contains(".titlebar .titlebutton"));
    assert!(!gtk4_css.contains("color-scheme:"));
    let gtk4_ini = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(!gtk4_ini.contains("gtk-application-prefer-dark-theme"));
    assert!(gtk4_ini.contains("gtk-decoration-layout=:minimize,maximize,close"));
    assert!(gtk4_ini.contains("gtk-icon-theme-name=desktop-settings-cosmic"));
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
    assert!(qt_conf.contains("icon=desktop-settings-cosmic"));

    let globals = read_to_string(&home.join(".config/kdeglobals"));
    assert!(globals.contains("ColorScheme=desktop-settings-ashell"));
    assert!(globals.contains("SomeKey=keep"));
    assert!(globals.contains("ButtonsOnLeft="));
    assert!(globals.contains("ButtonsOnRight=IAX"));
    assert!(globals.contains("Theme=desktop-settings-cosmic"));
    assert!(!globals.contains("Theme=OldIcon"));
    let kde_scheme =
        read_to_string(&home.join(".local/share/color-schemes/desktop-settings-ashell.colors"));
    assert!(kde_scheme.contains("[Colors:Window]"));
    assert!(kde_scheme.contains("[Colors:Selection]"));
    assert!(kde_scheme.contains("[Colors:Window]\nBackgroundNormal=5,6,7\n"));
    assert!(kde_scheme.contains("ForegroundNormal=240,240,240"));
    assert!(kde_scheme.contains("ForegroundActive=240,240,240"));
    assert!(kde_scheme.contains("ForegroundInactive=134,135,135"));
    assert!(kde_scheme.contains("[Colors:Header]\nBackgroundNormal=5,6,7\n"));
    assert!(kde_scheme.contains("DecorationFocus=17,34,51"));
    assert!(kde_scheme.contains("[Colors:Selection]\nBackgroundNormal=17,34,51\n"));
    assert!(kde_scheme.contains("[Colors:Header]"));
    assert!(kde_scheme.contains("[Colors:Complementary]"));
    assert!(kde_scheme.contains("[ColorEffects:Disabled]"));
    assert!(kde_scheme.contains("[WM]"));

    let icon_dir = home.join(".local/share/icons/desktop-settings-cosmic");
    let index = read_to_string(&icon_dir.join("index.theme"));
    assert!(index.contains("Inherits=OldIcon,hicolor"), "{index}");
    let close = read_to_string(&icon_dir.join("scalable/actions/window-close-symbolic.svg"));
    assert!(close.contains("stroke=\"#f0f0f0\""), "{close}");
    assert!(close.contains("M4.5 4.5l7 7"), "{close}");
    let maximize = read_to_string(&icon_dir.join("actions/16/window-maximize.svg"));
    assert!(maximize.contains("<rect"), "{maximize}");
    for name in [
        "window-minimize-symbolic.svg",
        "window-maximize-symbolic.svg",
        "window-restore-symbolic.svg",
        "window-close-symbolic.svg",
    ] {
        assert!(
            icon_dir.join("scalable/actions").join(name).is_file(),
            "{name}"
        );
        assert!(icon_dir.join("actions/16").join(name).is_file(), "{name}");
    }
    // Toolkit alias names (plain Qt, KDE/Breeze decoration lookups) resolve
    // to the same glyph bytes as the canonical window-* icons so every
    // headerbar renders identical COSMIC controls.
    let aliases: [(&str, &str); 8] = [
        ("close.svg", "window-close.svg"),
        ("close-symbolic.svg", "window-close-symbolic.svg"),
        ("draw-close.svg", "window-close.svg"),
        ("draw-close-symbolic.svg", "window-close-symbolic.svg"),
        ("draw-minimize.svg", "window-minimize.svg"),
        ("draw-maximize.svg", "window-maximize.svg"),
        ("draw-unmaximize.svg", "window-restore.svg"),
        ("unmaximize-symbolic.svg", "window-restore-symbolic.svg"),
    ];
    for (alias, canonical) in aliases {
        let alias_path = icon_dir.join("scalable/actions").join(alias);
        assert!(alias_path.is_file(), "{alias}");
        assert_eq!(
            std::fs::read(&alias_path).expect("read alias icon"),
            std::fs::read(icon_dir.join("scalable/actions").join(canonical))
                .expect("read canonical icon"),
            "{alias} glyph differs from {canonical}"
        );
    }

    let flatpak = read_to_string(&home.join(".local/share/flatpak/overrides/global"));
    assert!(flatpak.contains("[Context]"));
    for mount in [
        "xdg-config/gtk-3.0:ro",
        "xdg-config/gtk-4.0:ro",
        "xdg-config/kdeglobals:ro",
        "xdg-config/qt5ct:ro",
        "xdg-config/qt6ct:ro",
        "xdg-data/color-schemes:ro",
        "xdg-data/icons:ro",
    ] {
        assert!(flatpak.contains(mount), "{flatpak}");
    }
    assert!(flatpak.contains("[Environment]"), "{flatpak}");
    assert!(flatpak.contains("QT_QPA_PLATFORMTHEME=kde"), "{flatpak}");

    let environment =
        read_to_string(&home.join(".config/environment.d/95-desktop-settings-theme.conf"));
    assert!(environment.contains("QT_QPA_PLATFORMTHEME=qt6ct"));
    assert!(environment.contains("ICON_THEME=desktop-settings-cosmic"));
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
    assert!(user_js.contains("user_pref(\"font.name.sans-serif.x-western\", \"Noto Sans\");"));
    assert!(user_js.contains("user_pref(\"font.name.monospace.x-western\", \"Monospace\");"));
    assert!(user_js.contains("user_pref(\"font.size.variable.x-western\", 20);"));
    assert!(user_js.contains("user_pref(\"font.size.monospace.x-western\", 16);"));

    let vscodium = read_to_string(&home.join(".config/VSCodium/User/settings.json"));
    assert!(vscodium.contains("workbench.colorCustomizations"));
    assert!(vscodium.contains("files.autoSave"));
    assert!(vscodium.contains("\"terminal.ansiRed\": \"#445566\""));
    assert!(vscodium.contains("\"editor.fontFamily\": \"'Noto Sans', monospace\""));
    assert!(vscodium.contains("\"editor.fontSize\": 14"));
    assert!(!vscodium.contains("workbench.colorTheme"));

    let alacritty_theme =
        read_to_string(&home.join(".config/alacritty/desktop-settings-ashell.toml"));
    assert!(alacritty_theme.contains("Written by desktop-settings"));
    assert!(alacritty_theme.contains("[colors.primary]"));
    assert!(alacritty_theme.contains("[window]\ndecorations_theme_variant = 'Dark'"));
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
    assert!(foot.contains("font=Noto Sans:size=14"));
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
    let libreoffice =
        read_to_string(&home.join(".config/libreoffice/4/user/registrymodifications.xcu"));
    assert!(libreoffice.contains("desktop-settings-theme begin"));
    assert!(libreoffice.contains(r#"<node oor:name="desktop-settings-ashell" oor:op="replace">"#));
    assert!(libreoffice.contains("<value>329223</value>"));

    let after_first = collect_files(&home);
    assert_eq!(
        fs::read(&config).expect("read source config"),
        source_before,
        "Ashell config must stay read-only"
    );
    let second = theming::apply_in_with(&home, &config, true, &system_probe).expect("re-apply");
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
fn font_propagation_applies_ashell_fonts_to_supported_targets() {
    let (home, config) = prepare_full_home("font-propagation");
    let report = theming::apply_in_with(&home, &config, true, &system_probe).expect("apply");
    assert!(
        report
            .results
            .iter()
            .all(|item| item.outcome != ApplyOutcome::Failed),
        "{report:?}"
    );

    for rel in [
        ".config/gtk-3.0/settings.ini",
        ".config/gtk-4.0/settings.ini",
    ] {
        let text = read_to_string(&home.join(rel));
        assert!(text.contains("gtk-font-name=Noto Sans 14"), "{rel}: {text}");
    }
    let gtk2 = read_to_string(&home.join(".gtkrc-2.0"));
    assert!(gtk2.contains("gtk-font-name = \"Noto Sans 14\""), "{gtk2}");

    for rel in [".config/qt5ct/qt5ct.conf", ".config/qt6ct/qt6ct.conf"] {
        let text = read_to_string(&home.join(rel));
        assert!(text.contains("[Fonts]"), "{rel}: {text}");
        assert!(
            text.contains("general=\"Noto Sans,14,-1,5,63,0,0,0,0,0\""),
            "{rel}: {text}"
        );
        assert!(
            text.contains("fixed=\"Monospace,14,-1,5,63,0,0,0,0,0\""),
            "{rel}: {text}"
        );
    }

    let kdeglobals = read_to_string(&home.join(".config/kdeglobals"));
    for line in [
        "Font=Noto Sans,14,-1,5,63,0,0,0,0,0",
        "MenuFont=Noto Sans,14,-1,5,63,0,0,0,0,0",
        "ToolBarFont=Noto Sans,14,-1,5,63,0,0,0,0,0",
        "SmallestReadableFont=Noto Sans,14,-1,5,63,0,0,0,0,0",
        "FixedFont=Monospace,14,-1,5,63,0,0,0,0,0",
    ] {
        assert!(kdeglobals.contains(line), "missing {line}:\n{kdeglobals}");
    }
    let konsole = read_to_string(&home.join(".local/share/konsole/desktop-settings.profile"));
    assert!(
        konsole.contains("Font=Noto Sans,14,-1,5,63,0,0,0,0,0"),
        "{konsole}"
    );

    for theme in [
        ".config/cosmic/com.system76.CosmicTheme.Dark/v2",
        ".config/cosmic/com.system76.CosmicTheme.Light/v2",
    ] {
        let font = read_to_string(&home.join(theme).join("font"));
        assert!(font.contains("family: \"Noto Sans\""), "{font}");
        assert!(font.contains("weight: Semibold"), "{font}");
        let mono = read_to_string(&home.join(theme).join("mono_font"));
        assert!(mono.contains("family: \"Monospace\""), "{mono}");
    }

    let user_js = read_to_string(&home.join(".mozilla/firefox/abc.default/user.js"));
    for pref in [
        "user_pref(\"font.name.sans-serif.x-western\", \"Noto Sans\");",
        "user_pref(\"font.name.monospace.x-western\", \"Monospace\");",
        "user_pref(\"font.size.variable.x-western\", 20);",
        "user_pref(\"font.size.monospace.x-western\", 16);",
    ] {
        assert!(user_js.contains(pref), "missing {pref}:\n{user_js}");
    }

    let vscodium = read_to_string(&home.join(".config/VSCodium/User/settings.json"));
    for needle in [
        "\"editor.fontFamily\": \"'Noto Sans', monospace\"",
        "\"terminal.integrated.fontFamily\": \"'Monospace', monospace\"",
        "\"editor.fontSize\": 14",
        "\"terminal.integrated.fontSize\": 14",
        "\"editor.fontWeight\": \"600\"",
    ] {
        assert!(vscodium.contains(needle), "missing {needle}:\n{vscodium}");
    }

    let alacritty = read_to_string(&home.join(".config/alacritty/desktop-settings-ashell.toml"));
    for needle in [
        "[font]",
        "size = 14.0",
        "[font.normal]",
        "family = 'Noto Sans'",
    ] {
        assert!(alacritty.contains(needle), "missing {needle}:\n{alacritty}");
    }
    let kitty = read_to_string(&home.join(".config/kitty/desktop-settings-theme.conf"));
    assert!(kitty.contains("font_family Noto Sans"), "{kitty}");
    assert!(kitty.contains("font_size 14"), "{kitty}");
    let ghostty = read_to_string(&home.join(".config/ghostty/config"));
    assert!(ghostty.contains("font-family = \"Noto Sans\""), "{ghostty}");
    assert!(ghostty.contains("font-size = 14"), "{ghostty}");
    let foot = read_to_string(&home.join(".config/foot/foot.ini"));
    assert!(foot.contains("font=Noto Sans:size=14"), "{foot}");
    let wezterm = read_to_string(&home.join(".config/wezterm/wezterm.lua"));
    assert!(
        wezterm.contains("font = wezterm.font('Noto Sans')"),
        "{wezterm}"
    );
    assert!(wezterm.contains("font_size = 14.0"), "{wezterm}");

    let galculator = read_to_string(&home.join(".config/galculator/galculator.conf"));
    for key in [
        "display_result_font",
        "display_stack_font",
        "display_module_font",
        "button_font",
    ] {
        let line = format!("{key}=\"Noto Sans 14\"");
        assert!(galculator.contains(&line), "missing {line}:\n{galculator}");
    }

    let libreoffice =
        read_to_string(&home.join(".config/libreoffice/4/user/registrymodifications.xcu"));
    assert!(
        libreoffice.contains(
            "<item oor:path=\"/org.openoffice.Office.Writer/DefaultFont\"><prop oor:name=\"Standard\" oor:op=\"fuse\"><value>Noto Sans</value></prop></item>"
        ),
        "{libreoffice}"
    );
    assert!(
        libreoffice.contains(
            "<item oor:path=\"/org.openoffice.Office.Writer/DefaultFont\"><prop oor:name=\"StandardHeight\" oor:op=\"fuse\"><value>14</value></prop></item>"
        ),
        "{libreoffice}"
    );

    let raffi = read_to_string(&home.join(".config/raffi/raffi.yaml"));
    assert!(raffi.contains("font_family: \"Noto Sans\""), "{raffi}");
    assert!(raffi.contains("font_size: 14"), "{raffi}");
    assert!(raffi.contains("mono_font_family: Monospace"), "{raffi}");
    let veila = read_to_string(&home.join(".config/veila/config.toml"));
    assert!(veila.contains("font_family = \"Noto Sans\""), "{veila}");
    assert!(veila.contains("font_weight = 600"), "{veila}");
    assert!(veila.contains("font_size = 14"), "{veila}");
}

#[test]
fn font_propagation_without_font_name_preserves_existing_fonts() {
    let (home, _) = prepare_full_home("font-absent");
    let config = config_in(
        &home,
        "[appearance]\nbackground_color = \"#050607\"\ntext_color = \"#f0f0f0\"\n",
    );
    write(
        &home.join(".config/kdeglobals"),
        "[General]\nFont=Existing,10,-1,5,50,0,0,0,0,0\n",
    );
    write(
        &home.join(".config/foot/foot.ini"),
        "[main]\nfont=existing:size=10\n",
    );
    write(
        &home.join(".config/qt5ct/qt5ct.conf"),
        "[Fonts]\ngeneral=\"Existing,10,-1,5,50,0,0,0,0,0\"\n",
    );
    write(
        &home.join(".config/VSCodium/User/settings.json"),
        "{\n  \"editor.fontFamily\": \"Existing\"\n}\n",
    );
    write(
        &home.join(".config/raffi/raffi.yaml"),
        "general:\n  font_family: Existing\n  font_size: 12\n",
    );
    write(
        &home.join(".config/veila/config.toml"),
        "[visuals.input]\nfont_family = \"Existing\"\n",
    );

    let report = theming::apply_in_with(&home, &config, true, &system_probe).expect("apply");
    assert!(
        report
            .results
            .iter()
            .all(|item| item.outcome != ApplyOutcome::Failed),
        "{report:?}"
    );

    let kde = read_to_string(&home.join(".config/kdeglobals"));
    assert!(kde.contains("Font=Existing,10,-1,5,50,0,0,0,0,0"), "{kde}");
    assert!(!kde.contains("MenuFont="), "{kde}");
    assert!(!kde.contains("FixedFont="), "{kde}");
    let konsole = read_to_string(&home.join(".local/share/konsole/desktop-settings.profile"));
    assert!(!konsole.contains("Font="), "{konsole}");
    let foot = read_to_string(&home.join(".config/foot/foot.ini"));
    assert!(foot.contains("font=existing:size=10"), "{foot}");
    let qt5 = read_to_string(&home.join(".config/qt5ct/qt5ct.conf"));
    assert!(
        qt5.contains("general=\"Existing,10,-1,5,50,0,0,0,0,0\""),
        "{qt5}"
    );
    let qt6 = read_to_string(&home.join(".config/qt6ct/qt6ct.conf"));
    assert!(!qt6.contains("[Fonts]"), "{qt6}");

    let alacritty = read_to_string(&home.join(".config/alacritty/desktop-settings-ashell.toml"));
    assert!(!alacritty.contains("[font]"), "{alacritty}");
    let kitty = read_to_string(&home.join(".config/kitty/desktop-settings-theme.conf"));
    assert!(!kitty.contains("font_family"), "{kitty}");
    let ghostty = read_to_string(&home.join(".config/ghostty/config"));
    assert!(!ghostty.contains("font-family"), "{ghostty}");
    let wezterm = read_to_string(&home.join(".config/wezterm/wezterm.lua"));
    assert!(!wezterm.contains("font ="), "{wezterm}");
    let galculator = read_to_string(&home.join(".config/galculator/galculator.conf"));
    assert!(!galculator.contains("display_result_font"), "{galculator}");
    let libreoffice =
        read_to_string(&home.join(".config/libreoffice/4/user/registrymodifications.xcu"));
    assert!(!libreoffice.contains("DefaultFont"), "{libreoffice}");
    let vscodium = read_to_string(&home.join(".config/VSCodium/User/settings.json"));
    assert!(
        vscodium.contains("\"editor.fontFamily\": \"Existing\""),
        "{vscodium}"
    );
    assert!(!vscodium.contains("editor.fontSize"), "{vscodium}");
    let user_js = read_to_string(&home.join(".mozilla/firefox/abc.default/user.js"));
    assert!(!user_js.contains("font.name."), "{user_js}");
    let raffi = read_to_string(&home.join(".config/raffi/raffi.yaml"));
    assert!(raffi.contains("font_family: Existing"), "{raffi}");
    let veila = read_to_string(&home.join(".config/veila/config.toml"));
    assert!(veila.contains("font_family = \"Existing\""), "{veila}");
    assert!(!veila.contains("font_weight"), "{veila}");
    let cosmic_dark = home.join(".config/cosmic/com.system76.CosmicTheme.Dark/v2");
    assert!(!cosmic_dark.join("font").exists());
    assert!(!cosmic_dark.join("mono_font").exists());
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
    assert_eq!(seen.len(), 26);
}

const COSMIC_FIELDS: [&str; 41] = [
    "active_hint",
    "accent",
    "accent_button",
    "accent_text",
    "alpha_map",
    "background",
    "button",
    "control_tint",
    "corner_radii",
    "destructive",
    "destructive_button",
    "font",
    "frosted",
    "frosted_applets",
    "frosted_maximized_apps",
    "frosted_panel",
    "frosted_system_interface",
    "frosted_windows",
    "gaps",
    "icon_button",
    "is_dark",
    "is_high_contrast",
    "link_button",
    "list_button",
    "mono_font",
    "name",
    "palette",
    "primary",
    "secondary",
    "shade",
    "spacing",
    "success",
    "success_button",
    "text_button",
    "text_tint",
    "transparent_background",
    "transparent_primary",
    "transparent_secondary",
    "warning",
    "warning_button",
    "window_hint",
];

fn li_decimal(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("hex color")
}

fn backup_count(dir: &Path) -> usize {
    fs::read_dir(dir)
        .expect("read dir")
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-")
        })
        .count()
}

fn assert_well_formed_xml(xml: &str) {
    assert!(!xml.contains('\0'), "NUL in XML");
    let mut stack: Vec<String> = Vec::new();
    let bytes = xml.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        let rest = &xml[index..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            let relative = comment.find("-->").expect("XML comment close");
            let body = &comment[..relative];
            assert!(!body.contains("--"), "invalid XML comment: {body}");
            index += 4 + relative + 3;
            continue;
        }
        if let Some(cdata) = rest.strip_prefix("<![CDATA[") {
            let relative = cdata.find("]]>").expect("CDATA close");
            index += 9 + relative + 3;
            continue;
        }
        if let Some(instruction) = rest.strip_prefix("<?") {
            let relative = instruction
                .find("?>")
                .expect("processing instruction close");
            index += 2 + relative + 2;
            continue;
        }
        if rest.starts_with("<!") {
            let relative = rest.find('>').expect("declaration close");
            index += relative + 1;
            continue;
        }
        if rest.starts_with("</") {
            let relative = rest.find('>').expect("closing tag end");
            let name = rest[2..relative].trim();
            assert_eq!(
                stack.pop().as_deref(),
                Some(name),
                "mismatched XML closing tag {name}"
            );
            index += relative + 1;
            continue;
        }
        let mut quote: Option<char> = None;
        let mut end = None;
        for (offset, ch) in rest[1..].char_indices() {
            match ch {
                '"' | '\'' if quote.is_none() => quote = Some(ch),
                current if quote == Some(current) => quote = None,
                '>' if quote.is_none() => {
                    end = Some(offset + 2);
                    break;
                }
                _ => {}
            }
        }
        let end = end.expect("XML start tag end");
        let inside = &rest[1..end - 1];
        let trimmed = inside.trim_end();
        let self_closing = trimmed.ends_with('/');
        let body = if self_closing {
            trimmed[..trimmed.len() - 1].trim_end()
        } else {
            trimmed
        };
        let name = body.split_whitespace().next().expect("XML tag name");
        if !self_closing {
            stack.push(name.to_string());
        }
        index += end;
    }
    assert!(stack.is_empty(), "unclosed XML elements: {stack:?}");
}

fn dir_names(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Collect every RON string literal starting with `#` (colors) from `text`.
fn quoted_colors(text: &str) -> Vec<String> {
    text.split('"')
        .enumerate()
        .filter(|&(index, piece)| index % 2 == 1 && piece.starts_with('#'))
        .map(|(_, piece)| piece.to_string())
        .collect()
}

fn assert_ron_colors_are_eight_digit_hex(text: &str) {
    for color in quoted_colors(text) {
        let body = color.trim_start_matches('#');
        assert_eq!(
            color.len(),
            9,
            "six-digit or malformed hex in RON: {color}\n{text}"
        );
        assert!(
            body.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "non-hex RON color: {color}"
        );
    }
}

fn assert_balanced_ron(text: &str) {
    let mut depth = 0_i32;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                assert!(depth >= 0, "closing paren without open: {text}");
            }
            _ => {}
        }
    }
    assert_eq!(depth, 0, "unbalanced RON parens: {text}");
}

#[test]
fn cosmic_ron_writer_emits_full_theme_tree_and_mode() {
    let home = case("cosmic-ron");
    let config = config_in(&home, COMPLETE);
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let cosmic = result(&report, ThemingTarget::Cosmic);
    assert_eq!(cosmic.outcome, ApplyOutcome::Written, "{cosmic:?}");

    let dark = home.join(".config/cosmic/com.system76.CosmicTheme.Dark/v2");
    let light = home.join(".config/cosmic/com.system76.CosmicTheme.Light/v2");
    let mut expected = COSMIC_FIELDS.map(str::to_string).to_vec();
    expected.sort();
    for dir in [&dark, &light] {
        assert_eq!(dir_names(dir), expected, "field map for {}", dir.display());
        for field in COSMIC_FIELDS {
            let text = read_to_string(&dir.join(field));
            assert!(!text.trim().is_empty(), "{field} is empty");
            assert_ron_colors_are_eight_digit_hex(&text);
            assert_balanced_ron(&text);
        }
    }
    assert_eq!(read_to_string(&dark.join("is_dark")), "true");
    assert_eq!(read_to_string(&light.join("is_dark")), "false");
    assert_eq!(
        read_to_string(&dark.join("name")),
        "\"desktop-settings-ashell\""
    );
    assert_eq!(
        read_to_string(&dark.join("font")),
        concat!(
            "(\n",
            "    family: \"Inter\",\n",
            "    weight: Bold,\n",
            "    stretch: Normal,\n",
            "    style: Normal,\n",
            ")"
        )
    );
    assert_eq!(
        read_to_string(&dark.join("mono_font")),
        concat!(
            "(\n",
            "    family: \"Monospace\",\n",
            "    weight: Bold,\n",
            "    stretch: Normal,\n",
            "    style: Normal,\n",
            ")"
        )
    );
    assert_eq!(read_to_string(&dark.join("is_high_contrast")), "false");
    assert_eq!(read_to_string(&dark.join("frosted")), "Medium");
    assert_eq!(read_to_string(&dark.join("gaps")), "(0, 8)");
    assert_eq!(read_to_string(&dark.join("active_hint")), "3");
    for key in ["window_hint", "accent_text", "control_tint", "text_tint"] {
        assert_eq!(read_to_string(&dark.join(key)), "None", "{key}");
    }
    assert_eq!(read_to_string(&dark.join("shade")), "\"#090909ff\"");
    assert_eq!(
        read_to_string(&dark.join("background")),
        concat!(
            "(\n",
            "    base: \"#101010ff\",\n",
            "    component: (\n",
            "        base: \"#202020ff\",\n",
            "        hover: \"#292929ff\",\n",
            "        pressed: \"#313131ff\",\n",
            "        selected: \"#aa0000ff\",\n",
            "        selected_text: \"#ffffffff\",\n",
            "        focus: \"#aa0000ff\",\n",
            "        divider: \"#393939ff\",\n",
            "        on: \"#ddddddff\",\n",
            "        disabled: \"#252525ff\",\n",
            "        on_disabled: \"#777777ff\",\n",
            "        border: \"#434343ff\",\n",
            "        disabled_border: \"#292929ff\",\n",
            "    ),\n",
            "    divider: \"#434343ff\",\n",
            "    on: \"#ddddddff\",\n",
            "    small_widget: \"#1c1c1cff\",\n",
            ")"
        )
    );
    let transparent = read_to_string(&dark.join("transparent_background"));
    let transparent_colors = quoted_colors(&transparent);
    assert!(!transparent_colors.is_empty());
    assert!(
        transparent_colors.iter().all(|color| color.ends_with("d9")),
        "{transparent}"
    );
    let background_colors = quoted_colors(&read_to_string(&dark.join("background")));
    assert!(
        background_colors.iter().all(|color| color.ends_with("ff")),
        "{background_colors:?}"
    );
    assert_eq!(
        read_to_string(&dark.join("corner_radii")),
        concat!(
            "(\n",
            "    radius_0: (16.0, 16.0, 16.0, 16.0),\n",
            "    radius_xs: (16.0, 16.0, 16.0, 16.0),\n",
            "    radius_s: (16.0, 16.0, 16.0, 16.0),\n",
            "    radius_m: (16.0, 16.0, 16.0, 16.0),\n",
            "    radius_l: (16.0, 16.0, 16.0, 16.0),\n",
            "    radius_xl: (16.0, 16.0, 16.0, 16.0),\n",
            ")"
        )
    );
    assert_eq!(
        read_to_string(&dark.join("spacing")),
        concat!(
            "(\n",
            "    space_none: 0,\n",
            "    space_xxxs: 4,\n",
            "    space_xxs: 8,\n",
            "    space_xs: 12,\n",
            "    space_s: 16,\n",
            "    space_m: 24,\n",
            "    space_l: 32,\n",
            "    space_xl: 48,\n",
            "    space_xxl: 64,\n",
            "    space_xxxl: 128,\n",
            ")"
        )
    );
    let palette = read_to_string(&dark.join("palette"));
    for expected_line in [
        "    name: \"desktop-settings-ashell\",",
        "    bright_red: \"#ff0000ff\",",
        "    bright_green: \"#00ff00ff\",",
        "    bright_orange: \"#ffff00ff\",",
        "    gray_1: \"#202020ff\",",
        "    gray_2: \"#3c3c3cff\",",
        "    neutral_0: \"#101010ff\",",
        "    neutral_10: \"#ddddddff\",",
        "    accent_blue: \"#460a0aff\",",
        "    accent_orange: \"#ffad00ff\",",
        "    accent_warm_grey: \"#303030ff\",",
        "    ext_indigo: \"#3e88ffff\",",
    ] {
        assert!(
            palette.contains(expected_line),
            "missing {expected_line}\n{palette}"
        );
    }
    let alpha_map = read_to_string(&dark.join("alpha_map"));
    assert!(alpha_map.starts_with("(\n    extremely_low: 0.9,\n"));
    assert!(alpha_map.ends_with("\n)"));
    assert_eq!(
        read_to_string(&home.join(".config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark")),
        "true"
    );
    assert_eq!(
        read_to_string(&home.join(".config/cosmic/com.system76.CosmicTheme.Mode/v1/auto_switch")),
        "false"
    );
    let first = collect_files(&home);
    let second = theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert!(
        second
            .results
            .iter()
            .all(|item| item.outcome != ApplyOutcome::Failed),
        "{second:?}"
    );
    assert_eq!(
        collect_files(&home),
        first,
        "second cosmic apply changed files"
    );
}

#[test]
fn cosmic_light_selection_and_auto_switch_validation() {
    let home = case("cosmic-light");
    let config = config_in(
        &home,
        "[appearance]\nbackground_color = \"#ffffff\"\ntext_color = \"#000000\"\n",
    );
    let mode = home.join(".config/cosmic/com.system76.CosmicTheme.Mode/v1");
    write(&mode.join("auto_switch"), "true\n");
    write(&mode.join("is_dark"), "true\n");
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Cosmic).outcome,
        ApplyOutcome::Written
    );
    assert_eq!(read_to_string(&mode.join("auto_switch")), "true");
    assert_eq!(read_to_string(&mode.join("is_dark")), "false");
    let light = home.join(".config/cosmic/com.system76.CosmicTheme.Light/v2");
    let dark = home.join(".config/cosmic/com.system76.CosmicTheme.Dark/v2");
    assert_eq!(read_to_string(&light.join("is_dark")), "false");
    assert_eq!(read_to_string(&dark.join("is_dark")), "true");
    assert_eq!(
        read_to_string(&light.join("name")),
        "\"desktop-settings-ashell\""
    );
    assert_eq!(read_to_string(&light.join("shade")), "\"#8c8c8cff\"");

    let invalid = case("cosmic-invalid-auto");
    let invalid_config = config_in(&invalid, SIMPLE);
    let invalid_mode = invalid.join(".config/cosmic/com.system76.CosmicTheme.Mode/v1");
    write(&invalid_mode.join("auto_switch"), "not-a-bool\n");
    write(&invalid_mode.join("is_dark"), "false\n");
    theming::apply_in_with(&invalid, &invalid_config, true, &|_| false).expect("apply invalid");
    assert_eq!(read_to_string(&invalid_mode.join("auto_switch")), "false");
    assert_eq!(read_to_string(&invalid_mode.join("is_dark")), "true");
}

#[cfg(unix)]
#[test]
fn cosmic_symlink_escape_is_rejected() {
    use std::os::unix::fs::symlink;

    let root = case("cosmic-symlink");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let outside = root.join("outside");
    fs::create_dir_all(&outside).expect("create outside");
    let config = config_in(&home, SIMPLE);
    symlink(&outside, home.join(".config/cosmic")).expect("symlink cosmic");
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let cosmic = result(&report, ThemingTarget::Cosmic);
    assert_eq!(cosmic.outcome, ApplyOutcome::Failed);
    assert!(
        cosmic
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("symlinked theming path"),
        "{cosmic:?}"
    );
    assert!(
        fs::read_dir(&outside)
            .expect("read outside")
            .flatten()
            .next()
            .is_none(),
        "cosmic files escaped home"
    );
}

#[test]
fn thunderbird_profiles_relative_absolute_escape_and_clobber_protection() {
    let root = case("thunderbird");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let config = config_in(&home, SIMPLE);
    let relative = home.join(".thunderbird/tb-rel");
    let absolute = home.join("tb-absolute");
    let flatpak = home.join(".var/app/org.mozilla.Thunderbird/.thunderbird/flat-tb");
    let flatpak_lower = home.join(".var/app/org.mozilla.thunderbird/.thunderbird/flat-tb-lower");
    let outside_home = root.join("outside-home");
    let outside_relative = home.join("outside-relative");
    for dir in [
        &relative,
        &absolute,
        &flatpak,
        &flatpak_lower,
        &outside_home,
        &outside_relative,
    ] {
        fs::create_dir_all(dir).expect("create profile dir");
    }
    write(
        &relative.join("user.js"),
        "user_pref(\"thunderbird.keep\", 1);\n",
    );
    // Foreign userChrome.css without our marker must stay untouched.
    write(
        &relative.join("chrome/userChrome.css"),
        "/* my custom chrome */\n",
    );
    let absolute_text = absolute.display().to_string();
    let outside_text = outside_home.display().to_string();
    write(
        &home.join(".thunderbird/profiles.ini"),
        &format!(
            "[Profile0]\nName=rel\nPath=tb-rel\nIsRelative=1\n\
            [Profile1]\nName=abs\nPath={absolute_text}\nIsRelative=0\n\
            [Profile2]\nName=escape\nPath=../outside-relative\nIsRelative=1\n\
            [Profile3]\nName=outside\nPath={outside_text}\nIsRelative=0\n"
        ),
    );
    write(
        &home.join(".var/app/org.mozilla.Thunderbird/.thunderbird/profiles.ini"),
        "[Profile0]\nName=flat\nPath=flat-tb\nIsRelative=1\n",
    );
    write(
        &home.join(".var/app/org.mozilla.thunderbird/.thunderbird/profiles.ini"),
        "[Profile0]\nName=flat-lower\nPath=flat-tb-lower\nIsRelative=1\n",
    );

    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(available_names(&status).contains(&"firefox"));
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let firefox = result(&report, ThemingTarget::Firefox);
    assert_eq!(firefox.outcome, ApplyOutcome::Written, "{firefox:?}");
    assert!(
        firefox
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("preserved"),
        "{firefox:?}"
    );
    for profile in [&absolute, &flatpak, &flatpak_lower] {
        let chrome = read_to_string(&profile.join("chrome/userChrome.css"));
        assert!(chrome.contains("/* Written by desktop-settings"));
        assert!(chrome.contains("color-scheme: dark !important"));
        assert!(chrome.contains("--in-content-page-background: #050607 !important"));
        assert!(chrome.contains("--toolbar-bgcolor: #131415 !important"));
        assert!(chrome.contains("--layout-background-0: #050607 !important"));
        assert!(chrome.contains("--layout-background-1: #131415 !important"));
        assert!(chrome.contains("--tree-view-bg: #050607 !important"));
        assert!(chrome.contains("#messengerWindow"));
        let prefs = read_to_string(&profile.join("user.js"));
        assert!(prefs.contains("toolkit.legacyUserProfileCustomizations.stylesheets\", true"));
        assert!(prefs.contains("ui.systemUsesDarkTheme\", 1"));
        assert!(prefs.contains("browser.theme.content-theme\", 0"));
        assert!(prefs.contains("browser.theme.toolbar-theme\", 0"));
    }
    assert_eq!(
        read_to_string(&relative.join("chrome/userChrome.css")),
        "/* my custom chrome */\n"
    );
    let relative_prefs = read_to_string(&relative.join("user.js"));
    assert!(relative_prefs.contains("thunderbird.keep"));
    assert!(relative_prefs.contains("toolkit.legacyUserProfileCustomizations.stylesheets"));
    for escaped in [&outside_home, &outside_relative] {
        assert!(!escaped.join("chrome").exists(), "escaped profile themed");
        assert!(
            !escaped.join("user.js").exists(),
            "escaped profile prefs written"
        );
    }
}

#[test]
fn waterfox_and_other_firefox_family_profiles_are_themed() {
    let root = case("firefox-family");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let config = config_in(&home, SIMPLE);
    let roots = [
        (".waterfox", "waterfox-native"),
        (".config/waterfox", "waterfox-xdg"),
        (
            ".var/app/net.waterfox.waterfox/.waterfox",
            "waterfox-flatpak",
        ),
        (
            ".var/app/net.waterfox.waterfox/.config/waterfox",
            "waterfox-flatpak-xdg",
        ),
        (
            ".var/app/net.waterfox.waterfox/config/waterfox",
            "waterfox-flatpak-config",
        ),
        (".librewolf", "librewolf-native"),
        (
            ".var/app/io.gitlab.librewolf-community/.librewolf",
            "librewolf-flatpak",
        ),
        (".floorp", "floorp-native"),
        (".var/app/one.ablaze.floorp/.floorp", "floorp-flatpak"),
        (".zen", "zen-native"),
        (".var/app/app.zen_browser.zen/.zen", "zen-flatpak"),
    ];
    for (rel, profile) in roots {
        let base = home.join(rel);
        fs::create_dir_all(base.join(profile)).expect("create browser profile");
        write(
            &base.join("profiles.ini"),
            &format!("[Profile0]\nName=default\nPath={profile}\nIsRelative=1\n"),
        );
    }

    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(available_names(&status).contains(&"firefox"));
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let firefox = result(&report, ThemingTarget::Firefox);
    assert_eq!(firefox.outcome, ApplyOutcome::Written, "{firefox:?}");
    assert!(
        firefox
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("11 Firefox-family profile(s)"),
        "{firefox:?}"
    );
    for (rel, profile) in roots {
        let profile = home.join(rel).join(profile);
        let chrome = read_to_string(&profile.join("chrome/userChrome.css"));
        assert!(
            chrome.contains("/* Written by desktop-settings"),
            "{chrome}"
        );
        assert!(chrome.contains("color-scheme: dark !important"), "{chrome}");
        assert!(
            chrome.contains("--toolbar-color: #f0f0f0 !important"),
            "{chrome}"
        );
        assert!(chrome.contains("!important;"), "{chrome}");
        let prefs = read_to_string(&profile.join("user.js"));
        assert!(
            prefs.contains("toolkit.legacyUserProfileCustomizations.stylesheets\", true"),
            "{prefs}"
        );
        assert!(prefs.contains("ui.systemUsesDarkTheme\", 1"), "{prefs}");
        assert!(
            prefs.contains("browser.theme.toolbar-theme\", 0"),
            "{prefs}"
        );
    }
}

#[test]
fn wayle_theme_writer_merges_palette_preserves_config_and_is_idempotent() {
    let home = case("wayle-theme");
    let config = config_in(&home, SIMPLE);
    let path = home.join(".config/wayle/config.toml");
    write(
        &path,
        "# keep wayle comment\n[bar]\nlocation = \"bottom\"\n\n[styling]\ntheme-provider = \"matugen\"\nrounding = \"lg\"\n",
    );
    let report =
        theming::apply_in_with(&home, &config, true, &|path| path == "wayle").expect("apply wayle");
    assert_eq!(
        result(&report, ThemingTarget::Wayle).outcome,
        ApplyOutcome::Written
    );
    let text = read_to_string(&path);
    assert!(text.contains("# keep wayle comment"), "{text}");
    assert!(text.contains("location = \"bottom\""), "{text}");
    assert!(text.contains("theme-provider = \"wayle\""), "{text}");
    assert!(text.contains("rounding = \"lg\""), "{text}");
    for needle in [
        "bg = \"#050607\"",
        "surface = \"#131415\"",
        "elevated = \"#252627\"",
        "fg = \"#f0f0f0\"",
        "fg-muted = \"#868787\"",
        "primary = \"#112233\"",
        "red = \"#445566\"",
        "yellow = \"#334455\"",
        "green = \"#223344\"",
        "blue = \"#091016\"",
    ] {
        assert!(text.contains(needle), "missing {needle}:\n{text}");
    }
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|path| path == "wayle").expect("re-apply wayle");
    assert_eq!(
        collect_files(&home),
        first,
        "second wayle apply changed files"
    );
}

#[test]
fn dms_theme_writer_writes_custom_theme_updates_settings_and_is_idempotent() {
    let home = case("dms-theme");
    let config = config_in(&home, SIMPLE);
    let settings = home.join(".config/DankMaterialShell/settings.json");
    write(
        &settings,
        "{\n  // keep dms comment\n  \"configVersion\": 1,\n  \"currentThemeName\": \"green\",\n  \"keep\": \"yes\",\n}\n",
    );
    let report =
        theming::apply_in_with(&home, &config, true, &|path| path == "dms").expect("apply dms");
    assert_eq!(
        result(&report, ThemingTarget::Dms).outcome,
        ApplyOutcome::Written
    );
    let theme_path = home.join(".config/DankMaterialShell/desktop-settings-ashell.json");
    let theme: serde_json::Value =
        serde_json::from_str(&read_to_string(&theme_path)).expect("parse DMS theme");
    for variant in ["dark", "light"] {
        let colors = &theme[variant];
        assert_eq!(colors["primary"], "#112233", "{colors}");
        assert_eq!(colors["primaryText"], "#ffffff", "{colors}");
        assert_eq!(colors["background"], "#050607", "{colors}");
        assert_eq!(colors["backgroundText"], "#f0f0f0", "{colors}");
        assert_eq!(colors["surface"], "#131415", "{colors}");
        assert_eq!(colors["surfaceText"], "#f0f0f0", "{colors}");
        assert_eq!(colors["outline"], "#4c4c4d", "{colors}");
        assert_eq!(colors["error"], "#445566", "{colors}");
        assert_eq!(colors["warning"], "#334455", "{colors}");
        assert_eq!(colors["info"], "#091016", "{colors}");
        assert_eq!(colors["matugen_type"], "scheme-tonal-spot", "{colors}");
    }
    let settings_text = read_to_string(&settings);
    assert!(
        settings_text.contains("// keep dms comment"),
        "{settings_text}"
    );
    assert!(
        settings_text.contains("\"keep\": \"yes\""),
        "{settings_text}"
    );
    assert!(
        settings_text.contains("\"currentThemeName\": \"custom\""),
        "{settings_text}"
    );
    let expected_path = theme_path.display().to_string();
    assert!(
        settings_text.contains(&format!("\"customThemeFile\": \"{expected_path}\"")),
        "{settings_text}"
    );
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|path| path == "dms").expect("re-apply dms");
    assert_eq!(
        collect_files(&home),
        first,
        "second dms apply changed files"
    );
}

#[test]
fn wezterm_writer_only_creates_when_no_config_exists() {
    let home = case("wezterm-create");
    let config = config_in(&home, SIMPLE);
    fs::create_dir_all(home.join(".config/wezterm")).expect("wezterm dir");
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Wezterm).outcome,
        ApplyOutcome::Written
    );
    let path = home.join(".config/wezterm/wezterm.lua");
    let lua = read_to_string(&path);
    assert!(lua.starts_with("-- Written by desktop-settings (uniform theming)\n"));
    assert!(lua.contains("local wezterm = require 'wezterm'"));
    assert!(lua.contains("background = '#050607'"));
    assert!(lua.contains("foreground = '#f0f0f0'"));
    assert!(lua.contains("ansi = {"));
    assert!(lua.contains("brights = {"));
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(collect_files(&home), first);
    write(
        &config,
        "[appearance]\nbackground_color = \"#000000\"\ntext_color = \"#ffffff\"\n",
    );
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply new palette");
    let lua = read_to_string(&path);
    assert_eq!(lua.matches("-- Written by desktop-settings").count(), 1);
    assert!(lua.contains("background = '#000000'"));

    let foreign = case("wezterm-foreign");
    let foreign_config = config_in(&foreign, SIMPLE);
    let foreign_path = foreign.join(".config/wezterm/wezterm.lua");
    write(&foreign_path, "return {}\n");
    let report =
        theming::apply_in_with(&foreign, &foreign_config, true, &|_| false).expect("apply");
    let wezterm = result(&report, ThemingTarget::Wezterm);
    assert_eq!(wezterm.outcome, ApplyOutcome::Skipped);
    assert!(wezterm.detail.as_deref().unwrap_or("").contains("existing"));
    assert_eq!(read_to_string(&foreign_path), "return {}\n");

    let root_home = case("wezterm-root-file");
    let root_config = config_in(&root_home, SIMPLE);
    write(
        &root_home.join(".wezterm.lua"),
        "return { color_scheme = 'mine' }\n",
    );
    let status = theming::status_in_with(&root_home, &root_config, &|_| false);
    assert!(available_names(&status).contains(&"wezterm"));
    let report = theming::apply_in_with(&root_home, &root_config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Wezterm).outcome,
        ApplyOutcome::Skipped
    );
    assert_eq!(
        read_to_string(&root_home.join(".wezterm.lua")),
        "return { color_scheme = 'mine' }\n"
    );
    assert!(!root_home.join(".config/wezterm/wezterm.lua").exists());
}

#[test]
fn gtk_settings_prefer_dark_follows_snapshot() {
    let home = case("gtk-prefer-dark");
    let config = config_in(&home, SIMPLE);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("dark apply");
    // GTK3 keeps the dark key (valid there); GTK4 = the key must NOT ship
    // (libadwaita rejects it — the dark channel = the color-scheme GSetting,
    // applied by the run; see the theming::color_scheme report note).
    let gtk3_ini = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(
        gtk3_ini.contains("gtk-application-prefer-dark-theme=true"),
        "{gtk3_ini}"
    );
    let gtk4_ini = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(
        !gtk4_ini.contains("gtk-application-prefer-dark-theme"),
        "{gtk4_ini}"
    );
    write(
        &config,
        "[appearance]\nbackground_color = \"#ffffff\"\ntext_color = \"#000000\"\n",
    );
    theming::apply_in_with(&home, &config, true, &|_| false).expect("light apply");
    let gtk3_ini = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(
        gtk3_ini.contains("gtk-application-prefer-dark-theme=false"),
        "{gtk3_ini}"
    );
    let gtk4_ini = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(
        !gtk4_ini.contains("gtk-application-prefer-dark-theme"),
        "{gtk4_ini}"
    );
}

#[test]
fn electron_flags_cover_logseq_flatpak() {
    let home = case("electron-logseq");
    let config = config_in(&home, SIMPLE);
    let logseq_dir = home.join(".var/app/com.logseq.Logseq");
    let logseq_flags = logseq_dir.join("config/electron-flags.conf");
    write(&logseq_flags, "--disable-features=Foo\n");
    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(available_names(&status).contains(&"electron"));
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Electron).outcome,
        ApplyOutcome::Written
    );
    let flags = read_to_string(&logseq_flags);
    assert!(flags.contains("--disable-features=Foo"));
    assert!(flags.contains("# Written by desktop-settings (uniform theming)"));
    assert_eq!(flags.matches("--gtk-version=4").count(), 1);
    let logseq_config = read_to_string(&home.join(".logseq/config/config.edn"));
    assert!(
        logseq_config.contains(":custom-css-url \"/* Written by desktop-settings"),
        "{logseq_config}"
    );
    assert!(
        logseq_config.contains("--ls-primary-background-color: #050607 !important;"),
        "{logseq_config}"
    );
    assert!(logseq_config.contains("--primary: "), "{logseq_config}");
    assert!(
        logseq_config.contains("--ls-font-family:"),
        "{logseq_config}"
    );
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(collect_files(&home), first);

    let already = case("electron-logseq-present");
    let already_config = config_in(&already, SIMPLE);
    let already_flags = already.join(".var/app/com.logseq.Logseq/config/electron-flags.conf");
    write(&already_flags, "--gtk-version=4\n");
    let report =
        theming::apply_in_with(&already, &already_config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Electron).outcome,
        ApplyOutcome::Written
    );
    assert_eq!(read_to_string(&already_flags), "--gtk-version=4\n");
    assert!(already.join(".logseq/config/config.edn").is_file());
}

#[test]
fn logseq_config_merge_preserves_foreign_edn_and_custom_css() {
    let home = case("logseq-edn");
    let config = config_in(&home, SIMPLE);
    fs::create_dir_all(home.join(".var/app/com.logseq.Logseq")).expect("flatpak dir");
    let path = home.join(".logseq/config/config.edn");
    write(
        &path,
        "{:meta/version 1\n ;; keep this comment\n :preferred-format :org\n :shortcuts {:ui/toggle-theme \"t z\"}}\n",
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let electron = result(&report, ThemingTarget::Electron);
    assert_eq!(electron.outcome, ApplyOutcome::Written, "{electron:?}");
    let merged = read_to_string(&path);
    assert!(merged.contains(";; keep this comment"), "{merged}");
    assert!(merged.contains(":preferred-format :org"), "{merged}");
    assert!(
        merged.contains(":shortcuts {:ui/toggle-theme \"t z\"}"),
        "{merged}"
    );
    assert_eq!(merged.matches(":custom-css-url").count(), 1, "{merged}");
    assert!(
        merged.contains("/* Written by desktop-settings"),
        "{merged}"
    );
    assert!(
        merged.contains("--ls-primary-background-color: #050607"),
        "{merged}"
    );
    assert!(merged.ends_with("}\n"), "{merged}");

    // Changing the palette replaces only our own value, keeping exactly one key.
    let changed = config_in(&home, &SIMPLE.replace("#112233", "#445566"));
    theming::apply_in_with(&home, &changed, true, &|_| false).expect("re-apply changed");
    let updated = read_to_string(&path);
    assert_eq!(updated.matches(":custom-css-url").count(), 1, "{updated}");
    assert!(updated.contains(";; desktop-settings-theme"), "{updated}");
    assert!(updated.contains(";; keep this comment"), "{updated}");
    assert!(updated.contains("#445566"), "{updated}");

    // A foreign custom CSS value is never replaced.
    let foreign = "{:custom-css-url \".user-css { color: red; }\"\n :meta/version 1}\n";
    write(&path, foreign);
    let report = theming::apply_in_with(&home, &changed, true, &|_| false).expect("apply foreign");
    let electron = result(&report, ThemingTarget::Electron);
    assert_eq!(electron.outcome, ApplyOutcome::Skipped, "{electron:?}");
    assert_eq!(read_to_string(&path), foreign);

    // A non-map config file is preserved untouched.
    let non_map = "[1 2 3]\n";
    write(&path, non_map);
    theming::apply_in_with(&home, &changed, true, &|_| false).expect("apply non-map");
    assert_eq!(read_to_string(&path), non_map);
}

#[test]
fn konsole_colorscheme_profile_and_konsolerc_merge() {
    let home = case("konsole");
    let config = config_in(&home, SIMPLE);
    fs::create_dir_all(home.join(".local/share/konsole")).expect("konsole dir");
    let konsolerc = home.join(".config/konsolerc");
    write(
        &konsolerc,
        "[Desktop Entry]\nOther=keep\nDefaultProfile=other.profile\n[General]\nFoo=Bar\n",
    );
    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(available_names(&status).contains(&"kde"));
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let kde = result(&report, ThemingTarget::Kde);
    assert_eq!(kde.outcome, ApplyOutcome::Written, "{kde:?}");
    assert!(
        kde.detail.as_deref().unwrap_or("").contains("konsole"),
        "{kde:?}"
    );
    let scheme = read_to_string(&home.join(".local/share/konsole/desktop-settings.colorscheme"));
    assert!(scheme.starts_with("# Written by desktop-settings (uniform theming)\n"));
    assert!(scheme.contains("[Background]\nColor=5,6,7"));
    assert!(scheme.contains("[Foreground]\nColor=240,240,240"));
    for index in 0..8 {
        assert!(
            scheme.contains(&format!("[Color{index}]\nColor=")),
            "missing Color{index}\n{scheme}"
        );
        assert!(
            scheme.contains(&format!("[Color{index}Intense]\nColor=")),
            "missing Color{index}Intense\n{scheme}"
        );
    }
    let profile = read_to_string(&home.join(".local/share/konsole/desktop-settings.profile"));
    assert!(profile.starts_with("# Written by desktop-settings (uniform theming)\n"));
    assert!(profile.contains("[General]"));
    assert!(profile.contains("Name=desktop-settings-ashell"));
    assert!(profile.contains("[Appearance]"));
    assert!(profile.contains("ColorScheme=desktop-settings"));
    let rc = read_to_string(&konsolerc);
    assert!(rc.contains("Other=keep"));
    assert!(rc.contains("Foo=Bar"));
    assert_eq!(rc.matches("DefaultProfile=").count(), 1);
    assert!(rc.contains("DefaultProfile=desktop-settings.profile"));
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(collect_files(&home), first);

    let foreign = case("konsole-foreign-profile");
    let foreign_config = config_in(&foreign, SIMPLE);
    fs::create_dir_all(foreign.join(".local/share/konsole")).expect("konsole dir");
    let foreign_profile = foreign.join(".local/share/konsole/desktop-settings.profile");
    write(&foreign_profile, "[General]\nName=mine\n");
    let foreign_rc = foreign.join(".config/konsolerc");
    write(
        &foreign_rc,
        "[Desktop Entry]\nDefaultProfile=other.profile\n",
    );
    let report =
        theming::apply_in_with(&foreign, &foreign_config, true, &|_| false).expect("apply");
    let kde = result(&report, ThemingTarget::Kde);
    assert!(
        kde.detail.as_deref().unwrap_or("").contains("Konsole"),
        "{kde:?}"
    );
    assert_eq!(read_to_string(&foreign_profile), "[General]\nName=mine\n");
    assert_eq!(
        read_to_string(&foreign_rc),
        "[Desktop Entry]\nDefaultProfile=other.profile\n"
    );
}

#[test]
fn obs_theme_variant_and_user_ini_merge() {
    let home = case("obs");
    let config = config_in(&home, SIMPLE);
    let user_ini = home.join(".config/obs-studio/user.ini");
    write(
        &user_ini,
        "[General]\nFirstRun=true\n; keep comment\n[Appearance]\nTheme=Yami\nAutoReload=true\n",
    );
    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(available_names(&status).contains(&"qt6"));
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let qt6 = result(&report, ThemingTarget::Qt6);
    assert_eq!(qt6.outcome, ApplyOutcome::Written, "{qt6:?}");
    assert!(
        qt6.detail.as_deref().unwrap_or("").contains("OBS"),
        "{qt6:?}"
    );
    assert!(
        home.join(".config/qt6ct/qt6ct.conf").is_file(),
        "Qt6 target must generate qt6ct defaults alongside OBS"
    );
    let ovt = read_to_string(&home.join(".config/obs-studio/themes/desktop-settings.ovt"));
    assert!(ovt.starts_with("/* Written by desktop-settings (uniform theming) */"));
    assert!(ovt.contains("@OBSThemeMeta"));
    assert!(ovt.contains("id: 'com.desktop-settings.ashell'"));
    assert!(ovt.contains("extends: 'com.obsproject.Yami'"));
    assert!(ovt.contains("dark: 'true'"));
    assert!(ovt.contains("--bg_window: #050607;"));
    assert!(ovt.contains("--primary: #112233;"));
    assert!(ovt.contains("--text: #f0f0f0;"));
    let ini = read_to_string(&user_ini);
    assert!(ini.contains("FirstRun=true"));
    assert!(ini.contains("; keep comment"));
    assert!(ini.contains("AutoReload=true"));
    assert_eq!(ini.matches("Theme=").count(), 1);
    assert!(ini.contains("Theme=com.desktop-settings.ashell"));
    let first = collect_files(&home);
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(collect_files(&home), first);

    let foreign = case("obs-foreign-theme");
    let foreign_config = config_in(&foreign, SIMPLE);
    let foreign_ovt = foreign.join(".config/obs-studio/themes/desktop-settings.ovt");
    write(&foreign_ovt, "/* my own variant */\n");
    let foreign_ini = foreign.join(".config/obs-studio/user.ini");
    write(&foreign_ini, "[Appearance]\nTheme=Yami\n");
    let report =
        theming::apply_in_with(&foreign, &foreign_config, true, &|_| false).expect("apply");
    let qt6 = result(&report, ThemingTarget::Qt6);
    assert_eq!(qt6.outcome, ApplyOutcome::Written, "{qt6:?}");
    assert!(
        qt6.detail.as_deref().unwrap_or("").contains("preserved"),
        "{qt6:?}"
    );
    assert_eq!(read_to_string(&foreign_ovt), "/* my own variant */\n");
    assert_eq!(read_to_string(&foreign_ini), "[Appearance]\nTheme=Yami\n");
    assert!(
        foreign.join(".config/qt6ct/qt6ct.conf").is_file(),
        "Qt6 target must still generate qt6ct defaults when OBS theme is foreign"
    );
}

#[test]
fn libreoffice_missing_profile_is_skipped() {
    let home = case("libreoffice-missing");
    let config = config_in(&home, SIMPLE);
    let status = theming::status_in_with(&home, &config, &|_| false);
    let row = status
        .targets
        .iter()
        .find(|target| target.target == ThemingTarget::Libreoffice)
        .expect("LibreOffice status row");
    assert!(!row.available);
    assert!(
        row.detail
            .as_deref()
            .unwrap_or("")
            .contains("no LibreOffice profile"),
        "{row:?}"
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(libreoffice.outcome, ApplyOutcome::Skipped);
    assert!(
        libreoffice
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("no LibreOffice profile"),
        "{libreoffice:?}"
    );
    assert!(!home.join(".config/libreoffice").exists());
    assert!(
        !home
            .join(".var/app/org.libreoffice.LibreOffice/.config/libreoffice")
            .exists()
    );
}

#[test]
fn libreoffice_creates_minimal_xcu_and_reports_target() {
    let home = case("libreoffice-create");
    let config = config_in(&home, SIMPLE);
    let user_dir = home.join(".config/libreoffice/4/user");
    fs::create_dir_all(&user_dir).expect("create LibreOffice profile");
    let status = theming::status_in_with(&home, &config, &|_| false);
    let row = status
        .targets
        .iter()
        .find(|target| target.target == ThemingTarget::Libreoffice)
        .expect("LibreOffice status row");
    assert!(row.available);
    assert!(
        row.detail
            .as_deref()
            .unwrap_or("")
            .contains("registrymodifications.xcu"),
        "{row:?}"
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(
        libreoffice.outcome,
        ApplyOutcome::Written,
        "{libreoffice:?}"
    );
    let detail = libreoffice.detail.as_deref().unwrap_or("");
    assert!(detail.contains("LibreOffice"), "{detail}");
    assert!(detail.contains("desktop-settings-ashell"), "{detail}");
    let xcu = user_dir.join("registrymodifications.xcu");
    let content = read_to_string(&xcu);
    assert!(content.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(content.contains("xmlns:oor=\"http://openoffice.org/2001/registry\""));
    assert!(content.contains("xmlns:xs=\"http://www.w3.org/2001/XMLSchema\""));
    assert!(content.contains("xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\""));
    assert!(content.contains("<!-- desktop-settings-theme begin -->"));
    assert!(content.contains("<!-- desktop-settings-theme end -->"));
    assert!(content.contains(
        "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme\"><prop oor:name=\"CurrentColorScheme\" oor:op=\"fuse\"><value>desktop-settings-ashell</value></prop></item>"
    ));
    assert!(content.contains(
        "<item oor:path=\"/org.openoffice.Office.Common/Appearance\"><prop oor:name=\"LibreOfficeTheme\" oor:op=\"fuse\"><value>1</value></prop></item>"
    ));
    assert!(content.contains(
        "<item oor:path=\"/org.openoffice.Office.Common/Appearance\"><prop oor:name=\"ApplicationAppearance\" oor:op=\"fuse\"><value>2</value></prop></item>"
    ));
    assert!(content.contains(
        "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme/ColorSchemes\"><node oor:name=\"desktop-settings-ashell\" oor:op=\"replace\">"
    ));
    assert!(content.contains(&format!(
        "<node oor:name=\"AppBackground\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>{}</value></prop></node>",
        li_decimal("#050607")
    )));
    assert!(content.contains(&format!(
        "<node oor:name=\"DocColor\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>{}</value></prop></node>",
        li_decimal("#131415")
    )));
    assert!(content.contains(&format!(
        "<node oor:name=\"FontColor\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>{}</value></prop></node>",
        li_decimal("#f0f0f0")
    )));
    assert_well_formed_xml(&content);
    let second = theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(
        result(&second, ThemingTarget::Libreoffice).outcome,
        ApplyOutcome::Written
    );
    assert_eq!(read_to_string(&xcu), content, "second apply changed XCU");
}

#[test]
fn libreoffice_merges_into_existing_xcu_and_is_idempotent() {
    let home = case("libreoffice-merge");
    let config = config_in(&home, SIMPLE);
    let user_dir = home.join(".config/libreoffice/4/user");
    fs::create_dir_all(&user_dir).expect("create LibreOffice profile");
    let xcu = user_dir.join("registrymodifications.xcu");
    let original = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\" ",
        "xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" ",
        "xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n",
        "<!-- keep this user comment -->\n",
        "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme\">",
        "<prop oor:name=\"CurrentColorScheme\" oor:op=\"fuse\"><value>mine</value></prop>",
        "</item>\n",
        "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme/ColorSchemes\">",
        "<node oor:name=\"my-user-scheme\" oor:op=\"replace\">",
        "<node oor:name=\"DocColor\"><prop oor:name=\"Color\" oor:op=\"fuse\">",
        "<value>123</value></prop></node></node></item>\n",
        "<item oor:path=\"/org.openoffice.Office.Common/Misc\">",
        "<prop oor:name=\"SymbolStyle\" oor:op=\"fuse\"><value>keep</value></prop>",
        "</item>\n",
        "</oor:items>\n"
    );
    write(&xcu, original);
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(
        libreoffice.outcome,
        ApplyOutcome::Written,
        "{libreoffice:?}"
    );
    let merged = read_to_string(&xcu);
    assert!(merged.contains("<!-- keep this user comment -->"));
    assert!(merged.contains("<value>mine</value>"));
    assert!(merged.contains("my-user-scheme"));
    assert!(merged.contains("<value>123</value>"));
    assert!(merged.contains("<value>keep</value>"));
    assert!(merged.contains("<value>desktop-settings-ashell</value>"));
    assert_eq!(merged.matches("desktop-settings-theme begin").count(), 1);
    assert_eq!(merged.matches("desktop-settings-theme end").count(), 1);
    assert_eq!(
        merged
            .matches(r#"<node oor:name="desktop-settings-ashell" oor:op="replace">"#)
            .count(),
        1
    );
    assert_well_formed_xml(&merged);
    let backups = backup_count(&user_dir);
    assert_eq!(backups, 1, "first change must create one backup");
    let backup = user_dir
        .read_dir()
        .expect("read user dir")
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(".desktop-settings-backup-")
        })
        .expect("backup file");
    assert_eq!(read_to_string(&backup.path()), original);

    let second = theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(
        result(&second, ThemingTarget::Libreoffice).outcome,
        ApplyOutcome::Written
    );
    assert_eq!(read_to_string(&xcu), merged, "second apply changed XCU");
    assert_eq!(backup_count(&user_dir), 1, "idempotent apply made backup");

    let changed = SIMPLE.replace("#112233", "#445566");
    write(&config, &changed);
    let third = theming::apply_in_with(&home, &config, true, &|_| false).expect("changed apply");
    assert_eq!(
        result(&third, ThemingTarget::Libreoffice).outcome,
        ApplyOutcome::Written
    );
    let updated = read_to_string(&xcu);
    assert!(updated.contains(&format!("<value>{}</value>", li_decimal("#445566"))));
    assert!(updated.contains("my-user-scheme"));
    assert!(updated.contains("<!-- keep this user comment -->"));
    assert_well_formed_xml(&updated);
    assert_eq!(backup_count(&user_dir), 2, "changed apply rotated backup");
}

#[test]
fn libreoffice_colors_are_normalized_and_xml_escaped() {
    assert_eq!(
        theming::escape_xml_for_test("a&b<c>\"'"),
        "a&amp;b&lt;c&gt;&quot;&apos;"
    );
    let home = case("libreoffice-escaped");
    fs::create_dir_all(home.join(".config/libreoffice/4/user")).expect("create profile");
    let mut snapshot = theming::snapshot_from_str(SIMPLE).expect("snapshot");
    snapshot.name = "ashell&<x>".to_string();
    snapshot.colors.background = "#AABBCC".to_string();
    snapshot.colors.primary = "#112233DD".to_string();
    let report = theming::apply_snapshot_with(&home, &snapshot, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(
        libreoffice.outcome,
        ApplyOutcome::Written,
        "{libreoffice:?}"
    );
    let xcu = read_to_string(&home.join(".config/libreoffice/4/user/registrymodifications.xcu"));
    assert!(xcu.contains("desktop-settings-ashell&amp;&lt;x&gt;"));
    assert!(!xcu.contains("desktop-settings-ashell&<x>"));
    assert!(xcu.contains(&format!(
        "<node oor:name=\"AppBackground\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>{}</value></prop></node>",
        li_decimal("#aabbcc")
    )));
    assert!(xcu.contains(&format!(
        "<node oor:name=\"AccentColor\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>{}</value></prop></node>",
        li_decimal("#112233")
    )));
    assert!(!xcu.contains("#aabbcc"));
    assert!(!xcu.contains("#112233dd"));
    assert_well_formed_xml(&xcu);
}

#[test]
fn libreoffice_flatpak_profile_path_is_supported() {
    let home = case("libreoffice-flatpak");
    let config = config_in(&home, SIMPLE);
    let flatpak_user = home.join(".var/app/org.libreoffice.LibreOffice/config/libreoffice/4/user");
    fs::create_dir_all(&flatpak_user).expect("create Flatpak profile");
    let status = theming::status_in_with(&home, &config, &|_| false);
    let row = status
        .targets
        .iter()
        .find(|target| target.target == ThemingTarget::Libreoffice)
        .expect("LibreOffice status row");
    assert!(row.available);
    assert!(
        row.detail
            .as_deref()
            .unwrap_or("")
            .contains(".var/app/org.libreoffice.LibreOffice"),
        "{row:?}"
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(
        libreoffice.outcome,
        ApplyOutcome::Written,
        "{libreoffice:?}"
    );
    assert!(
        libreoffice
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("Flatpak")
    );
    let flatpak_xcu = read_to_string(&flatpak_user.join("registrymodifications.xcu"));
    assert_well_formed_xml(&flatpak_xcu);
    assert!(flatpak_xcu.contains("<value>desktop-settings-ashell</value>"));
    assert!(!home.join(".config/libreoffice").exists());

    let native_user = home.join(".config/libreoffice/4/user");
    fs::create_dir_all(&native_user).expect("create native profile");
    let both = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply both");
    let both_result = result(&both, ThemingTarget::Libreoffice);
    assert_eq!(
        both_result.outcome,
        ApplyOutcome::Written,
        "{both_result:?}"
    );
    assert!(both_result.detail.as_deref().unwrap_or("").contains("2"));
    assert_well_formed_xml(&read_to_string(
        &native_user.join("registrymodifications.xcu"),
    ));
    assert_well_formed_xml(&read_to_string(
        &flatpak_user.join("registrymodifications.xcu"),
    ));
}

#[cfg(unix)]
#[test]
fn libreoffice_symlink_escape_is_rejected() {
    use std::os::unix::fs::symlink;

    let root = case("libreoffice-symlink");
    let home = root.join("home");
    let outside = root.join("outside/libreoffice/4/user");
    fs::create_dir_all(&home).expect("create home");
    fs::create_dir_all(&outside).expect("create outside profile");
    let config = config_in(&home, SIMPLE);
    symlink(
        root.join("outside/libreoffice"),
        home.join(".config/libreoffice"),
    )
    .expect("symlink LibreOffice profile");
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(libreoffice.outcome, ApplyOutcome::Failed, "{libreoffice:?}");
    assert!(
        libreoffice
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("symlinked theming path"),
        "{libreoffice:?}"
    );
    assert!(!outside.join("registrymodifications.xcu").exists());
}

#[test]
fn libreoffice_malformed_registry_fails_without_writing() {
    for (name, content) in [
        (
            "libreoffice-missing-close",
            "<?xml version=\"1.0\"?>\n<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\">\n<item/>\n",
        ),
        (
            "libreoffice-unterminated-marker",
            "<?xml version=\"1.0\"?>\n<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\">\n<!-- desktop-settings-theme begin -->\n</oor:items>\n",
        ),
    ] {
        let home = case(name);
        let config = config_in(&home, SIMPLE);
        let user_dir = home.join(".config/libreoffice/4/user");
        fs::create_dir_all(&user_dir).expect("create profile");
        let xcu = user_dir.join("registrymodifications.xcu");
        write(&xcu, content);
        let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
        let libreoffice = result(&report, ThemingTarget::Libreoffice);
        assert_eq!(libreoffice.outcome, ApplyOutcome::Failed, "{libreoffice:?}");
        assert_eq!(read_to_string(&xcu), content);
        assert_eq!(backup_count(&user_dir), 0);
    }
}

#[test]
fn apply_boundary_rejects_malicious_snapshots_and_normalizes_values() {
    let base = theming::snapshot_from_str(SIMPLE).expect("snapshot");
    let home = case("malicious-snapshot");
    type Mutation = fn(&mut ThemeSnapshot);
    let mutations: Vec<(Mutation, &str)> = vec![
        (
            |snapshot| snapshot.colors.background = "red".to_string(),
            "colors.background",
        ),
        (
            |snapshot| snapshot.colors.primary = "#112233\n".to_string(),
            "colors.primary",
        ),
        (
            |snapshot| snapshot.workspace_colors = vec!["#zzzzzz".to_string()],
            "workspace_colors[0]",
        ),
        (
            |snapshot| snapshot.fonts.ui = "Bad'Font".to_string(),
            "fonts.ui",
        ),
        (
            |snapshot| snapshot.fonts.ui = "Bad\"Font".to_string(),
            "fonts.ui",
        ),
        (
            |snapshot| snapshot.fonts.mono = "Bad=Font".to_string(),
            "fonts.mono",
        ),
        (|snapshot| snapshot.fonts.weight = 0, "fonts.weight"),
        (|snapshot| snapshot.fonts.scale = f64::NAN, "fonts.scale"),
        (
            |snapshot| snapshot.corner_radius = Some(9999),
            "corner_radius",
        ),
        (
            |snapshot| snapshot.icon_theme = Some("Icon\nTheme".to_string()),
            "icon_theme",
        ),
        (
            |snapshot| {
                snapshot.cursor = Some(theming::CursorTheme {
                    name: "Cursor'Name".to_string(),
                    size: 24,
                });
            },
            "cursor",
        ),
        (
            |snapshot| {
                snapshot.cursor = Some(theming::CursorTheme {
                    name: "Cursor".to_string(),
                    size: 0,
                });
            },
            "cursor",
        ),
    ];
    for (mutate, needle) in mutations {
        let mut snapshot = base.clone();
        mutate(&mut snapshot);
        let error = theming::apply_snapshot_with(&home, &snapshot, true, &|_| false)
            .expect_err("malicious snapshot must be rejected");
        assert!(error.to_string().contains(needle), "{needle}: {error}");
    }
    assert!(
        !home.join(".config/gtk-3.0/settings.ini").exists(),
        "rejected snapshot wrote target files"
    );

    fs::create_dir_all(home.join(".config/wezterm")).expect("create wezterm dir");
    let mut normal = base;
    normal.colors.background = "#AABBCC".to_string();
    normal.colors.primary = "#112233DD".to_string();
    normal.workspace_colors = vec!["#AABBCC".to_string()];
    let normalized = theming::normalize_snapshot(&normal).expect("normalize");
    assert_eq!(normalized.colors.background, "#aabbcc");
    assert_eq!(normalized.colors.primary, "#112233dd");
    assert_eq!(normalized.workspace_colors, vec!["#aabbcc"]);
    let report =
        theming::apply_snapshot_with(&home, &normal, true, &|_| false).expect("apply normalized");
    assert!(
        report
            .results
            .iter()
            .all(|result| result.outcome != ApplyOutcome::Failed),
        "{report:?}"
    );
    let css = read_to_string(&home.join(".config/gtk-3.0/gtk.css"));
    assert!(css.contains("window_bg_color #aabbcc;"), "{css}");
    let lua = read_to_string(&home.join(".config/wezterm/wezterm.lua"));
    assert!(lua.contains("background = '#aabbcc'"), "{lua}");
}

#[test]
fn target_escaping_helpers_escape_quotes_backslashes_and_controls() {
    assert_eq!(
        theming::escape_lua_string_for_test("a'b\\c\nd\u{1}"),
        "a\\'b\\\\c\\nd\\001"
    );
    assert_eq!(
        theming::escape_ron_string_for_test("a\"b\\c\nd\u{1}"),
        "a\\\"b\\\\c\\nd\\u{1}"
    );
}

#[test]
fn merge_user_prefs_preserves_comments_and_inline_suffixes() {
    let home = case("user-prefs-comments");
    let config = config_in(&home, SIMPLE);
    let profile = home.join(".mozilla/firefox/abc.default");
    write(
        &home.join(".mozilla/firefox/profiles.ini"),
        "[Profile0]\nPath=abc.default\nIsRelative=1\n",
    );
    write(
        &profile.join("user.js"),
        concat!(
            "// user_pref(\"ui.systemUsesDarkTheme\", 0);\n",
            "/* block comment\n",
            "user_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", false);\n",
            "*/\n",
            "user_pref(\"keep.me\", 1);\n",
            "user_pref(\"browser.theme.content-theme\", 9); // keep suffix\n",
        ),
    );
    theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let merged = read_to_string(&profile.join("user.js"));
    assert!(merged.contains("// user_pref(\"ui.systemUsesDarkTheme\", 0);"));
    assert!(merged.contains("/* block comment"));
    assert!(
        merged
            .contains("user_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", false);")
    );
    assert!(merged.contains("user_pref(\"keep.me\", 1);"));
    assert!(merged.contains("user_pref(\"browser.theme.content-theme\", 0); // keep suffix"));
    assert_eq!(
        merged
            .lines()
            .filter(|line| line.starts_with("user_pref(\"ui.systemUsesDarkTheme\""))
            .count(),
        1
    );
}

#[test]
fn gtk_theme_probe_controls_adw_choice_for_present_and_absent() {
    for (name, present) in [("gtk-adw-present", true), ("gtk-adw-absent", false)] {
        let home = case(name);
        let config = config_in(
            &home,
            "[appearance]\nbackground_color = \"#ffffff\"\ntext_color = \"#000000\"\n",
        );
        let probe = move |path: &str| present && path == "/usr/share/themes/adw-gtk3-dark/gtk-3.0";
        let report = theming::apply_in_with(&home, &config, true, &probe).expect("apply");
        assert_eq!(
            result(&report, ThemingTarget::Gtk3).outcome,
            ApplyOutcome::Written
        );
        let gtk3 = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
        let expected = if present { "adw-gtk3-dark" } else { "Adwaita" };
        assert!(
            gtk3.contains(&format!("gtk-theme-name={expected}")),
            "{gtk3}"
        );
        assert!(
            gtk3.contains("gtk-application-prefer-dark-theme=false"),
            "{gtk3}"
        );
        let gtk4 = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
        assert!(gtk4.contains("gtk-theme-name=Adwaita"), "{gtk4}");
        assert!(
            !gtk4.contains("gtk-application-prefer-dark-theme"),
            "{gtk4}"
        );
    }
}

#[test]
fn xdg_roots_outside_home_config_drive_status_apply_and_wezterm() {
    let root = case("xdg-outside-home");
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
        "libreoffice/4/user",
        "obs-studio",
    ] {
        fs::create_dir_all(config_home.join(dir)).expect("create custom config dir");
    }
    for dir in ["color-schemes", "konsole"] {
        fs::create_dir_all(data_home.join(dir)).expect("create custom data dir");
    }
    let config = config_home.join("ashell/config.toml");
    write(&config, SIMPLE);
    write(
        &config_home.join("VSCodium/User/settings.json"),
        "{\n  // custom config root\n  \"files.autoSave\": \"afterDelay\",\n}\n",
    );
    write(
        &config_home.join("galculator/galculator.conf"),
        "[general]\nmode=0\n",
    );
    write(&config_home.join("electron-flags.conf"), "--disable-gpu\n");
    write(
        &config_home.join("gtk-4.0/settings.ini"),
        "[Settings]\ngtk-decoration-layout=:maximize,close\n",
    );

    let roots = theming::ThemeRoots::resolve(&home, Some(&config_home), Some(&data_home), None)
        .expect("resolve XDG roots");
    assert_eq!(roots.config_home, config_home);
    assert_eq!(roots.data_home, data_home);

    let status = theming::status_in_with_roots(&roots, &config, &system_probe);
    assert!(status.available);
    assert!(!status.show_minimize);
    let names = available_names(&status);
    assert!(names.contains(&"wezterm"), "{names:?}");
    assert!(names.contains(&"gtk3"));
    assert!(names.contains(&"qt5"));
    assert!(names.contains(&"kde"));
    assert!(names.contains(&"libreoffice"));
    assert!(!home.join(".config/wezterm").exists());

    let report = theming::apply_in_with_roots(&roots, &config, true, &system_probe).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Wezterm).outcome,
        ApplyOutcome::Written
    );
    let wezterm = read_to_string(&config_home.join("wezterm/wezterm.lua"));
    assert!(wezterm.contains("background = '#050607'"), "{wezterm}");
    assert!(!home.join(".config/wezterm/wezterm.lua").exists());
    assert!(
        !home.join(".config").exists(),
        "home/.config must stay untouched"
    );

    for rel in [
        "gtk-3.0/settings.ini",
        "gtk-4.0/settings.ini",
        "qt5ct/qt5ct.conf",
        "VSCodium/User/settings.json",
        "alacritty/alacritty.toml",
        "kitty/kitty.conf",
        "ghostty/config",
        "foot/foot.ini",
        "cava/config",
        "galculator/galculator.conf",
        "electron-flags.conf",
        "kdeglobals",
        "konsolerc",
        "environment.d/95-desktop-settings-theme.conf",
        "cosmic/com.system76.CosmicTheme.Mode/v1/is_dark",
        "libreoffice/4/user/registrymodifications.xcu",
        "obs-studio/themes/desktop-settings.ovt",
    ] {
        assert!(
            config_home.join(rel).is_file(),
            "missing custom config file {rel}"
        );
    }
    for rel in [
        "color-schemes/desktop-settings-ashell.colors",
        "konsole/desktop-settings.colorscheme",
        "flatpak/overrides/global",
    ] {
        assert!(
            data_home.join(rel).is_file(),
            "missing custom data file {rel}"
        );
    }
    assert!(home.join(".gtkrc-2.0").is_file());
    assert!(
        !home.join(".config").exists(),
        "home/.config created by writers"
    );
    let vscodium = read_to_string(&config_home.join("VSCodium/User/settings.json"));
    assert!(vscodium.contains("// custom config root"), "{vscodium}");
    assert!(
        vscodium.contains("workbench.colorCustomizations"),
        "{vscodium}"
    );
}

#[test]
fn theme_roots_validate_xdg_and_reject_degenerate_roots() {
    let root = case("theme-roots-validation");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");

    let fallback = theming::ThemeRoots::resolve(
        &home,
        Some(Path::new("relative-config")),
        Some(Path::new("")),
        Some(Path::new("")),
    )
    .expect("relative/empty XDG falls back");
    assert_eq!(fallback.config_home, home.join(".config"));
    assert_eq!(fallback.data_home, home.join(".local/share"));
    assert_eq!(fallback.wezterm_config_file, None);

    let config_home = root.join("config");
    let data_home = root.join("data");
    let custom_wez = root.join("explicit-wezterm.lua");
    let custom = theming::ThemeRoots::resolve(
        &home,
        Some(&config_home),
        Some(&data_home),
        Some(&custom_wez),
    )
    .expect("absolute XDG roots");
    assert_eq!(custom.config_home, config_home);
    assert_eq!(custom.data_home, data_home);
    assert_eq!(
        custom.wezterm_config_file.as_deref(),
        Some(custom_wez.as_path())
    );

    assert!(theming::ThemeRoots::resolve(Path::new("/"), None, None, None).is_err());
    assert!(theming::ThemeRoots::resolve(&home, Some(Path::new("/")), None, None).is_err());
    assert!(
        theming::ThemeRoots::resolve(&home, None, Some(&home.join("../outside")), None).is_err()
    );
}

#[test]
fn apply_rejects_root_home_and_invalid_explicit_roots() {
    let home = case("apply-validation");
    let config = config_in(&home, SIMPLE);
    let snapshot = theming::snapshot_from_str(SIMPLE).expect("snapshot");

    let error =
        theming::apply_in(Path::new("/"), &config, true).expect_err("root home must be rejected");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
    assert!(error.to_string().contains("/"), "{error}");

    let error = theming::apply_snapshot_in(Path::new("/"), &snapshot, true)
        .expect_err("root home must be rejected for snapshots");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));

    let invalid_roots = theming::ThemeRoots {
        home: home.clone(),
        config_home: PathBuf::from("/"),
        data_home: home.join(".local/share"),
        wezterm_config_file: None,
    };
    let error = theming::apply_snapshot_with_roots(&invalid_roots, &snapshot, true, &|_| false)
        .expect_err("root config must be rejected");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
    assert!(!home.join(".config/gtk-3.0/settings.ini").exists());
}

#[test]
fn invalid_utf8_file_is_rejected_without_modification() {
    let home = case("invalid-utf8");
    let config = config_in(&home, SIMPLE);
    fs::create_dir_all(home.join(".config/VSCodium/User")).expect("create vscodium user dir");
    let path = home.join(".config/VSCodium/User/settings.json");
    let original = vec![
        b'{', b'"', b'k', b'"', b':', b' ', b'"', 0xff, 0xfe, b'"', b'}', b'\n',
    ];
    fs::write(&path, &original).expect("write invalid utf8 fixture");

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let failed = result(&report, ThemingTarget::Vscodium);
    assert_eq!(failed.outcome, ApplyOutcome::Failed);
    assert!(
        failed
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("not valid UTF-8"),
        "{failed:?}"
    );
    assert_eq!(fs::read(&path).expect("read settings after"), original);
}

#[cfg(unix)]
#[test]
fn final_symlink_is_not_followed_on_read_or_replaced() {
    use std::os::unix::fs::symlink;

    let root = case("final-symlink");
    let home = root.join("home");
    let outside = root.join("outside");
    fs::create_dir_all(home.join(".config/gtk-3.0")).expect("create gtk3 dir");
    fs::create_dir_all(&outside).expect("create outside dir");
    let outside_file = outside.join("settings.ini");
    let outside_contents =
        "[Settings]\ngtk-decoration-layout=:minimize,maximize,close\n# OUTSIDE-SECRET\n";
    write(&outside_file, outside_contents);
    let outside_env = outside.join("env.conf");
    write(&outside_env, "# OUTSIDE-ENV\n");
    let config = config_in(&home, SIMPLE);
    let link = home.join(".config/gtk-3.0/settings.ini");
    symlink(&outside_file, &link).expect("symlink gtk settings");
    let env_link = home.join(".config/environment.d/95-desktop-settings-theme.conf");
    fs::create_dir_all(env_link.parent().expect("env parent")).expect("create env dir");
    symlink(&outside_env, &env_link).expect("symlink environment file");

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let gtk3 = result(&report, ThemingTarget::Gtk3);
    assert_eq!(gtk3.outcome, ApplyOutcome::Failed);
    let detail = gtk3.detail.as_deref().unwrap_or("");
    assert!(
        detail.contains("refusing symlinked theming file"),
        "{detail}"
    );
    assert!(!detail.contains("OUTSIDE-SECRET"), "{detail}");
    assert_eq!(read_to_string(&outside_file), outside_contents);
    assert!(
        fs::symlink_metadata(&link)
            .expect("link metadata")
            .file_type()
            .is_symlink()
    );
    assert!(!home.join(".config/gtk-3.0/gtk.css").exists());

    let environment = result(&report, ThemingTarget::Environment);
    assert_eq!(environment.outcome, ApplyOutcome::Failed);
    let detail = environment.detail.as_deref().unwrap_or("");
    assert!(
        detail.contains("refusing symlinked theming file"),
        "{detail}"
    );
    assert_eq!(read_to_string(&outside_env), "# OUTSIDE-ENV\n");
    assert!(
        fs::symlink_metadata(&env_link)
            .expect("env link metadata")
            .file_type()
            .is_symlink()
    );
}

#[test]
fn wezterm_safe_config_rule_with_explicit_roots() {
    let root = case("wezterm-roots-safe");
    let home = root.join("home");
    let config_home = root.join("config");
    let data_home = root.join("data");
    fs::create_dir_all(&home).expect("create home");
    fs::create_dir_all(config_home.join("ashell")).expect("create ashell dir");
    let config = config_home.join("ashell/config.toml");
    write(&config, SIMPLE);
    let foreign = config_home.join("wezterm/wezterm.lua");
    write(&foreign, "return { custom = true }\n");

    let roots = theming::ThemeRoots::resolve(&home, Some(&config_home), Some(&data_home), None)
        .expect("roots");
    let status = theming::status_in_with_roots(&roots, &config, &|_| false);
    assert!(available_names(&status).contains(&"wezterm"));
    let report = theming::apply_in_with_roots(&roots, &config, true, &|_| false).expect("apply");
    let wezterm = result(&report, ThemingTarget::Wezterm);
    assert_eq!(wezterm.outcome, ApplyOutcome::Skipped);
    assert!(wezterm.detail.as_deref().unwrap_or("").contains("existing"));
    assert_eq!(read_to_string(&foreign), "return { custom = true }\n");
    assert!(!home.join(".config/wezterm/wezterm.lua").exists());

    let root2 = case("wezterm-roots-env");
    let home2 = root2.join("home");
    let config_home2 = root2.join("config");
    fs::create_dir_all(&home2).expect("create home2");
    fs::create_dir_all(config_home2.join("ashell")).expect("create ashell2");
    let config2 = config_home2.join("ashell/config.toml");
    write(&config2, SIMPLE);
    let custom = root2.join("custom-wezterm.lua");
    write(&custom, "return { mine = true }\n");
    let roots2 = theming::ThemeRoots::resolve(&home2, Some(&config_home2), None, Some(&custom))
        .expect("roots2");
    let report =
        theming::apply_in_with_roots(&roots2, &config2, true, &|_| false).expect("apply env");
    let wezterm = result(&report, ThemingTarget::Wezterm);
    assert_eq!(wezterm.outcome, ApplyOutcome::Skipped);
    assert!(
        wezterm
            .detail
            .as_deref()
            .unwrap_or("")
            .contains(custom.to_str().unwrap())
    );
    assert_eq!(read_to_string(&custom), "return { mine = true }\n");
    assert!(!config_home2.join("wezterm/wezterm.lua").exists());
    assert!(!home2.join(".wezterm.lua").exists());
}

#[test]
fn vscodium_jsonc_merge_preserves_comments_order_and_trailing_commas() {
    let home = case("vscodium-jsonc-update");
    let config = config_in(&home, SIMPLE);
    let path = home.join(".config/VSCodium/User/settings.json");
    write(
        &path,
        concat!(
            "{\n",
            "  // top comment\n",
            "  \"editor.fontSize\": 14,\n",
            "  /* block comment */\n",
            "  \"files.autoSave\": \"afterDelay\",\n",
            "  \"workbench.colorCustomizations\": {\n",
            "    // keep custom override\n",
            "    \"editor.background\": \"#000000\",\n",
            "    \"custom.key\": \"#123456\",\n",
            "  },\n",
            "  \"workbench.colorTheme\": \"Default Dark+\",\n",
            "}\n",
        ),
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Vscodium).outcome,
        ApplyOutcome::Written
    );
    let merged = read_to_string(&path);
    for needle in [
        "// top comment",
        "/* block comment */",
        "// keep custom override",
        "\"files.autoSave\": \"afterDelay\",",
        "\"workbench.colorTheme\": \"Default Dark+\",",
        "\"custom.key\": \"#123456\",",
        "\"editor.background\": \"#050607\"",
        "\"terminal.ansiRed\": \"#445566\"",
    ] {
        assert!(merged.contains(needle), "missing {needle}:\n{merged}");
    }
    let pos = |needle: &str| {
        merged
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}:\n{merged}"))
    };
    assert!(pos("\"editor.fontSize\"") < pos("\"files.autoSave\""));
    assert!(pos("\"files.autoSave\"") < pos("\"workbench.colorCustomizations\""));
    assert!(pos("\"workbench.colorCustomizations\"") < pos("\"workbench.colorTheme\""));
    assert!(pos("\"editor.background\"") < pos("\"custom.key\""));
    assert!(pos("\"custom.key\"") < pos("\"terminal.ansiRed\""));
    assert!(merged.contains("\"workbench.colorTheme\": \"Default Dark+\","));
    assert!(merged.contains("\"editor.fontFamily\": \"'Noto Sans', monospace\""));
    assert!(merged.contains("\"terminal.integrated.fontFamily\": \"'Monospace', monospace\""));
    assert!(merged.contains("\"editor.fontSize\": 14"));
    assert!(merged.contains("\"terminal.integrated.fontSize\": 14"));
    assert!(merged.contains("\"editor.fontWeight\": \"600\""));
    assert!(merged.contains(",\n  },\n  \"workbench.colorTheme\""));
    let before = fs::read(&path).expect("read merged settings");
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(fs::read(&path).expect("read re-applied settings"), before);

    let insert_home = case("vscodium-jsonc-insert");
    let insert_config = config_in(&insert_home, SIMPLE);
    let insert_path = insert_home.join(".config/VSCodium/User/settings.json");
    write(
        &insert_path,
        concat!(
            "{\n",
            "  // keep autosave\n",
            "  \"files.autoSave\": \"afterDelay\",\n",
            "  \"workbench.colorTheme\": \"Default Dark+\",\n",
            "}\n",
        ),
    );
    let report =
        theming::apply_in_with(&insert_home, &insert_config, true, &|_| false).expect("insert");
    assert_eq!(
        result(&report, ThemingTarget::Vscodium).outcome,
        ApplyOutcome::Written
    );
    let inserted = read_to_string(&insert_path);
    assert!(inserted.contains("// keep autosave"), "{inserted}");
    assert!(
        inserted.contains("workbench.colorCustomizations"),
        "{inserted}"
    );
    let insert_pos = |needle: &str| {
        inserted
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}:\n{inserted}"))
    };
    assert!(insert_pos("// keep autosave") < insert_pos("\"files.autoSave\""));
    assert!(insert_pos("\"files.autoSave\"") < insert_pos("\"workbench.colorTheme\""));
    assert!(
        insert_pos("\"workbench.colorTheme\"") < insert_pos("\"workbench.colorCustomizations\"")
    );
    assert!(
        inserted.contains(
            "\"workbench.colorTheme\": \"Default Dark+\",\n  \"workbench.colorCustomizations\": {"
        ),
        "{inserted}"
    );
    assert!(inserted.contains("\"workbench.colorCustomizations\""));
    let before = fs::read(&insert_path).expect("read inserted settings");
    theming::apply_in_with(&insert_home, &insert_config, true, &|_| false).expect("re-insert");
    assert_eq!(
        fs::read(&insert_path).expect("read re-inserted settings"),
        before
    );
}

#[test]
fn vscodium_jsonc_duplicate_keys_update_effective_last_and_stay_idempotent() {
    let home = case("vscodium-jsonc-duplicate-keys");
    let config = config_in(&home, SIMPLE);
    let path = home.join(".config/VSCodium/User/settings.json");
    write(
        &path,
        concat!(
            "{\n",
            "  \"workbench.colorCustomizations\": {\n",
            "    \"editor.background\": \"#111111\",\n",
            "    \"custom.keep\": \"#abcdef\"\n",
            "  },\n",
            "  \"editor.fontSize\": 14,\n",
            "  \"workbench.colorCustomizations\": {\n",
            "    \"editor.background\": \"#999999\",\n",
            "    \"editor.background\": \"#000000\",\n",
            "    \"custom.keep\": \"#fedcba\"\n",
            "  }\n",
            "}\n",
        ),
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let vscodium = result(&report, ThemingTarget::Vscodium);
    assert_eq!(vscodium.outcome, ApplyOutcome::Written, "{vscodium:?}");
    let merged = read_to_string(&path);
    let value: serde_json::Value = serde_json::from_str(&merged).expect("parse merged settings");
    assert_eq!(
        value["workbench.colorCustomizations"]["editor.background"],
        "#050607"
    );
    assert_eq!(
        value["workbench.colorCustomizations"]["custom.keep"],
        "#fedcba"
    );
    assert!(
        merged.contains("\"editor.background\": \"#111111\""),
        "{merged}"
    );
    assert!(
        merged.contains("\"editor.background\": \"#999999\""),
        "{merged}"
    );
    assert_eq!(
        merged.matches("\"workbench.colorCustomizations\"").count(),
        2
    );
    let before = fs::read(&path).expect("read first merge");
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(fs::read(&path).expect("read second merge"), before);
}

#[test]
fn vscodium_light_then_dark_matches_dark_only_and_stays_stable() {
    let light_source = "[appearance]\nbackground_color = \"#ffffff\"\ntext_color = \"#000000\"\n";
    let initial = "{\n  // keep formatting\n  \"editor.fontSize\": 14,\n}\n";

    let sequence = case("vscodium-light-then-dark");
    let sequence_config = config_in(&sequence, light_source);
    let sequence_path = sequence.join(".config/VSCodium/User/settings.json");
    write(&sequence_path, initial);
    let report =
        theming::apply_in_with(&sequence, &sequence_config, true, &|_| false).expect("apply light");
    assert_eq!(
        result(&report, ThemingTarget::Vscodium).outcome,
        ApplyOutcome::Written
    );
    let light = read_to_string(&sequence_path);
    assert!(light.contains("// keep formatting"), "{light}");
    assert!(
        light.contains("\"editorLineNumber.foreground\": \"#808080\""),
        "{light}"
    );

    write(&sequence_config, SIMPLE);
    theming::apply_in_with(&sequence, &sequence_config, true, &|_| false).expect("apply dark");
    let after_dark = read_to_string(&sequence_path);

    let dark_only = case("vscodium-dark-only");
    let dark_config = config_in(&dark_only, SIMPLE);
    let dark_path = dark_only.join(".config/VSCodium/User/settings.json");
    write(&dark_path, initial);
    let report = theming::apply_in_with(&dark_only, &dark_config, true, &|_| false)
        .expect("apply dark only");
    assert_eq!(
        result(&report, ThemingTarget::Vscodium).outcome,
        ApplyOutcome::Written
    );
    let dark = read_to_string(&dark_path);
    assert_eq!(after_dark, dark, "apply history changed dark output");
    assert!(
        dark.contains("\"editorLineNumber.foreground\": \"#7"),
        "{dark}"
    );
    assert!(
        !dark.contains("\"editorLineNumber.foreground\": \"#808080\""),
        "{dark}"
    );

    let before = fs::read(&dark_path).expect("read dark settings");
    theming::apply_in_with(&dark_only, &dark_config, true, &|_| false).expect("re-apply dark");
    assert_eq!(
        fs::read(&dark_path).expect("read re-applied dark settings"),
        before
    );
}

#[test]
fn snapshot_missing_muted_deserializes_and_applies_derived_color() {
    let snapshot = theming::snapshot_from_str(SIMPLE).expect("snapshot");
    let mut value = serde_json::to_value(&snapshot).expect("serialize snapshot");
    value["colors"]
        .as_object_mut()
        .expect("colors object")
        .remove("muted")
        .expect("muted field present");
    let missing: ThemeSnapshot =
        serde_json::from_value(value).expect("deserialize snapshot without muted");
    assert_eq!(missing.colors.muted, "");
    let normalized = theming::normalize_snapshot(&missing).expect("normalize missing muted");
    assert_eq!(normalized.colors.muted, "#868787");

    let home = case("missing-muted-apply");
    fs::create_dir_all(home.join(".config/libreoffice/4/user")).expect("create profile dir");
    let report = theming::apply_snapshot_with(&home, &missing, true, &|_| false).expect("apply");
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(
        libreoffice.outcome,
        ApplyOutcome::Written,
        "{libreoffice:?}"
    );
    let xcu = read_to_string(&home.join(".config/libreoffice/4/user/registrymodifications.xcu"));
    assert!(
        xcu.contains(&format!("<value>{}</value>", li_decimal("#868787"))),
        "{xcu}"
    );
}

#[test]
fn invalid_roots_report_unavailable_statuses() {
    let root = case("invalid-roots-status");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let config = config_in(&home, SIMPLE);
    let invalid_config_root = theming::ThemeRoots {
        home: home.clone(),
        config_home: PathBuf::from("/"),
        data_home: home.join(".local/share"),
        wezterm_config_file: None,
    };
    let status = theming::status_in_roots(&invalid_config_root, &config);
    assert!(!status.available);
    assert_eq!(status.source, None);
    assert!(status.targets.is_empty());
    let rows = theming::target_statuses_with_roots(&invalid_config_root, &|_| true);
    assert_eq!(rows.len(), ThemingTarget::ALL.len());
    assert!(rows.iter().all(|row| !row.available), "{rows:?}");
    assert!(
        rows.iter().all(|row| row
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("invalid theming roots")),
        "{rows:?}"
    );

    let invalid_parent_root = theming::ThemeRoots {
        home: home.clone(),
        config_home: home.join("../outside"),
        data_home: home.join(".local/share"),
        wezterm_config_file: None,
    };
    let status = theming::status_in_with_roots(&invalid_parent_root, &config, &|_| true);
    assert!(!status.available);
    assert_eq!(status.source, None);
    assert!(status.targets.is_empty());
    let rows = theming::target_statuses_with_roots(&invalid_parent_root, &|_| true);
    assert!(rows.iter().all(|row| !row.available), "{rows:?}");

    let snapshot = theming::snapshot_from_str(SIMPLE).expect("snapshot");
    let error =
        theming::apply_snapshot_with_roots(&invalid_config_root, &snapshot, true, &|_| false)
            .expect_err("invalid roots must be rejected by apply");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
}

#[test]
fn jsonc_deep_nesting_is_rejected_without_modification() {
    let home = case("jsonc-deep-nesting");
    let config = config_in(&home, SIMPLE);
    let path = home.join(".config/VSCodium/User/settings.json");
    let depth = 1024;
    let original = format!(
        "{{\"workbench.colorCustomizations\": {}{}}}\n",
        "[".repeat(depth),
        "]".repeat(depth)
    );
    write(&path, &original);
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply report");
    let vscodium = result(&report, ThemingTarget::Vscodium);
    assert_eq!(vscodium.outcome, ApplyOutcome::Failed, "{vscodium:?}");
    let detail = vscodium.detail.as_deref().unwrap_or("");
    assert!(detail.contains("nesting"), "{detail}");
    assert_eq!(read_to_string(&path), original);
}

#[test]
fn jsonc_merge_handles_strings_escapes_arrays_and_trailing_commas() {
    let home = case("jsonc-edge-valid");
    let config = config_in(&home, SIMPLE);
    let path = home.join(".config/VSCodium/User/settings.json");
    write(
        &path,
        concat!(
            "{\n",
            "  // line comment with /* not a block */ and ://\n",
            "  \"url\": \"https://example.invalid/a://b/*still-string*/\\\"quoted\\\"\",\n",
            "  \"escaped\": \"say \\\"hi\\\" and \\\\ backslash\",\n",
            "  \"array\": [1, 2, /* inline */ [3,], \"x\",],\n",
            "  \"files.autoSave\": \"afterDelay\",\n",
            "}\n",
        ),
    );
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    assert_eq!(
        result(&report, ThemingTarget::Vscodium).outcome,
        ApplyOutcome::Written
    );
    let merged = read_to_string(&path);
    for needle in [
        r#"// line comment with /* not a block */ and ://"#,
        r#""url": "https://example.invalid/a://b/*still-string*/\"quoted\"","#,
        r#""escaped": "say \"hi\" and \\ backslash","#,
        r#""array": [1, 2, /* inline */ [3,], "x",],"#,
    ] {
        assert!(merged.contains(needle), "missing {needle}:\n{merged}");
    }
    assert!(
        merged.contains("\"workbench.colorCustomizations\""),
        "{merged}"
    );
    let before = fs::read(&path).expect("read merged settings");
    theming::apply_in_with(&home, &config, true, &|_| false).expect("re-apply");
    assert_eq!(fs::read(&path).expect("read re-applied settings"), before);
}

#[test]
fn jsonc_malformed_documents_are_rejected_without_modification() {
    let home = case("jsonc-malformed");
    let config = config_in(&home, SIMPLE);
    let path = home.join(".config/VSCodium/User/settings.json");
    for (source, needle) in [
        (
            "{\n  \"files.autoSave\": \"off\" /* unterminated\n",
            "unterminated block comment",
        ),
        ("{\n  \"files.autoSave\": \"off", "unterminated string"),
        ("[1, 2, 3]\n", "root is not an object"),
    ] {
        write(&path, source);
        let report =
            theming::apply_in_with(&home, &config, true, &|_| false).expect("apply report");
        let vscodium = result(&report, ThemingTarget::Vscodium);
        assert_eq!(vscodium.outcome, ApplyOutcome::Failed, "{vscodium:?}");
        let detail = vscodium.detail.as_deref().unwrap_or("");
        assert!(detail.contains(needle), "{detail}");
        assert_eq!(read_to_string(&path), source);
    }
}

#[test]
fn invalid_utf8_ini_xml_and_ashell_inputs_are_rejected_without_modification() {
    let home = case("invalid-utf8-shared-inputs");
    let config = config_in(&home, SIMPLE);
    let ini = home.join(".config/gtk-3.0/settings.ini");
    let ini_original = b"[Settings]\ngtk-theme-name=\xffBad\n".to_vec();
    fs::create_dir_all(ini.parent().expect("gtk3 parent")).expect("create gtk3 dir");
    fs::write(&ini, &ini_original).expect("write invalid utf8 ini");
    let xcu = home.join(".config/libreoffice/4/user/registrymodifications.xcu");
    let xcu_original = b"<oor:items>\xff</oor:items>\n".to_vec();
    fs::create_dir_all(xcu.parent().expect("libreoffice parent")).expect("create libreoffice dir");
    fs::write(&xcu, &xcu_original).expect("write invalid utf8 xml");

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply report");
    let gtk3 = result(&report, ThemingTarget::Gtk3);
    assert_eq!(gtk3.outcome, ApplyOutcome::Failed, "{gtk3:?}");
    assert!(
        gtk3.detail
            .as_deref()
            .unwrap_or("")
            .contains("not valid UTF-8"),
        "{gtk3:?}"
    );
    assert_eq!(fs::read(&ini).expect("read ini after"), ini_original);
    let libreoffice = result(&report, ThemingTarget::Libreoffice);
    assert_eq!(libreoffice.outcome, ApplyOutcome::Failed, "{libreoffice:?}");
    assert!(
        libreoffice
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("not valid UTF-8"),
        "{libreoffice:?}"
    );
    assert_eq!(fs::read(&xcu).expect("read xcu after"), xcu_original);

    let ashell_home = case("invalid-utf8-ashell");
    let ashell_config = ashell_home.join(".config/ashell/config.toml");
    let ashell_original = b"[appearance]\nbackground_color = \"\xff\"\n".to_vec();
    fs::create_dir_all(ashell_config.parent().expect("ashell parent")).expect("create ashell dir");
    fs::write(&ashell_config, &ashell_original).expect("write invalid utf8 ashell");
    let error = theming::snapshot_in(&ashell_config).expect_err("invalid ashell utf8");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
    assert!(error.to_string().contains("not UTF-8"), "{error}");
    let error = theming::apply_in_with(&ashell_home, &ashell_config, true, &|_| false)
        .expect_err("apply rejects invalid ashell utf8");
    assert!(matches!(error, theming::ThemingError::Invalid(_)));
    assert_eq!(
        fs::read(&ashell_config).expect("read ashell after"),
        ashell_original
    );
    assert!(!ashell_home.join(".config/gtk-3.0").exists());
}

fn read_to_string(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

#[test]
fn minimize_baseline_reads_gtk4_decoration_layout_only() {
    let home = case("minimize-baseline-gtk4");
    let config = home.join(".config/ashell/config.toml");
    let config_home = home.join(".config");
    let gtk4 = config_home.join("gtk-4.0/settings.ini");
    let gtk3 = config_home.join("gtk-3.0/settings.ini");

    // Missing GTK4 settings: default layout includes minimize.
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);

    write(
        &gtk4,
        "[Settings]\ngtk-decoration-layout=:minimize,maximize,close\n",
    );
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);
    let appearance = iced_headerbar::read_gtk4_appearance(&config_home);
    assert!(
        appearance
            .buttons
            .contains(iced_headerbar::WindowButton::Minimize)
    );

    write(&gtk4, "[Settings]\ngtk-decoration-layout=:maximize,close\n");
    assert!(!theming::status_in_with(&home, &config, &|_| false).show_minimize);
    assert!(
        !iced_headerbar::read_gtk4_appearance(&config_home)
            .buttons
            .contains(iced_headerbar::WindowButton::Minimize)
    );

    // GTK3 settings alone are ignored; missing GTK4 keeps default minimize on.
    fs::remove_file(&gtk4).expect("remove gtk4 settings");
    write(&gtk3, "[Settings]\ngtk-decoration-layout=:maximize,close\n");
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);

    // KDE layout is no longer read back either.
    write(&config_home.join("kdeglobals"), "[WM]\nButtonsOnRight=AX\n");
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);

    write(&gtk4, "[Settings]\ngtk-decoration-layout=close:minimize\n");
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);

    // A syntactically valid layout with no supported buttons is explicit empty.
    write(&gtk4, "[Settings]\ngtk-decoration-layout=menu\n");
    assert!(!theming::status_in_with(&home, &config, &|_| false).show_minimize);
    let empty = iced_headerbar::read_gtk4_appearance(&config_home).buttons;
    assert!(empty.left.is_empty() && empty.right.is_empty());

    // Malformed GTK4 layouts fall back to the default right-side trio.
    write(
        &gtk4,
        "[Settings]\ngtk-decoration-layout=minimize:maximize:close\n",
    );
    assert!(theming::status_in_with(&home, &config, &|_| false).show_minimize);
}

#[test]
fn flatpak_app_theme_keys_are_written_and_preserved() {
    let root = case("flatpak-app-keys");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let config = config_in(&home, SIMPLE);
    for app in [
        "org.localsend.localsend_app",
        "app.organicmaps.desktop",
        "io.github.zarestia_dev.rclone-manager",
    ] {
        fs::create_dir_all(home.join(".var/app").join(app)).expect("create flatpak app dir");
    }
    let localsend =
        home.join(".var/app/org.localsend.localsend_app/data/org.localsend.localsend_app");
    fs::create_dir_all(&localsend).expect("create LocalSend data dir");
    write(
        &localsend.join("shared_preferences.json"),
        "{\n  \"flutter.ls_alias\": \"keep\"\n}\n",
    );
    let organic = home.join(".var/app/app.organicmaps.desktop/config/OrganicMaps");
    fs::create_dir_all(&organic).expect("create Organic Maps config dir");
    write(
        &organic.join("settings.ini"),
        "Units=1\nNightMode=2\nMapLanguageCode=en\n",
    );
    let rclone =
        home.join(".var/app/io.github.zarestia_dev.rclone-manager/data/com.rclone.manager");
    fs::create_dir_all(&rclone).expect("create Rclone Manager data dir");
    write(
        &rclone.join("settings.json"),
        "{\n  \"general\": {\"language\": \"en-US\"},\n  \"runtime\": {\"theme\": \"system\"}\n}\n",
    );

    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let flatpak = result(&report, ThemingTarget::Flatpak);
    assert_eq!(flatpak.outcome, ApplyOutcome::Written, "{flatpak:?}");
    for needle in ["LocalSend", "Organic Maps", "Rclone Manager"] {
        assert!(
            flatpak.detail.as_deref().unwrap_or("").contains(needle),
            "{flatpak:?}"
        );
    }

    let localsend_prefs = read_to_string(&localsend.join("shared_preferences.json"));
    assert!(localsend_prefs.contains("\"flutter.ls_alias\": \"keep\""));
    assert!(localsend_prefs.contains("\"flutter.ls_theme\": \"dark\""));
    assert!(localsend_prefs.contains("\"flutter.ls_color\": \"custom\""));
    assert!(localsend_prefs.contains("\"flutter.ls_custom_color\": \"112233\""));

    let organic_settings = read_to_string(&organic.join("settings.ini"));
    assert!(organic_settings.contains("Units=1"));
    assert!(organic_settings.contains("NightMode=1"));
    assert!(organic_settings.contains("MapLanguageCode=en"));
    assert!(!organic_settings.contains("NightMode=2"));

    let rclone_settings = read_to_string(&rclone.join("settings.json"));
    assert!(rclone_settings.contains("\"language\": \"en-US\""));
    assert!(rclone_settings.contains("\"theme\": \"dark\""));

    let override_text = read_to_string(&home.join(".local/share/flatpak/overrides/global"));
    assert!(override_text.contains("xdg-config/kdeglobals:ro"));
    assert!(override_text.contains("xdg-data/color-schemes:ro"));
    assert!(override_text.contains("QT_QPA_PLATFORMTHEME=kde"));
}

#[test]
fn localsend_flatpak_without_existing_data_dir_is_themed() {
    let home = case("localsend-installed");
    let config = config_in(&home, SIMPLE);
    let install = home.join(".local/share/flatpak/app/org.localsend.localsend_app/current/active");
    fs::create_dir_all(&install).expect("flatpak install marker");
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let flatpak = result(&report, ThemingTarget::Flatpak);
    assert_eq!(flatpak.outcome, ApplyOutcome::Written, "{flatpak:?}");
    assert!(
        flatpak
            .detail
            .as_deref()
            .unwrap_or("")
            .contains("LocalSend"),
        "{flatpak:?}"
    );
    let prefs =
        home.join(".var/app/org.localsend.localsend_app/data/org.localsend.localsend_app/shared_preferences.json");
    let text = read_to_string(&prefs);
    assert!(text.contains("\"flutter.ls_theme\": \"dark\""), "{text}");
    assert!(text.contains("\"flutter.ls_color\": \"custom\""), "{text}");
    assert!(
        text.contains("\"flutter.ls_custom_color\": \"112233\""),
        "{text}"
    );

    let absent = case("localsend-absent");
    let absent_config = config_in(&absent, SIMPLE);
    let report =
        theming::apply_in_with(&absent, &absent_config, true, &|_| false).expect("apply absent");
    assert!(
        !absent.join(".var/app/org.localsend.localsend_app").exists(),
        "{report:?}"
    );
}

#[test]
fn flatpak_mozilla_profiles_without_profiles_ini_are_discovered() {
    let root = case("flatpak-mozilla-scan");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let config = config_in(&home, SIMPLE);
    let waterfox = home.join(".var/app/net.waterfox.waterfox/config/waterfox/wf.default");
    let thunderbird = home.join(".var/app/org.mozilla.thunderbird/.thunderbird/tb.default");
    for profile in [&waterfox, &thunderbird] {
        fs::create_dir_all(profile).expect("create profile");
        write(&profile.join("prefs.js"), "// keep existing prefs\n");
    }

    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(available_names(&status).contains(&"firefox"));
    let report = theming::apply_in_with(&home, &config, true, &|_| false).expect("apply");
    let firefox = result(&report, ThemingTarget::Firefox);
    assert_eq!(firefox.outcome, ApplyOutcome::Written, "{firefox:?}");
    for profile in [&waterfox, &thunderbird] {
        let chrome = read_to_string(&profile.join("chrome/userChrome.css"));
        assert!(chrome.contains("--in-content-page-background: #050607"));
        let prefs = read_to_string(&profile.join("user.js"));
        assert!(prefs.contains("toolkit.legacyUserProfileCustomizations.stylesheets"));
        assert!(prefs.contains("ui.systemUsesDarkTheme\", 1"));
    }
}

#[test]
fn window_button_toggles_and_cosmic_icon_theme() {
    let home = case("window-buttons");
    let config = config_in(&home, SIMPLE);
    let buttons = theming::WindowButtons {
        minimize: false,
        maximize: true,
        close: false,
    };
    let report =
        theming::apply_in_with_buttons(&home, &config, buttons, &|_| false).expect("apply buttons");
    let gtk4 = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(gtk4.contains("gtk-decoration-layout=:maximize"), "{gtk4}");
    let gtk3 = read_to_string(&home.join(".config/gtk-3.0/settings.ini"));
    assert!(gtk3.contains("gtk-decoration-layout=:maximize"), "{gtk3}");
    let kde = read_to_string(&home.join(".config/kdeglobals"));
    assert!(kde.contains("ButtonsOnRight=A\n"), "{kde}");
    assert!(kde.contains("ButtonsOnLeft=\n"), "{kde}");
    assert!(
        kde.contains("Icons\\nTheme=desktop-settings-cosmic")
            || kde.contains("Theme=desktop-settings-cosmic")
    );

    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(!status.show_minimize);
    assert!(status.show_maximize);
    assert!(!status.show_close);

    let all_off = theming::apply_in_with_buttons(
        &home,
        &config,
        theming::WindowButtons {
            minimize: false,
            maximize: false,
            close: false,
        },
        &|_| false,
    )
    .expect("apply all off");
    assert!(
        all_off
            .results
            .iter()
            .all(|r| r.outcome != ApplyOutcome::Failed)
    );
    let gtk4 = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(gtk4.contains("gtk-decoration-layout=:\n"), "{gtk4}");
    let kde = read_to_string(&home.join(".config/kdeglobals"));
    assert!(kde.contains("ButtonsOnRight=\n"), "{kde}");
    let status = theming::status_in_with(&home, &config, &|_| false);
    assert!(!status.show_minimize && !status.show_maximize && !status.show_close);
    let _ = report;

    let index =
        read_to_string(&home.join(".local/share/icons/desktop-settings-cosmic/index.theme"));
    assert!(index.contains("Inherits=Adwaita,hicolor"), "{index}");
}

#[test]
fn icon_theme_inherits_existing_gtk_icon_theme() {
    let home = case("icon-theme-base");
    let config = config_in(&home, SIMPLE);
    write(
        &home.join(".config/gtk-4.0/settings.ini"),
        "[Settings]\ngtk-icon-theme-name=FeralOS\n",
    );
    theming::apply_in(&home, &config, true).expect("apply");
    let index =
        read_to_string(&home.join(".local/share/icons/desktop-settings-cosmic/index.theme"));
    assert!(index.contains("Inherits=FeralOS,hicolor"), "{index}");
    let gtk4 = read_to_string(&home.join(".config/gtk-4.0/settings.ini"));
    assert!(
        gtk4.contains("gtk-icon-theme-name=desktop-settings-cosmic"),
        "{gtk4}"
    );
    // Re-apply must preserve the detected base theme.
    theming::apply_in(&home, &config, true).expect("reapply");
    let index =
        read_to_string(&home.join(".local/share/icons/desktop-settings-cosmic/index.theme"));
    assert!(index.contains("Inherits=FeralOS,hicolor"), "{index}");
}

#[test]
fn kde_foreground_tokens_match_shared_palette() {
    let home = case("kde-foregrounds");
    let config = config_in(&home, SIMPLE);
    theming::apply_in(&home, &config, true).expect("apply");
    let scheme =
        read_to_string(&home.join(".local/share/color-schemes/desktop-settings-ashell.colors"));
    // #868787 muted -> 134,135,135; foreground #f0f0f0 -> 240,240,240.
    for section in [
        "Button",
        "Complementary",
        "Header",
        "Tooltip",
        "View",
        "Window",
    ] {
        let start = scheme
            .find(&format!("[Colors:{section}]\n"))
            .unwrap_or_else(|| panic!("missing {section}"));
        let end = scheme[start + 1..]
            .find("\n[")
            .map_or(scheme.len(), |offset| start + 1 + offset);
        let block = &scheme[start..end];
        assert!(block.contains("ForegroundNormal=240,240,240"), "{block}");
        assert!(block.contains("ForegroundActive=240,240,240"), "{block}");
        assert!(block.contains("ForegroundInactive=134,135,135"), "{block}");
    }
    let header_start = scheme.find("[Colors:Header]\n").expect("header");
    let header_end = scheme[header_start + 1..]
        .find("\n[")
        .map_or(scheme.len(), |offset| header_start + 1 + offset);
    assert!(
        scheme[header_start..header_end].contains("BackgroundNormal=5,6,7"),
        "KDE header background must match GTK headerbar background"
    );
}
