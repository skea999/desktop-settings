//! Validation report types shared by the library and the JSON CLI.

use serde::{Deserialize, Serialize};

/// Maximum number of findings retained per report list.
pub(crate) const MAX_REPORT_ITEMS: usize = 200;

/// Marker appended when findings are omitted.
pub(crate) const TRUNCATION_MESSAGE: &str = "additional issues omitted; report truncated";

/// Add a finding while keeping report lists bounded.
pub(crate) fn push_capped(issues: &mut Vec<ValidationIssue>, issue: ValidationIssue) {
    let len = issues.len();
    if len < MAX_REPORT_ITEMS {
        issues.push(issue);
    } else if len == MAX_REPORT_ITEMS {
        issues.push(ValidationIssue::new(TRUNCATION_MESSAGE));
    }
}

fn cap_issues(mut issues: Vec<ValidationIssue>) -> Vec<ValidationIssue> {
    if issues.len() > MAX_REPORT_ITEMS {
        issues.truncate(MAX_REPORT_ITEMS);
        issues.push(ValidationIssue::new(TRUNCATION_MESSAGE));
    }
    issues
}

/// One validation error or warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Human-readable message.
    pub message: String,
    /// Dotted configuration path, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl ValidationIssue {
    /// Build an issue without a configuration path.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: None,
        }
    }

    /// Build an issue tied to a dotted configuration path.
    #[must_use]
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: Some(path.into()),
        }
    }
}

/// Result of parsing and validating one ashell configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// True when the file parsed and no hard error was found.
    pub valid: bool,
    /// Hard errors. Any error blocks Apply.
    pub errors: Vec<ValidationIssue>,
    /// Warnings. Warnings never block Apply.
    pub warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Build a valid report with the supplied warnings.
    #[must_use]
    pub fn valid(warnings: Vec<ValidationIssue>) -> Self {
        Self {
            valid: true,
            errors: Vec::new(),
            warnings: cap_issues(warnings),
        }
    }

    /// Build an invalid report with one hard error.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        Self {
            valid: false,
            errors: vec![ValidationIssue::new(message)],
            warnings: Vec::new(),
        }
    }
}
