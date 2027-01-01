//! Lossless log-notify TOML reader and semantic validation.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use regex::Regex;
use toml_edit::DocumentMut;

use super::values::{LogNotifyValues, Source};
use crate::error::{Error, invalid};
use crate::lines;

pub const DEFAULT_LINE_CAP_BYTES: usize = 8192;
pub const MAX_LINE_CAP_BYTES: usize = 1_048_576;
pub const DEFAULT_DROPPED_LOG: &str = "/var/log/log-notify.log";
pub const DEFAULT_DROPPED_LOG_MAX_BYTES: usize = 1_048_576;
pub const MAX_DROPPED_LOG_MAX_BYTES: usize = 67_108_864;
pub const DEFAULT_DROPPED_LOG_BACKUPS: usize = 3;
pub const MAX_DROPPED_LOG_BACKUPS: usize = 10;
pub const DEFAULT_QUEUE_CAPACITY: usize = 10;
pub const MAX_QUEUE_CAPACITY: usize = 100;

/// Parsed log-notify document plus typed values.
#[derive(Debug, Clone)]
pub struct LogNotifyConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: LogNotifyValues,
}

crate::toml::impl_toml_config!(LogNotifyConfig, LogNotifyValues);

impl LogNotifyConfig {
    /// Parse log-notify TOML, read typed values, and enforce semantic validity.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let config = Self::parse_unvalidated(source)?;
        validate_values(&config.values)?;
        Ok(config)
    }

    /// Parse log-notify TOML without semantic validation, preserving an
    /// editable baseline for invalid existing files.
    #[doc(hidden)]
    pub fn parse_unvalidated(source: impl Into<String>) -> Result<Self, Error> {
        crate::toml::parse_lossless(source, "log-notify")
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn values(&self) -> &LogNotifyValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> LogNotifyValues {
        self.values
    }
}

/// Reparse rendered source and enforce semantic validity without cloning it.
pub(crate) fn validate_rendered(source: &str) -> Result<(), Error> {
    let values = crate::toml::parse_values::<LogNotifyValues>(source, "log-notify")?;
    validate_values(&values)
}

/// Strict semantic validation shared by CLI, GUI, and apply.
pub(crate) fn validate_values(values: &LogNotifyValues) -> Result<(), Error> {
    let general = values.general.clone().unwrap_or_default();
    let line_cap = general.line_cap_bytes.unwrap_or(DEFAULT_LINE_CAP_BYTES);
    if !(1..=MAX_LINE_CAP_BYTES).contains(&line_cap) {
        return Err(invalid(format!(
            "log-notify general.line_cap_bytes must be between 1 and {MAX_LINE_CAP_BYTES}"
        )));
    }
    let dropped_log_max_bytes = general
        .dropped_log_max_bytes
        .unwrap_or(DEFAULT_DROPPED_LOG_MAX_BYTES);
    if dropped_log_max_bytes > MAX_DROPPED_LOG_MAX_BYTES {
        return Err(invalid(format!(
            "log-notify general.dropped_log_max_bytes must be 0 (disabled) or between 1 and {MAX_DROPPED_LOG_MAX_BYTES}"
        )));
    }
    let dropped_log_backups = general
        .dropped_log_backups
        .unwrap_or(DEFAULT_DROPPED_LOG_BACKUPS);
    if dropped_log_backups > MAX_DROPPED_LOG_BACKUPS {
        return Err(invalid(format!(
            "log-notify general.dropped_log_backups must be between 0 and {MAX_DROPPED_LOG_BACKUPS}"
        )));
    }
    let dropped = general
        .dropped_log
        .unwrap_or_else(|| DEFAULT_DROPPED_LOG.to_owned());
    if dropped.trim().is_empty() {
        return Err(invalid("log-notify general.dropped_log must not be empty"));
    }
    let dropped_path = PathBuf::from(&dropped);
    if !dropped_path.is_absolute() {
        return Err(invalid("log-notify general.dropped_log must be absolute"));
    }
    if values.sources.is_empty() {
        return Err(invalid("log-notify requires at least one [[source]]"));
    }
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for (index, source) in values.sources.iter().enumerate() {
        validate_source(source, index + 1, &dropped_path, &mut seen)?;
    }
    Ok(())
}

fn validate_source(
    source: &Source,
    number: usize,
    dropped_log: &Path,
    seen: &mut HashSet<PathBuf>,
) -> Result<(), Error> {
    let path = required_text(source.path.as_ref(), &format!("source {number}: path"))?;
    let path_buf = PathBuf::from(path);
    if !path_buf.is_absolute() {
        return Err(invalid(format!(
            "log-notify source {number}: path must be absolute"
        )));
    }
    let normalized = normalized_path(&path_buf);
    if !seen.insert(normalized) {
        return Err(invalid(format!(
            "log-notify source {number}: duplicate path {path}"
        )));
    }
    if normalized_path(&path_buf) == normalized_path(dropped_log) {
        return Err(invalid(format!(
            "log-notify general.dropped_log must not equal source path {path}"
        )));
    }
    let pattern = required_text(
        source.pattern.as_ref(),
        &format!("source {number}: pattern"),
    )?;
    let summary = required_text(
        source.summary.as_ref(),
        &format!("source {number}: summary"),
    )?;
    let body = source.body.as_deref().unwrap_or_default();
    validate_pattern(pattern, summary, body)
        .map_err(|message| invalid(format!("log-notify source {number}: {message}")))?;
    if let Some(capacity) = source.queue_capacity
        && !(1..=MAX_QUEUE_CAPACITY).contains(&capacity)
    {
        return Err(invalid(format!(
            "log-notify source {number}: queue_capacity must be 1..={MAX_QUEUE_CAPACITY}"
        )));
    }
    Ok(())
}

fn required_text<'a>(value: Option<&'a String>, context: &str) -> Result<&'a str, Error> {
    let value = value.ok_or_else(|| invalid(format!("log-notify {context} is required")))?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(invalid(format!("log-notify {context} must not be empty")));
    }
    lines::validate_text(value, &format!("log-notify {context}"), false)?;
    Ok(value.as_str())
}

fn validate_pattern(pattern: &str, summary: &str, body: &str) -> Result<(), String> {
    let regex = Regex::new(pattern).map_err(|error| format!("pattern: {error}"))?;
    let mut names = HashSet::new();
    for name in regex.capture_names().flatten() {
        if name == "line" {
            return Err("pattern: capture group `line` is reserved".to_string());
        }
        names.insert(name.to_owned());
    }
    validate_template(summary, "summary", &names)?;
    validate_template(body, "body", &names)?;
    Ok(())
}

fn validate_template(input: &str, field: &str, names: &HashSet<String>) -> Result<(), String> {
    let mut chars = input.char_indices().peekable();
    while let Some((start, character)) = chars.next() {
        match character {
            '{' => {
                if let Some((_, '{')) = chars.peek() {
                    chars.next();
                    continue;
                }
                let mut end = None;
                for (index, next) in chars.by_ref() {
                    match next {
                        '}' => {
                            end = Some(index);
                            break;
                        }
                        '{' => return Err(format!("{field}: nested `{{` in placeholder")),
                        _ => {}
                    }
                }
                let Some(end) = end else {
                    return Err(format!("{field}: unclosed `{{`; use `{{{{`"));
                };
                let name = input
                    .get(start + 1..end)
                    .ok_or_else(|| format!("{field}: invalid placeholder boundary"))?;
                if name.is_empty() {
                    return Err(format!("{field}: empty placeholder `{{}}`"));
                }
                if name != "line" && !names.contains(name) {
                    return Err(format!("{field}: unknown placeholder `{{{name}}}`"));
                }
            }
            '}' => {
                if let Some((_, '}')) = chars.peek() {
                    chars.next();
                } else {
                    return Err(format!("{field}: unmatched `}}`; use `}}}}`"));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn normalized_path(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() && !normalized.has_root() {
                    normalized.push("..");
                }
            }
            Component::RootDir | Component::Prefix(_) | Component::Normal(_) => {
                normalized.push(component.as_os_str());
            }
        }
    }
    normalized
}
