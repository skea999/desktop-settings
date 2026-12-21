//! XDG default-application associations in `mimeapps.list`.
//!
//! Only the `[Default Applications]` section is edited. Comments, ordering,
//! unknown keys, and the association sections stay byte-for-byte intact.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::lines;

/// Default-application associations.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MimeappsValues {
    /// MIME type to ordered desktop IDs.
    pub defaults: BTreeMap<String, Vec<String>>,
}

/// Parsed mimeapps file plus typed values.
#[derive(Debug, Clone)]
pub struct MimeappsConfig {
    pub(crate) source: String,
    pub(crate) values: MimeappsValues,
}

const HEADER: &str = "[Default Applications]";

impl MimeappsConfig {
    /// Parse `mimeapps.list`; a missing file is represented by an empty string.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let mut defaults = BTreeMap::new();
        let mut in_defaults = false;
        for line in source.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                in_defaults = trimmed == HEADER;
                continue;
            }
            if !in_defaults || trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key.is_empty() {
                continue;
            }
            let values: Vec<String> = value
                .split(';')
                .map(str::trim)
                .filter(|desktop| !desktop.is_empty())
                .map(str::to_owned)
                .collect();
            if !values.is_empty() {
                defaults.insert(key.to_owned(), values);
            }
        }
        Ok(Self {
            source,
            values: MimeappsValues { defaults },
        })
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn values(&self) -> &MimeappsValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> MimeappsValues {
        self.values
    }
}

/// Render only changed default associations into the original file.
pub fn apply(config: &MimeappsConfig, values: &MimeappsValues) -> Result<String, Error> {
    let (mut lines, trailing, newline) = lines::split_for_edit(&config.source)?;
    let keys: Vec<&String> = config
        .values
        .defaults
        .keys()
        .chain(values.defaults.keys())
        .collect();
    let mut seen = Vec::new();
    for key in keys {
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let before = config.values.defaults.get(key);
        let after = values.defaults.get(key).filter(|value| !value.is_empty());
        if before == after {
            continue;
        }
        let indices = find_keys(&lines, key);
        match (indices.as_slice(), after) {
            ([], Some(desktop)) => {
                let position = section_end(&lines);
                let line = format!("{key}={}", desktop.join(";"));
                match position {
                    Some(position) => lines.insert(position, line),
                    None => {
                        if !lines.is_empty()
                            && !lines.last().is_some_and(|line| line.trim().is_empty())
                        {
                            lines.push(String::new());
                        }
                        lines.push(HEADER.to_owned());
                        lines.push(line);
                    }
                }
            }
            (_, Some(desktop)) => {
                for &index in &indices {
                    let line = &lines[index];
                    let prefix = &line[..line.find('=').map_or(0, |position| position + 1)];
                    lines[index] = format!("{prefix}{}", desktop.join(";"));
                }
            }
            (_, None) => {
                for &index in indices.iter().rev() {
                    lines.remove(index);
                }
            }
        }
    }
    Ok(lines::join(&lines, trailing, newline))
}

fn find_keys(lines: &[String], key: &str) -> Vec<usize> {
    let mut indices = Vec::new();
    let mut inside = false;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            inside = trimmed == HEADER;
            continue;
        }
        if !inside || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((candidate, _)) = trimmed.split_once('=')
            && candidate.trim() == key
        {
            indices.push(index);
        }
    }
    indices
}

fn section_start(lines: &[String]) -> Option<usize> {
    lines.iter().position(|line| line.trim() == HEADER)
}

fn section_end(lines: &[String]) -> Option<usize> {
    let start = section_start(lines)?;
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if line.trim_start().starts_with('[') {
            let mut position = index;
            while position > start + 1 && lines[position - 1].trim().is_empty() {
                position -= 1;
            }
            return Some(position);
        }
    }
    Some(lines.len())
}

/// Common application roles and the MIME keys each one owns.
pub const ROLES: [(&str, &[&str]); 8] = [
    (
        "browser",
        &[
            "x-scheme-handler/http",
            "x-scheme-handler/https",
            "text/html",
        ],
    ),
    ("mail", &["x-scheme-handler/mailto"]),
    ("files", &["inode/directory"]),
    ("image", &["image/png", "image/jpeg", "image/webp"]),
    ("video", &["video/mp4", "video/x-matroska"]),
    ("audio", &["audio/mpeg", "audio/ogg"]),
    ("pdf", &["application/pdf"]),
    ("editor", &["text/plain"]),
];

/// Validate a desktop file ID before writing it.
pub fn validate_desktop_id(id: &str) -> Result<(), String> {
    if !id.ends_with(".desktop") {
        return Err(format!("{id} is not a .desktop file ID"));
    }
    if id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err(format!("{id} contains a path separator or traversal"));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
    {
        return Err(format!("{id} contains invalid characters"));
    }
    Ok(())
}

/// Validate a MIME type key before writing it into mimeapps.list.
pub fn validate_mime_type(mime: &str) -> Result<(), String> {
    if mime.is_empty() || mime.len() > 255 {
        return Err("MIME type is empty or too long".to_owned());
    }
    let mut parts = mime.split('/');
    let (Some(kind), Some(subtype), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err(format!("{mime} is not a MIME type"));
    };
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'))
    };
    if !valid(kind) || !valid(subtype) {
        return Err(format!("{mime} contains invalid characters"));
    }
    Ok(())
}
