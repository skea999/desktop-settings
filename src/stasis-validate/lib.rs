#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-only
//! Standalone Stasis RUNE configuration validator.
//!
//! Schema aligned with FeralOS Stasis `1.6.3`, with forward-compatible keys
//! from reference `1.7.0` examples (lid pause and game detection).

mod io;
mod report;
mod rune;

pub use io::read_bounded_file;
pub use report::{ValidationIssue, ValidationReport};

/// Pinned Stasis version this validator tracks.
pub const SCHEMA_VERSION: &str = "1.6.3";

/// Maximum bytes accepted for a configuration file.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Parse and validate one Stasis RUNE configuration document.
#[must_use]
pub fn validate_content(content: &str) -> ValidationReport {
    rune::validate_source(content)
}

/// Crate version, used by the CLI.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
