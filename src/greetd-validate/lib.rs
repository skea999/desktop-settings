#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-only
//! Standalone greetd `config.toml` validator.
//!
//! The parser (`config::parse_config` and `inish::parse`) is extracted from
//! greetd `0.10.3` (`greetd/src/config/mod.rs` and `inish/src/lib.rs`), with
//! the project's lossless unknown-key warnings and model checks in the
//! adapter. The crate has no GUI, model, or core dependency; the CLI reads the
//! file.

pub mod config;
pub mod error;
mod files;
#[doc(hidden)]
pub mod inish;
mod validator;

use serde::{Deserialize, Serialize};

pub use error::Error;

/// Pinned greetd version this validator tracks.
pub const SCHEMA_VERSION: &str = "0.10.3";

/// Maximum bytes accepted for a configuration file.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Maximum issue count retained in each report list.
const ISSUE_CAP: usize = 200;

const CAP_MARKER: &str = "additional issues omitted; report truncated";

/// One hard error or non-blocking warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    /// Human-readable description of the problem.
    pub message: String,
    /// Dotted configuration key path when tied to one field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Issue {
    /// Build a finding without a configuration key path.
    #[must_use]
    pub fn pathless(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: None,
        }
    }

    /// Build a finding tied to a dotted configuration key path.
    #[must_use]
    pub fn field(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: Some(path.into()),
        }
    }
}

/// Result of checking one greetd configuration document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// True when no hard error was found.
    pub valid: bool,
    /// Hard errors; any entry blocks Apply.
    pub errors: Vec<Issue>,
    /// Non-blocking findings such as unknown keys.
    pub warnings: Vec<Issue>,
}

impl Report {
    /// Build a report while keeping both lists within `ISSUE_CAP`.
    #[must_use]
    pub fn from_findings(errors: Vec<Issue>, warnings: Vec<Issue>) -> Self {
        Self {
            valid: errors.is_empty(),
            errors: limit_findings(errors),
            warnings: limit_findings(warnings),
        }
    }

    /// Build a report with a single parse or UTF-8 failure.
    #[must_use]
    pub fn rejected(message: impl Into<String>) -> Self {
        Self {
            valid: false,
            errors: vec![Issue::pathless(message)],
            warnings: Vec::new(),
        }
    }
}

fn limit_findings(mut findings: Vec<Issue>) -> Vec<Issue> {
    if findings.len() > ISSUE_CAP {
        if findings
            .last()
            .is_some_and(|issue| issue.message == CAP_MARKER)
        {
            findings.truncate(ISSUE_CAP + 1);
        } else {
            findings.truncate(ISSUE_CAP);
            findings.push(Issue::pathless(CAP_MARKER));
        }
    }
    findings
}

/// Validate one greetd configuration using the extracted upstream parser.
///
/// Missing required sections/fields, invalid VT keywords, parse errors,
/// empty/control-bearing strings, and out-of-range VT numbers are hard
/// errors. Unknown keys become warnings.
#[must_use]
pub fn validate_content(source: &str) -> Report {
    validator::validate_document(source)
}

/// Read a greetd configuration file with the shared 1 MiB cap.
///
/// # Errors
///
/// Returns a display message for non-regular files, FIFOs/devices, oversized
/// files, permission errors, or other read failures.
pub fn read_file_bounded(path: &std::path::Path) -> Result<Vec<u8>, String> {
    files::load_bounded(path)
}

/// Crate version exposed by the CLI.
#[must_use]
pub const fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
