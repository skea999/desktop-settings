#![forbid(unsafe_code)]
//! `ashell-validate <path> [--json]`
//!
//! Exit codes: `0` valid, `1` invalid, `2` usage or I/O error.

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ashell_validate::{
    SCHEMA_VERSION, ValidationIssue, ValidationReport, parse_and_validate, version,
};

/// Hard cap from DS-072.
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

const USAGE: &str = "usage: ashell-validate <path> [--json]";

/// Parsed command line.
enum Command {
    Validate(Options),
    Version,
    Help,
}

/// Parsed validation options.
struct Options {
    path: PathBuf,
    json: bool,
}

fn main() -> ExitCode {
    let command = match parse_args(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("ashell-validate: {message}");
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };

    match command {
        Command::Version => {
            println!(
                "ashell-validate {} (ashell schema {SCHEMA_VERSION})",
                version()
            );
            ExitCode::SUCCESS
        }
        Command::Help => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Command::Validate(options) => validate(&options),
    }
}

fn validate(options: &Options) -> ExitCode {
    let bytes = match read_config(&options.path) {
        Ok(bytes) => bytes,
        Err(message) => {
            eprintln!("ashell-validate: {message}");
            return ExitCode::from(2);
        }
    };

    let report = match String::from_utf8(bytes) {
        Ok(content) => parse_and_validate(&content),
        Err(error) => ValidationReport::invalid(format!("config is not valid UTF-8: {error}")),
    };

    if options.json {
        match serde_json::to_string_pretty(&report) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("ashell-validate: cannot serialize report: {error}");
                return ExitCode::from(2);
            }
        }
    } else {
        print_report(&report);
    }

    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn parse_args(args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut path = None;
    let mut json = false;

    for arg in args {
        match arg.to_str() {
            Some("--json") => json = true,
            Some("--version" | "-V") => return Ok(Command::Version),
            Some("--help" | "-h") => return Ok(Command::Help),
            Some(flag) if flag.starts_with('-') => {
                return Err(format!("unknown option: {flag}"));
            }
            _ => {
                if path.replace(PathBuf::from(&arg)).is_some() {
                    return Err("unexpected extra argument".to_owned());
                }
            }
        }
    }

    let path = path.ok_or_else(|| "missing configuration path".to_owned())?;
    Ok(Command::Validate(Options { path, json }))
}

fn read_config(path: &Path) -> Result<Vec<u8>, String> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    check_metadata(path, &metadata)?;

    let file =
        fs::File::open(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    check_metadata(path, &metadata)?;

    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(format!("file is larger than 1 MiB: {}", path.display()));
    }
    Ok(bytes)
}

fn check_metadata(path: &Path, metadata: &fs::Metadata) -> Result<(), String> {
    if !metadata.is_file() {
        return Err(format!("not a regular file: {}", path.display()));
    }
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(format!("file is larger than 1 MiB: {}", path.display()));
    }
    Ok(())
}

fn print_report(report: &ValidationReport) {
    if report.valid {
        println!("valid");
    }
    for error in &report.errors {
        eprintln!("error: {}", format_issue(error));
    }
    for warning in &report.warnings {
        eprintln!("warning: {}", format_issue(warning));
    }
}

fn format_issue(issue: &ValidationIssue) -> String {
    match &issue.path {
        Some(path) => format!("{path}: {}", issue.message),
        None => issue.message.clone(),
    }
}
