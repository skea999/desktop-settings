//! System feature configuration parsing, lossless edits, and direct apply.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use desktop_settings_core::fs::guard::MAX_CONFIG_BYTES;
use desktop_settings_core::system_config::{
    Feature, SYSTEM_CONFIG_PATH, SystemConfig, SystemConfigApplyError, SystemConfigError,
    apply_system_config, load_file, load_file_strict, update_feature, update_features,
};

fn fixture_dir(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("system-config")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create fixture dir");
    root
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[test]
fn missing_file_uses_safe_defaults() {
    let root = fixture_dir("missing");
    let path = root.join("config.yaml");

    let loaded = load_file(&path).expect("missing config loads defaults");
    assert_eq!(loaded.path, path);
    assert!(loaded.source.is_empty());
    assert_eq!(loaded.config, SystemConfig::defaults());
    for feature in Feature::ALL {
        assert_eq!(
            loaded.config.enabled(feature),
            feature != Feature::LegacyAwww,
            "default for {}",
            feature.key()
        );
    }
    assert!(!loaded.config.enabled(Feature::LegacyAwww));
    assert!(loaded.config.enabled(Feature::AwwwSession));
    assert!(loaded.config.enabled(Feature::Theming));
    assert!(loaded.config.enabled(Feature::Applications));
    assert_eq!(SYSTEM_CONFIG_PATH, "/etc/desktop-settings/config.yaml");

    let _ = fs::remove_dir_all(root);
}

#[test]
fn parse_known_features_and_preserve_unknown() {
    let source = "# top comment\ncustom:\n  nested: [1, 2]\nfeatures:\n  ashell: false\n  legacy_awww: true\n  future_feature: true\n  niri: true # keep\nother: value\n";
    let config = SystemConfig::parse(source).expect("parse config");

    assert!(!config.enabled(Feature::Ashell));
    assert!(config.enabled(Feature::Niri));
    assert!(config.enabled(Feature::LegacyAwww));
    assert!(config.enabled(Feature::Stasis));
    assert_eq!(config.features().len(), Feature::ALL.len());
}

#[test]
fn parse_rejects_bad_yaml_types_and_roots() {
    let invalid_yaml = SystemConfig::parse("features: [unterminated\n").expect_err("bad YAML");
    assert!(invalid_yaml.to_string().contains("invalid YAML"));

    let root_scalar = SystemConfig::parse("just a string\n").expect_err("root scalar");
    assert!(root_scalar.to_string().contains("root must be a mapping"));

    let features_list = SystemConfig::parse("features:\n  - ashell\n").expect_err("features list");
    assert!(
        features_list
            .to_string()
            .contains("features` must be a mapping")
    );

    let non_bool = SystemConfig::parse("features:\n  ashell: maybe\n").expect_err("non-bool");
    assert!(non_bool.to_string().contains("ashell"));
    assert!(non_bool.to_string().contains("true or false"));

    let multi = SystemConfig::parse("features:\n  ashell: true\n---\nfeatures:\n  niri: false\n")
        .expect_err("multiple docs");
    assert!(multi.to_string().contains("multiple YAML documents"));

    let empty = SystemConfig::parse("# comment only\n").expect("empty config");
    assert_eq!(empty, SystemConfig::defaults());

    let no_features = SystemConfig::parse("custom:\n  value: 1\n").expect("no features");
    assert_eq!(no_features, SystemConfig::defaults());
}

#[test]
fn update_feature_preserves_comments_unknown_keys_and_order() {
    let source = "# headline\ncustom:\n  nested:\n    keep: true\nextra: value\nfeatures:\n  # feature docs\n  ashell: true # inline comment\n  niri: true\n  future_feature: mystery\n  legacy_awww: false\ntrailer: 42\n";
    let rendered = update_feature(source, Feature::Ashell, false).expect("update ashell");
    assert!(rendered.starts_with("# headline\ncustom:\n  nested:\n    keep: true\nextra: value\nfeatures:\n  # feature docs\n  ashell: false # inline comment\n  niri: true\n  future_feature: mystery\n  legacy_awww: false\ntrailer: 42\n"), "{rendered}");

    let rendered = update_feature(&rendered, Feature::LegacyAwww, true).expect("update legacy");
    assert!(rendered.contains("  legacy_awww: true\n"), "{rendered}");
    assert!(rendered.contains("future_feature: mystery"));
    assert!(rendered.contains("trailer: 42"));

    let config = SystemConfig::parse(&rendered).expect("parse updated");
    assert!(!config.enabled(Feature::Ashell));
    assert!(config.enabled(Feature::LegacyAwww));
}

#[test]
fn update_feature_appends_missing_key_with_existing_indent() {
    let source = "features:\n    ashell: true\n    niri: true\n\n# trailing comment\nother: 1\n";
    let rendered = update_feature(source, Feature::LegacyAwww, true).expect("append feature");
    assert!(
        rendered.contains("    ashell: true\n    niri: true\n    legacy_awww: true\n"),
        "{rendered}"
    );
    assert!(
        rendered.contains("# trailing comment\nother: 1\n"),
        "{rendered}"
    );
    let config = SystemConfig::parse(&rendered).expect("parse");
    assert!(config.enabled(Feature::LegacyAwww));

    let empty_rendered = update_feature("", Feature::LegacyAwww, true).expect("empty source");
    assert!(empty_rendered.contains("features:\n  legacy_awww: true\n"));
    assert_eq!(SystemConfig::parse(&empty_rendered).unwrap(), {
        let mut config = SystemConfig::defaults();
        config.set(Feature::LegacyAwww, true);
        config
    });

    let other = update_feature("custom: true\n", Feature::Niri, false).expect("append features");
    assert!(other.starts_with("custom: true\nfeatures:\n  niri: false\n"));

    let flow =
        update_feature("features: { ashell: true }\n", Feature::Niri, false).expect("flow map");
    assert!(flow.contains("niri: false"), "{flow}");
    let flow_empty =
        update_feature("features: {}\n", Feature::LegacyAwww, true).expect("empty flow map");
    assert!(flow_empty.contains("legacy_awww: true"), "{flow_empty}");
}

#[test]
fn update_feature_handles_flow_trailing_comma_and_compact_entries() {
    let rendered =
        update_feature("features: { ashell: true, }\n", Feature::Niri, false).expect("flow comma");
    assert!(!rendered.contains(",,"), "{rendered}");
    let config = SystemConfig::parse(&rendered).expect("parse flow comma");
    assert!(config.enabled(Feature::Ashell));
    assert!(!config.enabled(Feature::Niri));

    for source in ["features: {\"ashell\":true}\n", "features: {ashell:true}\n"] {
        let rendered = update_feature(source, Feature::Ashell, false).expect("compact flow");
        let config = SystemConfig::parse(&rendered).expect("parse compact flow");
        assert!(!config.enabled(Feature::Ashell), "{source} -> {rendered}");
        assert!(rendered.contains("ashell"), "{rendered}");
    }
}

#[test]
fn update_feature_replaces_yaml_null_features_with_block_mapping() {
    for source in [
        "features: null\n",
        "features: ~\n",
        "features: Null # keep comment\n",
        "features: NULL\nextra: 1\n",
    ] {
        let config = SystemConfig::parse(source).expect("parse null features");
        assert_eq!(config, SystemConfig::defaults());

        let rendered = update_feature(source, Feature::LegacyAwww, true).expect("update null");

        let parsed = SystemConfig::parse(&rendered).expect("parse updated block");
        assert!(parsed.enabled(Feature::LegacyAwww), "{rendered}");
        assert!(rendered.starts_with("features:"), "{rendered}");
        assert!(rendered.contains("  legacy_awww: true"), "{rendered}");
        if source.contains("# keep comment") {
            assert!(rendered.contains("# keep comment"), "{rendered}");
        }
        if source.contains("extra: 1") {
            assert!(rendered.contains("extra: 1"), "{rendered}");
        }
    }

    let rendered = update_feature("features: ~\n", Feature::Niri, false).expect("update niri");
    let parsed = SystemConfig::parse(&rendered).expect("parse niri update");
    assert!(!parsed.enabled(Feature::Niri));
    assert!(rendered.contains("niri: false"), "{rendered}");
}

#[test]
fn update_feature_handles_root_null_and_empty_flow_documents() {
    for source in ["null\n", "~\n", "NULL\n"] {
        let rendered = update_feature(source, Feature::LegacyAwww, true).expect("update root null");
        let parsed = SystemConfig::parse(&rendered).expect("parse root null update");
        assert!(
            parsed.enabled(Feature::LegacyAwww),
            "{source} -> {rendered}"
        );
        assert!(
            rendered.contains("features:\n  legacy_awww: true\n"),
            "{rendered}"
        );
    }

    let commented = update_feature("# keep\nNull # inline\n", Feature::LegacyAwww, true)
        .expect("update commented root null");
    let parsed = SystemConfig::parse(&commented).expect("parse commented root null");
    assert!(parsed.enabled(Feature::LegacyAwww), "{commented}");
    assert!(commented.contains("# keep\n"), "{commented}");
    assert!(commented.contains("# inline"), "{commented}");

    let rendered =
        update_feature("{}\n", Feature::Niri, false).expect("update empty root flow map");
    let parsed = SystemConfig::parse(&rendered).expect("parse empty root flow update");
    assert!(!parsed.enabled(Feature::Niri), "{rendered}");
    assert!(rendered.contains("features"), "{rendered}");

    let commented = update_feature("{} # keep\n", Feature::LegacyAwww, true)
        .expect("update commented root flow");
    let parsed = SystemConfig::parse(&commented).expect("parse commented root flow");
    assert!(parsed.enabled(Feature::LegacyAwww), "{commented}");
    assert!(commented.contains("# keep"), "{commented}");
}

#[test]
fn update_feature_preserves_root_flow_and_nested_flow_mappings() {
    let source = "{custom: {keep: true}, features: {ashell: false, nested: {stay: 1}}} # note\n";
    let rendered = update_feature(source, Feature::Ashell, true).expect("update root flow");
    assert!(rendered.contains("custom: {keep: true}"), "{rendered}");
    assert!(rendered.contains("nested: {stay: 1}"), "{rendered}");
    assert!(rendered.contains("# note"), "{rendered}");
    let parsed = SystemConfig::parse(&rendered).expect("parse root flow update");
    assert!(parsed.enabled(Feature::Ashell), "{rendered}");

    let rendered =
        update_feature(&rendered, Feature::LegacyAwww, true).expect("add root flow feature");
    let parsed = SystemConfig::parse(&rendered).expect("parse root flow addition");
    assert!(parsed.enabled(Feature::LegacyAwww), "{rendered}");
    assert!(rendered.contains("custom: {keep: true}"), "{rendered}");
    assert!(rendered.contains("nested: {stay: 1}"), "{rendered}");

    let rendered = update_feature("{custom: {keep: true}}\n", Feature::Niri, false)
        .expect("add features to root flow");
    let parsed = SystemConfig::parse(&rendered).expect("parse root flow without features");
    assert!(!parsed.enabled(Feature::Niri), "{rendered}");
    assert!(rendered.contains("custom: {keep: true}"), "{rendered}");

    let rendered = update_feature("{features: null, custom: 1}\n", Feature::LegacyAwww, true)
        .expect("replace null features in root flow");
    let parsed = SystemConfig::parse(&rendered).expect("parse root flow null features");
    assert!(parsed.enabled(Feature::LegacyAwww), "{rendered}");
    assert!(rendered.contains("custom: 1"), "{rendered}");
}

#[test]
fn parse_rejects_quoted_null_scalars_but_accepts_unquoted_null() {
    for quoted in ["\"null\"", "\"Null\"", "\"NULL\"", "\"~\"", "'null'", "'~'"] {
        let root_source = format!("{quoted}\n");
        let error = SystemConfig::parse(&root_source).expect_err("quoted root null rejected");
        assert!(
            error.to_string().contains("root must be a mapping"),
            "{quoted}: {error}"
        );

        let features_source = format!("features: {quoted}\n");
        let error =
            SystemConfig::parse(&features_source).expect_err("quoted features null rejected");
        assert!(
            error.to_string().contains("`features` must be a mapping"),
            "{quoted}: {error}"
        );

        let flow_source = format!("{{features: {quoted}}}\n");
        let error =
            SystemConfig::parse(&flow_source).expect_err("quoted flow features null rejected");
        assert!(
            error.to_string().contains("`features` must be a mapping"),
            "{quoted}: {error}"
        );
    }

    for plain in ["null", "Null", "NULL", "~"] {
        let config = SystemConfig::parse(&format!("{plain}\n")).expect("plain root null");
        assert_eq!(config, SystemConfig::defaults());
        let config =
            SystemConfig::parse(&format!("features: {plain}\n")).expect("plain features null");
        assert_eq!(config, SystemConfig::defaults());
        let config = SystemConfig::parse(&format!("{{features: {plain}}}\n"))
            .expect("plain flow features null");
        assert_eq!(config, SystemConfig::defaults());
    }

    for quoted in [
        "features: \"null\"\n",
        "features: 'Null'\n",
        "{features: \"~\"}\n",
    ] {
        assert!(
            update_feature(quoted, Feature::Niri, false).is_err(),
            "quoted null must not be edited as a null mapping: {quoted:?}"
        );
    }
}

#[test]
fn update_feature_handles_utf8_bom_documents() {
    let block = "\u{feff}features:\n  ashell: true\n";
    let config = SystemConfig::parse(block).expect("parse bom block");
    assert!(config.enabled(Feature::Ashell));
    let rendered = update_feature(block, Feature::Niri, false).expect("edit bom block");
    assert_eq!(rendered.matches("features:").count(), 1, "{rendered:?}");
    assert!(rendered.starts_with('\u{feff}'), "{rendered:?}");
    let parsed = SystemConfig::parse(&rendered).expect("parse edited bom block");
    assert!(!parsed.enabled(Feature::Niri));
    assert!(parsed.enabled(Feature::Ashell));

    for source in ["\u{feff}null\n", "\u{feff}~\n"] {
        let rendered =
            update_feature(source, Feature::LegacyAwww, true).expect("edit bom root null");
        assert!(rendered.starts_with('\u{feff}'), "{rendered:?}");
        let parsed = SystemConfig::parse(&rendered).expect("parse edited bom root null");
        assert!(parsed.enabled(Feature::LegacyAwww), "{rendered:?}");
    }

    for source in [
        "\u{feff}{features: {ashell: true}}\n",
        "\u{feff}features: {ashell: true}\n",
    ] {
        let rendered = update_feature(source, Feature::Niri, false).expect("edit bom flow");
        assert!(rendered.starts_with('\u{feff}'), "{rendered:?}");
        let parsed = SystemConfig::parse(&rendered).expect("parse edited bom flow");
        assert!(!parsed.enabled(Feature::Niri), "{rendered:?}");
        assert!(parsed.enabled(Feature::Ashell), "{rendered:?}");
    }
}

#[test]
fn update_feature_preserves_multiword_plain_scalars_in_flow_maps() {
    let source = "features: {ashell: true, custom: hello world}\n";
    let rendered =
        update_feature(source, Feature::LegacyAwww, true).expect("add to flow multiword value");
    assert!(
        rendered.contains("custom: hello world, legacy_awww: true"),
        "{rendered}"
    );
    let parsed = SystemConfig::parse(&rendered).expect("parse flow multiword value");
    assert!(parsed.enabled(Feature::LegacyAwww));
    assert!(parsed.enabled(Feature::Ashell));

    let rendered = update_feature("{custom: hello world}\n", Feature::Niri, false)
        .expect("add features to root flow multiword value");
    assert!(
        rendered.contains("custom: hello world, features: {niri: false}"),
        "{rendered}"
    );
    let parsed = SystemConfig::parse(&rendered).expect("parse root flow multiword value");
    assert!(!parsed.enabled(Feature::Niri));

    let source = "{custom: hello world, features: {ashell: true}}\n";
    let rendered = update_feature(source, Feature::Ashell, false)
        .expect("edit root flow with multiword sibling");
    assert!(rendered.contains("custom: hello world"), "{rendered}");
    let parsed = SystemConfig::parse(&rendered).expect("parse root flow sibling");
    assert!(!parsed.enabled(Feature::Ashell));

    let source = "features: {ashell: true, custom: hello world } # keep\n";
    let rendered =
        update_feature(source, Feature::Niri, false).expect("edit flow with trailing comment");
    assert!(rendered.contains("custom: hello world"), "{rendered}");
    assert!(rendered.contains("# keep"), "{rendered}");
    let parsed = SystemConfig::parse(&rendered).expect("parse flow trailing comment");
    assert!(!parsed.enabled(Feature::Niri));
}

#[test]
fn update_feature_edits_multiline_flow_features() {
    let source = "features: {\n  ashell: false, # keep\n  nested: {value: true},\n}\n";
    let rendered = update_feature(source, Feature::Ashell, true).expect("update multiline flow");
    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(rendered.contains("nested: {value: true}"), "{rendered}");
    let parsed = SystemConfig::parse(&rendered).expect("parse multiline flow update");
    assert!(parsed.enabled(Feature::Ashell), "{rendered}");

    let rendered =
        update_feature(&rendered, Feature::Niri, false).expect("add multiline flow feature");
    let parsed = SystemConfig::parse(&rendered).expect("parse multiline flow addition");
    assert!(!parsed.enabled(Feature::Niri), "{rendered}");
    assert!(rendered.contains("# keep"), "{rendered}");
    assert!(rendered.contains("nested: {value: true}"), "{rendered}");

    let no_comma = "features: {\n  ashell: false\n}\n";
    let rendered =
        update_feature(no_comma, Feature::Niri, false).expect("add without trailing comma");
    let parsed = SystemConfig::parse(&rendered).expect("parse flow added without comma");
    assert!(!parsed.enabled(Feature::Niri), "{rendered}");
    assert!(!parsed.enabled(Feature::Ashell), "{rendered}");

    let compact = "features: {\n ashell:false,\n}\n";
    let rendered =
        update_feature(compact, Feature::Ashell, false).expect("normalize compact multiline flow");
    let parsed = SystemConfig::parse(&rendered).expect("parse compact multiline flow");
    assert!(!parsed.enabled(Feature::Ashell), "{rendered}");
    let rendered =
        update_feature(compact, Feature::Niri, false).expect("add to compact multiline flow");
    let parsed = SystemConfig::parse(&rendered).expect("parse compact multiline addition");
    assert!(!parsed.enabled(Feature::Niri), "{rendered}");

    let nested_root = "{\n  features: {\n    ashell: true,\n  },\n  custom: 1,\n}\n";
    let rendered = update_feature(nested_root, Feature::Ashell, false)
        .expect("update multiline root flow features");
    let parsed = SystemConfig::parse(&rendered).expect("parse multiline root flow");
    assert!(!parsed.enabled(Feature::Ashell), "{rendered}");
    assert!(rendered.contains("custom: 1"), "{rendered}");
}

#[test]
fn update_features_applies_only_changed_flags() {
    let source = "# keep\nfeatures:\n  ashell: true\n  niri: true\n";
    let mut target = SystemConfig::parse(source).unwrap();
    target.set(Feature::Ashell, false);
    target.set(Feature::LegacyAwww, true);
    let rendered = update_features(source, &target).expect("update multiple");
    let config = SystemConfig::parse(&rendered).expect("parse");
    assert!(!config.enabled(Feature::Ashell));
    assert!(config.enabled(Feature::LegacyAwww));
    assert!(rendered.contains("# keep\nfeatures:\n  ashell: false\n  niri: true\n"));
    assert_eq!(
        update_features(source, &SystemConfig::parse(source).unwrap()).unwrap(),
        source
    );
}

#[test]
fn load_file_enforces_file_safety_checks() {
    let root = fixture_dir("safety");
    let target = root.join("config.yaml");
    fs::write(&target, "features:\n  legacy_awww: true\n").expect("write target");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).expect("chmod target");
    let loaded = load_file(&target).expect("load safe override");
    assert!(loaded.config.enabled(Feature::LegacyAwww));

    let link = root.join("link.yaml");
    symlink(&target, &link).expect("create symlink");
    let error = load_file(&link).expect_err("symlink rejected");
    assert!(
        matches!(error, SystemConfigError::Symlink { .. }),
        "{error}"
    );

    let directory = root.join("dir.yaml");
    fs::create_dir(&directory).expect("create dir");
    let error = load_file(&directory).expect_err("directory rejected");
    assert!(
        matches!(error, SystemConfigError::NotRegular { .. }),
        "{error}"
    );

    let writable = root.join("writable.yaml");
    fs::write(&writable, "features: {}\n").expect("write writable");
    fs::set_permissions(&writable, fs::Permissions::from_mode(0o666)).expect("chmod writable");
    let error = load_file(&writable).expect_err("writable rejected");
    assert!(
        matches!(error, SystemConfigError::Writable { .. }),
        "{error}"
    );

    let oversized = root.join("large.yaml");
    let file = fs::File::create(&oversized).expect("create large");
    file.set_len(desktop_settings_core::fs::guard::MAX_CONFIG_BYTES + 1)
        .expect("extend large");
    let error = load_file(&oversized).expect_err("oversized rejected");
    assert!(
        matches!(error, SystemConfigError::TooLarge { .. }),
        "{error}"
    );

    let bad_utf8 = root.join("bad-utf8.yaml");
    fs::write(&bad_utf8, [0xff, 0xfe]).expect("write bad utf8");
    fs::set_permissions(&bad_utf8, fs::Permissions::from_mode(0o644)).expect("chmod bad utf8");
    let error = load_file(&bad_utf8).expect_err("bad utf8 rejected");
    assert!(
        matches!(error, SystemConfigError::NotUtf8 { .. }),
        "{error}"
    );

    let parsed_error = {
        let invalid = root.join("invalid.yaml");
        fs::write(&invalid, "features:\n  ashell: nope\n").expect("write invalid");
        fs::set_permissions(&invalid, fs::Permissions::from_mode(0o644)).expect("chmod invalid");
        load_file(&invalid).expect_err("invalid yaml")
    };
    assert!(parsed_error.to_string().contains("ashell"));
    assert!(parsed_error.to_string().contains(&target_contains(&root)));

    if fs::metadata(&target).unwrap().uid() != 0 {
        let error = load_file_strict(&target).expect_err("non-root owner rejected");
        assert!(matches!(error, SystemConfigError::Owner { .. }), "{error}");
    }

    let _ = fs::remove_dir_all(root);
}

fn target_contains(root: &Path) -> String {
    root.display().to_string()
}

#[test]
fn default_asset_parses_and_matches_defaults() {
    let asset =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/desktop-settings-config.yaml");
    let source = fs::read_to_string(asset).expect("read default asset");
    let config = SystemConfig::parse(&source).expect("parse default asset");
    assert_eq!(config, SystemConfig::defaults());
    assert_eq!(config.render(), SystemConfig::defaults().render());
    assert!(source.contains("#"));
}

#[test]
fn direct_apply_creates_with_0644_backs_up_and_preserves_mode() {
    let root = fixture_dir("apply");
    let path = root.join("config.yaml");
    let proposed = b"features:\n  legacy_awww: true\n";

    let outcome = apply_system_config(&path, b"", proposed, false).expect("create system config");
    assert_eq!(fs::read(&path).unwrap(), proposed);
    assert_eq!(mode(&path), 0o644);
    assert!(outcome.backup.is_none(), "new file has no backup");
    assert_eq!(outcome.written, proposed.len());

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("chmod existing");
    let updated = b"features:\n  legacy_awww: true\n  niri: false\n";
    let outcome =
        apply_system_config(&path, proposed, updated, false).expect("update system config");
    assert_eq!(fs::read(&path).unwrap(), updated);
    assert_eq!(mode(&path), 0o600, "existing mode preserved");
    let backup = outcome.backup.expect("existing update backs up");
    assert_eq!(fs::read(backup).unwrap(), proposed);

    let error = apply_system_config(&path, b"stale", updated, false).expect_err("external change");
    assert!(matches!(error, SystemConfigApplyError::ExternalChange));
    assert_eq!(fs::read(&path).unwrap(), updated);

    let invalid = b"features:\n  ashell: 1\n";
    let error = apply_system_config(&path, updated, invalid, false).expect_err("invalid draft");
    assert!(matches!(
        error,
        SystemConfigApplyError::Config(SystemConfigError::Parse(_))
    ));
    assert_eq!(fs::read(&path).unwrap(), updated);

    let link = root.join("link.yaml");
    symlink(&path, &link).expect("create symlink");
    let error = apply_system_config(&link, updated, updated, false).expect_err("symlink target");
    assert!(matches!(
        error,
        SystemConfigApplyError::Config(SystemConfigError::Symlink { .. })
    ));
    assert_eq!(
        fs::read(&path).unwrap(),
        updated,
        "symlink target must stay untouched"
    );

    let _ = fs::remove_dir_all(root);
}

#[test]
fn direct_apply_overwrite_replaces_external_change_with_backup_and_preserves_mode() {
    let root = fixture_dir("apply-overwrite");
    let path = root.join("config.yaml");
    let staged = b"features:\n  legacy_awww: false\n";
    let external = b"features:\n  legacy_awww: true\n";
    let proposed = b"features:\n  niri: false\n";
    fs::write(&path, external).expect("write external change");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("chmod external");

    let outcome = apply_system_config(&path, staged, proposed, true).expect("overwrite");

    assert_eq!(fs::read(&path).unwrap(), proposed);
    assert_eq!(mode(&path), 0o600);
    let backup = outcome.backup.expect("overwrite backs up external content");
    assert_eq!(fs::read(backup).unwrap(), external);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn apply_system_config_rejects_oversized_proposed_and_leaves_target_untouched() {
    let root = fixture_dir("apply-oversized");
    let path = root.join("config.yaml");
    let original = b"features:\n  legacy_awww: false\n";
    fs::write(&path, original).expect("write target");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod target");
    let proposed = vec![b'a'; usize::try_from(MAX_CONFIG_BYTES).expect("fits") + 1];

    for overwrite in [false, true] {
        let error = apply_system_config(&path, original, &proposed, overwrite)
            .expect_err("oversized system config must fail");
        assert!(
            matches!(
                error,
                SystemConfigApplyError::Config(SystemConfigError::TooLarge { .. })
            ),
            "{error}"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn direct_apply_rejects_world_writable_existing_target_and_leaves_it_untouched() {
    let root = fixture_dir("apply-writable-target");
    let original = b"features:\n  legacy_awww: false\n";
    let proposed = b"features:\n  legacy_awww: true\n";
    for (name, target_mode) in [("world", 0o666), ("group", 0o660)] {
        let path = root.join(format!("{name}.yaml"));
        fs::write(&path, original).expect("write target");
        fs::set_permissions(&path, fs::Permissions::from_mode(target_mode)).expect("chmod target");

        let error = apply_system_config(&path, original, proposed, false)
            .expect_err("writable target must be rejected");
        assert!(
            matches!(
                error,
                SystemConfigApplyError::Config(SystemConfigError::Writable { .. })
            ),
            "{error}"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(mode(&path), target_mode);
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn direct_apply_creates_traversable_parent_for_system_settings() {
    let root = fixture_dir("apply-missing-parent");
    let directory = root.join("desktop-settings");
    let path = directory.join("config.yaml");
    let proposed = b"features:\n  legacy_awww: true\n";

    apply_system_config(&path, b"", proposed, false).expect("create system settings");

    assert_eq!(mode(&directory), 0o755);
    assert_eq!(mode(&path), 0o644);
    assert_eq!(fs::read(&path).unwrap(), proposed);
    let _ = fs::remove_dir_all(root);
}
