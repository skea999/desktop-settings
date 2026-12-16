//! Subprocess validation orchestration for ashell and Niri.
//!
//! Validators run without a shell, with a private temporary config file, a
//! fixed timeout, and capped output. A non-zero exit is a validation result,
//! not an orchestration error.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::fs::private;
use crate::subprocess::{self, Limits, SubprocessError};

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
    let captured = subprocess::run(
        command,
        Limits {
            timeout: limits.timeout,
            output_limit: limits.output_limit,
        },
    )
    .map_err(|error| match error {
        SubprocessError::Spawn { program, source } => ValidationError::Spawn { program, source },
        SubprocessError::Timeout { timeout } => ValidationError::Timeout { timeout },
        SubprocessError::Io(source) => ValidationError::Io(source),
    })?;
    Ok(ValidationReport {
        exit_code: captured.status.code(),
        stdout: String::from_utf8_lossy(&captured.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&captured.stderr).into_owned(),
        truncated: captured.truncated,
    })
}

struct TempConfig {
    directory: PathBuf,
    path: PathBuf,
}

impl TempConfig {
    fn new(content: &[u8]) -> Result<Self, ValidationError> {
        for _ in 0..100 {
            let directory =
                std::env::temp_dir().join(format!("{TEMP_PREFIX}-{}", random_suffix()?));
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

fn random_suffix() -> Result<String, ValidationError> {
    let mut bytes = [0_u8; 16];
    rustix::rand::getrandom(&mut bytes, rustix::rand::GetRandomFlags::empty())
        .map_err(|error| ValidationError::Temp(io::Error::other(error.to_string())))?;
    use std::fmt::Write as _;
    let mut token = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(token, "{byte:02x}");
    }
    Ok(token)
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
