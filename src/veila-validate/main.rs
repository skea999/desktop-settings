#![forbid(unsafe_code)]
//! `veila-validate <path> [--json] [--base-dir DIR]`
//!
//! Exit codes: `0` valid, `1` invalid, `2` usage or I/O error.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use veila_validate::{SCHEMA_VERSION, ValidationReport, read_bounded_file, version};

const USAGE: &str = "usage: veila-validate <path> [--json] [--base-dir DIR]";

enum Command {
    Check(Options),
    Version,
    Help,
}

struct Options {
    path: PathBuf,
    json: bool,
    base_dir: Option<PathBuf>,
}

fn main() -> ExitCode {
    let command = match parse_args(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("veila-validate: {message}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Version => {
            println!(
                "veila-validate {} (veila schema {SCHEMA_VERSION})",
                version()
            );
            ExitCode::SUCCESS
        }
        Command::Help => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Command::Check(options) => check(&options),
    }
}

fn check(options: &Options) -> ExitCode {
    let bytes = match read_bounded_file(&options.path) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("veila-validate: {message}");
            return ExitCode::from(2);
        }
    };
    let report = match String::from_utf8(bytes) {
        Ok(content) => {
            let config_dir = options.base_dir.as_deref().or_else(|| {
                options
                    .path
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                    .or(Some(Path::new(".")))
            });
            veila_validate::validate_content(&content, config_dir)
        }
        Err(error) => ValidationReport::invalid(format!("config is not valid UTF-8: {error}")),
    };
    if options.json {
        if let Err(error) = print_json(&report) {
            eprintln!("veila-validate: cannot serialize report: {error}");
            return ExitCode::from(2);
        }
    } else {
        print_text(&report);
    }
    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut path = None;
    let mut json = false;
    let mut base_dir = None;
    while let Some(arg) = args.next() {
        let Some(text) = arg.to_str() else {
            return Err("arguments must be valid UTF-8".to_owned());
        };
        if text == "--json" {
            json = true;
        } else if text == "--base-dir" {
            let value = args
                .next()
                .ok_or_else(|| "--base-dir needs a directory".to_owned())?;
            base_dir = Some(PathBuf::from(value));
        } else if let Some(value) = text.strip_prefix("--base-dir=") {
            if value.is_empty() {
                return Err("--base-dir needs a directory".to_owned());
            }
            base_dir = Some(PathBuf::from(value));
        } else if text == "--version" || text == "-V" {
            return Ok(Command::Version);
        } else if text == "--help" || text == "-h" {
            return Ok(Command::Help);
        } else if text.starts_with('-') {
            return Err(format!("unknown option: {text}"));
        } else if path.replace(PathBuf::from(text)).is_some() {
            return Err("unexpected extra argument".to_owned());
        }
    }
    let path = path.ok_or_else(|| "missing configuration path".to_owned())?;
    Ok(Command::Check(Options {
        path,
        json,
        base_dir,
    }))
}

fn print_json(report: &ValidationReport) -> Result<(), serde_json::Error> {
    println!("{}", serde_json::to_string_pretty(report)?);
    Ok(())
}

fn print_text(report: &ValidationReport) {
    if report.valid {
        println!("valid");
    }
    for issue in &report.errors {
        eprintln!("error: {}", formatted(issue));
    }
    for issue in &report.warnings {
        eprintln!("warning: {}", formatted(issue));
    }
}

fn formatted(issue: &veila_validate::ValidationIssue) -> String {
    match issue.path.as_deref() {
        Some(path) => format!("{path}: {}", issue.message),
        None => issue.message.clone(),
    }
}
