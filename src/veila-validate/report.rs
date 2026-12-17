//! Validation report types shared by the library and the JSON CLI.
//!
//! Shape matches `ashell-validate`: `{ valid, errors, warnings }` with a
//! message and optional dotted key path on each issue.

use serde::{Deserialize, Serialize};

/// One validation finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Human-readable message.
    pub message: String,
    /// Dotted configuration key path, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl ValidationIssue {
    /// Build an issue without a key path.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: None,
        }
    }

    /// Build an issue tied to a dotted key path.
    #[must_use]
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: Some(path.into()),
        }
    }
}

/// Result of validating one Veila configuration document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// True when no hard error was found.
    pub valid: bool,
    /// Hard errors. Any error blocks Apply.
    pub errors: Vec<ValidationIssue>,
    /// Non-blocking findings such as unknown keys or legacy syntax.
    pub warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Build a report from issue lists.
    #[must_use]
    pub fn from_issues(errors: Vec<ValidationIssue>, warnings: Vec<ValidationIssue>) -> Self {
        Self {
            valid: errors.is_empty(),
            errors,
            warnings,
        }
    }

    /// Build an invalid report with one hard error.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        let mut report = Self::from_issues(Vec::new(), Vec::new());
        report.valid = false;
        report.errors.push(ValidationIssue::new(message));
        report
    }
}
