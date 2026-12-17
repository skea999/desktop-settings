#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-only
//! `stasis-validate <path> [--json]`
//!
//! Exit codes: `0` valid, `1` invalid, `2` usage or I/O error.

use std::path::PathBuf;
use std::process::ExitCode;

use stasis_validate::{SCHEMA_VERSION, ValidationReport, read_bounded_file, version};

const USAGE: &str = "usage: stasis-validate <path> [--json]";

fn main() -> ExitCode {
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for arg in std::env::args_os().skip(1) {
        let Some(text) = arg.to_str() else {
            fail_usage("arguments must be valid UTF-8");
            return ExitCode::from(2);
        };
        match text {
            "--json" => json = true,
            "--version" | "-V" => {
                println!(
                    "stasis-validate {} (stasis schema {SCHEMA_VERSION})",
                    version()
                );
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ if text.starts_with('-') => {
                fail_usage(&format!("unknown option: {text}"));
                return ExitCode::from(2);
            }
            _ => {
                if path.replace(PathBuf::from(arg)).is_some() {
                    fail_usage("unexpected extra argument");
                    return ExitCode::from(2);
                }
            }
        }
    }
    let Some(path) = path else {
        fail_usage("missing configuration path");
        return ExitCode::from(2);
    };
    let bytes = match read_bounded_file(&path) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("stasis-validate: {message}");
            return ExitCode::from(2);
        }
    };
    let report = match String::from_utf8(bytes) {
        Ok(content) => stasis_validate::validate_content(&content),
        Err(error) => ValidationReport::invalid(format!("config is not valid UTF-8: {error}")),
    };
    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(rendered) => println!("{rendered}"),
            Err(error) => {
                eprintln!("stasis-validate: cannot serialize report: {error}");
                return ExitCode::from(2);
            }
        }
    } else {
        if report.valid {
            println!("valid");
        }
        for issue in &report.errors {
            eprintln!("error: {}", format_issue(issue));
        }
        for issue in &report.warnings {
            eprintln!("warning: {}", format_issue(issue));
        }
    }
    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn fail_usage(message: &str) {
    eprintln!("stasis-validate: {message}");
    eprintln!("{USAGE}");
}

fn format_issue(issue: &stasis_validate::ValidationIssue) -> String {
    match issue.path.as_deref() {
        Some(path) => format!("{path}: {}", issue.message),
        None => issue.message.clone(),
    }
}
