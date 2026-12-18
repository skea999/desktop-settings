//! Bounded subprocess execution with process-group cleanup.
//!
//! Child output is drained concurrently through capped reader threads. Waiting
//! uses a blocking waiter thread and a timeout channel instead of polling. A
//! timed-out child is killed together with its process group, and reader
//! joins are bounded after exit so descendants holding inherited pipes cannot
//! block the worker.

use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// How long to wait for reader threads to finish after the child exits.
const READER_GRACE: Duration = Duration::from_millis(100);
/// How long to wait for the reaper after killing a timed-out process group.
const REAP_GRACE: Duration = Duration::from_secs(1);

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
    done: mpsc::Receiver<()>,
}

fn lock_state(state: &Mutex<ReaderState>) -> std::sync::MutexGuard<'_, ReaderState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn spawn_reader(mut reader: impl Read + Send + 'static, limit: usize) -> io::Result<Reader> {
    let state = Arc::new(Mutex::new(ReaderState::default()));
    let thread_state = Arc::clone(&state);
    let (done_tx, done_rx) = mpsc::channel();
    thread::Builder::new()
        .name("bounded-output-reader".to_owned())
        .spawn(move || {
            let mut buffer = [0_u8; 8192];
            loop {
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
        done: done_rx,
    })
}

impl Reader {
    fn join_bounded(self, deadline: Instant) -> Result<(Vec<u8>, bool), SubprocessError> {
        let wait = deadline.saturating_duration_since(Instant::now());
        let completed = match self.done.recv_timeout(wait) {
            Ok(()) => true,
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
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
            return Err(SubprocessError::Io(source));
        }
    };
    let (status_tx, status_rx) = mpsc::channel();
    let raw_pid = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw);
    #[cfg(unix)]
    let waiter = {
        thread::Builder::new()
            .name("bounded-subprocess-waiter".to_owned())
            .spawn(move || wait_for_pid(raw_pid, status_tx))
    };
    #[cfg(not(unix))]
    let waiter = {
        thread::Builder::new()
            .name("bounded-subprocess-waiter".to_owned())
            .spawn(move || {
                let _ = status_tx.send(child.wait());
            })
    };
    if let Err(source) = waiter {
        #[cfg(unix)]
        kill_and_reap(&mut child, pid);
        return Err(SubprocessError::Io(source));
    }

    match status_rx.recv_timeout(limits.timeout) {
        Ok(Ok(status)) => {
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
        Ok(Err(error)) => {
            // The waiter could not reap the child; kill the process group and
            // reap it before surfacing the typed error.
            kill_and_reap(&mut child, pid);
            Err(SubprocessError::Io(error))
        }
        Err(RecvTimeoutError::Timeout) => {
            #[cfg(unix)]
            kill_pid(raw_pid);
            #[cfg(not(unix))]
            {
                let _ = child.kill();
                let _ = child.wait();
            }
            // Let the waiter reap the killed child, but never wait forever.
            let _ = status_rx.recv_timeout(REAP_GRACE);
            Err(SubprocessError::Timeout {
                timeout: limits.timeout,
            })
        }
        Err(RecvTimeoutError::Disconnected) => {
            kill_and_reap(&mut child, pid);
            Err(SubprocessError::Io(io::Error::other(
                "subprocess waiter disconnected",
            )))
        }
    }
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

#[cfg(unix)]
fn wait_for_pid(pid: Option<rustix::process::Pid>, sender: mpsc::Sender<io::Result<ExitStatus>>) {
    let Some(pid) = pid else {
        let _ = sender.send(Err(io::Error::other("invalid child process id")));
        return;
    };
    let _ = sender.send(waitpid_retry(pid));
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

fn kill_and_reap(child: &mut std::process::Child, pid: u32) {
    #[cfg(unix)]
    kill_pid(
        i32::try_from(pid)
            .ok()
            .and_then(rustix::process::Pid::from_raw),
    );
    let _ = child.kill();
    let _ = child.wait();
}
