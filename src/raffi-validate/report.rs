// SPDX-License-Identifier: GPL-3.0-or-later
//! Bounded issue and report types for the Raffi validator library and CLI.

use serde::{Deserialize, Serialize};

/// Largest number of findings retained in either report list.
pub(crate) const FINDING_LIMIT: usize = 200;

/// Marker replacing overflow findings once `FINDING_LIMIT` is reached.
pub(crate) const OVERFLOW: &str = "additional issues omitted; report truncated";

/// Append a finding unless the bounded list is already full.
pub(crate) fn push_issue(list: &mut Vec<ValidationIssue>, issue: ValidationIssue) {
    match list.len().cmp(&FINDING_LIMIT) {
        std::cmp::Ordering::Less => list.push(issue),
        std::cmp::Ordering::Equal => list.push(ValidationIssue::new(OVERFLOW)),
        std::cmp::Ordering::Greater => {}
    }
}

fn trim_to_limit(mut findings: Vec<ValidationIssue>) -> Vec<ValidationIssue> {
    if findings.len() > FINDING_LIMIT {
        findings.truncate(FINDING_LIMIT);
        findings.push(ValidationIssue::new(OVERFLOW));
    }
    findings
}

/// One hard error or non-blocking warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    /// Human-readable description of the finding.
    pub message: String,
    /// Dotted configuration key path when the finding belongs to a field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl ValidationIssue {
    /// Create a finding without a configuration path.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            path: None,
            message: message.into(),
        }
    }

    /// Create a finding attached to a dotted configuration path.
    #[must_use]
    pub fn at(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: Some(path.into()),
            message: message.into(),
        }
    }
}

/// Validation outcome for one Raffi YAML document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    /// True when the document has no hard errors.
    pub valid: bool,
    /// Hard errors; any entry blocks Apply.
    pub errors: Vec<ValidationIssue>,
    /// Warnings such as unknown configuration keys.
    pub warnings: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Assemble a report while bounding both finding lists.
    #[must_use]
    pub fn from_issues(errors: Vec<ValidationIssue>, warnings: Vec<ValidationIssue>) -> Self {
        Self {
            valid: errors.is_empty(),
            errors: trim_to_limit(errors),
            warnings: trim_to_limit(warnings),
        }
    }

    /// Create an invalid report containing one hard error.
    #[must_use]
    pub fn invalid(message: impl Into<String>) -> Self {
        Self {
            valid: false,
            errors: vec![ValidationIssue::new(message)],
            warnings: Vec::new(),
        }
    }
}
