//! Subprocess validation orchestration for ashell and Niri.
//!
//! Validators run without a shell, with a private temporary config file, a
//! fixed timeout, and capped output. A non-zero exit is a validation result,
//! not an orchestration error.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const TEMP_PREFIX: &str = "desktop-settings-validate";

/// Pinned ashell schema version shown in the About window.
pub const ASHELL_SCHEMA_VERSION: &str = "0.12.1";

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
    let mut child = command
        .spawn()
        .map_err(|source| ValidationError::Spawn { program, source })?;
    let stdout = child.stdout.take().expect("stdout was piped by run");
    let stderr = child.stderr.take().expect("stderr was piped by run");
    let stdout_reader = thread::spawn(move || read_capped(stdout, limits.output_limit));
    let stderr_reader = thread::spawn(move || read_capped(stderr, limits.output_limit));

    let status = wait_with_timeout(&mut child, limits.timeout)?;
    let (stdout, stdout_truncated) = join_reader(stdout_reader)?;
    let (stderr, stderr_truncated) = join_reader(stderr_reader)?;

    if status.timed_out {
        return Err(ValidationError::Timeout {
            timeout: limits.timeout,
        });
    }
    Ok(ValidationReport {
        exit_code: status.status.code(),
        stdout,
        stderr,
        truncated: stdout_truncated || stderr_truncated,
    })
}

struct WaitStatus {
    status: ExitStatus,
    timed_out: bool,
}

fn wait_with_timeout(child: &mut Child, timeout: Duration) -> Result<WaitStatus, ValidationError> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(WaitStatus {
                    status,
                    timed_out: false,
                });
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let status = child.wait().map_err(ValidationError::Io)?;
                return Ok(WaitStatus {
                    status,
                    timed_out: true,
                });
            }
            Ok(None) => thread::sleep(Duration::from_millis(10)),
            Err(source) => return Err(ValidationError::Io(source)),
        }
    }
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
            match private_dir(&directory) {
                Ok(()) => {
                    let path = directory.join("config");
                    write_private(&path, content)?;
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

fn private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

fn write_private(path: &Path, content: &[u8]) -> Result<(), ValidationError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(ValidationError::Temp)?;
    file.write_all(content).map_err(ValidationError::Temp)?;
    Ok(())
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
