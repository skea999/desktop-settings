// SPDX-License-Identifier: GPL-3.0-only
//! Validation report types shared by the library and the JSON CLI.

use serde::{Deserialize, Serialize};

/// One validation finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Human-readable message.
    pub message: String,
    /// Dotted configuration path, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl ValidationIssue {
    /// Build an issue without a path.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: None,
        }
    }

    /// Build an issue tied to a dotted path.
    #[must_use]
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: Some(path.into()),
        }
    }
}

/// Result of validating one Stasis RUNE document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// True when the document parsed and no hard error was found.
    pub valid: bool,
    /// Hard errors. Any error blocks Apply.
    pub errors: Vec<ValidationIssue>,
    /// Non-blocking findings such as legacy key aliases.
    pub warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Build a report from errors and warnings.
    #[must_use]
    pub fn from_issues(errors: Vec<ValidationIssue>, warnings: Vec<ValidationIssue>) -> Self {
        Self {
            valid: errors.is_empty(),
            errors,
            warnings,
        }
    }

    /// Build an invalid report with one error.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        let issue = ValidationIssue::new(message);
        Self {
            valid: false,
            errors: vec![issue],
            warnings: Vec::new(),
        }
    }
}
