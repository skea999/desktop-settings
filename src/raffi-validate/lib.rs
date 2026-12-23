#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! Standalone Raffi YAML configuration validator.
//!
//! The schema follows Raffi `v0.27.0` (`examples/raffi-schema.json`,
//! Apache-2.0). The validator keeps no GUI or core dependency; the CLI reads
//! the file and this crate validates the YAML value against the embedded
//! schema.

mod io;
pub mod report;
mod validate;

pub use io::read_bounded_file;
pub use report::{ValidationIssue, ValidationReport};

/// Pinned Raffi version this validator tracks.
pub const SCHEMA_VERSION: &str = "0.27.0";

/// Maximum bytes accepted for a configuration file.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Parse and validate one Raffi YAML configuration document.
///
/// A versionless flat configuration is migrated in memory like the upstream
/// `--check-config` path. Unknown keys are reported as warnings; schema, type,
/// enum, range, required-key, and clipboard pattern errors are hard errors.
#[must_use]
pub fn validate_content(content: &str) -> ValidationReport {
    validate::validate_content(content)
}

/// Crate version, used by the CLI.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
