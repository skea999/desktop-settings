//! User-home file writes for theming: containment-checked atomic replace,
//! backup rotation, and small merge helpers (INI, flatpak overrides, JSON).
//!
//! The app runs as the current user, so no ownership changes are needed, but
//! every path must stay strictly under the resolved home directory and no
//! parent component may be a symlink.

use std::path::{Component, Path};

use crate::fs::atomic;
use crate::fs::backup;
use crate::fs::guard;

use super::ThemingError;
use super::color::sane_ini_value;

/// Verify `dir` lies under `home` component by component: reject symlinks,
/// reject `..`, and optionally create missing directories (0700).
fn verify_dir_under(home: &Path, dir: &Path, create: bool) -> Result<bool, ThemingError> {
    if !home.is_absolute() {
        return Err(ThemingError::Invalid(format!(
            "home is not absolute: {}",
            home.display()
        )));
    }
    if !dir.starts_with(home) {
        return Err(ThemingError::Invalid(format!(
            "theming path escapes home: {}",
            dir.display()
        )));
    }
    let home_real = std::fs::canonicalize(home)
        .map_err(|error| ThemingError::Io(format!("resolve home {}: {error}", home.display())))?;
    let rel = dir.strip_prefix(home).map_err(|_| {
        ThemingError::Invalid(format!("theming path escapes home: {}", dir.display()))
    })?;
    let mut current = home_real;
    for component in rel.components() {
        let Component::Normal(part) = component else {
            return Err(ThemingError::Invalid(format!(
                "theming path escapes home: {}",
                dir.display()
            )));
        };
        current.push(part);
        match std::fs::symlink_metadata(&current) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(ThemingError::Invalid(format!(
                    "refusing symlinked theming path: {}",
                    current.display()
                )));
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => {
                return Err(ThemingError::Invalid(format!(
                    "not a directory: {}",
                    current.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Ok(false);
                }
                let mut builder = std::fs::DirBuilder::new();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    builder.mode(0o700);
                }
                builder.create(&current).map_err(|error| {
                    ThemingError::Io(format!("create {}: {error}", current.display()))
                })?;
            }
            Err(error) => {
                return Err(ThemingError::Io(format!(
                    "stat {}: {error}",
                    current.display()
                )));
            }
        }
    }
    Ok(true)
}

/// Create a directory chain under `home` (no symlinks, no `..`).
pub(super) fn mkdir_under_home(home: &Path, dir: &Path) -> Result<(), ThemingError> {
    verify_dir_under(home, dir, true).map(|_| ())
}

/// Read a user file under `home` (bounded), treating "missing" as empty.
pub(super) fn read_under_home(home: &Path, path: &Path) -> Result<String, ThemingError> {
    if !path.starts_with(home) {
        return Err(ThemingError::Invalid(format!(
            "theming path escapes home: {}",
            path.display()
        )));
    }
    let Some(dir) = path.parent() else {
        return Err(ThemingError::Invalid(format!(
            "theming path has no parent: {}",
            path.display()
        )));
    };
    if !verify_dir_under(home, dir, false)? {
        return Ok(String::new());
    }
    let bytes = guard::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Write `contents` to `path` under `home` atomically, rotating a backup of
/// the previous regular file. Returns `true` when the file changed.
pub(super) fn write_under_home(
    home: &Path,
    path: &Path,
    contents: &[u8],
) -> Result<bool, ThemingError> {
    if !path.starts_with(home) {
        return Err(ThemingError::Invalid(format!(
            "theming path escapes home: {}",
            path.display()
        )));
    }
    let dir = path.parent().ok_or_else(|| {
        ThemingError::Invalid(format!("theming path has no parent: {}", path.display()))
    })?;
    verify_dir_under(home, dir, true)?;

    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            // Replace the link itself (never write through it).
        }
        Ok(meta) if meta.is_file() => {
            let existing = guard::read(path)?;
            if existing == contents {
                return Ok(false);
            }
            backup::create(path)?;
        }
        Ok(_) => {
            return Err(ThemingError::Invalid(format!(
                "not a regular file: {}",
                path.display()
            )));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(ThemingError::Io(format!(
                "stat {}: {error}",
                path.display()
            )));
        }
    }
    atomic::write(path, contents, 0o600)?;
    Ok(true)
}

/// Merge `updates` into the INI `section` of `existing` (kept lines outside
/// the section are preserved; keys in the section are replaced in place and
/// new keys appended).
pub(super) fn merge_ini(
    existing: &str,
    section: &str,
    updates: &[(&str, &str)],
) -> Result<String, ThemingError> {
    for &(key, value) in updates {
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            || !sane_ini_value(value)
        {
            return Err(ThemingError::Invalid(format!(
                "unsafe INI key or value for `{key}`"
            )));
        }
    }
    let header = format!("[{section}]");
    let mut out: Vec<String> = Vec::new();
    let mut matched: Vec<&str> = Vec::new();
    let mut in_section = false;
    let mut section_done = false;

    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_section {
                for &(key, value) in updates {
                    if !matched.contains(&key) {
                        out.push(format!("{key}={value}"));
                        matched.push(key);
                    }
                }
                in_section = false;
                section_done = true;
            }
            if trimmed == header && !section_done {
                in_section = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_section {
            let mut replaced = false;
            for &(key, value) in updates {
                if let Some(rest) = line.trim_start().strip_prefix(key)
                    && rest.trim_start().starts_with('=')
                {
                    out.push(format!("{key}={value}"));
                    matched.push(key);
                    replaced = true;
                    break;
                }
            }
            if replaced {
                continue;
            }
        }
        out.push(line.to_string());
    }

    if in_section {
        for &(key, value) in updates {
            if !matched.contains(&key) {
                out.push(format!("{key}={value}"));
            }
        }
    } else if !section_done {
        push_section(
            &mut out,
            &header,
            updates.iter().map(|(key, value)| format!("{key}={value}")),
        );
    }

    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

/// Merge a flatpak override `filesystems=` value: existing entries kept,
/// new `entry:ro` entries added (idempotent).
pub(super) fn merge_filesystems(existing: &str, add: &[&str]) -> String {
    let mut entries: Vec<String> = existing
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    for &wanted in add {
        let wanted_path = wanted.split(':').next().unwrap_or(wanted);
        let mut present = false;
        for entry in &mut entries {
            let entry_path = entry.split(':').next().unwrap_or(entry.as_str());
            if entry_path == wanted_path {
                present = true;
                if entry != wanted {
                    *entry = wanted.to_string();
                }
            }
        }
        if !present {
            entries.push(wanted.to_string());
        }
    }
    entries.join(";")
}

/// Strip `//` / `/* */` comments outside of strings (JSONC as written by
/// VSCode/VSCodium settings.json). Trailing commas are dropped separately.
fn strip_jsonc(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escape = false;
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
            }
            '/' => match chars.peek() {
                Some('/') => {
                    for next in chars.by_ref() {
                        if next == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                }
                Some('*') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '*' && chars.peek() == Some(&'/') {
                            chars.next();
                            out.push('\n');
                            break;
                        }
                    }
                }
                _ => out.push(ch),
            },
            _ => out.push(ch),
        }
    }
    out
}

/// Drop commas whose next non-whitespace character (outside strings) is `}`
/// or `]` — the trailing commas valid JSON never contains.
fn drop_trailing_commas(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_string = false;
    let mut escape = false;
    let chars: Vec<char> = input.chars().collect();
    for (index, ch) in chars.iter().copied().enumerate() {
        if in_string {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }
        if ch == ',' {
            let mut probe = chars.iter().skip(index + 1).copied();
            let mut next = probe.next();
            while next.is_some_and(char::is_whitespace) {
                next = probe.next();
            }
            if matches!(next, Some('}' | ']')) {
                continue;
            }
        }
        out.push(ch);
    }
    out
}

/// Append one managed block; the body bytes are kept, only the closing
/// newline is ensured before the end marker.
fn push_block(out: &mut String, begin: &str, end: &str, body: &str) {
    out.push_str(begin);
    out.push('\n');
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(end);
    out.push('\n');
}

/// Append a missing section: one blank line after existing content (none at
/// the top of the file), the header, then the body lines.
fn push_section<T: Into<String>>(
    out: &mut Vec<String>,
    header: &str,
    lines: impl IntoIterator<Item = T>,
) {
    if !out.is_empty() && out.last().is_some_and(|line| !line.trim().is_empty()) {
        out.push(String::new());
    }
    out.push(header.to_string());
    out.extend(lines.into_iter().map(Into::into));
}

/// Only the FIRST balanced `begin`..`end` block is ours: a `begin` without a
/// matching `end` leaves the file untouched (never eat user content), and
/// anything after the first `end` passes through verbatim.
pub(super) fn replace_block(existing: &str, begin: &str, end: &str, body: &str) -> String {
    let lines: Vec<&str> = existing.lines().collect();
    let start = lines.iter().position(|line| line.trim() == begin);
    let Some(start) = start else {
        let mut out = existing.to_string();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        push_block(&mut out, begin, end, body);
        return out;
    };
    let stop = lines
        .get(start + 1..)
        .and_then(|tail| tail.iter().position(|line| line.trim() == end))
        .map(|offset| offset + start + 1);
    let Some(stop) = stop else {
        return existing.to_string();
    };

    let mut out = String::new();
    for line in lines.iter().take(start) {
        out.push_str(line);
        out.push('\n');
    }
    push_block(&mut out, begin, end, body);
    for line in lines.iter().skip(stop + 1) {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Replace the body of INI `section` with `body` (lines, no header), or
/// append the section when missing. Other sections stay untouched.
pub(super) fn replace_ini_section(existing: &str, section: &str, body: &str) -> String {
    let header = format!("[{section}]");
    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    let mut seen = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if skipping {
                skipping = false;
            }
            if trimmed == header && !seen {
                skipping = true;
                seen = true;
                out.push(header.clone());
                for body_line in body.lines() {
                    out.push(body_line.to_string());
                }
            } else {
                out.push(line.to_string());
            }
            continue;
        }
        if !skipping {
            out.push(line.to_string());
        }
    }
    if !seen {
        push_section(&mut out, &header, body.lines());
    }
    let mut text = out.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Merge a JSON object file: `updates` replace/add keys, everything else is
/// preserved. Returns the pretty-printed document. JSONC input (comments,
/// trailing commas — `VSCode` settings.json) is tolerated.
pub(super) fn merge_json(
    existing: &str,
    updates: &[(&str, serde_json::Value)],
) -> Result<String, ThemingError> {
    let cleaned = drop_trailing_commas(&strip_jsonc(existing));
    let mut value: serde_json::Value = if cleaned.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(&cleaned)
            .map_err(|error| ThemingError::Invalid(format!("parse json settings: {error}")))?
    };
    if !value.is_object() {
        return Err(ThemingError::Invalid(
            "json settings root is not an object".to_string(),
        ));
    }
    if let Some(object) = value.as_object_mut() {
        for (key, update) in updates {
            object.insert((*key).to_string(), update.clone());
        }
    }
    let mut text = serde_json::to_string_pretty(&value)
        .map_err(|error| ThemingError::Invalid(format!("encode json settings: {error}")))?;
    text.push('\n');
    Ok(text)
}
