// SPDX-License-Identifier: GPL-3.0-only
//! Adapter around the upstream greetd config/inish parser.
//!
//! Parsing and defaults come from `config::parse_config` (adapted directly
//! from greetd 0.10.3). This module adds the project's `ValidationReport`
//! contract: unknown-key warnings, the model's VT range 1..=63, control/format
//! character rejection, and a stable dotted path for each error.

use std::collections::BTreeSet;

use crate::config::{ConfigFile, VtSelection, parse_config};
use crate::inish::{self, Inish};
use crate::{Issue, Report};

const TOP_LEVEL_SECTIONS: [&str; 4] = ["terminal", "general", "default_session", "initial_session"];

fn allowed_fields(section: &str) -> &'static [&'static str] {
    match section {
        "terminal" => &["vt", "switch"],
        "general" => &["source_profile", "runfile", "service"],
        "default_session" | "initial_session" => &["command", "user", "service"],
        _ => &[],
    }
}

fn unknown_warnings(sections: &Inish<'_>) -> Vec<Issue> {
    let mut warnings = Vec::new();
    let names: BTreeSet<&str> = sections.keys().copied().collect();
    for &section in &names {
        let allowed = allowed_fields(section);
        if !section.is_empty() && !TOP_LEVEL_SECTIONS.contains(&section) {
            warnings.push(Issue::field(
                section.to_owned(),
                format!("unknown configuration section: {section}"),
            ));
            continue;
        }
        if let Some(fields) = sections.get(section) {
            let keys: BTreeSet<&str> = fields.keys().copied().collect();
            for &field in &keys {
                if !allowed.contains(&field) {
                    let path = if section.is_empty() {
                        field.to_owned()
                    } else {
                        format!("{section}.{field}")
                    };
                    warnings.push(Issue::field(
                        path,
                        format!("unknown configuration key: {field}"),
                    ));
                }
            }
        }
    }
    warnings
}

fn forbidden(character: char) -> bool {
    character.is_control()
        || matches!(character, '\u{2028}' | '\u{2029}')
        || matches!(
            character,
            '\u{061C}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

fn text_error(value: &str, path: &str) -> Option<Issue> {
    if value.trim().is_empty() {
        return Some(Issue::field(path, "must not be empty"));
    }
    if value.chars().any(forbidden) {
        return Some(Issue::field(
            path,
            "contains unsupported control or format characters",
        ));
    }
    None
}

fn check_session(session: &crate::config::ConfigSession, prefix: &str, out: &mut Vec<Issue>) {
    for (path, value) in [
        (format!("{prefix}.command"), session.command.as_str()),
        (format!("{prefix}.user"), session.user.as_str()),
        (format!("{prefix}.service"), session.service.as_str()),
    ] {
        if let Some(issue) = text_error(value, &path) {
            out.push(issue);
        }
    }
}

fn model_checks(file: &ConfigFile) -> Vec<Issue> {
    let mut errors = Vec::new();
    if let VtSelection::Specific(number) = file.terminal.vt
        && !(1..=63).contains(&number)
    {
        errors.push(Issue::field(
            "terminal.vt",
            "VT number must be within 1..=63",
        ));
    }
    check_session(&file.default_session, "default_session", &mut errors);
    if let Some(initial) = &file.initial_session {
        check_session(initial, "initial_session", &mut errors);
    }
    for (path, value) in [
        ("general.runfile", file.general.runfile.as_str()),
        ("general.service", file.general.service.as_str()),
    ] {
        if let Some(issue) = text_error(value, path) {
            errors.push(issue);
        }
    }
    errors
}

fn error_issue(error: &str) -> Issue {
    let path = if error.contains("no terminal specified") {
        Some("terminal")
    } else if error.contains("VT not specified")
        || error.contains("terminal.vt")
        || error.contains("vt number")
    {
        Some("terminal.vt")
    } else if error.contains("switch") {
        Some("terminal.switch")
    } else if error.contains("source_profile") {
        Some("general.source_profile")
    } else if error.contains("general.runfile") {
        Some("general.runfile")
    } else if error.contains("general.service") {
        Some("general.service")
    } else if error.contains("no default_session") {
        Some("default_session")
    } else if error.contains("default_session contains no command")
        || error.contains("default_session.command")
    {
        Some("default_session.command")
    } else if error.contains("default_session.user") {
        Some("default_session.user")
    } else if error.contains("default_session.service") {
        Some("default_session.service")
    } else if error.contains("initial_session contains no user") {
        Some("initial_session.user")
    } else if error.contains("initial_session contains no command")
        || error.contains("initial_session.command")
    {
        Some("initial_session.command")
    } else if error.contains("initial_session.user") {
        Some("initial_session.user")
    } else if error.contains("initial_session.service") {
        Some("initial_session.service")
    } else {
        None
    };

    let mut message = error.to_owned();
    if error.contains("could not parse vt number") {
        message.push_str(" (expected \"next\", \"current\", \"none\", or an integer 1..=63)");
    } else if error.contains("could not parse source_profile") {
        message.push_str(" (expected boolean true or false)");
    }
    match path {
        Some(path) => Issue::field(path, message),
        None => Issue::pathless(message),
    }
}

pub(crate) fn validate_document(source: &str) -> Report {
    let sections = match inish::parse(source) {
        Ok(sections) => sections,
        Err(error) => return Report::rejected(format!("invalid greetd config: {error}")),
    };
    let warnings = unknown_warnings(&sections);
    let parsed = match parse_config(source) {
        Ok(parsed) => parsed,
        Err(error) => {
            let message = error.to_string();
            return Report::from_findings(vec![error_issue(&message)], warnings);
        }
    };
    let errors = model_checks(&parsed);
    Report::from_findings(errors, warnings)
}
