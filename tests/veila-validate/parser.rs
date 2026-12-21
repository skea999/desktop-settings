//! Library-level Veila schema and semantic validation tests.

use std::fs;

use veila_validate::{MAX_INCLUDE_FILES, SCHEMA_VERSION, validate_content};

#[path = "../support/validator.rs"]
mod support;

use support::{fixture, read_text as read, temp_root};

fn fixture_path(name: &str) -> std::path::PathBuf {
    fixture("veila-validate", name)
}

#[test]
fn schema_version_is_pinned() {
    assert_eq!(SCHEMA_VERSION, "0.6.0");
}

#[test]
fn full_fixture_covers_schema_without_errors() {
    let report = validate_content(&read(&fixture_path("valid-full.toml")), None);
    assert!(report.valid, "errors: {:?}", report.errors);
    assert!(report.errors.is_empty());
}

#[test]
fn empty_document_uses_defaults() {
    let report = validate_content("", None);
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn bundled_theme_name_is_accepted_without_asset_files() {
    let report = validate_content(&read(&fixture_path("valid-minimal.toml")), None);
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn unknown_keys_are_warnings_and_keep_document_valid() {
    let report = validate_content(&read(&fixture_path("unknown-key.toml")), None);
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 2, "{:?}", report.warnings);
    let messages: Vec<String> = report
        .warnings
        .iter()
        .map(|issue| issue.message.clone())
        .collect();
    assert!(
        messages
            .iter()
            .any(|message| message.contains("unknown_bg"))
    );
    assert!(messages.iter().any(|message| message.contains("accent")));
}

#[test]
fn invalid_color_is_reported() {
    let report = validate_content(&read(&fixture_path("invalid-color.toml")), None);
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("background.color")
            && issue.message.contains("unsupported color")
    }));
}

#[test]
fn color_formats_match_upstream_rules() {
    let valid = [
        "\"#181E2A\"",
        "\"#181E2ACC\"",
        "[24, 30, 42]",
        "[24, 30, 42, 180]",
        "\"rgb(96, 164, 255)\"",
        "\"rgba(96, 164, 255, 0.5)\"",
        "\"rgba(96, 164, 255, 50%)\"",
        "\"rgba(96, 164, 255, 128)\"",
    ];
    for color in valid {
        let report = validate_content(&format!("[background]\ncolor = {color}\n"), None);
        assert!(report.valid, "{color}: {:?}", report.errors);
    }
    let invalid = [
        "\"#12345\"",
        "\"#GGGGGG\"",
        "[1, 2]",
        "[1, 2, 256]",
        "[-1, 2, 3]",
        "[1, 2, 3, 4, 5]",
        "\"rgb(1, 2)\"",
        "\"rgba(1, 2, 3, 2.0)\"",
        "\"rgba(1, 2, 3, 120%)\"",
    ];
    for color in invalid {
        let report = validate_content(&format!("[background]\ncolor = {color}\n"), None);
        assert!(!report.valid, "{color} should fail");
    }
}

#[test]
fn leading_plus_color_components_are_rejected() {
    for color in [
        "\"#+12345\"",
        "\"#+1234567\"",
        "\"rgb(+1, 2, 3)\"",
        "\"rgba(1, 2, +3, 1)\"",
        "\"rgba(1, 2, 3, +1)\"",
        "\"rgba(1, 2, 3, +50%)\"",
        "\"rgba(1, 2, 3, +0.5)\"",
    ] {
        let report = validate_content(&format!("[background]\ncolor = {color}\n"), None);
        assert!(!report.valid, "{color} should fail");
    }
}

#[test]
fn invalid_enum_is_reported() {
    let report = validate_content(&read(&fixture_path("invalid-enum.toml")), None);
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("background.mode") && issue.message.contains("invalid value")
    }));
}

#[test]
fn idle_range_is_validated() {
    let report = validate_content(&read(&fixture_path("invalid-idle.toml")), None);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("5..=86400"))
    );
    for seconds in [5, 86_400] {
        let report = validate_content(
            &format!("[idle]\nenabled = true\nlock_after_seconds = {seconds}\n"),
            None,
        );
        assert!(report.valid, "{seconds}: {:?}", report.errors);
    }
}

#[test]
fn invalid_types_and_custom_constraints_are_reported() {
    let report = validate_content(&read(&fixture_path("invalid-type.toml")), None);
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("visuals.input.width")
            && issue.message.contains("expected integer")
    }));

    let report = validate_content(&read(&fixture_path("invalid-fingerprint.toml")), None);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| { issue.path.as_deref() == Some("fingerprint.max_failed_attempts") })
    );

    let report = validate_content("[weather]\nlatitude = 100000.0\nlongitude = 0.0\n", None);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("out of range"))
    );
}

#[test]
fn theme_name_and_include_shape_are_validated() {
    let report = validate_content(&read(&fixture_path("invalid-theme-name.toml")), None);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("invalid theme name"))
    );

    let report = validate_content(&read(&fixture_path("invalid-include.toml")), None);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("include entries must be strings"))
    );

    let report = validate_content(&read(&fixture_path("invalid-syntax.toml")), None);
    assert!(!report.valid);
    assert!(report.errors[0].message.contains("invalid Veila TOML"));
}

#[test]
fn missing_unknown_theme_is_an_error() {
    let report = validate_content("theme = \"does_not_exist\"\n", None);
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("theme not found"))
    );
}

#[test]
fn user_theme_and_relative_include_layers_merge_and_report_unknowns() {
    let layers = fixture_path("layers");
    let config = layers.join("config.toml");
    let report = validate_content(&read(&config), Some(&layers));
    assert!(report.valid, "errors: {:?}", report.errors);
    let warnings = report
        .warnings
        .iter()
        .map(|issue| issue.message.clone())
        .collect::<Vec<_>>();
    assert!(
        warnings.iter().any(|message| message.contains("accent")),
        "{warnings:?}"
    );
}

#[test]
fn omitted_include_file_is_ignored_like_upstream() {
    let layers = fixture_path("layers");
    let report = validate_content("include = \"missing.toml\"\n", Some(&layers));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[test]
fn missing_required_background_output_fields_fail() {
    let report = validate_content("[[background.outputs]]\nname = \"eDP-1\"\n", None);
    assert!(!report.valid);
    assert!(report.errors.iter().any(|issue| {
        issue.path.as_deref() == Some("background.outputs[0].path")
            && issue.message.contains("missing required key")
    }));
}

#[test]
fn retired_flat_visual_keys_are_warnings() {
    let report = validate_content(
        "[visuals]\nclock_font_size = 1\ninput_radius = 99\nforeground = '#010203'\n",
        None,
    );
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 3);
}

#[test]
fn include_count_and_cumulative_bytes_are_capped() {
    let root = temp_root("veila-validate", "include-count");
    let names: Vec<String> = (0..=MAX_INCLUDE_FILES)
        .map(|index| format!("\"missing-{index}.toml\""))
        .collect();
    let source = format!("include = [{}]\n", names.join(", "));
    let report = validate_content(&source, Some(&root));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("too many include entries")),
        "{:?}",
        report.errors
    );

    let big = temp_root("veila-validate", "include-bytes");
    let mut names = Vec::new();
    for index in 0..5 {
        let name = format!("big-{index}.toml");
        fs::write(big.join(&name), vec![b'#'; 900 * 1024]).expect("write large include");
        names.push(format!("\"{name}\""));
    }
    let source = format!("include = [{}]\n", names.join(", "));
    let report = validate_content(&source, Some(&big));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("exceeds")),
        "{:?}",
        report.errors
    );
}

#[test]
fn include_and_theme_paths_are_confined_and_deduped() {
    let root = temp_root("veila-validate", "include-confinement");
    let parent = root.parent().expect("temp parent");
    let outside = parent.join(format!("outside-{}.toml", std::process::id()));
    fs::write(&outside, "[visuals.palette]\nforeground = \"#111111\"\n").expect("write outside");
    fs::write(
        root.join("colors.toml"),
        "[visuals.palette]\naccent = \"#bad\"\n",
    )
    .expect("write colors include");

    let report = validate_content(
        "include = [\"colors.toml\", \"./colors.toml\", \"sub/../colors.toml\"]\n",
        Some(&root),
    );
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);

    let report = validate_content("include = \"../outside.toml\"\n", Some(&root));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("escapes")),
        "{:?}",
        report.errors
    );

    let absolute_outside = format!("include = \"{}\"\n", outside.display());
    let report = validate_content(&absolute_outside, Some(&root));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("escapes")),
        "{:?}",
        report.errors
    );

    let absolute_inside = format!("include = \"{}\"\n", root.join("colors.toml").display());
    let report = validate_content(&absolute_inside, Some(&root));
    assert!(report.valid, "errors: {:?}", report.errors);

    let mut deep = root.join("deep");
    for index in 0..20 {
        deep = deep.join(format!("level{index}"));
    }
    fs::create_dir_all(&deep).expect("create deep dirs");
    fs::write(
        deep.join("leaf.toml"),
        "[visuals.palette]\nmuted = \"#222222\"\n",
    )
    .expect("write deep include");
    let deep_rel = (0..20)
        .map(|index| format!("level{index}"))
        .collect::<Vec<_>>()
        .join("/");
    let source = format!("include = \"deep/{deep_rel}/leaf.toml\"\n");
    let report = validate_content(&source, Some(&root));
    assert!(report.valid, "errors: {:?}", report.errors);

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        symlink(&outside, root.join("linked.toml")).expect("create include symlink");
        let report = validate_content("include = \"linked.toml\"\n", Some(&root));
        assert!(!report.valid);
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains("escapes")),
            "{:?}",
            report.errors
        );

        let themes = root.join("themes");
        fs::create_dir_all(&themes).expect("create themes dir");
        symlink(&outside, themes.join("evil.toml")).expect("create theme symlink");
        let report = validate_content("theme = \"evil\"\n", Some(&root));
        assert!(!report.valid);
        assert!(
            report
                .errors
                .iter()
                .any(|issue| issue.message.contains("escapes")),
            "{:?}",
            report.errors
        );

        let mut previous = outside.clone();
        for index in 0..45 {
            let link = root.join(format!("chain-{index}.toml"));
            symlink(&previous, &link).expect("create symlink chain");
            previous = link;
        }
        let report = validate_content("include = \"chain-44.toml\"\n", Some(&root));
        assert!(!report.valid, "deep symlink chain must fail");
    }
}

#[cfg(unix)]
#[test]
fn absolute_include_through_symlinked_config_root_is_confined() {
    use std::os::unix::fs::symlink;
    let base = temp_root("veila-validate", "symlink-root");
    let real = base.join("real");
    fs::create_dir_all(&real).expect("create real config dir");
    let link = base.join("link");
    symlink(&real, &link).expect("create config root symlink");
    fs::write(
        real.join("colors.toml"),
        "[visuals.palette]\naccent = \"#bad\"\n",
    )
    .expect("write in-root include");
    let source = format!("include = \"{}\"\n", link.join("colors.toml").display());
    let report = validate_content(&source, Some(&link));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    let report = validate_content(&source, Some(&real));
    assert!(report.valid, "errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);

    let missing_alias = format!("include = \"{}\"\n", link.join("missing.toml").display());
    let report = validate_content(&missing_alias, Some(&real));
    assert!(report.valid, "errors: {:?}", report.errors);
}

#[cfg(unix)]
#[test]
fn symlink_parent_traversal_cannot_escape_config_root() {
    use std::os::unix::fs::symlink;
    let base = temp_root("veila-validate", "symlink-dotdot");
    let root = base.join("cfg");
    let outside = base.join("outside");
    let outside_sub = outside.join("sub");
    fs::create_dir_all(&root).expect("create config root");
    fs::create_dir_all(&outside_sub).expect("create outside dir");
    fs::write(
        outside.join("secret.toml"),
        "[visuals.palette]\naccent = \"#bad\"\n",
    )
    .expect("write outside secret");
    symlink(&outside_sub, root.join("link")).expect("create link");

    let report = validate_content("include = \"link/../secret.toml\"\n", Some(&root));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("escapes")),
        "{:?}",
        report.errors
    );

    let report = validate_content("include = \"link/../missing.toml\"\n", Some(&root));
    assert!(!report.valid);
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("escapes")),
        "{:?}",
        report.errors
    );
}

#[test]
fn issue_lists_are_capped_with_truncation_marker() {
    let mut source = String::new();
    for index in 0..300 {
        source.push_str(&format!("unknown_key_{index} = {index}\n"));
    }
    let report = validate_content(&source, None);
    assert!(report.valid);
    assert_eq!(report.warnings.len(), 201);
    assert!(report.warnings[200].message.contains("truncated"));
    let value = serde_json::to_value(&report).expect("serialize report value");
    let entries = value.get("warnings").and_then(|v| v.as_array());
    assert_eq!(entries.map(Vec::len), Some(201));

    let mut outputs = String::new();
    for _ in 0..300 {
        outputs.push_str("[[background.outputs]]\nname = \"eDP-1\"\n");
    }
    let report = validate_content(&outputs, None);
    assert!(!report.valid);
    assert_eq!(report.errors.len(), 201);
    assert!(
        report
            .errors
            .last()
            .is_some_and(|issue| issue.message.contains("truncated"))
    );
    let value = serde_json::to_value(&report).expect("serialize report value");
    assert_eq!(
        value.get("errors").and_then(|v| v.as_array()).map(Vec::len),
        Some(201)
    );
}

#[test]
fn included_values_are_not_echoed_in_errors() {
    let root = temp_root("veila-validate", "include-leak");
    fs::write(
        root.join("bad.toml"),
        "[background]\nmode = \"SECRET_ENUM_MARKER\"\ncolor = \"SECRET_COLOR_MARKER\"\n",
    )
    .expect("write bad include");
    let report = validate_content("include = \"bad.toml\"\n", Some(&root));
    assert!(!report.valid);
    let rendered = format!("{:?}", report.errors);
    assert!(!rendered.contains("SECRET_ENUM_MARKER"), "{rendered}");
    assert!(!rendered.contains("SECRET_COLOR_MARKER"), "{rendered}");
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("invalid value")),
        "{:?}",
        report.errors
    );
    assert!(
        report
            .errors
            .iter()
            .any(|issue| issue.message.contains("unsupported color")),
        "{:?}",
        report.errors
    );

    fs::write(
        root.join("syntax.toml"),
        "[background]\nmode = SECRET_SYNTAX_MARKER\n",
    )
    .expect("write syntax include");
    let report = validate_content("include = \"syntax.toml\"\n", Some(&root));
    assert!(!report.valid);
    let rendered = format!("{:?}", report.errors);
    assert!(!rendered.contains("SECRET_SYNTAX_MARKER"), "{rendered}");
    assert!(rendered.contains("invalid TOML syntax"), "{rendered}");
}
