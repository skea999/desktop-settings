//! GTK4 settings/CSS parsing, safe reads, and iced theme conversion.

use std::fs;
use std::path::{Path, PathBuf};

use iced_headerbar::{
    Gtk4Appearance, Gtk4Colors, WindowButton, WindowButtonLayout, read_gtk4_appearance,
};

#[path = "../support/temp.rs"]
mod temp;

fn case(name: &str) -> PathBuf {
    temp::case_dir("iced-headerbar-gtk4", name)
}

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, contents).expect("write fixture file");
}

fn write_gtk4(config_home: &Path, settings: &str, css: &str) {
    let dir = config_home.join("gtk-4.0");
    write(&dir.join("settings.ini"), settings);
    write(&dir.join("gtk.css"), css);
}

fn default_buttons(layout: &WindowButtonLayout) -> bool {
    layout.left.is_empty()
        && layout.right
            == vec![
                WindowButton::Minimize,
                WindowButton::Maximize,
                WindowButton::Close,
            ]
}

fn assert_no_settings_values(appearance: &Gtk4Appearance) {
    assert!(appearance.colors.is_none());
    assert!(default_buttons(&appearance.buttons));
    assert!(appearance.theme_name.is_none());
    assert!(appearance.font_name.is_none());
}

fn full_css() -> &'static str {
    r#"
// not a CSS comment, ignored as text
/* @define-color success_color #ff0000; @define-color warning_color #ff0000; */
@define-color window_bg_color #ABC;
@define-color headerbar_bg_color @window_bg_color;
@define-color window_fg_color #AbCdEf;
@define-color headerbar_fg_color @window_fg_color;
@define-color theme_selected_bg_color rgb(17, 34, 51);
@define-color accent_bg_color rgba(255, 0, 128, 0.5);
@define-color success_alias #0F0;
@define-color success_color @success_alias;
@define-color warning_color #123456;
@define-color error_color #11223344;
:root { color-scheme: light; }
"#
}

#[test]
fn missing_gtk4_files_return_defaults() {
    let home = case("missing");
    let appearance = read_gtk4_appearance(&home);
    assert_eq!(appearance, Gtk4Appearance::default());
    assert!(!appearance.present);
    assert!(!appearance.dark);
    assert_no_settings_values(&appearance);
}

#[test]
fn gtk4_only_source_ignores_other_config_sources() {
    let home = case("gtk4-only-source");
    write(
        &home.join("gtk-3.0/settings.ini"),
        "[Settings]\ngtk-decoration-layout=:close\ngtk-application-prefer-dark-theme=true\ngtk-theme-name=GTK3\n",
    );
    write(
        &home.join("kdeglobals"),
        "[WM]\nButtonsOnLeft=XI\nButtonsOnRight=A\n",
    );
    write(
        &home.join("cosmic/com.system76.CosmicTheme.Mode/v1/is_dark"),
        "true\n",
    );
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[test]
fn invalid_utf8_files_fall_back_to_defaults() {
    let home = case("invalid-utf8");
    let dir = home.join("gtk-4.0");
    fs::create_dir_all(&dir).expect("create gtk4 dir");
    fs::write(dir.join("settings.ini"), [0xff, 0xfe, 0xfd]).expect("write invalid settings");
    fs::write(dir.join("gtk.css"), [0xc3, 0x28]).expect("write invalid css");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[test]
fn settings_ini_reads_only_exact_settings_section() {
    let home = case("settings-section");
    write_gtk4(
        &home,
        "[Other]\ngtk-decoration-layout=minimize\ngtk-theme-name=Wrong\ngtk-font-name=Wrong 9\ngtk-application-prefer-dark-theme=true\n[Settings]\n# comment\ngtk-decoration-layout=close:minimize,maximize\ngtk-theme-name=\"Adwaita-dark\"\ngtk-font-name=Cantarell 11\ngtk-application-prefer-dark-theme=yes\n[After]\ngtk-decoration-layout=:close\n",
        "",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert!(appearance.colors.is_none());
    assert_eq!(
        appearance.buttons,
        WindowButtonLayout {
            left: vec![WindowButton::Close],
            right: vec![WindowButton::Minimize, WindowButton::Maximize],
        }
    );
    assert_eq!(appearance.theme_name.as_deref(), Some("Adwaita-dark"));
    assert_eq!(appearance.font_name.as_deref(), Some("Cantarell 11"));
}

#[test]
fn settings_without_settings_section_is_ignored() {
    let home = case("settings-no-section");
    write_gtk4(
        &home,
        "gtk-decoration-layout=:close\ngtk-theme-name=Ignored\n",
        "",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(default_buttons(&appearance.buttons));
    assert!(appearance.theme_name.is_none());
}

#[test]
fn prefer_dark_accepts_boolean_spellings() {
    for value in ["true", "TRUE", "1", "yes", "YES", "on", "On"] {
        let home = case(&format!("bool-true-{value}"));
        write_gtk4(
            &home,
            &format!("[Settings]\ngtk-application-prefer-dark-theme={value}\n"),
            "",
        );
        let appearance = read_gtk4_appearance(&home);
        assert!(appearance.present, "value {value}");
        assert!(appearance.dark, "value {value}");
    }
    for value in [
        "false", "FALSE", "0", "no", "NO", "off", "Off", "invalid", "",
    ] {
        let home = case(&format!("bool-false-{value}"));
        write_gtk4(
            &home,
            &format!("[Settings]\ngtk-application-prefer-dark-theme={value}\n"),
            "",
        );
        let appearance = read_gtk4_appearance(&home);
        assert!(appearance.present, "value {value}");
        assert!(!appearance.dark, "value {value}");
    }
}

#[test]
fn invalid_layout_falls_back_to_default() {
    let home = case("invalid-layout");
    write_gtk4(
        &home,
        "[Settings]\ngtk-decoration-layout=minimize:maximize:close\n",
        "",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(default_buttons(&appearance.buttons));

    write_gtk4(&home, "[Settings]\ngtk-decoration-layout=menu,icon\n", "");
    assert!(default_buttons(&read_gtk4_appearance(&home).buttons));
}

#[test]
fn css_reads_complete_palette_with_comments_references_and_functions() {
    let home = case("css-complete");
    write_gtk4(&home, "", full_css());
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(default_buttons(&appearance.buttons));
    assert_eq!(
        appearance.colors,
        Some(Gtk4Colors {
            background: "#aabbcc".to_owned(),
            foreground: "#abcdef".to_owned(),
            primary: "#ff008080".to_owned(),
            success: "#00ff00".to_owned(),
            warning: "#123456".to_owned(),
            error: "#11223344".to_owned(),
        })
    );
}

#[test]
fn css_rgb_percentages_and_uppercase_functions_are_normalized() {
    let home = case("css-rgb-percent");
    let css = r#"
@define-color headerbar_bg_color RGB(100%, 0%, 50%);
@define-color headerbar_fg_color rgba(255, 255, 255, 50%);
@define-color accent_bg_color rgb(0, 100, 0);
@define-color success_color rgba(0, 1, 0, 0.5);
@define-color warning_color #0F0;
@define-color error_color #123456;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#ff0080");
    assert_eq!(colors.foreground, "#ffffff80");
    assert_eq!(colors.primary, "#006400");
    assert_eq!(colors.success, "#00010080");
}

#[test]
fn css_malformed_define_color_prefix_is_ignored() {
    let home = case("css-malformed-define");
    let css = r#"
@define-color headerbar_bg_color #aabbcc;
@define-color headerbar_fg_color #ffffff;
@define-color accent_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color error_color #ff0000;
@define-colorheaderbar_bg_color #000000;
@define-color bad.name #000000;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#aabbcc");
}

#[test]
fn css_deep_reference_chain_is_bounded() {
    let home = case("css-deep-chain");
    let mut css = String::from("@define-color headerbar_bg_color @c0;\n");
    for index in 0..64 {
        let next = if index == 63 {
            "#aabbcc".to_owned()
        } else {
            format!("@c{}", index + 1)
        };
        css.push_str(&format!("@define-color c{index} {next};\n"));
    }
    css.push_str(
        "@define-color headerbar_fg_color #ffffff;\n@define-color accent_bg_color #112233;\n@define-color success_color #00ff00;\n@define-color warning_color #ffff00;\n@define-color error_color #ff0000;\n",
    );
    write_gtk4(&home, "", &css);
    assert!(read_gtk4_appearance(&home).colors.is_none());
}

#[test]
fn css_fallback_color_names_use_documented_priority() {
    let home = case("css-fallbacks");
    let css = r#"
@define-color theme_bg_color #010203;
@define-color window_bg_color #a1a2a3;
@define-color theme_fg_color #ffffff;
@define-color window_fg_color #040506;
@define-color theme_selected_bg_color #070809;
@define-color accent_bg_color #b1b2b3;
@define-color success_color #0a0b0c;
@define-color warning_color #0d0e0f;
@define-color error_color #f0f0f0;
@define-color error_bg_color #101112;
@define-color destructive_bg_color #131415;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home)
        .colors
        .expect("complete palette");
    assert_eq!(colors.background, "#a1a2a3");
    assert_eq!(colors.foreground, "#040506");
    assert_eq!(colors.primary, "#b1b2b3");
    assert_eq!(colors.success, "#0a0b0c");
    assert_eq!(colors.warning, "#0d0e0f");
    assert_eq!(colors.error, "#131415");

    let home = case("css-theme-names");
    let css = r#"
@define-color theme_bg_color #010203;
@define-color theme_fg_color #ffffff;
@define-color theme_selected_bg_color #070809;
@define-color success_color #0a0b0c;
@define-color warning_color #0d0e0f;
@define-color error_color #101112;
"#;
    write_gtk4(&home, "", css);
    let colors = read_gtk4_appearance(&home).colors.expect("theme palette");
    assert_eq!(colors.background, "#010203");
    assert_eq!(colors.foreground, "#ffffff");
    assert_eq!(colors.primary, "#070809");
    assert_eq!(colors.error, "#101112");
}

#[test]
fn css_partial_or_invalid_palette_returns_none_colors() {
    let home = case("css-partial");
    let partial = r#"
@define-color theme_bg_color #000000;
@define-color theme_fg_color #ffffff;
@define-color theme_selected_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
"#;
    write_gtk4(&home, "", partial);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.colors.is_none());

    let home = case("css-cycle");
    let cycle = r#"
@define-color h @a;
@define-color a @b;
@define-color b @a;
@define-color background @h;
@define-color headerbar_bg_color @a;
@define-color headerbar_fg_color #ffffff;
@define-color accent_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color error_color #ff0000;
"#;
    write_gtk4(&home, "", cycle);
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.colors.is_none());
}

#[test]
fn css_invalid_hex_or_rgb_returns_none_colors() {
    let home = case("css-invalid-color");
    let css = r#"
@define-color headerbar_bg_color #12345;
@define-color headerbar_fg_color #ffffff;
@define-color accent_bg_color #112233;
@define-color success_color #00ff00;
@define-color warning_color #ffff00;
@define-color error_color rgb(1, 2);
"#;
    write_gtk4(&home, "", css);
    assert!(read_gtk4_appearance(&home).colors.is_none());
}

#[test]
fn color_scheme_overrides_settings_prefer_dark() {
    let home = case("color-scheme");
    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=false\n",
        ":root { color-scheme: dark; }\n",
    );
    assert!(read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        "color-scheme: light;\n",
    );
    assert!(!read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        "/* color-scheme: light; */\n",
    );
    assert!(read_gtk4_appearance(&home).dark);

    write_gtk4(
        &home,
        "[Settings]\ngtk-application-prefer-dark-theme=true\n",
        ":root { --color-scheme: light; my-color-scheme: light; }\n",
    );
    assert!(read_gtk4_appearance(&home).dark);
}

#[test]
fn css_only_appearance_is_present_and_uses_css_darkness() {
    let home = case("css-only");
    let dir = home.join("gtk-4.0");
    write(&dir.join("gtk.css"), "color-scheme: dark;\n");
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(appearance.dark);
    assert_no_settings_values(&appearance);
}

#[test]
fn settings_only_appearance_is_present_without_colors() {
    let home = case("settings-only");
    let dir = home.join("gtk-4.0");
    write(
        &dir.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=:close\n",
    );
    let appearance = read_gtk4_appearance(&home);
    assert!(appearance.present);
    assert!(!appearance.dark);
    assert!(appearance.colors.is_none());
    assert_eq!(appearance.buttons.right, vec![WindowButton::Close]);
}

#[test]
fn oversized_files_are_rejected() {
    let home = case("oversized");
    let dir = home.join("gtk-4.0");
    let mut contents = "[Settings]\ngtk-theme-name=Ignored\n".to_owned();
    contents.extend(std::iter::repeat_n('x', 1024 * 1024));
    write(&dir.join("settings.ini"), &contents);
    let appearance = read_gtk4_appearance(&home);
    assert!(!appearance.present);
    assert!(default_buttons(&appearance.buttons));

    let home = case("oversized-css");
    let dir = home.join("gtk-4.0");
    let mut css = "@define-color success_color #00ff00;\n".to_owned();
    css.extend(std::iter::repeat_n(' ', 1024 * 1024));
    write(&dir.join("gtk.css"), &css);
    let appearance = read_gtk4_appearance(&home);
    assert!(!appearance.present);
    assert!(appearance.colors.is_none());
}

#[test]
fn relative_and_parent_paths_are_rejected() {
    assert_eq!(
        read_gtk4_appearance(Path::new("relative/config")),
        Gtk4Appearance::default()
    );
    let home = case("parent-component");
    write_gtk4(&home, "[Settings]\ngtk-decoration-layout=:close\n", "");
    let with_parent = home.join("gtk-4.0").join("..");
    let appearance = read_gtk4_appearance(&with_parent);
    assert!(!appearance.present);
    assert!(default_buttons(&appearance.buttons));
}

#[cfg(unix)]
#[test]
fn symlinks_directories_and_fifos_are_rejected_without_hanging() {
    use std::os::unix::fs::symlink;

    use rustix::fs::{CWD, FileType, Mode, makedev, mknodat};

    let outside = case("safe-outside");
    let outside_dir = outside.join("gtk-4.0");
    write(
        &outside_dir.join("settings.ini"),
        "[Settings]\ngtk-decoration-layout=:close\n",
    );

    // Symlinked gtk-4.0 directory is rejected.
    let home = case("safe-symlink-dir");
    fs::create_dir_all(&home).expect("create config home");
    symlink(&outside_dir, home.join("gtk-4.0")).expect("symlink gtk-4.0 dir");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());

    // Symlinked final file is rejected.
    let home = case("safe-symlink-file");
    let gtk4 = home.join("gtk-4.0");
    fs::create_dir_all(&gtk4).expect("create gtk4 dir");
    symlink(outside_dir.join("settings.ini"), gtk4.join("settings.ini"))
        .expect("symlink settings.ini");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());

    // Symlinked config_home component is rejected.
    let home = case("safe-symlink-home");
    let real_home = home.join("real");
    write_gtk4(&real_home, "[Settings]\ngtk-decoration-layout=:close\n", "");
    let linked_home = home.join("linked");
    symlink(&real_home, &linked_home).expect("symlink config home");
    assert_eq!(
        read_gtk4_appearance(&linked_home),
        Gtk4Appearance::default()
    );

    // Directory where settings.ini is expected is rejected.
    let home = case("safe-dir-file");
    let gtk4 = home.join("gtk-4.0");
    fs::create_dir_all(gtk4.join("settings.ini")).expect("create settings.ini directory");
    assert!(!read_gtk4_appearance(&home).present);

    // FIFO where settings.ini is expected is rejected without blocking.
    let home = case("safe-fifo");
    let gtk4 = home.join("gtk-4.0");
    fs::create_dir_all(&gtk4).expect("create gtk4 dir");
    mknodat(
        CWD,
        gtk4.join("settings.ini"),
        FileType::Fifo,
        Mode::RUSR | Mode::WUSR,
        makedev(0, 0),
    )
    .expect("create fifo");
    assert_eq!(read_gtk4_appearance(&home), Gtk4Appearance::default());
}

#[cfg(feature = "widget")]
mod widget_tests {
    use iced::Element;
    use iced::window;

    use super::*;
    use iced_headerbar::{HEADER_HEIGHT, HeaderBar};

    #[derive(Clone, Debug)]
    enum DirectMessage {
        Drag,
        Minimize,
        Maximize,
        Close,
    }

    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    enum WindowMessage {
        Drag(window::Id),
        Minimize(window::Id),
        Maximize(window::Id),
        Close(window::Id),
    }

    #[test]
    fn header_bar_builds_views_with_and_without_callbacks() {
        assert!((HEADER_HEIGHT - 40.0).abs() < f32::EPSILON);
        let id = window::Id::unique();
        let layout = WindowButtonLayout::default();
        let view: Element<'static, DirectMessage> = HeaderBar::new("Title", id, layout.clone())
            .radius(8.0)
            .on_drag(DirectMessage::Drag)
            .on_minimize(DirectMessage::Minimize)
            .on_maximize(DirectMessage::Maximize)
            .on_close(DirectMessage::Close)
            .view();
        let _ = view;

        let view: Element<'static, WindowMessage> = HeaderBar::new("Title", id, layout.clone())
            .radius(8.0)
            .on_drag(WindowMessage::Drag)
            .on_minimize(WindowMessage::Minimize)
            .on_maximize(WindowMessage::Maximize)
            .on_close(WindowMessage::Close)
            .view();
        let _ = view;

        let view: Element<'static, DirectMessage> = HeaderBar::new("Title", id, layout).view();
        let _ = view;
    }

    #[test]
    fn header_bar_accepts_partial_callbacks() {
        let id = window::Id::unique();
        let layout = WindowButtonLayout {
            left: vec![WindowButton::Close],
            right: Vec::new(),
        };
        let view: Element<'static, DirectMessage> = HeaderBar::new("Title", id, layout)
            .on_close(DirectMessage::Close)
            .view();
        let _ = view;
    }
}

#[cfg(feature = "widget")]
mod theme_tests {
    use iced::Theme;

    use super::*;
    use iced_headerbar::iced_theme;

    fn colors() -> Gtk4Colors {
        Gtk4Colors {
            background: "#0a0b0c".to_owned(),
            foreground: "#eeeeee".to_owned(),
            primary: "#ff0000".to_owned(),
            success: "#00ff00".to_owned(),
            warning: "#ffff00".to_owned(),
            error: "#0000ff".to_owned(),
        }
    }

    #[test]
    fn complete_colors_produce_custom_gtk4_theme() {
        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: Some(colors()),
            ..Gtk4Appearance::default()
        };
        let theme = iced_theme(&appearance);
        assert_eq!(theme.to_string(), "gtk4");
        let palette = theme.palette();
        assert_eq!(palette.background, iced::Color::from_rgb8(0x0a, 0x0b, 0x0c));
        assert_eq!(palette.text, iced::Color::from_rgb8(0xee, 0xee, 0xee));
        assert_eq!(palette.primary, iced::Color::from_rgb8(0xff, 0x00, 0x00));
        assert_eq!(palette.success, iced::Color::from_rgb8(0x00, 0xff, 0x00));
        assert_eq!(palette.warning, iced::Color::from_rgb8(0xff, 0xff, 0x00));
        assert_eq!(palette.danger, iced::Color::from_rgb8(0x00, 0x00, 0xff));
    }

    #[test]
    fn fallback_uses_dark_by_default_and_light_for_present_light() {
        assert_eq!(iced_theme(&Gtk4Appearance::default()), Theme::Dark);

        let light = Gtk4Appearance {
            present: true,
            dark: false,
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&light), Theme::Light);

        let dark = Gtk4Appearance {
            present: true,
            dark: true,
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&dark), Theme::Dark);

        let absent_light = Gtk4Appearance {
            present: false,
            dark: false,
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&absent_light), Theme::Dark);
    }

    #[test]
    fn invalid_custom_colors_fall_back_to_present_or_dark() {
        let invalid = Gtk4Colors {
            background: "not-a-color".to_owned(),
            ..colors()
        };
        let appearance = Gtk4Appearance {
            present: true,
            dark: false,
            colors: Some(invalid.clone()),
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&appearance), Theme::Light);

        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: Some(invalid),
            ..Gtk4Appearance::default()
        };
        assert_eq!(iced_theme(&appearance), Theme::Dark);
    }

    #[test]
    fn custom_theme_accepts_short_hex_and_alpha() {
        let appearance = Gtk4Appearance {
            present: true,
            dark: true,
            colors: Some(Gtk4Colors {
                background: "#abc".to_owned(),
                foreground: "#11223344".to_owned(),
                ..colors()
            }),
            ..Gtk4Appearance::default()
        };
        let palette = iced_theme(&appearance).palette();
        assert_eq!(palette.background, iced::Color::from_rgb8(0xaa, 0xbb, 0xcc));
        assert_eq!(
            palette.text,
            iced::Color::from_rgba8(0x11, 0x22, 0x33, 0x44 as f32 / 255.0)
        );
    }
}
