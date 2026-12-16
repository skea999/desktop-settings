#![forbid(unsafe_code)]
//! Standalone ashell configuration validator.
//!
//! The schema is derived from ashell `src/config.rs` at pinned post-tag
//! snapshot `0.12.1-171-g650887e` (base tag `0.12.1`; upstream manifest
//! version `0.12.1`). This crate has no GUI dependency and performs no file
//! I/O; the CLI reads the file.

pub mod config;
pub mod report;
pub mod shim;

pub use report::{ValidationIssue, ValidationReport};

/// Pinned ashell snapshot version this validator implements.
pub const SCHEMA_VERSION: &str = "0.12.1-171-g650887e";

/// Parse and validate one ashell TOML document.
///
/// Unknown fields and semantic normalizations become warnings. A syntax,
/// type, or value error becomes a hard error.
#[must_use]
pub fn parse_and_validate(content: &str) -> ValidationReport {
    match config::parse(content) {
        Ok((_config, unknown, warnings)) => {
            let mut issues: Vec<ValidationIssue> = unknown
                .into_iter()
                .map(|path| ValidationIssue::at(path, "unknown configuration field ignored"))
                .collect();
            issues.extend(warnings.into_iter().map(ValidationIssue::new));
            ValidationReport::valid(issues)
        }
        Err(error) => ValidationReport::invalid(error.to_string()),
    }
}

/// Crate version, used by the CLI.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
