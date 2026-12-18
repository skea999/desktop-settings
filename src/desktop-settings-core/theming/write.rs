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

enum PathKind {
    Missing,
    Symlink,
    File,
    Dir,
    Other,
}

fn path_kind(path: &Path) -> Result<PathKind, ThemingError> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Ok(PathKind::Symlink),
        Ok(meta) if meta.is_file() => Ok(PathKind::File),
        Ok(meta) if meta.is_dir() => Ok(PathKind::Dir),
        Ok(_) => Ok(PathKind::Other),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(PathKind::Missing),
        Err(error) => Err(ThemingError::Io(format!(
            "stat {}: {error}",
            path.display()
        ))),
    }
}

/// Return whether `path` is an existing regular file, rejecting symlinks and
/// non-regular files with the shared theming error.
fn regular_path(path: &Path) -> Result<bool, ThemingError> {
    match path_kind(path)? {
        PathKind::File => Ok(true),
        PathKind::Missing => Ok(false),
        PathKind::Symlink => Err(ThemingError::Invalid(format!(
            "refusing symlinked theming file: {}",
            path.display()
        ))),
        PathKind::Dir | PathKind::Other => Err(ThemingError::Invalid(format!(
            "not a regular file: {}",
            path.display()
        ))),
    }
}

fn create_dir_700(path: &Path, recursive: bool) -> Result<(), ThemingError> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(recursive);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(path)
        .map_err(|error| ThemingError::Io(format!("create {}: {error}", path.display())))
}

/// Verify `dir` lies under `root` component by component: reject symlinks,
/// reject `..`, and optionally create missing directories (0700).
fn verify_dir_under(root: &Path, dir: &Path, create: bool) -> Result<bool, ThemingError> {
    if !root.is_absolute() {
        return Err(ThemingError::Invalid(format!(
            "root is not absolute: {}",
            root.display()
        )));
    }
    if !dir.starts_with(root) {
        return Err(ThemingError::Invalid(format!(
            "theming path escapes root: {}",
            dir.display()
        )));
    }
    let rel = dir.strip_prefix(root).map_err(|_| {
        ThemingError::Invalid(format!("theming path escapes root: {}", dir.display()))
    })?;
    for component in rel.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(ThemingError::Invalid(format!(
                "theming path escapes root: {}",
                dir.display()
            )));
        }
    }
    let root_real = match std::fs::canonicalize(root) {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if !create {
                return Ok(false);
            }
            create_dir_700(root, true)?;
            std::fs::canonicalize(root).map_err(|error| {
                ThemingError::Io(format!("resolve root {}: {error}", root.display()))
            })?
        }
        Err(error) => {
            return Err(ThemingError::Io(format!(
                "resolve root {}: {error}",
                root.display()
            )));
        }
    };
    if !root_real.is_dir() {
        return Err(ThemingError::Invalid(format!(
            "not a directory: {}",
            root_real.display()
        )));
    }
    let mut current = root_real;
    for component in rel.components() {
        let Component::Normal(part) = component else {
            return Err(ThemingError::Invalid(format!(
                "theming path escapes root: {}",
                dir.display()
            )));
        };
        current.push(part);
        match path_kind(&current)? {
            PathKind::Dir => {}
            PathKind::Missing => {
                if !create {
                    return Ok(false);
                }
                create_dir_700(&current, false)?;
            }
            PathKind::Symlink => {
                return Err(ThemingError::Invalid(format!(
                    "refusing symlinked theming path: {}",
                    current.display()
                )));
            }
            PathKind::File | PathKind::Other => {
                return Err(ThemingError::Invalid(format!(
                    "not a directory: {}",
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

/// Read a user file under `root` (bounded, no final symlink), treating
/// "missing" as empty. Non-UTF-8 input is rejected without modification.
pub(super) fn read_under_home(root: &Path, path: &Path) -> Result<String, ThemingError> {
    if !path.starts_with(root) {
        return Err(ThemingError::Invalid(format!(
            "theming path escapes root: {}",
            path.display()
        )));
    }
    let Some(dir) = path.parent() else {
        return Err(ThemingError::Invalid(format!(
            "theming path has no parent: {}",
            path.display()
        )));
    };
    if !verify_dir_under(root, dir, false)? {
        return Ok(String::new());
    }
    if !regular_path(path)? {
        return Ok(String::new());
    }
    let bytes = guard::read_optional_nofollow(path)?.unwrap_or_default();
    String::from_utf8(bytes).map_err(|_| {
        ThemingError::Invalid(format!(
            "theming file is not valid UTF-8: {}",
            path.display()
        ))
    })
}

/// Write `contents` to `path` under `root` atomically, rotating a backup of
/// the previous regular file. Returns `true` when the file changed.
pub(super) fn write_under_home(
    root: &Path,
    path: &Path,
    contents: &[u8],
) -> Result<bool, ThemingError> {
    if !path.starts_with(root) {
        return Err(ThemingError::Invalid(format!(
            "theming path escapes root: {}",
            path.display()
        )));
    }
    let dir = path.parent().ok_or_else(|| {
        ThemingError::Invalid(format!("theming path has no parent: {}", path.display()))
    })?;
    verify_dir_under(root, dir, true)?;

    if regular_path(path)? {
        let existing = guard::read_optional_nofollow(path)?;
        if existing.as_deref() == Some(contents) {
            return Ok(false);
        }
        if existing.is_some() {
            backup::create(path)?;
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

#[derive(Debug)]
enum JsoncKind {
    Object(Vec<JsoncMember>),
    Other,
}

#[derive(Debug)]
struct JsoncMember {
    key: String,
    key_start: usize,
    value: JsoncNode,
    comma_after: Option<usize>,
}

#[derive(Debug)]
struct JsoncNode {
    start: usize,
    end: usize,
    kind: JsoncKind,
}

const MAX_JSONC_DEPTH: usize = 128;

/// Minimal JSONC syntax tree with byte spans so merges splice only the
/// affected values and keep comments, whitespace, trailing commas, and key
/// order byte-for-byte.
struct JsoncParser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsoncParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn error(&self, message: &str) -> ThemingError {
        ThemingError::Invalid(format!(
            "parse json settings: {message} at byte {}",
            self.pos
        ))
    }

    fn json_error(&self, error: serde_json::Error) -> ThemingError {
        ThemingError::Invalid(format!("parse json settings: {error}"))
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_document(&mut self) -> Result<JsoncNode, ThemingError> {
        self.skip_ws_comments()?;
        if self.pos >= self.bytes.len() {
            return Err(self.error("expected JSON value"));
        }
        let node = self.parse_value(0)?;
        self.skip_ws_comments()?;
        if self.pos != self.bytes.len() {
            return Err(self.error("unexpected trailing characters"));
        }
        Ok(node)
    }

    fn skip_ws_comments(&mut self) -> Result<(), ThemingError> {
        loop {
            while self
                .peek()
                .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
            {
                self.pos += 1;
            }
            if self.peek() != Some(b'/') {
                return Ok(());
            }
            match self.bytes.get(self.pos + 1).copied() {
                Some(b'/') => {
                    self.pos += 2;
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                }
                Some(b'*') => {
                    self.pos += 2;
                    let mut closed = false;
                    while self.pos + 1 < self.bytes.len() {
                        if self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/' {
                            self.pos += 2;
                            closed = true;
                            break;
                        }
                        self.pos += 1;
                    }
                    if !closed {
                        return Err(self.error("unterminated block comment"));
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn scan_string(&mut self) -> Result<usize, ThemingError> {
        self.pos += 1; // opening quote
        let mut escaped = false;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            self.pos += 1;
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                return Ok(self.pos);
            } else if byte < 0x20 {
                return Err(self.error("control character in string"));
            }
        }
        Err(self.error("unterminated string"))
    }

    fn parse_string_value(&mut self) -> Result<(usize, usize), ThemingError> {
        let start = self.pos;
        let end = self.scan_string()?;
        serde_json::from_str::<String>(&self.input[start..end])
            .map_err(|error| self.json_error(error))?;
        Ok((start, end))
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsoncNode, ThemingError> {
        if depth > MAX_JSONC_DEPTH {
            return Err(self.error("nesting exceeds maximum depth"));
        }
        self.skip_ws_comments()?;
        let start = self.pos;
        let byte = self
            .peek()
            .ok_or_else(|| self.error("expected JSON value"))?;
        match byte {
            b'{' => self.parse_object(depth),
            b'[' => self.parse_array(depth),
            b'"' => {
                let (start, end) = self.parse_string_value()?;
                Ok(JsoncNode {
                    start,
                    end,
                    kind: JsoncKind::Other,
                })
            }
            b'-' | b'0'..=b'9' => {
                self.pos += 1;
                while self.peek().is_some_and(|byte| {
                    matches!(byte, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                }) {
                    self.pos += 1;
                }
                let end = self.pos;
                serde_json::from_str::<serde_json::Value>(&self.input[start..end])
                    .map_err(|error| self.json_error(error))?;
                Ok(JsoncNode {
                    start,
                    end,
                    kind: JsoncKind::Other,
                })
            }
            b't' | b'f' | b'n' => {
                let (literal, length) = match byte {
                    b't' => ("true", 4),
                    b'f' => ("false", 5),
                    _ => ("null", 4),
                };
                if self.input[start..].starts_with(literal) {
                    self.pos += length;
                    Ok(JsoncNode {
                        start,
                        end: self.pos,
                        kind: JsoncKind::Other,
                    })
                } else {
                    Err(self.error("invalid literal"))
                }
            }
            _ => Err(self.error("expected JSON value")),
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsoncNode, ThemingError> {
        let start = self.pos;
        self.pos += 1;
        let mut members = Vec::new();
        self.skip_ws_comments()?;
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsoncNode {
                start,
                end: self.pos,
                kind: JsoncKind::Object(members),
            });
        }
        loop {
            self.skip_ws_comments()?;
            if self.peek() != Some(b'"') {
                return Err(self.error("expected object key string"));
            }
            let key_start = self.pos;
            let key_end = self.scan_string()?;
            let key: String = serde_json::from_str(&self.input[key_start..key_end])
                .map_err(|error| self.json_error(error))?;
            self.skip_ws_comments()?;
            if self.peek() != Some(b':') {
                return Err(self.error("expected ':' after object key"));
            }
            self.pos += 1;
            let value = self.parse_value(depth + 1)?;
            self.skip_ws_comments()?;
            match self.peek() {
                Some(b',') => {
                    let comma_after = self.pos;
                    self.pos += 1;
                    members.push(JsoncMember {
                        key,
                        key_start,
                        value,
                        comma_after: Some(comma_after),
                    });
                    self.skip_ws_comments()?;
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        break;
                    }
                }
                Some(b'}') => {
                    self.pos += 1;
                    members.push(JsoncMember {
                        key,
                        key_start,
                        value,
                        comma_after: None,
                    });
                    break;
                }
                _ => return Err(self.error("expected ',' or '}' in object")),
            }
        }
        Ok(JsoncNode {
            start,
            end: self.pos,
            kind: JsoncKind::Object(members),
        })
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsoncNode, ThemingError> {
        let start = self.pos;
        self.pos += 1;
        self.skip_ws_comments()?;
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsoncNode {
                start,
                end: self.pos,
                kind: JsoncKind::Other,
            });
        }
        loop {
            let _ = self.parse_value(depth + 1)?;
            self.skip_ws_comments()?;
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws_comments()?;
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        break;
                    }
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.error("expected ',' or ']' in array")),
            }
        }
        Ok(JsoncNode {
            start,
            end: self.pos,
            kind: JsoncKind::Other,
        })
    }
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

fn encode_json_error(error: serde_json::Error) -> ThemingError {
    ThemingError::Invalid(format!("encode json settings: {error}"))
}

fn render_json_value(value: &serde_json::Value) -> Result<String, ThemingError> {
    serde_json::to_string(value).map_err(encode_json_error)
}

fn render_json_value_at_indent(
    value: &serde_json::Value,
    member_indent: &str,
) -> Result<String, ThemingError> {
    let pretty = serde_json::to_string_pretty(value).map_err(encode_json_error)?;
    if pretty.contains('\n') {
        Ok(pretty.replace('\n', &format!("\n{member_indent}")))
    } else {
        Ok(pretty)
    }
}

fn line_start(input: &str, index: usize) -> usize {
    input[..index].rfind('\n').map_or(0, |newline| newline + 1)
}

fn leading_whitespace(input: &str, index: usize) -> &str {
    let start = line_start(input, index);
    let line = &input[start..index];
    let length = line
        .bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count();
    &line[..length]
}

#[derive(Debug)]
struct Edit {
    start: usize,
    end: usize,
    replacement: String,
}

fn insert_members(
    input: &str,
    node: &JsoncNode,
    members: &[JsoncMember],
    missing: &[(&str, &serde_json::Value)],
    edits: &mut Vec<Edit>,
) -> Result<(), ThemingError> {
    let close = node.end - 1;
    let open = node.start;
    let close_line_start = line_start(input, close);
    let before_close = &input[close_line_start..close];
    let own_line_close = before_close
        .bytes()
        .all(|byte| matches!(byte, b' ' | b'\t'))
        && close_line_start > open;
    let trailing_style = members
        .last()
        .and_then(|member| member.comma_after)
        .is_some();
    if let Some(last) = members.last()
        && last.comma_after.is_none()
    {
        edits.push(Edit {
            start: last.value.end,
            end: last.value.end,
            replacement: ",".to_string(),
        });
    }
    if own_line_close {
        let close_indent = before_close;
        let existing_indent = members.first().and_then(|member| {
            let start = line_start(input, member.key_start);
            let prefix = &input[start..member.key_start];
            (start > open && prefix.bytes().all(|byte| matches!(byte, b' ' | b'\t')))
                .then(|| prefix.to_string())
        });
        let member_indent = existing_indent.unwrap_or_else(|| format!("{close_indent}  "));
        let block = render_missing_block(missing, &member_indent, trailing_style)?;
        edits.push(Edit {
            start: close_line_start,
            end: close_line_start,
            replacement: block,
        });
        return Ok(());
    }

    let base_indent = leading_whitespace(input, open).to_string();
    let member_indent = format!("{base_indent}  ");
    let mut block = String::from("\n");
    block.push_str(&render_missing_block(
        missing,
        &member_indent,
        trailing_style,
    )?);
    block.push_str(&base_indent);
    edits.push(Edit {
        start: close,
        end: close,
        replacement: block,
    });
    Ok(())
}

fn render_missing_block(
    missing: &[(&str, &serde_json::Value)],
    member_indent: &str,
    trailing_style: bool,
) -> Result<String, ThemingError> {
    let mut lines = Vec::with_capacity(missing.len());
    for &(key, value) in missing {
        let key_json = serde_json::to_string(key).map_err(encode_json_error)?;
        let value_json = render_json_value_at_indent(value, member_indent)?;
        lines.push(format!("{member_indent}{key_json}: {value_json}"));
    }
    let mut block = lines.join(",\n");
    if trailing_style {
        block.push(',');
    }
    block.push('\n');
    Ok(block)
}

fn merge_object_edits(
    input: &str,
    node: &JsoncNode,
    updates: &[(&str, &serde_json::Value)],
    edits: &mut Vec<Edit>,
) -> Result<(), ThemingError> {
    let JsoncKind::Object(members) = &node.kind else {
        return Err(ThemingError::Invalid(
            "json settings root is not an object".to_string(),
        ));
    };
    let mut missing: Vec<(&str, &serde_json::Value)> = Vec::new();
    for &(key, update) in updates {
        if let Some(member) = members.iter().rev().find(|member| member.key == key) {
            match (&member.value.kind, update) {
                (JsoncKind::Object(_), serde_json::Value::Object(map)) => {
                    let nested: Vec<(&str, &serde_json::Value)> = map
                        .iter()
                        .map(|(nested_key, nested_value)| (nested_key.as_str(), nested_value))
                        .collect();
                    merge_object_edits(input, &member.value, &nested, edits)?;
                }
                _ => {
                    let rendered = render_json_value(update)?;
                    if input[member.value.start..member.value.end] != *rendered.as_str() {
                        edits.push(Edit {
                            start: member.value.start,
                            end: member.value.end,
                            replacement: rendered,
                        });
                    }
                }
            }
        } else if !missing.iter().any(|(existing, _)| *existing == key) {
            missing.push((key, update));
        }
    }
    if !missing.is_empty() {
        insert_members(input, node, members, &missing, edits)?;
    }
    Ok(())
}

fn apply_edits(input: &str, mut edits: Vec<Edit>) -> Result<String, ThemingError> {
    edits.sort_by_key(|edit| (edit.start, edit.end));
    let mut out = String::with_capacity(input.len() + 256);
    let mut cursor = 0usize;
    for edit in edits {
        if edit.start < cursor || edit.start > edit.end || edit.end > input.len() {
            return Err(ThemingError::Invalid(
                "overlapping json merge edits".to_string(),
            ));
        }
        out.push_str(&input[cursor..edit.start]);
        out.push_str(&edit.replacement);
        cursor = edit.end;
    }
    out.push_str(&input[cursor..]);
    Ok(out)
}

/// Merge a JSONC object file in place: `updates` replace/add keys inside the
/// existing document, preserving comments, formatting, trailing commas, key
/// order, and unrelated members byte-for-byte.
pub(super) fn merge_json(
    existing: &str,
    updates: &[(&str, serde_json::Value)],
) -> Result<String, ThemingError> {
    if existing.trim().is_empty() {
        let mut root = serde_json::Map::new();
        for (key, update) in updates {
            root.insert((*key).to_string(), update.clone());
        }
        let mut text = serde_json::to_string_pretty(&serde_json::Value::Object(root))
            .map_err(encode_json_error)?;
        text.push('\n');
        return Ok(text);
    }
    let mut parser = JsoncParser::new(existing);
    let root = parser.parse_document()?;
    if !matches!(&root.kind, JsoncKind::Object(_)) {
        return Err(ThemingError::Invalid(
            "json settings root is not an object".to_string(),
        ));
    }
    let update_refs: Vec<(&str, &serde_json::Value)> =
        updates.iter().map(|(key, value)| (*key, value)).collect();
    let mut edits = Vec::new();
    merge_object_edits(existing, &root, &update_refs, &mut edits)?;
    apply_edits(existing, edits)
}
