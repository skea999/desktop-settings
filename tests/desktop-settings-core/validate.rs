//! Subprocess validation orchestration with fake validators.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use desktop_settings_core::fs::guard::MAX_CONFIG_BYTES;
use desktop_settings_core::validate::{
    GREETD_SCHEMA_VERSION, RAFFI_SCHEMA_VERSION, ValidationError, ValidationLimits,
    validate_ashell, validate_ashell_with, validate_greetd, validate_greetd_with, validate_niri,
    validate_niri_draft, validate_niri_draft_with, validate_raffi, validate_raffi_with,
    validate_stasis, validate_stasis_with, validate_veila, validate_veila_draft,
    validate_veila_with,
};

fn fake(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/desktop-settings-core/fixtures/fake-bin")
        .join(name)
}

fn test_root(name: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("validate")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("create test root");
    directory
}

#[cfg(unix)]
fn write_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;

    std::fs::write(path, body).expect("write script");
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod script");
}

#[cfg(unix)]
fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn niri_if_available() -> Option<PathBuf> {
    let output = std::process::Command::new("niri").arg("--version").output();
    if output.is_ok_and(|output| output.status.success()) {
        return Some(PathBuf::from("niri"));
    }
    None
}

fn kdl_quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn assert_niri_draft_valid(niri: &Path, config_path: &Path, draft: &[u8], original: &[u8]) {
    let report = validate_niri_draft(niri, config_path, draft).expect("run niri validate");
    assert!(report.is_valid(), "stderr: {}", report.stderr);
    assert_eq!(std::fs::read(config_path).expect("read original"), original);
}

#[cfg(unix)]
#[test]
fn niri_draft_rewrites_top_level_relative_includes_in_private_temp() {
    use std::fs;

    let root = test_root("niri-draft-includes");
    let config_dir = root.join("config dir");
    fs::create_dir_all(config_dir.join("nested")).expect("create config dir");
    let config_path = config_dir.join("config.kdl");
    let original = b"// on-disk original\nlayout {\n    gaps 1\n}\n";
    fs::write(&config_path, original).expect("write original config");
    let nested_path = config_dir.join("nested/outer.kdl");
    let nested = b"include \"inner.kdl\"\n// nested untouched\n";
    fs::write(&nested_path, nested).expect("write nested include");
    let draft = br#"// keep comment
include "extra.kdl" // trailing comment
include "nested/outer.kdl"
include "/usr/share/niri/base.kdl"
include "sp ace/extra \"quoted\".kdl"
layout {
    gaps 8
}
"#;
    let capture = root.join("captured.kdl");
    let meta = root.join("meta.txt");
    let path_marker = root.join("temp-path.txt");
    let script = root.join("niri-capture.sh");
    let body = format!(
        "#!/bin/sh\nset -eu\n[ \"$1\" = validate ] && [ \"$2\" = -c ] || exit 2\nprintf '%s' \"$3\" > {}\ncat \"$3\" > {}\nprintf '%s %s\\n' \"$(stat -c '%a' \"$3\")\" \"$(stat -c '%a' \"$(dirname \"$3\")\")\" > {}\n",
        shell_quote(&path_marker),
        shell_quote(&capture),
        shell_quote(&meta),
    );
    write_script(&script, &body);

    let report = validate_niri_draft(&script, &config_path, draft).expect("run validator");

    assert!(report.is_valid());
    let base = if config_dir.is_absolute() {
        config_dir.clone()
    } else {
        std::env::current_dir().expect("cwd").join(&config_dir)
    };
    let expected = format!(
        "// keep comment\ninclude \"{0}/extra.kdl\" // trailing comment\ninclude \"{0}/nested/outer.kdl\"\ninclude \"/usr/share/niri/base.kdl\"\ninclude \"{0}/sp ace/extra \\\"quoted\\\".kdl\"\nlayout {{\n    gaps 8\n}}\n",
        base.display(),
    );
    assert_eq!(
        fs::read_to_string(&capture).expect("read captured draft"),
        expected
    );
    assert_eq!(
        fs::read_to_string(&meta)
            .expect("read modes")
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["600", "700"]
    );
    assert_eq!(fs::read(&config_path).expect("read original"), original);
    assert_eq!(fs::read(&nested_path).expect("read nested"), nested);
    let temp_path = PathBuf::from(fs::read_to_string(&path_marker).expect("read temp path"));
    assert!(!temp_path.exists(), "temp draft leaked");
    assert!(
        !temp_path.parent().expect("temp parent").exists(),
        "temp directory leaked"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn niri_draft_validates_relative_nested_absolute_and_quoted_includes() {
    use std::fs;

    let Some(niri) = niri_if_available() else {
        return;
    };
    let root = test_root("niri-real-includes");
    let config_dir = root.join("config dir");
    fs::create_dir_all(config_dir.join("nested")).expect("create nested dir");
    fs::create_dir_all(config_dir.join("sp ace")).expect("create space dir");
    let config_path = config_dir.join("config.kdl");
    let original = b"// on-disk original\nlayout {\n    gaps 1\n}\n";
    fs::write(&config_path, original).expect("write original config");
    let included = [
        (config_dir.join("extra.kdl"), "prefer-no-csd\n"),
        (
            config_dir.join("nested/outer.kdl"),
            "include \"inner.kdl\"\n",
        ),
        (
            config_dir.join("nested/inner.kdl"),
            "environment {\n    FERALOS_TEST \"ok\"\n}\n",
        ),
        (
            config_dir.join("sp ace/extra \"quoted\".kdl"),
            "cursor {\n    xcursor-size 24\n}\n",
        ),
        (root.join("absolute target.kdl"), "prefer-no-csd\n"),
    ];
    for (path, contents) in &included {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create include parent");
        }
        fs::write(path, contents).expect("write include");
    }
    let absolute = root.join("absolute target.kdl");
    let draft = format!(
        "// draft comment\ninclude \"extra.kdl\"\ninclude \"nested/outer.kdl\"\ninclude {}\ninclude \"sp ace/extra \\\"quoted\\\".kdl\"\nlayout {{\n    gaps 8\n}}\n",
        kdl_quote(absolute.to_str().expect("absolute utf-8 path"))
    );

    assert_niri_draft_valid(&niri, &config_path, draft.as_bytes(), original);

    for (path, contents) in &included {
        fs::write(path, b"draw-behind-window\n").expect("write invalid include");
        let report =
            validate_niri_draft(&niri, &config_path, draft.as_bytes()).expect("run niri validate");
        assert!(
            !report.is_valid(),
            "invalid included content was accepted: {}",
            path.display()
        );
        assert_eq!(report.exit_code, Some(1));
        fs::write(path, contents).expect("restore include");
    }
    assert_eq!(fs::read(&config_path).expect("read original"), original);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn feralos_niri_fixture_validates_with_absolute_include() {
    use std::fs;

    let Some(niri) = niri_if_available() else {
        return;
    };
    let root = test_root("feralos-niri");
    let config_path = root.join("config.kdl");
    let original = b"// original\nlayout {\n    gaps 1\n}\n";
    fs::write(&config_path, original).expect("write original");
    let base_fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/desktop-settings-model/fixtures/feralos-niri-base.kdl");
    let base_fixture = fs::canonicalize(&base_fixture).expect("canonicalize base fixture");
    let base_before = fs::read(&base_fixture).expect("read base fixture");
    let config_text = include_str!("../desktop-settings-model/fixtures/feralos-niri-config.kdl");
    assert!(config_text.contains("include \"/usr/share/niri/base.kdl\""));
    let include_line = format!(
        "include {}",
        kdl_quote(base_fixture.to_str().expect("base path utf-8"))
    );
    let draft = config_text.replace("include \"/usr/share/niri/base.kdl\"", &include_line);
    assert_ne!(draft, config_text);

    assert_niri_draft_valid(&niri, &config_path, draft.as_bytes(), original);
    assert_eq!(
        fs::read(&base_fixture).expect("read base fixture"),
        base_before
    );
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn niri_draft_timeout_cleans_temp_and_keeps_original() {
    use std::fs;

    let root = test_root("niri-draft-timeout");
    let config_path = root.join("config.kdl");
    let original = b"// original\nlayout {\n    gaps 1\n}\n";
    fs::write(&config_path, original).expect("write original");
    fs::write(root.join("extra.kdl"), b"prefer-no-csd\n").expect("write include");
    let marker = root.join("temp-path.txt");
    let script = root.join("niri-slow.sh");
    let body = format!(
        "#!/bin/sh\nprintf '%s' \"$3\" > {}\nsleep 5\n",
        shell_quote(&marker)
    );
    write_script(&script, &body);
    let limits = ValidationLimits {
        timeout: Duration::from_millis(100),
        output_limit: 1024,
    };

    let error = validate_niri_draft_with(
        &script,
        &config_path,
        b"include \"extra.kdl\"\nlayout {\n    gaps 8\n}\n",
        limits,
    )
    .expect_err("validator must time out");

    assert!(matches!(error, ValidationError::Timeout { .. }));
    let temp_path = PathBuf::from(fs::read_to_string(&marker).expect("read temp path"));
    assert!(!temp_path.exists(), "temp draft leaked after timeout");
    assert!(
        !temp_path.parent().expect("temp parent").exists(),
        "temp directory leaked after timeout"
    );
    assert_eq!(fs::read(&config_path).expect("read original"), original);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ashell_accepts_a_private_temp_file() {
    let report =
        validate_ashell(&fake("ashell-ok.sh"), b"position = \"Top\"\n").expect("run validator");

    assert!(report.is_valid());
    assert_eq!(report.exit_code, Some(0));
    assert!(report.stdout.contains("\"valid\":true"));
}

#[test]
fn ashell_reads_the_private_draft_and_cleans_it_up() {
    let report =
        validate_ashell(&fake("ashell-echo.sh"), b"position = \"Top\"\n").expect("run validator");
    let path = PathBuf::from(&report.stderr);

    assert_eq!(report.stdout, "position = \"Top\"\n");
    assert!(
        !path.exists(),
        "temp draft was not removed: {}",
        path.display()
    );
    assert!(!path.parent().expect("parent").exists());
}

#[test]
fn ashell_rejection_is_a_result_not_an_error() {
    let report = validate_ashell(&fake("ashell-invalid.sh"), b"").expect("run validator");

    assert!(!report.is_valid());
    assert_eq!(report.exit_code, Some(1));
    assert!(report.stdout.contains("boom"));
}

#[test]
fn niri_receives_validate_dash_c_and_the_path() {
    let report = validate_niri(&fake("niri-ok.sh"), b"layout {\n}\n").expect("run validator");

    assert!(report.is_valid());
}

#[test]
fn niri_rejection_keeps_stderr() {
    let report = validate_niri(&fake("niri-invalid.sh"), b"").expect("run validator");

    assert!(!report.is_valid());
    assert!(report.stderr.contains("bad config"));
}

#[test]
fn missing_validator_is_a_spawn_error() {
    let error = validate_ashell(&fake("does-not-exist"), b"").expect_err("spawn must fail");

    assert!(matches!(error, ValidationError::Spawn { .. }));
}

#[test]
fn greetd_schema_version_and_validator_round_trip() {
    assert_eq!(GREETD_SCHEMA_VERSION, "0.10.3");
    let valid = validate_greetd(
        &fake("validator-ok.sh"),
        b"[terminal]\nvt = 1\n[default_session]\ncommand = \"agreety\"\n",
    )
    .expect("greetd ok");
    assert!(valid.is_valid());
    assert_eq!(valid.exit_code, Some(0));
    assert!(valid.stdout.contains("\"valid\":true"));

    let rejected = validate_greetd(&fake("validator-invalid.sh"), b"").expect("greetd reject");
    assert!(!rejected.is_valid());
    assert_eq!(rejected.exit_code, Some(1));
    assert!(rejected.stdout.contains("boom"));

    let limits = ValidationLimits {
        timeout: Duration::from_millis(100),
        output_limit: 64 * 1024,
    };
    let timeout = validate_greetd_with(&fake("ashell-slow.sh"), b"", limits)
        .expect_err("greetd slow validator must time out");
    assert!(matches!(timeout, ValidationError::Timeout { .. }));
}

#[test]
fn raffi_schema_version_and_validator_round_trip() {
    assert_eq!(RAFFI_SCHEMA_VERSION, "0.27.0");
    let valid = validate_raffi(
        &fake("validator-ok.sh"),
        b"version: 1\ngeneral:\n  theme: dark\n",
    )
    .expect("raffi ok");
    assert!(valid.is_valid());
    assert_eq!(valid.exit_code, Some(0));
    assert!(valid.stdout.contains("\"valid\":true"));

    let invalid = validate_raffi(&fake("validator-invalid.sh"), b"").expect("raffi reject");
    assert_eq!(invalid.exit_code, Some(1));
    assert!(invalid.stdout.contains("boom"));
    assert!(!invalid.is_valid());

    let limits = ValidationLimits {
        timeout: Duration::from_millis(100),
        output_limit: 64 * 1024,
    };
    let timeout = validate_raffi_with(&fake("ashell-slow.sh"), b"", limits)
        .expect_err("raffi slow validator must time out");
    assert!(matches!(timeout, ValidationError::Timeout { .. }));
}

#[test]
fn veila_and_stasis_accept_a_private_temp_file_and_return_rejections() {
    let veila = validate_veila(&fake("veila-ok.sh"), b"theme = \"default\"\n").expect("veila ok");
    assert!(veila.is_valid());
    assert_eq!(veila.exit_code, Some(0));
    assert!(veila.stdout.contains("\"valid\":true"));

    let stasis = validate_stasis(&fake("stasis-ok.sh"), b"default:\nend\n").expect("stasis ok");
    assert!(stasis.is_valid());
    assert_eq!(stasis.exit_code, Some(0));

    let rejected = validate_veila(&fake("veila-invalid.sh"), b"").expect("veila reject");
    assert!(!rejected.is_valid());
    assert_eq!(rejected.exit_code, Some(1));
    assert!(rejected.stdout.contains("boom"));

    let rejected = validate_stasis(&fake("stasis-invalid.sh"), b"").expect("stasis reject");
    assert!(!rejected.is_valid());
    assert_eq!(rejected.exit_code, Some(1));
    assert!(rejected.stdout.contains("boom"));
}

#[cfg(unix)]
#[test]
fn veila_draft_passes_the_config_base_dir_and_cleans_the_temp_file() {
    use std::fs;

    let root = test_root("veila-draft-base-dir");
    let config_dir = root.join("config dir");
    fs::create_dir_all(&config_dir).expect("create config dir");
    let config_path = config_dir.join("config.toml");
    let original = b"theme = \"default\"\n";
    fs::write(&config_path, original).expect("write original config");
    let capture = root.join("capture.txt");
    let content_capture = root.join("draft.txt");
    let marker = root.join("temp-path.txt");
    let script = root.join("veila-capture.sh");
    let body = format!(
        "#!/bin/sh\nset -eu\nprintf '%s\\n' \"$@\" > {}\nprintf '%s' \"$1\" > {}\ncp \"$1\" {}\nprintf '{{\"valid\":true,\"errors\":[],\"warnings\":[]}}\\n'\n",
        shell_quote(&capture),
        shell_quote(&marker),
        shell_quote(&content_capture),
    );
    write_script(&script, &body);
    let draft = b"include = \"colors.toml\"\n";

    let report =
        validate_veila_draft(&script, &config_path, draft).expect("run veila draft validator");
    assert!(report.is_valid());
    let args = fs::read_to_string(&capture).expect("read captured args");
    let lines: Vec<&str> = args.lines().collect();
    assert!(lines.contains(&"--json"), "{args}");
    let base = lines
        .iter()
        .position(|line| *line == "--base-dir")
        .expect("--base-dir argument");
    assert_eq!(lines.get(base + 1).copied(), config_dir.to_str());
    assert_eq!(fs::read(&config_path).expect("read original"), original);
    assert_eq!(fs::read(&content_capture).expect("read temp draft"), draft);
    let temp_path = PathBuf::from(fs::read_to_string(&marker).expect("read temp path"));
    assert!(!temp_path.exists(), "temp draft leaked");
    assert!(!temp_path.parent().expect("temp parent").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn veila_and_stasis_timeouts_are_bounded() {
    let limits = ValidationLimits {
        timeout: Duration::from_millis(100),
        output_limit: 64 * 1024,
    };
    let veila = validate_veila_with(&fake("ashell-slow.sh"), b"", limits)
        .expect_err("veila slow validator must time out");
    assert!(matches!(veila, ValidationError::Timeout { .. }));
    let stasis = validate_stasis_with(&fake("ashell-slow.sh"), b"", limits)
        .expect_err("stasis slow validator must time out");
    assert!(matches!(stasis, ValidationError::Timeout { .. }));
}

#[test]
fn timeout_kills_the_validator() {
    let limits = ValidationLimits {
        timeout: Duration::from_millis(100),
        output_limit: 64 * 1024,
    };

    let error = validate_ashell_with(&fake("ashell-slow.sh"), b"", limits)
        .expect_err("validator must time out");

    assert!(matches!(error, ValidationError::Timeout { .. }));
}

#[test]
fn timeout_does_not_wait_for_background_descendants() {
    let limits = ValidationLimits {
        timeout: Duration::from_millis(150),
        output_limit: 64 * 1024,
    };
    let start = Instant::now();

    let error = validate_ashell_with(&fake("ashell-background.sh"), b"", limits)
        .expect_err("validator must time out");

    assert!(matches!(error, ValidationError::Timeout { .. }));
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "timeout took {:?}",
        start.elapsed()
    );
}

#[cfg(unix)]
#[test]
fn descendant_holding_pipes_after_exit_does_not_hang() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("validate-descendant-pipes")
        .join(format!("run-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create descendant script dir");
    let script = directory.join("ashell-descendant.sh");
    fs::write(&script, b"#!/bin/sh\nsleep 3 &\nexit 0\n").expect("write descendant script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod script");
    let limits = ValidationLimits {
        timeout: Duration::from_secs(2),
        output_limit: 64 * 1024,
    };
    let start = Instant::now();

    let report =
        validate_ashell_with(&script, b"a = 1\n", limits).expect("parent validator succeeds");

    assert!(report.is_valid());
    assert!(
        report.truncated,
        "unfinished output reader must mark partial output truncated"
    );
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "bounded reader join took {:?}",
        start.elapsed()
    );
    let _ = fs::remove_dir_all(&directory);
}

#[cfg(unix)]
#[test]
fn partial_output_from_unfinished_reader_is_marked_truncated() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("validate-partial-reader")
        .join(format!("run-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create partial reader script dir");
    let script = directory.join("ashell-partial.sh");
    fs::write(
        &script,
        b"#!/bin/sh\nprintf 'partial'\nsleep 1\nsleep 3 &\nexit 0\n",
    )
    .expect("write partial reader script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod script");
    let limits = ValidationLimits {
        timeout: Duration::from_secs(3),
        output_limit: 64 * 1024,
    };

    let report =
        validate_ashell_with(&script, b"a = 1\n", limits).expect("partial validator succeeds");

    assert!(report.is_valid());
    assert_eq!(report.stdout, "partial");
    assert!(
        report.truncated,
        "partial reader output must be marked truncated"
    );
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn output_is_capped_and_flagged() {
    let limits = ValidationLimits {
        timeout: Duration::from_secs(5),
        output_limit: 1024,
    };

    let report =
        validate_ashell_with(&fake("ashell-large.sh"), b"", limits).expect("run validator");

    assert!(report.truncated);
    assert!(report.stdout.len() <= 1024);
}

#[cfg(unix)]
#[test]
fn oversized_draft_is_rejected_before_validator_runs() {
    use std::fs;

    let root = test_root("oversized-draft");
    let marker = root.join("validator-ran");
    let script = root.join("marker-validator.sh");
    write_script(
        &script,
        &format!("#!/bin/sh\nprintf ran > {}\nexit 0\n", shell_quote(&marker)),
    );
    let max = usize::try_from(MAX_CONFIG_BYTES).expect("limit fits");
    let at_limit = vec![b'a'; max];
    let report = validate_ashell(&script, &at_limit).expect("draft at limit accepted");
    assert!(report.is_valid());
    assert!(marker.exists(), "validator must run for an at-limit draft");
    fs::remove_file(&marker).expect("clear marker");

    let over = vec![b'a'; max + 1];
    let error = validate_ashell(&script, &over).expect_err("oversized draft rejected");
    assert!(
        matches!(
            error,
            ValidationError::TooLarge { size } if size == MAX_CONFIG_BYTES + 1
        ),
        "{error}"
    );
    assert!(
        !marker.exists(),
        "validator must not run for oversized draft"
    );
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn temp_config_uses_random_names_and_cleans_up() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let stale = std::env::temp_dir().join(format!(
        "desktop-settings-validate-{}-0",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&stale);
    fs::create_dir_all(&stale).expect("create colliding predictable directory");

    let first = validate_ashell(&fake("ashell-echo.sh"), b"a = 1\n").expect("first validate");
    let second = validate_ashell(&fake("ashell-echo.sh"), b"b = 2\n").expect("second validate");
    let first_path = PathBuf::from(&first.stderr);
    let second_path = PathBuf::from(&second.stderr);
    assert_ne!(first_path, second_path, "temp paths must be random");
    assert_ne!(first_path.parent(), Some(stale.as_path()));
    for path in [&first_path, &second_path] {
        assert!(
            !path.exists(),
            "temp config not cleaned: {}",
            path.display()
        );
        assert!(
            !path.parent().expect("parent").exists(),
            "temp dir not cleaned: {}",
            path.parent().expect("parent").display()
        );
    }
    assert!(stale.exists(), "pre-existing directory must not be touched");

    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("validate-timeout-cleanup")
        .join(format!("run-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create timeout script dir");
    let marker = directory.join("path");
    let script = directory.join("ashell-slow.sh");
    let body = format!(
        "#!/bin/sh\nprintf '%s' \"$1\" > '{}'\nsleep 5\n",
        marker.display()
    );
    fs::write(&script, body).expect("write timeout script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod timeout script");
    let limits = ValidationLimits {
        timeout: Duration::from_millis(100),
        output_limit: 1024,
    };
    let error =
        validate_ashell_with(&script, b"a = 1\n", limits).expect_err("validator must time out");
    assert!(matches!(error, ValidationError::Timeout { .. }));
    let leaked = PathBuf::from(fs::read_to_string(&marker).expect("read temp path"));
    assert!(!leaked.exists(), "temp config left after timeout");
    assert!(
        !leaked.parent().expect("parent").exists(),
        "temp dir left after timeout"
    );
    let _ = fs::remove_dir_all(&stale);
    let _ = fs::remove_dir_all(&directory);
}
