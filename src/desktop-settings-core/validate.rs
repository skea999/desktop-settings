//! Subprocess validation orchestration for ashell, Niri, Veila, Stasis, and
//! Raffi.
//!
//! Validators run without a shell, with a private temporary config file, a
//! fixed timeout, and capped output. A non-zero exit is a validation result,
//! not an orchestration error.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::fs::guard::MAX_CONFIG_BYTES;
use crate::fs::private;
use crate::subprocess::{self, Limits, SubprocessError};

const TEMP_PREFIX: &str = "desktop-settings-validate";

/// Pinned ashell schema version shown in the About window (tag `0.12.1`;
/// upstream manifest version `0.12.1`).
pub const ASHELL_SCHEMA_VERSION: &str = "0.12.1";

/// Pinned Veila schema version (upstream reference `0.6.0`).
pub const VEILA_SCHEMA_VERSION: &str = "0.6.0";

/// Pinned greetd schema version (upstream tag `0.10.3`).
pub const GREETD_SCHEMA_VERSION: &str = "0.10.3";

/// Pinned Stasis schema version (FeralOS package pin `1.6.3`).
pub const STASIS_SCHEMA_VERSION: &str = "1.6.3";

/// Pinned Raffi schema version (upstream tag `v0.27.0`).
pub const RAFFI_SCHEMA_VERSION: &str = "0.27.0";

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
    validate_named_file_with(validator, config, &[OsStr::new("--json")], limits)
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

/// Validate a greetd config file with `greetd-validate <path> --json`.
pub fn validate_greetd_file(
    validator: &Path,
    config: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_greetd_file_with(validator, config, ValidationLimits::default())
}

/// Validate a greetd config file with explicit limits.
pub fn validate_greetd_file_with(
    validator: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    validate_named_file_with(validator, config, &[OsStr::new("--json")], limits)
}

/// Write `content` to a private temp file and validate it with greetd.
pub fn validate_greetd(
    validator: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_greetd_with(validator, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_greetd_with(
    validator: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_greetd_file_with(validator, &temp.path, limits)
}

/// Validate a Veila config file with `veila-validate <path> --json`.
pub fn validate_veila_file(
    validator: &Path,
    config: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_veila_file_with(validator, config, ValidationLimits::default())
}

/// Validate a Veila config file with explicit limits.
pub fn validate_veila_file_with(
    validator: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    validate_named_file_with(validator, config, &[OsStr::new("--json")], limits)
}

/// Write `content` to a private temp file and validate it with Veila.
pub fn validate_veila(
    validator: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_veila_with(validator, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_veila_with(
    validator: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_veila_file_with(validator, &temp.path, limits)
}

/// Validate draft `content` as if it were stored at `config`, so relative
/// theme and include paths resolve from the config directory.
pub fn validate_veila_draft(
    validator: &Path,
    config: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_veila_draft_with(validator, config, content, ValidationLimits::default())
}

/// Validate a Veila draft with explicit limits and a config-relative base dir.
pub fn validate_veila_draft_with(
    validator: &Path,
    config: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let base_dir = include_base_dir(config)?;
    let temp = TempConfig::new(content)?;
    validate_named_file_with(
        validator,
        &temp.path,
        &[
            OsStr::new("--json"),
            OsStr::new("--base-dir"),
            base_dir.as_os_str(),
        ],
        limits,
    )
}

/// Validate a Stasis config file with `stasis-validate <path> --json`.
pub fn validate_stasis_file(
    validator: &Path,
    config: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_stasis_file_with(validator, config, ValidationLimits::default())
}

/// Validate a Stasis config file with explicit limits.
pub fn validate_stasis_file_with(
    validator: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    validate_named_file_with(validator, config, &[OsStr::new("--json")], limits)
}

/// Write `content` to a private temp file and validate it with Stasis.
pub fn validate_stasis(
    validator: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_stasis_with(validator, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_stasis_with(
    validator: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_stasis_file_with(validator, &temp.path, limits)
}

/// Validate a Raffi config file with `raffi-validate <path> --json`.
pub fn validate_raffi_file(
    validator: &Path,
    config: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_raffi_file_with(validator, config, ValidationLimits::default())
}

/// Validate a Raffi config file with explicit limits.
pub fn validate_raffi_file_with(
    validator: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    validate_named_file_with(validator, config, &[OsStr::new("--json")], limits)
}

/// Write `content` to a private temp file and validate it with Raffi.
pub fn validate_raffi(
    validator: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_raffi_with(validator, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_raffi_with(
    validator: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_raffi_file_with(validator, &temp.path, limits)
}

/// Validate a log-notify config file with `log-notify --config <path> --validate`.
pub fn validate_log_notify_file(
    validator: &Path,
    config: &Path,
) -> Result<ValidationReport, ValidationError> {
    validate_log_notify_file_with(validator, config, ValidationLimits::default())
}

/// Validate a log-notify config file with explicit limits.
pub fn validate_log_notify_file_with(
    validator: &Path,
    config: &Path,
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let mut command = Command::new(validator);
    command.arg("--config");
    command.arg(config);
    command.arg("--validate");
    run(&mut command, limits)
}

/// Write `content` to a private temp file and validate it with log-notify.
pub fn validate_log_notify(
    validator: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_log_notify_with(validator, content, ValidationLimits::default())
}

/// Write `content` to a private temp file and validate it with explicit limits.
pub fn validate_log_notify_with(
    validator: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let temp = TempConfig::new(content)?;
    validate_log_notify_file_with(validator, &temp.path, limits)
}

fn validate_named_file_with(
    validator: &Path,
    config: &Path,
    args: &[&OsStr],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let mut command = Command::new(validator);
    command.arg(config);
    command.args(args);
    run(&mut command, limits)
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

/// Validate draft `content` as if it were stored at `config`, resolving
/// relative top-level `include` paths from the directory containing `config`.
pub fn validate_niri_draft(
    niri: &Path,
    config: &Path,
    content: &[u8],
) -> Result<ValidationReport, ValidationError> {
    validate_niri_draft_with(niri, config, content, ValidationLimits::default())
}

/// Validate draft `content` as if it were stored at `config` with explicit limits.
pub fn validate_niri_draft_with(
    niri: &Path,
    config: &Path,
    content: &[u8],
    limits: ValidationLimits,
) -> Result<ValidationReport, ValidationError> {
    let base_dir = include_base_dir(config)?;
    let prepared = std::str::from_utf8(content).map_or_else(
        |_| content.to_vec(),
        |source| {
            desktop_settings_model::niri::rewrite_validation_includes(source, &base_dir)
                .into_bytes()
        },
    );
    let temp = TempConfig::new(&prepared)?;
    validate_niri_file_with(niri, &temp.path, limits)
}

fn include_base_dir(config: &Path) -> Result<PathBuf, ValidationError> {
    let parent = config.parent().filter(|path| !path.as_os_str().is_empty());
    match parent {
        Some(parent) if parent.is_absolute() => Ok(parent.to_path_buf()),
        Some(parent) => std::env::current_dir()
            .map(|cwd| cwd.join(parent))
            .map_err(ValidationError::IncludeBase),
        None => std::env::current_dir().map_err(ValidationError::IncludeBase),
    }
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
        if content.len() as u64 > MAX_CONFIG_BYTES {
            return Err(ValidationError::TooLarge {
                size: content.len() as u64,
            });
        }
        for _ in 0..100 {
            let directory =
                std::env::temp_dir().join(format!("{TEMP_PREFIX}-{}", random_suffix()?));
            match private::create_dir(&directory) {
                Ok(()) => {
                    let path = directory.join("config");
                    if let Err(source) = private::write_file_unsynced(&path, content) {
                        let _ = fs::remove_dir_all(&directory);
                        return Err(ValidationError::Temp(source));
                    }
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
    #[error("configuration draft is larger than 1 MiB ({size} bytes)")]
    TooLarge { size: u64 },
    #[error("cannot resolve the configuration base directory: {0}")]
    IncludeBase(io::Error),
    #[error("cannot read validator output: {0}")]
    Io(io::Error),
}
