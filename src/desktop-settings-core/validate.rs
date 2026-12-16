//! Subprocess validation orchestration for ashell and Niri.
//!
//! Validators run without a shell, with a private temporary config file, a
//! fixed timeout, and capped output. A non-zero exit is a validation result,
//! not an orchestration error.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::fs::private;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const TEMP_PREFIX: &str = "desktop-settings-validate";

/// Pinned ashell schema snapshot shown in the About window (base tag `0.12.1`;
/// upstream manifest version `0.12.1`).
pub const ASHELL_SCHEMA_VERSION: &str = "0.12.1-171-g650887e";

/// Niri version shipped by Alpine 3.24.
pub const NIRI_TARGET_VERSION: &str = "25.11-r2";

/// Timeout and output limits for one validation run.
#[derive(Debug, Clone, Copy)]
pub struct ValidationLimits {
    pub timeout: Duration,
    pub output_limit: usize,
}

impl Default for ValidationLimits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            output_limit: 64 * 1024,
        }
    }
}

/// Result of running one validator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    /// True when the validator wrote more than the configured output cap.
    pub truncated: bool,
}

impl ValidationReport {
    /// A validator accepted the file only with exit code zero.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.exit_code == Some(0)
    }
}

/// Validate a config file with `ashell-validate <path> --json`.
pub fn validate_ashell_file(
    validator: &Path,
    config: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_ashell_file_with(validator, config, ValidationLimits::default())
}

/// Validate a config file with `ashell-validate <path> --json` and explicit limits.
pub fn validate_ashell_file_with(
    validator: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let mut command = Command::new(validator);
    command.arg(config).arg("--json");
    run(&mut command, limits)
}

/// Write `content` to a private temp file and validate it with ashell.
pub fn validate_ashell(
    validator: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_ashell_with(validator, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_ashell_with(
    validator: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_ashell_file_with(validator, &temp.path, limits)
}

/// Validate a config file with `niri validate -c <path>`.
pub fn validate_niri_file(niri: &Path, config: &Path) -> Result<ValidationReport, ValidationError> {
    validate_niri_file_with(niri, config, ValidationLimits::default())
}

/// Validate a config file with `niri validate -c <path>` and explicit limits.
pub fn validate_niri_file_with(
    niri: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let mut command = Command::new(niri);
    command.arg("validate").arg("-c").arg(config);
    run(&mut command, limits)
}

/// Write `content` to a private temp file and validate it with Niri.
pub fn validate_niri(niri: &Path, content: &[u8]) -> Result<ValidationReport, ValidationError> {
    validate_niri_with(niri, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_niri_with(
    niri: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_niri_file_with(niri, &temp.path, limits)
}

fn run(
    command: &mut Command,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let program = PathBuf::from(command.get_program());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .map_err(|source| ValidationError::Spawn { program, source })?;
    let pid = child.id();
    let stdout = child.stdout.take().expect("stdout was piped by run");
    let stderr = child.stderr.take().expect("stderr was piped by run");
    let stdout_reader = thread::spawn(move || read_capped(stdout, limits.output_limit));
    let stderr_reader = thread::spawn(move || read_capped(stderr, limits.output_limit));

    match wait_with_timeout(&mut child, pid, limits.timeout)? {
        WaitOutcome::TimedOut => Err(ValidationError::Timeout {
            timeout: limits.timeout,
        }),
        WaitOutcome::Exited(status) => {
            let (stdout, stdout_truncated) = join_reader(stdout_reader)?;
            let (stderr, stderr_truncated) = join_reader(stderr_reader)?;
            Ok(ValidationReport {
                exit_code: status.code(),
                stdout,
                stderr,
                truncated: stdout_truncated || stderr_truncated,
            })
        }
    }
}

enum WaitOutcome {
    Exited(ExitStatus),
    TimedOut,
}

fn wait_with_timeout(
    child: &mut Child,
    pid: u32,
    timeout: Duration,
) -> Result<WaitOutcome, ValidationError> {
    let deadline = Instant::now() + timeout;
    let mut backoff = Duration::from_millis(1);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(WaitOutcome::Exited(status)),
            Ok(None) => {
                let now = Instant::now();
                if now >= deadline {
                    terminate(child, pid);
                    return Ok(WaitOutcome::TimedOut);
                }
                thread::sleep(backoff.min(deadline.saturating_duration_since(now)));
                backoff = backoff.saturating_mul(2).min(Duration::from_millis(10));
            }
            Err(source) => {
                terminate(child, pid);
                return Err(ValidationError::Io(source));
            }
        }
    }
}

fn terminate(child: &mut Child, pid: u32) {
    #[cfg(unix)]
    {
        if let Ok(raw) = i32::try_from(pid)
            && let Some(pid) = rustix::process::Pid::from_raw(raw)
        {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_capped(mut reader: impl Read, limit: usize) -> io::Result<(String, bool)> {
    let mut output = Vec::new();
    let mut buffer = [0_u8; 8192];
    let mut truncated = false;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        let remaining = limit.saturating_sub(output.len());
        let take = remaining.min(read);
        output.extend_from_slice(&buffer[..take]);
        if take < read {
            truncated = true;
        }
    }
    Ok((String::from_utf8_lossy(&output).into_owned(), truncated))
}

fn join_reader(
    handle: thread::JoinHandle<io::Result<(String, bool)>>,
) -> Result<(String, bool), ValidationError> {
    handle
        .join()
        .map_err(|_| ValidationError::Io(io::Error::other("validator output reader panicked")))?
        .map_err(ValidationError::Io)
}

struct TempConfig {
    directory: PathBuf,
    path: PathBuf,
}

impl TempConfig {
    fn new(content: &[u8]) -> Result<Self, ValidationError> {
        for _ in 0..100 {
            let directory = std::env::temp_dir().join(format!(
                "{TEMP_PREFIX}-{}-{}",
                std::process::id(),
                TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            match private::create_dir(&directory) {
                Ok(()) => {
                    let path = directory.join("config");
                    private::write_file_unsynced(&path, content).map_err(ValidationError::Temp)?;
                    return Ok(Self { directory, path });
                }
                Err(source) if source.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(source) => return Err(ValidationError::Temp(source)),
            }
        }
        Err(ValidationError::Temp(io::Error::other(
            "cannot allocate a unique temp directory",
        )))
    }
}

impl Drop for TempConfig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// Failure to run a validator, distinct from a validation rejection.
#[derive(Debug, thiserror::Error)]
pub enum ValidationError {
    #[error("cannot run validator {program}: {source}")]
    Spawn { program: PathBuf, source: io::Error },
    #[error("validator timed out after {timeout:?}")]
    Timeout { timeout: Duration },
    #[error("cannot create a private temporary config: {0}")]
    Temp(io::Error),
    #[error("cannot read validator output: {0}")]
    Io(io::Error),
}
