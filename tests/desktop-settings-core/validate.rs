//! Subprocess validation orchestration with fake validators.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use desktop_settings_core::validate::{
    ValidationError, ValidationLimits, validate_ashell, validate_ashell_with, validate_niri,
};

fn fake(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/desktop-settings-core/fixtures/fake-bin")
        .join(name)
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
