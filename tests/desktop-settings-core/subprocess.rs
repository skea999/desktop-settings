//! Bounded subprocess execution: timeout, output caps, and cleanup.

use std::process::Command;
use std::time::{Duration, Instant};

use desktop_settings_core::subprocess::{self, Limits, SubprocessError};

#[test]
fn timeout_kills_and_returns_promptly() {
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 30"]);
    let start = Instant::now();

    let error = subprocess::run(
        &mut command,
        Limits {
            timeout: Duration::from_millis(100),
            output_limit: 1024,
        },
    )
    .expect_err("slow command must time out");

    assert!(matches!(error, SubprocessError::Timeout { .. }), "{error}");
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "timeout took {:?}",
        start.elapsed()
    );
}

#[test]
fn output_is_capped_per_stream_and_marked_truncated() {
    let mut command = Command::new("sh");
    command.args(["-c", "printf 'abcdefghij'; printf '0123456789' >&2"]);

    let captured = subprocess::run(
        &mut command,
        Limits {
            timeout: Duration::from_secs(5),
            output_limit: 4,
        },
    )
    .expect("short command succeeds");

    assert!(captured.status.success());
    assert_eq!(captured.stdout, b"abcd");
    assert_eq!(captured.stderr, b"0123");
    assert!(captured.truncated);
}
