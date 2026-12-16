// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Simone Camito (Zibo) and contributors
// Copyright (C) 2026 skea999
//
// Ported from ashell `src/config.rs` tests at pinned post-tag snapshot
// `0.12.1-171-g650887e` (base tag `0.12.1`; upstream manifest version
// `0.12.1`), commit 650887e71225320d6602e089dc1d228602e1aee9; adapted to the
// public validator API.
//
//! Ported upstream `config.rs` tests, adapted to the public validator API.

use ashell_validate::config::{
    BackgroundLevel, ColorRef, Config, FontSizeScale, MarginSize, ModuleDefaultStyle, ModuleName,
    ModulesAppearance, NetworkBackend, PaletteColor, Shade, SpaceSize, parse,
};

fn parse_config(source: &str) -> Config {
    parse(source).expect("parse config").0
}

#[test]
fn style_defaults_keep_current_look() {
    let appearance = parse_config("").appearance;
    assert_eq!(appearance.bar.border.width, 0.0);
    assert_eq!(
        appearance.bar.border.color,
        ColorRef::Palette(PaletteColor::Background(Some(BackgroundLevel::Strong)))
    );
    assert_eq!(appearance.modules, ModulesAppearance::default());
}

#[test]
fn network_backend_defaults_to_auto_and_parses_disabled() {
    assert_eq!(
        parse_config("").settings.network_backend,
        NetworkBackend::Auto
    );
    assert_eq!(
        parse_config("[settings]\nnetwork_backend = \"disabled\"")
            .settings
            .network_backend,
        NetworkBackend::Disabled
    );
}

#[test]
fn parses_issue_example() {
    let modules = parse_config(
        r##"
        [appearance.bar]
        border = { width = 1, color = "background.strong" }

        [appearance.modules.default]
        radius = "lg"
        padding = "none"
        border = { width = 1, color = "background.strong" }
        background = "background"

        [appearance.modules.group]
        radius = "md"
        padding = "xxs"
        border = { width = 1, color = "primary" }
        background = "background.weak"
        spacing = "xs"

        [appearance.modules.system_info]
        spacing = "xs"
        radius = "md"
        border = { width = 1, color = "#414868" }
        text_color = "primary"

        [appearance.modules.workspaces]
        font_size = "sm"

        [appearance.modules.custom.my_custom_module]
        font_size = "lg"
        "##,
    )
    .appearance
    .modules;

    assert_eq!(
        modules.default.background,
        Some(ColorRef::Palette(PaletteColor::Background(None)))
    );
    assert_eq!(
        modules.group.border.unwrap().color,
        ColorRef::Palette(PaletteColor::Primary(Shade::Base))
    );
    assert_eq!(
        modules.group.spacing,
        Some(MarginSize::SpaceSize(SpaceSize::Xs))
    );

    let system_info = modules.overrides[&ModuleName::SystemInfo];
    assert_eq!(
        system_info.border.unwrap().color,
        ColorRef::Hex(hex_color::HexColor::rgb(0x41, 0x48, 0x68))
    );
    assert_eq!(
        system_info.text_color,
        Some(ColorRef::Palette(PaletteColor::Primary(Shade::Base)))
    );
    assert_eq!(system_info.font_size, None);
    assert_eq!(
        modules.overrides[&ModuleName::Workspaces].font_size,
        Some(FontSizeScale::Sm)
    );
    assert_eq!(
        modules.overrides[&ModuleName::Custom("my_custom_module".into())].font_size,
        Some(FontSizeScale::Lg)
    );
}

#[test]
fn border_fields_default_individually() {
    let bar = parse_config("[appearance.bar]\nborder = { width = 2 }")
        .appearance
        .bar;
    assert_eq!(bar.border.width, 2.0);
    assert_eq!(
        bar.border.color,
        ColorRef::Palette(PaletteColor::Background(Some(BackgroundLevel::Strong)))
    );
}

#[test]
fn negative_border_width_falls_back_to_zero() {
    let (config, _, warnings) =
        parse("[appearance.modules.default]\nborder = { width = -1 }").expect("parse config");

    assert_eq!(config.appearance.modules.default.border.unwrap().width, 0.0);
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("border.width"))
    );
}

#[test]
fn parses_palette_references() {
    let cases = [
        (
            "background",
            ColorRef::Palette(PaletteColor::Background(None)),
        ),
        (
            "background.weakest",
            ColorRef::Palette(PaletteColor::Background(Some(BackgroundLevel::Weakest))),
        ),
        (
            "background.neutral",
            ColorRef::Palette(PaletteColor::Background(Some(BackgroundLevel::Neutral))),
        ),
        (
            "background.strongest",
            ColorRef::Palette(PaletteColor::Background(Some(BackgroundLevel::Strongest))),
        ),
        (
            "primary.weak",
            ColorRef::Palette(PaletteColor::Primary(Shade::Weak)),
        ),
        (
            "success",
            ColorRef::Palette(PaletteColor::Success(Shade::Base)),
        ),
        (
            "warning.strong",
            ColorRef::Palette(PaletteColor::Warning(Shade::Strong)),
        ),
        (
            "danger.weak",
            ColorRef::Palette(PaletteColor::Danger(Shade::Weak)),
        ),
        ("text", ColorRef::Palette(PaletteColor::Text)),
    ];
    for (name, expected) in cases {
        let config = parse_config(&format!(
            "[appearance.modules.default]\nbackground = \"{name}\""
        ));
        assert_eq!(
            config.appearance.modules.default.background,
            Some(expected),
            "{name}"
        );
    }
}

#[test]
fn rejects_unknown_colors() {
    for color in [
        "accent",
        "primary.base",
        "primary.strongest",
        "background.base",
        "text.weak",
        "#zzzzzz",
    ] {
        let source = format!("[appearance.modules.default]\nbackground = \"{color}\"");
        assert!(parse(&source).is_err(), "{color} should be rejected");
    }
}

#[test]
fn rejects_unknown_font_size() {
    assert!(parse("[appearance.modules.tray]\nfont_size = \"huge\"").is_err());
}

#[test]
fn module_overrides_use_section_names() {
    let error = |source: &str| parse(source).unwrap_err().message().to_owned();

    assert_eq!(
        error("[appearance.modules.SystemInfo]"),
        "unknown module `SystemInfo` in [appearance.modules], use `system_info`"
    );
    assert!(error("[appearance.modules.my_module]").contains("`custom.my_module`"));
}

#[test]
fn custom_overrides_stay_apart_from_builtins() {
    let modules = parse_config(
        r#"
        [appearance.modules.tray]
        font_size = "sm"

        [appearance.modules.custom.tray]
        font_size = "lg"

        [appearance.modules.custom.default]
        font_size = "xs"
        "#,
    )
    .appearance
    .modules;

    assert_eq!(
        modules.overrides[&ModuleName::Tray].font_size,
        Some(FontSizeScale::Sm)
    );
    assert_eq!(
        modules.overrides[&ModuleName::Custom("tray".into())].font_size,
        Some(FontSizeScale::Lg)
    );
    assert_eq!(
        modules.overrides[&ModuleName::Custom("default".into())].font_size,
        Some(FontSizeScale::Xs)
    );
    assert_eq!(modules.default, ModuleDefaultStyle::default());
}

#[test]
fn reports_options_outside_their_table() {
    let (_, unknown, _) = parse(
        r#"
        [appearance.modules.default]
        font_size = "sm"
        spacing = "xs"
        "#,
    )
    .expect("parse config");

    assert_eq!(
        unknown,
        [
            "appearance.modules.default.font_size",
            "appearance.modules.default.spacing",
        ]
    );
}

#[test]
fn syntax_error_is_a_parse_error() {
    assert!(parse("position = \"unterminated").is_err());
    assert!(parse("[bar").is_err());
    assert!(parse("position = 5").is_err());
}
