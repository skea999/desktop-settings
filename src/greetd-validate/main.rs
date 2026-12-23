#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-only
//! Command-line entry point for `greetd-validate`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use greetd_validate::{
    Issue, Report, SCHEMA_VERSION, crate_version, read_file_bounded, validate_content,
};

const HELP: &str = "usage: greetd-validate <path> [--json]";

enum Mode {
    Check,
    Help,
    Version,
}

struct Request {
    mode: Mode,
    file: Option<PathBuf>,
    json: bool,
}

fn parse_request(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Request, String> {
    let mut request = Request {
        mode: Mode::Check,
        file: None,
        json: false,
    };
    for raw in args {
        let arg = raw
            .to_str()
            .ok_or_else(|| "arguments must be valid UTF-8".to_owned())?;
        match arg {
            "--json" => request.json = true,
            "-h" | "--help" => {
                request.mode = Mode::Help;
                return Ok(request);
            }
            "-V" | "--version" => {
                request.mode = Mode::Version;
                return Ok(request);
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option: {value}"));
            }
            value => {
                if request.file.is_some() {
                    return Err("unexpected extra argument".to_owned());
                }
                request.file = Some(PathBuf::from(value));
            }
        }
    }
    if request.file.is_none() && matches!(request.mode, Mode::Check) {
        return Err("missing configuration path".to_owned());
    }
    Ok(request)
}

fn line_for(issue: &Issue) -> String {
    match &issue.path {
        Some(path) => format!("{path}: {}", issue.message),
        None => issue.message.clone(),
    }
}

fn output_report(report: &Report, json: bool) -> Result<(), String> {
    if json {
        let text = serde_json::to_string_pretty(report)
            .map_err(|error| format!("cannot encode report: {error}"))?;
        println!("{text}");
        return Ok(());
    }
    if report.valid {
        println!("valid");
    }
    for item in &report.errors {
        eprintln!("error: {}", line_for(item));
    }
    for item in &report.warnings {
        eprintln!("warning: {}", line_for(item));
    }
    Ok(())
}

fn validate_file(path: &Path, json: bool) -> ExitCode {
    let bytes = match read_file_bounded(path) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("greetd-validate: {message}");
            return ExitCode::from(2);
        }
    };
    let report = match String::from_utf8(bytes) {
        Ok(text) => validate_content(&text),
        Err(error) => Report::rejected(format!("configuration is not valid UTF-8: {error}")),
    };
    if let Err(error) = output_report(&report, json) {
        eprintln!("greetd-validate: {error}");
        return ExitCode::from(2);
    }
    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let request = match parse_request(std::env::args_os().skip(1)) {
        Ok(request) => request,
        Err(message) => {
            eprintln!("greetd-validate: {message}");
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match request.mode {
        Mode::Help => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Mode::Version => {
            println!(
                "greetd-validate {} (greetd schema {SCHEMA_VERSION})",
                crate_version()
            );
            ExitCode::SUCCESS
        }
        Mode::Check => match request.file {
            Some(file) => validate_file(&file, request.json),
            None => ExitCode::from(2),
        },
    }
}
