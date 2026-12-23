#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! Command-line front end for the standalone Raffi YAML validator.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use raffi_validate::{
    SCHEMA_VERSION, ValidationIssue, ValidationReport, read_bounded_file, version,
};

const USAGE: &str = "usage: raffi-validate <path> [--json]";

enum Invocation {
    Check { path: PathBuf, json: bool },
    ShowVersion,
    ShowHelp,
}

fn parse_args() -> Result<Invocation, String> {
    let mut target: Option<PathBuf> = None;
    let mut json_output = false;
    for argument in std::env::args_os().skip(1) {
        let text = argument
            .to_str()
            .ok_or_else(|| "arguments must be valid UTF-8".to_owned())?;
        match text {
            "--json" => json_output = true,
            "--version" | "-V" => return Ok(Invocation::ShowVersion),
            "--help" | "-h" => return Ok(Invocation::ShowHelp),
            value if value.starts_with('-') => {
                return Err(format!("unknown option: {value}"));
            }
            value => {
                if target.is_some() {
                    return Err("unexpected extra argument".to_owned());
                }
                target = Some(PathBuf::from(value));
            }
        }
    }
    let path = target.ok_or_else(|| "missing configuration path".to_owned())?;
    Ok(Invocation::Check {
        path,
        json: json_output,
    })
}

fn render_finding(issue: &ValidationIssue) -> String {
    let location = issue.path.as_deref().unwrap_or("<root>");
    format!("{location}: {}", issue.message)
}

fn emit(report: &ValidationReport, json: bool) -> Result<(), String> {
    if json {
        let body = serde_json::to_string_pretty(report)
            .map_err(|error| format!("cannot serialize report: {error}"))?;
        println!("{body}");
        return Ok(());
    }
    if report.valid {
        println!("valid");
    }
    for finding in &report.errors {
        eprintln!("error: {}", render_finding(finding));
    }
    for finding in &report.warnings {
        eprintln!("warning: {}", render_finding(finding));
    }
    Ok(())
}

fn check_file(path: &Path, json: bool) -> ExitCode {
    let bytes = match read_bounded_file(path) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("raffi-validate: {message}");
            return ExitCode::from(2);
        }
    };
    let report = match String::from_utf8(bytes) {
        Ok(document) => raffi_validate::validate_content(&document),
        Err(error) => ValidationReport::invalid(format!("config is not valid UTF-8: {error}")),
    };
    if let Err(message) = emit(&report, json) {
        eprintln!("raffi-validate: {message}");
        return ExitCode::from(2);
    }
    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let invocation = match parse_args() {
        Ok(invocation) => invocation,
        Err(message) => {
            eprintln!("raffi-validate: {message}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match invocation {
        Invocation::ShowHelp => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Invocation::ShowVersion => {
            println!(
                "raffi-validate {} (raffi schema {SCHEMA_VERSION})",
                version()
            );
            ExitCode::SUCCESS
        }
        Invocation::Check { path, json } => check_file(&path, json),
    }
}
