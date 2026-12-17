#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! Standalone Veila configuration validator.
//!
//! The schema tracks Veila `0.6.0` (`config.toml` defaults, themes, includes,
//! and nested `[visuals]`) while keeping the crate free of GUI and core
//! dependencies.

mod color;
mod io;
pub mod report;
mod schema;
mod validate;

pub use io::read_bounded_file;
pub(crate) use io::read_bounded_file_nofollow;
pub use report::{ValidationIssue, ValidationReport};

/// Pinned Veila version this validator tracks.
pub const SCHEMA_VERSION: &str = "0.6.0";

/// Maximum bytes accepted for the main config, themes, and includes.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Maximum include entries accepted in one document.
pub const MAX_INCLUDE_FILES: usize = 64;

/// Maximum cumulative bytes accepted across theme and include layers.
pub const MAX_TOTAL_INCLUDE_BYTES: u64 = 4 * 1024 * 1024;

/// Parse and validate one Veila TOML document.
///
/// `config_dir` supplies the base directory for relative `include` paths and
/// user themes (`<config_dir>/themes/<theme>.toml`). Unknown keys are reported
/// as warnings; syntax, type, color, enum, idle, and theme/include errors are
/// returned as hard errors.
#[must_use]
pub fn validate_content(content: &str, config_dir: Option<&std::path::Path>) -> ValidationReport {
    validate::validate_content(content, config_dir)
}

/// Crate version, used by the CLI.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
