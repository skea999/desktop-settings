//! Bounded subprocess execution: timeout, output caps, and cleanup.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use desktop_settings_core::subprocess::{self, Limits, SubprocessError};

#[test]
fn timeout_kills_child_and_background_descendants() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("subprocess-timeout")
        .join(format!("run-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("create timeout directory");
    let pids_file = directory.join("pids");
    let mut command = Command::new("sh");
    command.env("PIDS_FILE", &pids_file);
    command.args([
        "-c",
        "printf '%s\\n' \"$$\" > \"$PIDS_FILE\"\nsleep 30 &\nprintf '%s\\n' \"$!\" >> \"$PIDS_FILE\"\nwait",
    ]);

    let error = subprocess::run(
        &mut command,
        Limits {
            timeout: Duration::from_millis(300),
            output_limit: 1024,
        },
    )
    .expect_err("slow command must time out");

    assert!(matches!(error, SubprocessError::Timeout { .. }), "{error}");
    let contents = fs::read_to_string(&pids_file).expect("pids file written");
    let pids: Vec<i32> = contents
        .lines()
        .filter_map(|line| line.trim().parse::<i32>().ok())
        .collect();
    assert_eq!(pids.len(), 2, "expected shell and sleep pids: {contents:?}");
    assert_ne!(pids[0], pids[1], "shell and sleep pids must differ");
    assert_process_reaped(pids[0]);
    assert_process_terminated(pids[1]);
    let _ = fs::remove_dir_all(&directory);
}

fn process_state(pid: i32) -> Option<char> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let end = stat.rfind(')')?;
    stat[end + 1..].split_whitespace().next()?.chars().next()
}

fn process_exists(pid: i32) -> bool {
    rustix::process::Pid::from_raw(pid)
        .is_some_and(|pid| rustix::process::test_kill_process(pid).is_ok())
}

fn wait_until(deadline: Instant, mut done: impl FnMut() -> bool) -> bool {
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn assert_process_reaped(pid: i32) {
    let deadline = Instant::now() + Duration::from_secs(2);
    let gone = wait_until(deadline, || {
        !process_exists(pid) && !Path::new(&format!("/proc/{pid}")).exists()
    });
    assert!(
        gone,
        "child pid {pid} was not reaped: kill(pid,0)={}, state={:?}",
        process_exists(pid),
        process_state(pid)
    );
}

fn assert_process_terminated(pid: i32) {
    let deadline = Instant::now() + Duration::from_secs(2);
    let terminated = wait_until(deadline, || {
        let state = process_state(pid);
        !process_exists(pid) || !Path::new(&format!("/proc/{pid}")).exists() || state == Some('Z')
    });
    assert!(
        terminated,
        "descendant pid {pid} is still running: kill(pid,0)={}, state={:?}",
        process_exists(pid),
        process_state(pid)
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
