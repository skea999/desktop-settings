#![forbid(unsafe_code)]
//! Standalone ashell configuration validator.

/// Crate version, used by the CLI smoke test.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
