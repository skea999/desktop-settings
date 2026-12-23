// SPDX-License-Identifier: GPL-3.0-only
//! Error type adapted from greetd `greetd/src/error.rs` (tag `0.10.3`).
//!
//! Only the configuration/parser variants are needed by the standalone
//! validator; daemon, PAM, IPC, and I/O variants are omitted.

/// Configuration parsing or semantic failure.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum Error {
    /// Generic parser or value error.
    #[error("{0}")]
    Error(String),
    /// Configuration error from the upstream semantic checks.
    #[error("configuration error: {0}")]
    ConfigError(String),
}

impl From<Box<dyn std::error::Error>> for Error {
    fn from(error: Box<dyn std::error::Error>) -> Self {
        Self::Error(format!("{error}"))
    }
}

impl From<String> for Error {
    fn from(error: String) -> Self {
        Self::Error(error)
    }
}

impl From<&str> for Error {
    fn from(error: &str) -> Self {
        Self::Error(error.to_string())
    }
}
