#![forbid(unsafe_code)]
//! Standalone ashell configuration validator.
//!
//! The schema is derived from ashell `src/config.rs` at pinned tag `0.12.1`
//! (upstream manifest version `0.12.1`). This crate has no GUI dependency and
//! performs no file I/O; the CLI reads the file.

pub mod config;
pub mod report;
pub mod shim;

use report::push_capped;
pub use report::{ValidationIssue, ValidationReport};

/// Pinned ashell tag version this validator implements.
pub const SCHEMA_VERSION: &str = "0.12.1";

/// Parse and validate one ashell TOML document.
///
/// Unknown fields and semantic normalizations become warnings. A syntax,
/// type, or value error becomes a hard error.
#[must_use]
pub fn parse_and_validate(content: &str) -> ValidationReport {
    match config::parse(content) {
        Ok((_config, unknown, warnings)) => {
            let mut issues = Vec::new();
            for path in unknown {
                push_capped(
                    &mut issues,
                    ValidationIssue::at(path, "unknown configuration field ignored"),
                );
            }
            for warning in warnings {
                push_capped(&mut issues, ValidationIssue::new(warning));
            }
            ValidationReport::valid(issues)
        }
        Err(error) => ValidationReport::invalid(format_toml_error(content, &error)),
    }
}

fn format_toml_error(content: &str, error: &toml::de::Error) -> String {
    let message = error.message();
    let Some(span) = error.span() else {
        return message.to_owned();
    };
    let mut offset = span.start.min(content.len());
    while offset > 0 && !content.is_char_boundary(offset) {
        offset -= 1;
    }
    let prefix = &content[..offset];
    let line = prefix.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .map_or(0, |text| text.chars().count())
        + 1;
    format!("line {line}, column {column}: {message}")
}

/// Crate version, used by the CLI.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
