//! Bounded subprocess execution with process-group cleanup.
//!
//! Child output is drained concurrently through capped reader threads. Waiting
//! polls `Child::try_wait` against a deadline instead of reaping from a waiter
//! thread, so a timed-out pid cannot be reused while the process group is
//! killed. Reader joins are bounded after exit so descendants holding inherited
//! pipes cannot block the worker.

use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long to wait for reader threads to finish after the child exits.
const READER_GRACE: Duration = Duration::from_millis(100);
/// How long to wait for the reaper after killing a timed-out process group.
const REAP_GRACE: Duration = Duration::from_secs(1);
/// Polling interval while waiting for the child to exit.
const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// Polling interval for nonblocking pipe reads so readers can be stopped.
const READER_POLL_INTERVAL: Duration = Duration::from_millis(5);

/// Timeout and per-stream output cap for one subprocess run.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub timeout: Duration,
    pub output_limit: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            output_limit: 64 * 1024,
        }
    }
}

/// Captured output from a completed subprocess.
#[derive(Debug)]
pub struct Captured {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// True when stdout or stderr exceeded `Limits::output_limit`, or a reader
    /// did not finish within the bounded join grace period.
    pub truncated: bool,
}

/// Failure to run or finish a bounded subprocess.
#[derive(Debug, thiserror::Error)]
pub enum SubprocessError {
    #[error("cannot run {program}: {source}")]
    Spawn { program: PathBuf, source: io::Error },
    #[error("command timed out after {timeout:?}")]
    Timeout { timeout: Duration },
    #[error("cannot read command output: {0}")]
    Io(io::Error),
}

#[derive(Default)]
struct ReaderState {
    output: Vec<u8>,
    truncated: bool,
    error: Option<io::Error>,
}

struct Reader {
    state: Arc<Mutex<ReaderState>>,
    stop: Arc<AtomicBool>,
    done: mpsc::Receiver<()>,
    handle: Option<thread::JoinHandle<()>>,
}

fn lock_state(state: &Mutex<ReaderState>) -> std::sync::MutexGuard<'_, ReaderState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(unix)]
fn prepare_reader_fd<F: std::os::fd::AsFd>(fd: &F) -> io::Result<()> {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    let fd = fd.as_fd();
    let flags = fcntl_getfl(fd).map_err(io::Error::from)?;
    if !flags.contains(OFlags::NONBLOCK) {
        fcntl_setfl(fd, flags | OFlags::NONBLOCK).map_err(io::Error::from)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn prepare_reader_fd<T>(_fd: &T) -> io::Result<()> {
    Ok(())
}

fn spawn_reader(mut reader: impl Read + Send + 'static, limit: usize) -> io::Result<Reader> {
    let state = Arc::new(Mutex::new(ReaderState::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let thread_state = Arc::clone(&state);
    let thread_stop = Arc::clone(&stop);
    let (done_tx, done_rx) = mpsc::channel();
    let handle = thread::Builder::new()
        .name("bounded-output-reader".to_owned())
        .spawn(move || {
            let mut buffer = [0_u8; 8192];
            loop {
                if thread_stop.load(Ordering::Acquire) {
                    break;
                }
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => {
                        let mut state = lock_state(&thread_state);
                        let remaining = limit.saturating_sub(state.output.len());
                        let take = remaining.min(read);
                        state.output.extend_from_slice(&buffer[..take]);
                        if take < read {
                            state.truncated = true;
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        if thread_stop.load(Ordering::Acquire) {
                            break;
                        }
                        thread::sleep(READER_POLL_INTERVAL);
                    }
                    Err(error) => {
                        lock_state(&thread_state).error = Some(error);
                        break;
                    }
                }
            }
            let _ = done_tx.send(());
        })?;
    Ok(Reader {
        state,
        stop,
        done: done_rx,
        handle: Some(handle),
    })
}

impl Reader {
    fn join_bounded(mut self, deadline: Instant) -> Result<(Vec<u8>, bool), SubprocessError> {
        let wait = deadline.saturating_duration_since(Instant::now());
        let completed = match self.done.recv_timeout(wait) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
        if !completed {
            self.stop.store(true, Ordering::Release);
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let mut state = lock_state(&self.state);
        let error = state.error.take();
        let output = std::mem::take(&mut state.output);
        // An unfinished reader may still hold buffered output; never report a
        // partial capture as complete.
        let truncated = state.truncated || !completed;
        if completed && let Some(error) = error {
            return Err(SubprocessError::Io(error));
        }
        Ok((output, truncated))
    }

    fn shutdown(mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

enum WaitError {
    Timeout,
    Io(io::Error),
}

/// Wait for `child` to exit without reaping it from another thread.
///
/// A timeout is only reported after `try_wait` observes the child still
/// running, so the pid cannot have been reaped and reused before cleanup.
fn wait_with_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
) -> Result<ExitStatus, WaitError> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) => {
                let elapsed = start.elapsed();
                if elapsed >= timeout {
                    return Err(WaitError::Timeout);
                }
                thread::sleep((timeout - elapsed).min(POLL_INTERVAL));
            }
            Err(error) => return Err(WaitError::Io(error)),
        }
    }
}

/// Run `command` with a timeout, process-group cleanup, and capped output.
pub fn run(command: &mut Command, limits: Limits) -> Result<Captured, SubprocessError> {
    let program = PathBuf::from(command.get_program());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = {
        let mut attempts = 0;
        loop {
            match command.spawn() {
                Ok(child) => break child,
                Err(source) if source.raw_os_error() == Some(libc::ETXTBSY) && attempts < 20 => {
                    attempts += 1;
                    thread::sleep(Duration::from_millis(5));
                }
                Err(source) => return Err(SubprocessError::Spawn { program, source }),
            }
        }
    };
    let pid = child.id();
    let stdout = child.stdout.take().expect("stdout was piped by run");
    let stderr = child.stderr.take().expect("stderr was piped by run");
    if let Err(source) = prepare_reader_fd(&stdout) {
        kill_and_reap(&mut child, pid);
        return Err(SubprocessError::Io(source));
    }
    if let Err(source) = prepare_reader_fd(&stderr) {
        kill_and_reap(&mut child, pid);
        return Err(SubprocessError::Io(source));
    }
    let stdout_reader = match spawn_reader(stdout, limits.output_limit) {
        Ok(reader) => reader,
        Err(source) => {
            kill_and_reap(&mut child, pid);
            return Err(SubprocessError::Io(source));
        }
    };
    let stderr_reader = match spawn_reader(stderr, limits.output_limit) {
        Ok(reader) => reader,
        Err(source) => {
            kill_and_reap(&mut child, pid);
            stdout_reader.shutdown();
            return Err(SubprocessError::Io(source));
        }
    };
    let status = match wait_with_timeout(&mut child, limits.timeout) {
        Ok(status) => status,
        Err(WaitError::Timeout) => {
            reap_or_defer_timed_out(child, pid, REAP_GRACE);
            stdout_reader.shutdown();
            stderr_reader.shutdown();
            return Err(SubprocessError::Timeout {
                timeout: limits.timeout,
            });
        }
        Err(WaitError::Io(error)) => {
            kill_and_reap(&mut child, pid);
            stdout_reader.shutdown();
            stderr_reader.shutdown();
            return Err(SubprocessError::Io(error));
        }
    };
    let deadline = Instant::now() + READER_GRACE;
    let (stdout, stdout_truncated) = stdout_reader.join_bounded(deadline)?;
    let (stderr, stderr_truncated) = stderr_reader.join_bounded(deadline)?;
    Ok(Captured {
        status,
        stdout,
        stderr,
        truncated: stdout_truncated || stderr_truncated,
    })
}

#[cfg(unix)]
fn waitpid_retry(pid: rustix::process::Pid) -> io::Result<ExitStatus> {
    use rustix::process::WaitOptions;
    use std::os::unix::process::ExitStatusExt;
    loop {
        match rustix::process::waitpid(Some(pid), WaitOptions::empty()) {
            Ok(Some((_, status))) => return Ok(ExitStatus::from_raw(status.as_raw())),
            Ok(None) => return Ok(ExitStatus::from_raw(0)),
            Err(rustix::io::Errno::INTR) => continue,
            Err(error) => return Err(io::Error::from(error)),
        }
    }
}

/// Blocking wait helper used by signal interruption tests.
#[cfg(unix)]
#[doc(hidden)]
pub fn wait_for_pid_blocking(pid: i32) -> io::Result<()> {
    let pid = rustix::process::Pid::from_raw(pid)
        .ok_or_else(|| io::Error::other("invalid child process id"))?;
    waitpid_retry(pid).map(|_| ())
}

#[cfg(unix)]
fn kill_pid(pid: Option<rustix::process::Pid>) {
    if let Some(pid) = pid {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
    }
}

fn signal_kill(child: &mut std::process::Child, pid: u32) {
    #[cfg(unix)]
    kill_pid(
        i32::try_from(pid)
            .ok()
            .and_then(rustix::process::Pid::from_raw),
    );
    let _ = child.kill();
}

fn kill_and_reap(child: &mut std::process::Child, pid: u32) {
    signal_kill(child, pid);
    let _ = child.wait();
}

fn reap_or_defer_timed_out(mut child: std::process::Child, pid: u32, grace: Duration) {
    signal_kill(&mut child, pid);
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => {
                let elapsed = start.elapsed();
                if elapsed >= grace {
                    spawn_reaper(child);
                    return;
                }
                thread::sleep((grace - elapsed).min(POLL_INTERVAL));
            }
            Err(_) => {
                spawn_reaper(child);
                return;
            }
        }
    }
}

/// Keep waiting for the timed-out child in the background so its PID stays
/// reserved until it is reaped; the caller still returns promptly.
fn spawn_reaper(mut child: std::process::Child) {
    let _ = thread::Builder::new()
        .name("subprocess-reaper".to_owned())
        .spawn(move || {
            let _ = child.wait();
        });
}
