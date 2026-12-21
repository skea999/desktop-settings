//! RUNE parser and line-preserving editor for the managed Stasis subset.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use super::values::{
    StasisAction, StasisDefaults, StasisPattern, StasisProfile, StasisValues, render_quoted,
    valid_action_name, valid_profile_name, validate_regex,
};
use crate::error::Error;
use crate::lines;

const ACTION_NAMES: &[&str] = &[
    "startup",
    "early_dpms",
    "lock_screen",
    "dpms",
    "suspend",
    "brightness",
];

const ACTION_FIELDS: &[&str] = &[
    "timeout",
    "command",
    "resume_command",
    "notification",
    "notification_icon",
    "notify_seconds_before",
];

const MANAGED_KEYS: &[&str] = &[
    "enable_loginctl_integration",
    "enable_dbus_inhibit",
    "pre_suspend_command",
    "prepare_sleep_command",
    "monitor_gamepad",
    "monitor_games",
    "pause_on_lid_close",
    "monitor_media",
    "ignore_remote_media",
    "debounce_seconds",
    "lid_close_action",
    "lid_open_action",
    "notify_on_unpause",
    "notify_before_action",
    "notification_icon",
    "low_power_when_idle",
    "low_power_when_idle_timeout",
    "game_blacklist",
    "extra_games",
    "media_blacklist",
    "inhibit_apps",
    "suspend_inhibit_apps",
    "suspend_inhibit_media",
];

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn is_action_field(key: &str) -> bool {
    ACTION_FIELDS.contains(&key)
}

fn is_managed_key(key: &str) -> bool {
    MANAGED_KEYS.contains(&key)
}

struct RuneLineScan {
    comment_at: Option<usize>,
    close_at: Option<usize>,
    unexpected_close: bool,
    depth: usize,
}

fn regex_closes(rest: &str) -> bool {
    let mut escaped = false;
    for character in rest.chars() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '/' {
            return true;
        } else if character == '\n' {
            return false;
        }
    }
    false
}

/// Scan one RUNE line for comments, quotes, regex literals, and brackets.
fn scan_rune_line(segment: &str, starting_depth: usize, track_brackets: bool) -> RuneLineScan {
    let mut quote = None;
    let mut regex = false;
    let mut escaped = false;
    let mut depth = starting_depth;
    for (offset, character) in segment.char_indices() {
        if regex {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '/' {
                regex = false;
            }
            continue;
        }
        if let Some(active) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == active {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => {
                quote = Some(character);
                escaped = false;
            }
            '#' => {
                return RuneLineScan {
                    comment_at: Some(offset),
                    close_at: None,
                    unexpected_close: false,
                    depth,
                };
            }
            '/' if regex_closes(&segment[offset + character.len_utf8()..]) => {
                regex = true;
                escaped = false;
            }
            '[' if track_brackets => depth += 1,
            ']' if track_brackets => {
                if depth == 0 {
                    return RuneLineScan {
                        comment_at: None,
                        close_at: None,
                        unexpected_close: true,
                        depth,
                    };
                }
                depth -= 1;
                if depth == 0 {
                    return RuneLineScan {
                        comment_at: None,
                        close_at: Some(offset),
                        unexpected_close: false,
                        depth,
                    };
                }
            }
            _ => {}
        }
    }
    RuneLineScan {
        comment_at: None,
        close_at: None,
        unexpected_close: false,
        depth,
    }
}

/// First `#` comment outside RUNE quoted strings and `/.../` regex literals.
fn rune_comment_start(text: &str) -> Option<usize> {
    scan_rune_line(text, 0, false).comment_at
}

fn rune_trailing_comment(line: &str) -> Option<String> {
    rune_comment_start(line).map(|index| line[index..].trim_end().to_owned())
}

fn rune_strip_comment(line: &str) -> &str {
    match rune_comment_start(line) {
        Some(index) => &line[..index],
        None => line,
    }
}

fn rune_value_text(line: &str, value_start: usize) -> &str {
    let rest = &line[value_start..];
    let end = rune_comment_start(rest).unwrap_or(rest.len());
    rest[..end].trim()
}

fn rune_with_comment(value: &str, old: &str) -> String {
    match rune_comment_start(old) {
        Some(index) => {
            let comment = old[index..].trim_end();
            format!("{value} {comment}")
        }
        None => value.to_owned(),
    }
}

fn skip_rune_space(line: &str, mut position: usize) -> usize {
    while position < line.len() {
        let Some(character) = line[position..].chars().next() else {
            break;
        };
        if character.is_whitespace() {
            position += character.len_utf8();
        } else {
            break;
        }
    }
    position
}

/// Split a RUNE assignment into its key and value start column.
///
/// RUNE separates key and value with whitespace or an optional `=`; a `:`
/// mapping separator is not valid syntax.
fn rune_assignment(line: &str) -> Option<(&str, usize)> {
    let offset = lines::indent_of(line);
    let rest = &line[offset..];
    if rest.is_empty() {
        return None;
    }
    let separator = rest.char_indices().find_map(|(index, character)| {
        (character.is_whitespace() || character == '=').then_some(index)
    })?;
    let key = &rest[..separator];
    if key.is_empty()
        || !key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return None;
    }
    let mut value_start = skip_rune_space(line, offset + separator);
    if line[value_start..].starts_with('=') {
        value_start += 1;
        value_start = skip_rune_space(line, value_start);
    }
    if line[value_start..].starts_with(':') {
        return None;
    }
    Some((key, value_start))
}

fn is_end_marker(line: &str) -> bool {
    rune_strip_comment(line).trim() == "end"
}

fn header_name(line: &str) -> Option<&str> {
    let trimmed = rune_strip_comment(line).trim();
    let name = trimmed.strip_suffix(':')?.trim_end();
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return None;
    }
    Some(name)
}

fn rename_header_line(line: &str, new_name: &str) -> Result<String, Error> {
    let indent = lines::indent_of(line);
    let rest = &line[indent..];
    let code_end = rune_comment_start(rest).unwrap_or(rest.len());
    let Some(colon) = rest[..code_end].find(':') else {
        return Err(invalid("invalid block header"));
    };
    Ok(format!(
        "{}{new_name}:{}",
        " ".repeat(indent),
        &rest[colon + 1..]
    ))
}

#[derive(Debug, Clone, Copy)]
struct BlockSpan {
    header: usize,
    body_end: usize,
    content_end: usize,
    end_marker: Option<usize>,
    next: usize,
    indent: usize,
}

fn scan_span(lines: &[String], header: usize) -> Result<BlockSpan, Error> {
    if header_name(&lines[header]).is_none() {
        return Err(invalid(format!(
            "invalid block header at line {}",
            header + 1
        )));
    }
    let indent = lines::indent_of(&lines[header]);
    let mut last_content = header + 1;
    let mut index = header + 1;
    while index < lines.len() {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        let line_indent = lines::indent_of(line);
        if line_indent <= indent {
            if is_end_marker(line) && line_indent == indent {
                return Ok(BlockSpan {
                    header,
                    body_end: index,
                    content_end: last_content,
                    end_marker: Some(index),
                    next: index + 1,
                    indent,
                });
            }
            return Ok(BlockSpan {
                header,
                body_end: index,
                content_end: last_content,
                end_marker: None,
                next: index,
                indent,
            });
        }
        last_content = index + 1;
        index += 1;
    }
    Ok(BlockSpan {
        header,
        body_end: lines.len(),
        content_end: last_content,
        end_marker: None,
        next: lines.len(),
        indent,
    })
}

fn parse_direct_indent(
    lines: &[String],
    span: &BlockSpan,
    content_indent: &mut Option<usize>,
    index: usize,
) -> Result<(), Error> {
    let line = &lines[index];
    let indent = lines::indent_of(line);
    if indent <= span.indent {
        return Err(invalid(format!("bad indentation at line {}", index + 1)));
    }
    match content_indent {
        Some(expected) if *expected != indent => Err(invalid(format!(
            "inconsistent indentation at line {}",
            index + 1
        ))),
        Some(_) => Ok(()),
        None => {
            *content_indent = Some(indent);
            Ok(())
        }
    }
}

/// Collect an array value starting on `line_idx`, returning the bracket text and last line.
fn collect_array(
    lines: &[String],
    line_idx: usize,
    value_start: usize,
    block_indent: usize,
) -> Result<(String, usize), Error> {
    let key_indent = lines::indent_of(&lines[line_idx]);
    let mut combined = String::new();
    let mut current = line_idx;
    let mut start_col = value_start;
    let mut depth = 0usize;
    loop {
        let segment = &lines[current][start_col..];
        let scan = scan_rune_line(segment, depth, true);
        depth = scan.depth;
        if scan.unexpected_close {
            return Err(invalid(format!(
                "unexpected closing bracket at line {}",
                current + 1
            )));
        }
        let cut = scan
            .comment_at
            .unwrap_or_else(|| scan.close_at.map_or(segment.len(), |offset| offset + 1));
        combined.push_str(&segment[..cut]);
        if let Some(close_offset) = scan.close_at {
            let tail = &segment[close_offset + 1..];
            let tail_trimmed = tail.trim_start();
            if !tail_trimmed.is_empty() && !tail_trimmed.starts_with('#') {
                return Err(invalid(format!(
                    "unexpected text after array at line {}",
                    current + 1
                )));
            }
            return Ok((combined, current));
        }
        let next = current + 1;
        if next >= lines.len() {
            return Err(invalid("unterminated array value"));
        }
        if !lines::is_ignorable(&lines[next]) {
            let next_indent = lines::indent_of(&lines[next]);
            let next_trimmed = lines[next].trim_start();
            let top_level_close = next_indent == key_indent
                && key_indent == block_indent
                && next_trimmed.starts_with(']');
            if next_indent < block_indent || (next_indent == block_indent && !top_level_close) {
                return Err(invalid(format!(
                    "unterminated array at line {}",
                    current + 1
                )));
            }
            if next_indent <= key_indent && !next_trimmed.starts_with(']') {
                return Err(invalid(format!(
                    "bad array indentation at line {}",
                    next + 1
                )));
            }
        }
        combined.push('\n');
        current = next;
        start_col = 0;
    }
}

const MAX_VARIABLE_DEPTH: usize = 64;
const MAX_RESOLVED_NODES: usize = 100_000;
const MAX_RESOLVED_BYTES: usize = 4 * 1024 * 1024;
const MAX_RESOLVED_ARRAY_LEN: usize = 4_096;

#[derive(Debug, Clone, Default)]
struct RuneString {
    text: String,
    /// Byte offsets of `$` characters that were escaped as `\$` in the source.
    escaped_dollars: Vec<usize>,
}

impl RuneString {}

#[derive(Debug, Clone)]
struct GlobalDef {
    raw: String,
    is_array: bool,
}

#[derive(Debug, Clone)]
enum ResolvedValue {
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Null,
    Regex(String),
    Array(Vec<ResolvedValue>),
}

#[derive(Default)]
struct ExpansionBudget {
    nodes: Cell<usize>,
    bytes: Cell<usize>,
}

impl ExpansionBudget {
    fn charge_node(&self, context: &str) -> Result<(), Error> {
        let nodes = self.nodes.get().saturating_add(1);
        if nodes > MAX_RESOLVED_NODES {
            return Err(invalid(format!(
                "{context}: resolved value expansion exceeds maximum of {MAX_RESOLVED_NODES} nodes"
            )));
        }
        self.nodes.set(nodes);
        Ok(())
    }

    fn charge_bytes(&self, bytes: usize, context: &str) -> Result<(), Error> {
        let bytes = self.bytes.get().saturating_add(bytes);
        if bytes > MAX_RESOLVED_BYTES {
            return Err(invalid(format!(
                "{context}: resolved value expansion exceeds maximum of {MAX_RESOLVED_BYTES} bytes"
            )));
        }
        self.bytes.set(bytes);
        Ok(())
    }
}

struct Resolver {
    globals: BTreeMap<String, GlobalDef>,
    budget: ExpansionBudget,
    sys_cache: RefCell<BTreeMap<String, Result<String, String>>>,
    resolved_cache: RefCell<BTreeMap<String, ResolvedValue>>,
}

fn normalize_variable_key(key: &str) -> String {
    key.trim().replace('-', "_").to_ascii_lowercase()
}

fn valid_variable_path(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.')
        })
}

fn valid_reference_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
        && segment
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

fn next_unescaped_dollar(text: &str, from: usize, escaped: &[usize]) -> Option<usize> {
    let mut cursor = from;
    while let Some(relative) = text[cursor..].find('$') {
        let position = cursor + relative;
        if escaped.binary_search(&position).is_err() {
            return Some(position);
        }
        cursor = position + 1;
    }
    None
}

fn parse_dollar_segments(input: &str) -> Option<(Vec<&str>, usize)> {
    fn is_name_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
    }
    let bytes = input.as_bytes();
    let mut position = 0usize;
    while position < bytes.len() && is_name_byte(bytes[position]) {
        position += 1;
    }
    if position == 0 {
        return None;
    }
    let mut segments = vec![&input[..position]];
    loop {
        if position >= bytes.len() || bytes[position] != b'.' {
            break;
        }
        let mut next = position + 1;
        while next < bytes.len() && is_name_byte(bytes[next]) {
            next += 1;
        }
        if next == position + 1 {
            break;
        }
        segments.push(&input[position + 1..next]);
        position = next;
    }
    Some((segments, position))
}

fn decode_rune_string(inner: &str, context: &str) -> Result<RuneString, Error> {
    let mut out = RuneString::default();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            out.text.push(character);
            continue;
        }
        let Some(escaped) = chars.next() else {
            return Err(invalid(format!("{context}: trailing escape")));
        };
        let mapped = match escaped {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '\\' => '\\',
            '"' => '"',
            '\'' => '\'',
            '$' => '$',
            '{' => '{',
            '}' => '}',
            other => other,
        };
        if escaped == '$' {
            out.escaped_dollars.push(out.text.len());
        }
        out.text.push(mapped);
    }
    Ok(out)
}

fn parse_number_literal(token: &str, context: &str) -> Result<ResolvedValue, Error> {
    let mut seen_dot = false;
    for (index, character) in token.char_indices() {
        if index == 0 && character == '-' {
            continue;
        }
        if character.is_ascii_digit() {
            continue;
        }
        if character == '.' && !seen_dot {
            seen_dot = true;
            continue;
        }
        return Err(invalid(format!("{context}: invalid number `{token}`")));
    }
    if token == "-" || token.ends_with('.') {
        return Err(invalid(format!("{context}: invalid number `{token}`")));
    }
    if seen_dot {
        token
            .parse::<f64>()
            .map(ResolvedValue::Float)
            .map_err(|_| invalid(format!("{context}: invalid number `{token}`")))
    } else {
        match token.parse::<i64>() {
            Ok(number) => Ok(ResolvedValue::Int(number)),
            Err(_) => token
                .parse::<f64>()
                .map(ResolvedValue::Float)
                .map_err(|_| invalid(format!("{context}: invalid number `{token}`"))),
        }
    }
}

fn resolve_env(segments: &[&str]) -> Result<String, String> {
    if segments.len() != 2 {
        return Err(format!(
            "invalid $env path `${}`; use `$env.<NAME>`",
            segments.join(".")
        ));
    }
    Ok(std::env::var(segments[1]).unwrap_or_default())
}

fn resolve_runtime(segments: &[&str]) -> Result<String, String> {
    Ok(format!(
        "runtime_placeholder:{}",
        segments.get(1..).unwrap_or_default().join(".")
    ))
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn read_os_release_field(name: &str) -> Option<String> {
    let content = fs::read_to_string("/etc/os-release").ok()?;
    content
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key == name).then(|| value.trim_matches('"').to_owned())
        })
        .filter(|value| !value.is_empty())
}

fn memory_kb(name: &str) -> Option<u64> {
    let content = fs::read_to_string("/proc/meminfo").ok()?;
    content.lines().find_map(|line| {
        let rest = line.strip_prefix(name)?.strip_prefix(':')?;
        rest.split_whitespace().next()?.parse::<u64>().ok()
    })
}

fn sys_unresolved(key: &str) -> String {
    format!("unable to resolve $sys.{key}")
}

fn resolve_sys(key: &str) -> Result<String, String> {
    match key {
        "os" => Ok(std::env::consts::OS.to_owned()),
        "kernel_version" | "kernel-version" => {
            read_trimmed("/proc/sys/kernel/osrelease").ok_or_else(|| sys_unresolved(key))
        }
        "os_version" | "os-version" => Ok(read_os_release_field("PRETTY_NAME")
            .or_else(|| read_os_release_field("VERSION"))
            .unwrap_or_else(|| std::env::consts::OS.to_owned())),
        "hostname" => read_trimmed("/proc/sys/kernel/hostname")
            .or_else(|| {
                std::env::var("HOSTNAME")
                    .ok()
                    .filter(|value| !value.is_empty())
            })
            .or_else(|| std::env::var("HOST").ok().filter(|value| !value.is_empty()))
            .ok_or_else(|| sys_unresolved(key)),
        "cpu_arch" | "cpu-arch" => Ok(std::env::consts::ARCH.to_owned()),
        "uptime" => read_trimmed("/proc/uptime")
            .and_then(|value| value.split_whitespace().next().map(str::to_owned))
            .ok_or_else(|| sys_unresolved(key)),
        "cpu_count" | "cpu-count" => Ok(std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1)
            .to_string()),
        "memory_total" | "memory-total" => memory_kb("MemTotal")
            .map(|kb| format!("{kb} kB"))
            .ok_or_else(|| sys_unresolved(key)),
        "memory_free" | "memory-free" => memory_kb("MemAvailable")
            .or_else(|| memory_kb("MemFree"))
            .map(|kb| format!("{kb} kB"))
            .ok_or_else(|| sys_unresolved(key)),
        "memory_used" | "memory-used" => {
            let total = memory_kb("MemTotal").ok_or_else(|| sys_unresolved(key))?;
            let free = memory_kb("MemAvailable")
                .or_else(|| memory_kb("MemFree"))
                .ok_or_else(|| sys_unresolved(key))?;
            Ok(format!("{} kB", total.saturating_sub(free)))
        }
        other => Err(format!("unknown $sys key `{other}`")),
    }
}

impl Resolver {
    fn new(globals: BTreeMap<String, GlobalDef>) -> Self {
        Self {
            globals,
            budget: ExpansionBudget::default(),
            sys_cache: RefCell::new(BTreeMap::new()),
            resolved_cache: RefCell::new(BTreeMap::new()),
        }
    }

    fn validate_globals(&self) -> Result<(), Error> {
        for key in self.globals.keys() {
            let mut visiting = BTreeSet::new();
            self.resolve_global_with(key, key, &mut visiting, 0)?;
        }
        Ok(())
    }

    fn resolve_token(&self, raw: &str, context: &str) -> Result<ResolvedValue, Error> {
        self.resolve_token_with(raw, context, &mut BTreeSet::new(), 0)
    }

    fn string_value(&self, value: String, context: &str) -> Result<ResolvedValue, Error> {
        self.budget.charge_node(context)?;
        if !value.is_empty() {
            self.budget.charge_bytes(value.len(), context)?;
        }
        Ok(ResolvedValue::String(value))
    }

    fn resolve_token_with(
        &self,
        raw: &str,
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        if depth >= MAX_VARIABLE_DEPTH {
            return Err(invalid(format!(
                "{context}: variable resolution exceeds maximum depth {MAX_VARIABLE_DEPTH}"
            )));
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(invalid(format!("{context}: missing value")));
        }
        if trimmed.starts_with('[') {
            let items = self.resolve_array_items(trimmed, context, visiting, depth + 1)?;
            return Ok(ResolvedValue::Array(items));
        }
        if let Some(first) = trimmed.chars().next()
            && matches!(first, '"' | '\'')
        {
            return self.resolve_quoted_with(trimmed, context, visiting, depth);
        }
        match trimmed {
            "true" => {
                self.budget.charge_node(context)?;
                return Ok(ResolvedValue::Bool(true));
            }
            "false" => {
                self.budget.charge_node(context)?;
                return Ok(ResolvedValue::Bool(false));
            }
            "none" | "None" | "null" | "Null" => {
                self.budget.charge_node(context)?;
                return Ok(ResolvedValue::Null);
            }
            _ => {}
        }
        if let Some(first) = trimmed.chars().next()
            && (first.is_ascii_digit() || first == '-')
        {
            let value = parse_number_literal(trimmed, context)?;
            self.budget.charge_node(context)?;
            return Ok(value);
        }
        if let Some(name) = trimmed.strip_prefix('$') {
            if !valid_variable_path(name) {
                return Err(invalid(format!(
                    "{context}: invalid variable reference {trimmed}"
                )));
            }
            let namespace = name.split('.').next().unwrap_or("");
            if !matches!(namespace, "env" | "sys" | "runtime" | "var") {
                return Err(invalid(format!(
                    "{context}: unknown namespace `${namespace}`; use `$env`, `$sys`, `$runtime`, or `$var`"
                )));
            }
            return self.resolve_reference_with(name, context, visiting, depth);
        }
        if valid_variable_path(trimmed)
            && trimmed
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
        {
            return self.resolve_global_with(trimmed, context, visiting, depth);
        }
        Err(invalid(format!(
            "{context}: expected a quoted string or value, got {trimmed}"
        )))
    }

    fn resolve_reference_with(
        &self,
        name: &str,
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        if depth >= MAX_VARIABLE_DEPTH {
            return Err(invalid(format!(
                "{context}: variable resolution exceeds maximum depth {MAX_VARIABLE_DEPTH}"
            )));
        }
        if !valid_variable_path(name) {
            return Err(invalid(format!(
                "{context}: invalid variable reference ${name}"
            )));
        }
        let segments: Vec<&str> = name.split('.').collect();
        if segments
            .iter()
            .any(|segment| !valid_reference_segment(segment))
        {
            return Err(invalid(format!(
                "{context}: invalid variable reference ${name}"
            )));
        }
        match segments.first().copied().unwrap_or("") {
            "env" => {
                if segments.len() != 2 {
                    return Err(invalid(format!(
                        "{context}: invalid $env path `${name}`; use `$env.<NAME>`"
                    )));
                }
                let value = std::env::var(segments[1]).unwrap_or_default();
                self.string_value(value, context)
            }
            "sys" => {
                if segments.len() != 2 {
                    return Err(invalid(format!(
                        "{context}: invalid $sys path `${name}`; use `$sys.<KEY>`"
                    )));
                }
                let value = self.resolve_sys_cached(&segments)?;
                self.string_value(value, context)
            }
            "runtime" => {
                let value = resolve_runtime(&segments)
                    .map_err(|message| invalid(format!("{context}: {message}")))?;
                self.string_value(value, context)
            }
            "var" => {
                if segments.len() != 2 {
                    return Err(invalid(format!(
                        "{context}: unsupported $var path `${name}`"
                    )));
                }
                self.resolve_global_with(segments[1], context, visiting, depth)
            }
            namespace if segments.len() == 1 => {
                self.resolve_global_with(namespace, context, visiting, depth)
            }
            namespace => Err(invalid(format!(
                "{context}: unknown namespace `${namespace}`"
            ))),
        }
    }

    fn resolve_string_reference(
        &self,
        segments: &[&str],
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        match segments.first().copied().unwrap_or("") {
            "env" => {
                let value = resolve_env(segments)
                    .map_err(|message| invalid(format!("{context}: {message}")))?;
                self.string_value(value, context)
            }
            "sys" => {
                let value = self
                    .resolve_sys_cached(segments)
                    .map_err(|message| invalid(format!("{context}: {message}")))?;
                self.string_value(value, context)
            }
            "runtime" => {
                let value = resolve_runtime(segments)
                    .map_err(|message| invalid(format!("{context}: {message}")))?;
                self.string_value(value, context)
            }
            "var" => {
                if segments.len() != 2 {
                    return Err(invalid(format!(
                        "{context}: unsupported $var path `${}`",
                        segments.join(".")
                    )));
                }
                self.resolve_global_with(segments[1], context, visiting, depth)
            }
            namespace if segments.len() == 1 => {
                self.resolve_global_with(namespace, context, visiting, depth)
            }
            namespace => Err(invalid(format!(
                "{context}: unknown namespace `${namespace}`"
            ))),
        }
    }

    fn resolve_global_with(
        &self,
        name: &str,
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        if depth >= MAX_VARIABLE_DEPTH {
            return Err(invalid(format!(
                "{context}: variable resolution exceeds maximum depth {MAX_VARIABLE_DEPTH}"
            )));
        }
        if !valid_variable_path(name) {
            return Err(invalid(format!(
                "{context}: invalid variable reference ${name}"
            )));
        }
        let key = normalize_variable_key(name);
        if let Some(cached) = self.resolved_cache.borrow().get(&key).cloned() {
            return self.clone_charged(&cached, context, 0);
        }
        let Some(def) = self.globals.get(&key).cloned() else {
            return Err(invalid(format!("{context}: unknown variable ${name}")));
        };
        if !visiting.insert(key.clone()) {
            return Err(invalid(format!("{context}: recursive variable ${name}")));
        }
        let resolved = if def.is_array {
            self.resolve_array_items(&def.raw, context, visiting, depth + 1)
                .map(ResolvedValue::Array)
        } else {
            self.resolve_token_with(&def.raw, context, visiting, depth + 1)
        };
        visiting.remove(&key);
        let value = resolved?;
        let cached = self.clone_charged(&value, context, 0)?;
        self.resolved_cache.borrow_mut().insert(key, cached);
        Ok(value)
    }

    fn resolve_array_items(
        &self,
        raw: &str,
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<Vec<ResolvedValue>, Error> {
        if depth >= MAX_VARIABLE_DEPTH {
            return Err(invalid(format!(
                "{context}: variable resolution exceeds maximum depth {MAX_VARIABLE_DEPTH}"
            )));
        }
        self.budget.charge_node(context)?;
        let trimmed = raw.trim();
        if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
            return Err(invalid(format!("{context}: expected an array")));
        }
        let inner = &trimmed[1..trimmed.len() - 1];
        let mut rest = inner;
        let mut items = Vec::new();
        loop {
            rest = rest.trim_start_matches(|character: char| {
                character.is_whitespace() || character == ','
            });
            if rest.is_empty() {
                break;
            }
            if items.len() >= MAX_RESOLVED_ARRAY_LEN {
                return Err(invalid(format!(
                    "{context}: array exceeds maximum length {MAX_RESOLVED_ARRAY_LEN}"
                )));
            }
            if let Some(after) = rest.strip_prefix("r\"") {
                let Some(end) = find_quoted_end(after, '"') else {
                    return Err(invalid(format!("{context}: unterminated regex")));
                };
                let pattern = &after[..end];
                validate_regex(pattern).map_err(|error| invalid(format!("{context}: {error}")))?;
                self.budget.charge_node(context)?;
                items.push(ResolvedValue::Regex(pattern.to_owned()));
                rest = &after[end + 1..];
                continue;
            }
            if let Some(quote) = rest.chars().next()
                && matches!(quote, '"' | '\'')
            {
                let after = &rest[1..];
                let Some(end) = find_quoted_end(after, quote) else {
                    return Err(invalid(format!("{context}: unterminated string")));
                };
                let token = &rest[..end + 2];
                let value = self.resolve_quoted_with(token, context, visiting, depth + 1)?;
                items.push(value);
                rest = &rest[end + 2..];
                continue;
            }
            if let Some(after) = rest.strip_prefix('/') {
                let Some(end) = find_unescaped_slash(after) else {
                    return Err(invalid(format!("{context}: unterminated regex")));
                };
                let pattern = &after[..end];
                validate_regex(pattern).map_err(|error| invalid(format!("{context}: {error}")))?;
                self.budget.charge_node(context)?;
                items.push(ResolvedValue::Regex(pattern.to_owned()));
                rest = &after[end + 1..];
                continue;
            }
            if rest.starts_with('[') {
                let scan = scan_rune_line(rest, 0, true);
                if scan.unexpected_close {
                    return Err(invalid(format!(
                        "{context}: unexpected closing bracket in array"
                    )));
                }
                let Some(close) = scan.close_at else {
                    return Err(invalid(format!("{context}: unterminated array")));
                };
                let nested =
                    self.resolve_array_items(&rest[..=close], context, visiting, depth + 1)?;
                items.push(ResolvedValue::Array(nested));
                rest = &rest[close + 1..];
                continue;
            }
            let end = rest
                .find(|character: char| character.is_whitespace() || character == ',')
                .unwrap_or(rest.len());
            let token = &rest[..end];
            let value = self.resolve_token_with(token, context, visiting, depth + 1)?;
            items.push(value);
            rest = &rest[end..];
        }
        Ok(items)
    }

    fn resolve_quoted_with(
        &self,
        text: &str,
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        let trimmed = text.trim();
        let Some(first) = trimmed.chars().next() else {
            return Err(invalid(format!("{context}: expected a quoted string")));
        };
        if !matches!(first, '"' | '\'') || trimmed.len() < 2 || !trimmed.ends_with(first) {
            return Err(invalid(format!("{context}: expected a quoted string")));
        }
        let inner = &trimmed[1..trimmed.len() - 1];
        let decoded = decode_rune_string(inner, context)?;
        lines::validate_quoted_text(&decoded.text, context)?;
        self.resolve_string(&decoded, context, visiting, depth)
    }

    fn resolve_string(
        &self,
        text: &RuneString,
        context: &str,
        visiting: &mut BTreeSet<String>,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        let raw = text.text.as_str();
        let Some(first_dollar) = next_unescaped_dollar(raw, 0, &text.escaped_dollars) else {
            return self.string_value(raw.to_owned(), context);
        };
        if first_dollar == 0
            && let Some(rest) = raw.strip_prefix('$')
            && let Some((segments, consumed)) = parse_dollar_segments(rest)
            && consumed == rest.len()
        {
            return self.resolve_string_reference(&segments, context, visiting, depth);
        }
        self.interpolate_string(text, context)
    }

    fn interpolate_string(&self, text: &RuneString, context: &str) -> Result<ResolvedValue, Error> {
        self.budget.charge_node(context)?;
        let raw = text.text.as_str();
        let escaped = &text.escaped_dollars;
        let mut out = String::new();
        let mut cursor = 0usize;
        while let Some(dollar) = next_unescaped_dollar(raw, cursor, escaped) {
            self.push_interpolated(&mut out, &raw[cursor..dollar], context)?;
            let after = &raw[dollar + 1..];
            let Some((segments, consumed)) = parse_dollar_segments(after) else {
                self.push_interpolated(&mut out, "$", context)?;
                cursor = dollar + 1;
                continue;
            };
            match segments.first().copied().unwrap_or("") {
                "env" => {
                    let fragment = resolve_env(&segments)
                        .map_err(|message| invalid(format!("{context}: {message}")))?;
                    self.push_interpolated(&mut out, &fragment, context)?;
                }
                "sys" => {
                    let fragment = self
                        .resolve_sys_cached(&segments)
                        .map_err(|message| invalid(format!("{context}: {message}")))?;
                    self.push_interpolated(&mut out, &fragment, context)?;
                }
                _ => {
                    let literal = &raw[dollar..dollar + 1 + consumed];
                    self.push_interpolated(&mut out, literal, context)?;
                }
            }
            cursor = dollar + 1 + consumed;
        }
        self.push_interpolated(&mut out, &raw[cursor..], context)?;
        Ok(ResolvedValue::String(out))
    }

    fn push_interpolated(
        &self,
        out: &mut String,
        fragment: &str,
        context: &str,
    ) -> Result<(), Error> {
        if out.len().saturating_add(fragment.len()) > MAX_RESOLVED_BYTES {
            return Err(invalid(format!(
                "{context}: resolved value expansion exceeds maximum of {MAX_RESOLVED_BYTES} bytes"
            )));
        }
        self.budget.charge_bytes(fragment.len(), context)?;
        out.push_str(fragment);
        Ok(())
    }

    fn resolve_sys_cached(&self, segments: &[&str]) -> Result<String, Error> {
        if segments.len() != 2 {
            return Err(invalid(format!(
                "invalid $sys path `${}`; use `$sys.<KEY>`",
                segments.join(".")
            )));
        }
        let key = segments[1];
        let cached = self.sys_cache.borrow().get(key).cloned();
        let resolved = match cached {
            Some(result) => result,
            None => {
                let result = resolve_sys(key);
                self.sys_cache
                    .borrow_mut()
                    .insert(key.to_owned(), result.clone());
                result
            }
        };
        resolved.map_err(invalid)
    }

    fn clone_charged(
        &self,
        value: &ResolvedValue,
        context: &str,
        depth: usize,
    ) -> Result<ResolvedValue, Error> {
        if depth >= MAX_VARIABLE_DEPTH {
            return Err(invalid(format!(
                "{context}: variable resolution exceeds maximum depth {MAX_VARIABLE_DEPTH}"
            )));
        }
        match value {
            ResolvedValue::String(text) => {
                self.budget.charge_node(context)?;
                if !text.is_empty() {
                    self.budget.charge_bytes(text.len(), context)?;
                }
                Ok(ResolvedValue::String(text.clone()))
            }
            ResolvedValue::Int(value) => {
                self.budget.charge_node(context)?;
                Ok(ResolvedValue::Int(*value))
            }
            ResolvedValue::Float(value) => {
                self.budget.charge_node(context)?;
                Ok(ResolvedValue::Float(*value))
            }
            ResolvedValue::Bool(value) => {
                self.budget.charge_node(context)?;
                Ok(ResolvedValue::Bool(*value))
            }
            ResolvedValue::Null => {
                self.budget.charge_node(context)?;
                Ok(ResolvedValue::Null)
            }
            ResolvedValue::Regex(pattern) => {
                self.budget.charge_node(context)?;
                Ok(ResolvedValue::Regex(pattern.clone()))
            }
            ResolvedValue::Array(items) => {
                if items.len() > MAX_RESOLVED_ARRAY_LEN {
                    return Err(invalid(format!(
                        "{context}: resolved array exceeds maximum length {MAX_RESOLVED_ARRAY_LEN}"
                    )));
                }
                self.budget.charge_node(context)?;
                let mut cloned = Vec::with_capacity(items.len());
                for item in items {
                    cloned.push(self.clone_charged(item, context, depth + 1)?);
                }
                Ok(ResolvedValue::Array(cloned))
            }
        }
    }
}

fn parse_optional_string(
    raw: &str,
    context: &str,
    resolver: &Resolver,
) -> Result<Option<String>, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid(format!("{context}: missing value")));
    }
    if trimmed.eq_ignore_ascii_case("none") || trimmed.eq_ignore_ascii_case("null") {
        return Ok(None);
    }
    match resolver.resolve_token(trimmed, context)? {
        ResolvedValue::String(value) => Ok(Some(value)),
        ResolvedValue::Null => Ok(None),
        _ => Err(invalid(format!("{context}: expected a quoted string"))),
    }
}

fn parse_bool(raw: &str, context: &str, resolver: &Resolver) -> Result<bool, Error> {
    let trimmed = raw.trim();
    match resolver.resolve_token(trimmed, context)? {
        ResolvedValue::Bool(value) => Ok(value),
        _ => Err(invalid(format!(
            "{context}: expected true or false, got {trimmed}"
        ))),
    }
}

fn parse_u64(raw: &str, context: &str, resolver: &Resolver) -> Result<u64, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid(format!(
            "{context}: expected an unsigned integer, got {trimmed}"
        )));
    }
    let resolved = resolver.resolve_token(trimmed, context)?;
    match resolved {
        ResolvedValue::Int(value) if value >= 0 => Ok(value as u64),
        ResolvedValue::Float(value)
            if value.is_finite() && value >= 0.0 && value <= u64::MAX as f64 =>
        {
            Ok(value as u64)
        }
        _ => Err(invalid(format!(
            "{context}: expected an unsigned integer, got {trimmed}"
        ))),
    }
}

fn find_quoted_end(text: &str, quote: char) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
        } else if character == quote {
            return Some(index);
        }
    }
    None
}

fn find_unescaped_slash(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '/' {
            return Some(index);
        }
    }
    None
}

fn patterns_from_values(
    values: Vec<ResolvedValue>,
    context: &str,
) -> Result<Vec<StasisPattern>, Error> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        match value {
            ResolvedValue::String(value) => out.push(StasisPattern::Literal(value)),
            ResolvedValue::Regex(pattern) => out.push(StasisPattern::Regex(pattern)),
            _ => {
                return Err(invalid(format!(
                    "{context}: expected string or regex entry"
                )));
            }
        }
    }
    Ok(out)
}

fn parse_patterns(
    text: &str,
    context: &str,
    resolver: &Resolver,
) -> Result<Vec<StasisPattern>, Error> {
    let trimmed = text.trim();
    if trimmed.starts_with('[') {
        let values = resolver.resolve_array_items(trimmed, context, &mut BTreeSet::new(), 0)?;
        return patterns_from_values(values, context);
    }
    match resolver.resolve_token(trimmed, context)? {
        ResolvedValue::Array(values) => patterns_from_values(values, context),
        _ => Err(invalid(format!("{context}: expected an array"))),
    }
}

fn parse_array(raw: &str, context: &str, resolver: &Resolver) -> Result<Vec<StasisPattern>, Error> {
    parse_patterns(raw, context, resolver)
}

#[derive(Default)]
struct SectionCollect {
    values: StasisDefaults,
    seen: BTreeSet<String>,
    actions_seen: BTreeSet<String>,
    chassis_seen: BTreeSet<String>,
    mode: Option<String>,
    managed: bool,
}

fn parse_section_key(
    key: &str,
    raw: &str,
    is_array: bool,
    profile: bool,
    collect: &mut SectionCollect,
    line_no: usize,
    resolver: &Resolver,
) -> Result<(), Error> {
    let normalized = normalize_variable_key(key);
    if !collect.seen.insert(normalized.clone()) {
        return Err(invalid(format!(
            "duplicate {normalized} at line {}",
            line_no + 1
        )));
    }
    let context = normalized.clone();
    let out = &mut collect.values;
    match normalized.as_str() {
        "mode" => {
            if !profile {
                return Err(invalid(format!(
                    "mode is only valid in profiles (line {})",
                    line_no + 1
                )));
            }
            if is_array {
                return Err(invalid("mode: expected a string"));
            }
            let mode = parse_optional_string(raw, "mode", resolver)?
                .ok_or_else(|| invalid("mode: expected overlay or fresh"))?;
            let lowered = mode.to_ascii_lowercase();
            if lowered != "overlay" && lowered != "fresh" {
                return Err(invalid(format!(
                    "mode: expected overlay or fresh, got {mode}"
                )));
            }
            collect.mode = Some(lowered);
            collect.managed = true;
        }
        "enable_loginctl_integration" => {
            out.enable_loginctl_integration = Some(parse_bool(raw, &context, resolver)?);
        }
        "enable_dbus_inhibit" => {
            out.enable_dbus_inhibit = Some(parse_bool(raw, &context, resolver)?);
        }
        "pre_suspend_command" => {
            out.pre_suspend_command = parse_optional_string(raw, &context, resolver)?;
        }
        "prepare_sleep_command" => {
            out.prepare_sleep_command = parse_optional_string(raw, &context, resolver)?;
        }
        "monitor_gamepad" => out.monitor_gamepad = Some(parse_bool(raw, &context, resolver)?),
        "monitor_games" => out.monitor_games = Some(parse_bool(raw, &context, resolver)?),
        "pause_on_lid_close" => {
            out.pause_on_lid_close = Some(parse_bool(raw, &context, resolver)?);
        }
        "monitor_media" => out.monitor_media = Some(parse_bool(raw, &context, resolver)?),
        "ignore_remote_media" => {
            out.ignore_remote_media = Some(parse_bool(raw, &context, resolver)?);
        }
        "debounce_seconds" => out.debounce_seconds = Some(parse_u64(raw, &context, resolver)?),
        "lid_close_action" => {
            out.lid_close_action = parse_optional_string(raw, &context, resolver)?;
        }
        "lid_open_action" => {
            out.lid_open_action = parse_optional_string(raw, &context, resolver)?;
        }
        "notify_on_unpause" => {
            out.notify_on_unpause = Some(parse_bool(raw, &context, resolver)?);
        }
        "notify_before_action" => {
            out.notify_before_action = Some(parse_bool(raw, &context, resolver)?);
        }
        "notification_icon" => {
            out.notification_icon = parse_optional_string(raw, &context, resolver)?;
        }
        "low_power_when_idle" => {
            out.low_power_when_idle = Some(parse_bool(raw, &context, resolver)?);
        }
        "low_power_when_idle_timeout" => {
            out.low_power_when_idle_timeout = Some(parse_u64(raw, &context, resolver)?);
        }
        "game_blacklist" => {
            out.game_blacklist = Some(parse_array(raw, &context, resolver)?);
        }
        "extra_games" => {
            out.extra_games = Some(parse_array(raw, &context, resolver)?);
        }
        "media_blacklist" => {
            out.media_blacklist = Some(parse_array(raw, &context, resolver)?);
        }
        "inhibit_apps" => {
            out.inhibit_apps = Some(parse_array(raw, &context, resolver)?);
        }
        "suspend_inhibit_apps" => {
            out.suspend_inhibit_apps = Some(parse_array(raw, &context, resolver)?);
        }
        "suspend_inhibit_media" => {
            out.suspend_inhibit_media = Some(parse_array(raw, &context, resolver)?);
        }
        other if is_action_field(other) => {
            return Err(invalid(format!(
                "{other} is only valid inside an action block (line {})",
                line_no + 1
            )));
        }
        _ => return Ok(()),
    }
    collect.managed = true;
    Ok(())
}

fn parse_section(
    lines: &[String],
    span: &BlockSpan,
    profile: bool,
    resolver: &Resolver,
) -> Result<SectionCollect, Error> {
    let mut collect = SectionCollect::default();
    let mut content_indent = None;
    let mut index = span.header + 1;
    while index < span.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        parse_direct_indent(lines, span, &mut content_indent, index)?;
        let trimmed = rune_strip_comment(line).trim();
        if is_end_marker(line) {
            return Err(invalid(format!("misplaced end at line {}", index + 1)));
        }
        if let Some(name) = header_name(line) {
            let child = scan_span(lines, index)?;
            let normalized_name = normalize_variable_key(name);
            if normalized_name == "ac" || normalized_name == "battery" {
                if !collect.chassis_seen.insert(normalized_name.clone()) {
                    return Err(invalid(format!("duplicate {name} block")));
                }
                let actions = parse_chassis(lines, &child, resolver)?;
                if normalized_name == "ac" {
                    collect.values.ac = Some(actions);
                } else {
                    collect.values.battery = Some(actions);
                }
                collect.managed = true;
            } else if let Some(action) = parse_action_dispatch(lines, &child, name, resolver)? {
                if !collect.actions_seen.insert(normalized_name) {
                    return Err(invalid(format!("duplicate action block {name}")));
                }
                collect.values.actions.push(action);
                collect.managed = true;
            }
            index = child.next;
            continue;
        }
        if trimmed.ends_with(':') {
            return Err(invalid(format!(
                "invalid block header at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = rune_assignment(line) else {
            return Err(invalid(format!(
                "invalid declaration at line {}",
                index + 1
            )));
        };
        let raw_after = &line[value_start..];
        let (raw, is_array, end_line) = if raw_after.trim_start().starts_with('[') {
            let (text, end_line) = collect_array(lines, index, value_start, span.indent)?;
            (text, true, end_line)
        } else {
            (rune_value_text(line, value_start).to_owned(), false, index)
        };
        parse_section_key(key, &raw, is_array, profile, &mut collect, index, resolver)?;
        index = end_line + 1;
    }
    Ok(collect)
}

fn parse_chassis(
    lines: &[String],
    span: &BlockSpan,
    resolver: &Resolver,
) -> Result<Vec<StasisAction>, Error> {
    let mut actions = Vec::new();
    let mut seen = BTreeSet::new();
    let mut content_indent = None;
    let mut index = span.header + 1;
    while index < span.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        parse_direct_indent(lines, span, &mut content_indent, index)?;
        let trimmed = rune_strip_comment(line).trim();
        if is_end_marker(line) {
            return Err(invalid(format!("misplaced end at line {}", index + 1)));
        }
        if let Some(name) = header_name(line) {
            let child = scan_span(lines, index)?;
            let normalized_name = normalize_variable_key(name);
            if normalized_name == "ac" || normalized_name == "battery" {
                return Err(invalid(format!(
                    "nested {name} block is not valid inside a chassis block"
                )));
            }
            if let Some(action) = parse_action_dispatch(lines, &child, name, resolver)? {
                if !seen.insert(normalized_name) {
                    return Err(invalid(format!("duplicate action block {name}")));
                }
                actions.push(action);
            }
            index = child.next;
            continue;
        }
        if trimmed.ends_with(':') {
            return Err(invalid(format!(
                "invalid block header at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = rune_assignment(line) else {
            return Err(invalid(format!(
                "invalid declaration at line {}",
                index + 1
            )));
        };
        let normalized_key = normalize_variable_key(key);
        if is_managed_key(&normalized_key)
            || is_action_field(&normalized_key)
            || normalized_key == "mode"
        {
            return Err(invalid(format!(
                "{key} is not valid inside a chassis block (line {})",
                index + 1
            )));
        }
        if line[value_start..].trim_start().starts_with('[') {
            let (_, end_line) = collect_array(lines, index, value_start, span.indent)?;
            index = end_line + 1;
        } else {
            index += 1;
        }
    }
    Ok(actions)
}

fn has_action_fields(lines: &[String], span: &BlockSpan) -> bool {
    for line in &lines[span.header + 1..span.body_end] {
        if lines::is_ignorable(line) {
            continue;
        }
        if let Some((key, _)) = rune_assignment(line)
            && is_action_field(&normalize_variable_key(key))
        {
            return true;
        }
    }
    false
}

fn parse_action_dispatch(
    lines: &[String],
    span: &BlockSpan,
    name: &str,
    resolver: &Resolver,
) -> Result<Option<StasisAction>, Error> {
    if name == "default" {
        return Err(invalid(format!("invalid action block name {name}")));
    }
    let known = ACTION_NAMES.contains(&name);
    if !known && !has_action_fields(lines, span) {
        return Ok(None);
    }
    if header_name(&lines[span.header]).is_none() || !valid_action_name(name) {
        return Err(invalid(format!("invalid action block name {name}")));
    }
    let mut action = StasisAction {
        name: name.to_owned(),
        ..StasisAction::default()
    };
    let mut seen = BTreeSet::new();
    let mut content_indent = None;
    let mut index = span.header + 1;
    while index < span.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        parse_direct_indent(lines, span, &mut content_indent, index)?;
        if is_end_marker(line) {
            return Err(invalid(format!("misplaced end at line {}", index + 1)));
        }
        if header_name(line).is_some() {
            return Err(invalid(format!(
                "unexpected nested block inside action {name} at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = rune_assignment(line) else {
            return Err(invalid(format!(
                "invalid declaration at line {}",
                index + 1
            )));
        };
        let raw_after = &line[value_start..];
        if raw_after.trim_start().starts_with('[') {
            return Err(invalid(format!(
                "{key} inside action {name} cannot be an array"
            )));
        }
        let raw = rune_value_text(line, value_start).to_owned();
        let normalized_key = normalize_variable_key(key);
        let context = format!("{name}.{normalized_key}");
        if !seen.insert(normalized_key.clone()) {
            return Err(invalid(format!("duplicate {context}")));
        }
        match normalized_key.as_str() {
            "timeout" => action.timeout = Some(parse_u64(&raw, &context, resolver)?),
            "command" => action.command = parse_optional_string(&raw, &context, resolver)?,
            "resume_command" => {
                action.resume_command = parse_optional_string(&raw, &context, resolver)?;
            }
            "notification" => {
                action.notification = parse_optional_string(&raw, &context, resolver)?;
            }
            "notification_icon" => {
                action.notification_icon = parse_optional_string(&raw, &context, resolver)?;
            }
            "notify_seconds_before" => {
                action.notify_seconds_before = Some(parse_u64(&raw, &context, resolver)?);
            }
            other if is_managed_key(other) || other == "mode" => {
                return Err(invalid(format!(
                    "{other} is not valid inside action block {name} (line {})",
                    index + 1
                )));
            }
            _ => {}
        }
        index += 1;
    }
    Ok(Some(action))
}

fn collect_globals(lines: &[String]) -> Result<BTreeMap<String, GlobalDef>, Error> {
    let mut globals = BTreeMap::new();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if lines::is_ignorable(line) || lines::indent_of(line) != 0 {
            index += 1;
            continue;
        }
        let trimmed = rune_strip_comment(line).trim();
        if trimmed.starts_with('@') {
            let (_, end_line) = collect_metadata_line(lines, index)?;
            index = end_line + 1;
            continue;
        }
        if is_end_marker(line) {
            index += 1;
            continue;
        }
        if header_name(line).is_some() {
            let span = scan_span(lines, index)?;
            index = span.next;
            continue;
        }
        let Some((key, value_start)) = rune_assignment(line) else {
            index += 1;
            continue;
        };
        let normalized = normalize_variable_key(key);
        if is_managed_key(&normalized) || is_action_field(&normalized) || normalized == "mode" {
            index += 1;
            continue;
        }
        if globals.contains_key(&normalized) {
            return Err(invalid(format!(
                "duplicate top-level variable `{key}` at line {}",
                index + 1
            )));
        }
        let raw_after = &line[value_start..];
        if raw_after.trim_start().starts_with('[') {
            let (text, end_line) = collect_array(lines, index, value_start, 0)?;
            globals.insert(
                normalized,
                GlobalDef {
                    raw: text,
                    is_array: true,
                },
            );
            index = end_line + 1;
        } else {
            let raw = rune_value_text(line, value_start).to_owned();
            globals.insert(
                normalized,
                GlobalDef {
                    raw,
                    is_array: false,
                },
            );
            index += 1;
        }
    }
    Ok(globals)
}

fn valid_metadata_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

struct MetadataValueParser<'a> {
    input: &'a str,
    position: usize,
    line: usize,
}

impl MetadataValueParser<'_> {
    fn skip_space(&mut self) {
        while let Some(character) = self.peek() {
            if character.is_whitespace() {
                self.position += character.len_utf8();
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.position..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.position += character.len_utf8();
        Some(character)
    }

    fn parse_value(&mut self, depth: usize) -> Result<(), Error> {
        if depth >= MAX_VARIABLE_DEPTH {
            return Err(invalid(format!(
                "line {}: value nesting exceeds maximum depth {MAX_VARIABLE_DEPTH}",
                self.line
            )));
        }
        self.skip_space();
        let Some(character) = self.peek() else {
            return Err(invalid(format!("line {}: expected a value", self.line)));
        };
        match character {
            '"' | '\'' => self.parse_string(character),
            'r' if self.input[self.position..].starts_with("r\"") => self.parse_regex(),
            '[' => self.parse_array(depth),
            '-' | '0'..='9' => self.parse_number(),
            _ if character.is_ascii_alphabetic() || character == '_' || character == '$' => {
                self.parse_identifier()
            }
            other => Err(invalid(format!(
                "line {}: unexpected character `{other}` in value",
                self.line
            ))),
        }
    }

    fn parse_string(&mut self, quote: char) -> Result<(), Error> {
        self.bump();
        loop {
            let Some(character) = self.bump() else {
                return Err(invalid(format!(
                    "line {}: unterminated quoted string",
                    self.line
                )));
            };
            if character == quote {
                return Ok(());
            }
            if character == '\\' && self.bump().is_none() {
                return Err(invalid(format!(
                    "line {}: trailing backslash in string",
                    self.line
                )));
            }
        }
    }

    fn parse_regex(&mut self) -> Result<(), Error> {
        self.bump();
        self.bump();
        let mut out = String::new();
        loop {
            let Some(character) = self.bump() else {
                return Err(invalid(format!("line {}: unterminated regex", self.line)));
            };
            if character == '"' {
                break;
            }
            if character == '\\' {
                out.push('\\');
                let Some(escaped) = self.bump() else {
                    return Err(invalid(format!(
                        "line {}: trailing backslash in regex",
                        self.line
                    )));
                };
                out.push(escaped);
            } else {
                out.push(character);
            }
        }
        if out.contains('"') {
            return Err(invalid(format!(
                "line {}: regex cannot contain a double quote",
                self.line
            )));
        }
        validate_regex(&out).map_err(|error| invalid(format!("line {}: {error}", self.line)))
    }

    fn parse_array(&mut self, depth: usize) -> Result<(), Error> {
        self.bump();
        let mut items = 0usize;
        loop {
            self.skip_space();
            match self.peek() {
                None => {
                    return Err(invalid(format!("line {}: unterminated array", self.line)));
                }
                Some(']') => {
                    self.bump();
                    return Ok(());
                }
                Some(',') => {
                    self.bump();
                }
                Some(_) => {
                    if items >= MAX_RESOLVED_ARRAY_LEN {
                        return Err(invalid(format!(
                            "line {}: array exceeds maximum length {MAX_RESOLVED_ARRAY_LEN}",
                            self.line
                        )));
                    }
                    self.parse_value(depth + 1)?;
                    items += 1;
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<(), Error> {
        let start = self.position;
        let mut seen_dot = false;
        if self.peek() == Some('-') {
            self.bump();
        }
        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                self.bump();
            } else if character == '.' && !seen_dot {
                seen_dot = true;
                self.bump();
            } else {
                break;
            }
        }
        let token = &self.input[start..self.position];
        if token == "-" || token.ends_with('.') {
            return Err(invalid(format!(
                "line {}: invalid number `{token}`",
                self.line
            )));
        }
        if seen_dot {
            token
                .parse::<f64>()
                .map(|_| ())
                .map_err(|_| invalid(format!("line {}: invalid number `{token}`", self.line)))
        } else {
            match token.parse::<i64>() {
                Ok(_) => Ok(()),
                Err(_) => token
                    .parse::<f64>()
                    .map(|_| ())
                    .map_err(|_| invalid(format!("line {}: invalid number `{token}`", self.line))),
            }
        }
    }

    fn parse_identifier(&mut self) -> Result<(), Error> {
        if self.peek() == Some('$') {
            return self.parse_dollar_reference();
        }
        let start = self.position;
        while let Some(character) = self.peek() {
            if character.is_ascii_alphanumeric() || matches!(character, '_' | '-') {
                self.bump();
            } else {
                break;
            }
        }
        let token = &self.input[start..self.position];
        match token {
            "if" | "else" | "elseif" | "else-if" | "endif" | "gather" => Err(invalid(format!(
                "line {}: RUNE `{token}` expressions are not supported in Stasis configs",
                self.line
            ))),
            _ => Ok(()),
        }
    }

    fn parse_dollar_reference(&mut self) -> Result<(), Error> {
        self.bump();
        let namespace = self.parse_reference_segment("after `$`")?;
        if !matches!(namespace.as_str(), "env" | "sys" | "runtime" | "var") {
            return Err(invalid(format!(
                "line {}: unknown namespace `${namespace}`; use `$env`, `$sys`, `$runtime`, or `$var`",
                self.line
            )));
        }
        while self.peek() == Some('.') {
            self.bump();
            let _ = self.parse_reference_segment("after `.`")?;
        }
        Ok(())
    }

    fn parse_reference_segment(&mut self, context: &str) -> Result<String, Error> {
        let Some(first) = self.peek() else {
            return Err(invalid(format!(
                "line {}: incomplete variable reference {context}",
                self.line
            )));
        };
        if !(first.is_ascii_alphabetic() || first == '_') {
            return Err(invalid(format!(
                "line {}: expected identifier {context}",
                self.line
            )));
        }
        let mut segment = String::new();
        while let Some(character) = self.peek() {
            if character.is_ascii_alphanumeric() || matches!(character, '_' | '-') {
                segment.push(character);
                self.bump();
            } else {
                break;
            }
        }
        Ok(segment)
    }
}

fn reject_tab_indentation(lines: &[String]) -> Result<(), Error> {
    for (index, line) in lines.iter().enumerate() {
        for character in line.chars() {
            match character {
                ' ' => {}
                '\t' => {
                    return Err(invalid(format!(
                        "line {}: tabs are not allowed in indentation",
                        index + 1
                    )));
                }
                _ => break,
            }
        }
    }
    Ok(())
}

fn collect_metadata_line(lines: &[String], index: usize) -> Result<(String, usize), Error> {
    let mut combined = String::new();
    let mut depth = 0usize;
    let mut current = index;
    loop {
        let segment = lines[current].as_str();
        let scan = scan_rune_line(segment, depth, true);
        depth = scan.depth;
        if scan.unexpected_close {
            return Err(invalid(format!(
                "line {}: unexpected closing bracket in metadata",
                current + 1
            )));
        }
        if let Some(close) = scan.close_at {
            combined.push_str(&segment[..=close]);
            let tail = &segment[close + 1..];
            let code_end = rune_comment_start(tail).unwrap_or(tail.len());
            if !tail[..code_end].trim().is_empty() {
                return Err(invalid(format!(
                    "line {}: unexpected trailing text after metadata array",
                    current + 1
                )));
            }
            return Ok((combined, current));
        }
        let cut = scan.comment_at.unwrap_or(segment.len());
        combined.push_str(&segment[..cut]);
        if depth == 0 {
            return Ok((combined, current));
        }
        let next = current + 1;
        if next >= lines.len() {
            return Err(invalid(format!(
                "line {}: unterminated array in metadata",
                index + 1
            )));
        }
        combined.push('\n');
        current = next;
    }
}

fn validate_metadata_line(text: &str, line: usize) -> Result<(), Error> {
    if !text.starts_with('@') {
        return Err(invalid(format!("line {line}: expected metadata `@name`")));
    }
    let token_end = text
        .char_indices()
        .find_map(|(index, character)| character.is_whitespace().then_some(index))
        .unwrap_or(text.len());
    let (key, rest) = text.split_at(token_end);
    if key.len() == 1 {
        return Err(invalid(format!(
            "line {line}: expected metadata name after @"
        )));
    }
    let name = &key[1..];
    if !valid_metadata_name(name) {
        return Err(invalid(format!(
            "line {line}: invalid metadata name `{name}`"
        )));
    }
    let rest = rest.trim_start();
    let mut parser = MetadataValueParser {
        input: rest,
        position: 0,
        line,
    };
    parser.parse_value(0)?;
    parser.skip_space();
    if parser.position != parser.input.len() {
        return Err(invalid(format!(
            "line {line}: unexpected trailing text `{}`",
            &parser.input[parser.position..]
        )));
    }
    Ok(())
}

/// Parse the managed Stasis RUNE subset.
pub(crate) fn parse(source: &str) -> Result<StasisValues, Error> {
    let (lines, _) = lines::split(source);
    reject_tab_indentation(&lines)?;
    let resolver = Resolver::new(collect_globals(&lines)?);
    resolver.validate_globals()?;
    let mut values = StasisValues::default();
    let mut default_seen = false;
    let mut profile_names = BTreeSet::new();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        if lines::indent_of(line) != 0 {
            return Err(invalid(format!(
                "unexpected indentation at line {}",
                index + 1
            )));
        }
        let trimmed = rune_strip_comment(line).trim();
        if trimmed.starts_with('@') {
            let (text, end_line) = collect_metadata_line(&lines, index)?;
            validate_metadata_line(text.trim(), index + 1)?;
            index = end_line + 1;
            continue;
        }
        if is_end_marker(line) {
            return Err(invalid(format!("unexpected end at line {}", index + 1)));
        }
        if let Some(name) = header_name(line) {
            let span = scan_span(&lines, index)?;
            if name == "default" {
                if default_seen {
                    return Err(invalid("duplicate default block"));
                }
                let collect = parse_section(&lines, &span, false, &resolver)?;
                values.default = collect.values;
                default_seen = true;
            } else {
                if !valid_profile_name(name) {
                    return Err(invalid(format!("invalid profile name {name}")));
                }
                if !profile_names.insert(name.to_owned()) {
                    return Err(invalid(format!("duplicate profile {name}")));
                }
                let collect = parse_section(&lines, &span, true, &resolver)?;
                if collect.managed {
                    let profile = StasisProfile {
                        mode: collect.mode,
                        values: collect.values,
                    };
                    values.profiles.insert(name.to_owned(), profile);
                }
            }
            index = span.next;
            continue;
        }
        if trimmed.ends_with(':') {
            return Err(invalid(format!(
                "invalid block header at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = rune_assignment(line) else {
            return Err(invalid(format!(
                "invalid top-level declaration at line {}",
                index + 1
            )));
        };
        let normalized_key = normalize_variable_key(key);
        if is_managed_key(&normalized_key)
            || is_action_field(&normalized_key)
            || normalized_key == "mode"
        {
            return Err(invalid(format!(
                "{key} is outside a default or profile block (line {})",
                index + 1
            )));
        }
        if line[value_start..].trim_start().starts_with('[') {
            let (_, end_line) = collect_array(&lines, index, value_start, 0)?;
            index = end_line + 1;
        } else {
            index += 1;
        }
    }
    if !default_seen {
        return Err(invalid("missing default: section"));
    }
    Ok(values)
}

// ---------------------------------------------------------------------------
// Line-preserving apply
// ---------------------------------------------------------------------------

fn render_patterns(patterns: &[StasisPattern]) -> Result<String, Error> {
    if patterns.is_empty() {
        return Ok("[ ]".to_owned());
    }
    let mut out = String::from("[ ");
    for (index, pattern) in patterns.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        out.push_str(&pattern.render_rune()?);
    }
    out.push_str(" ]");
    Ok(out)
}

fn render_multiline_patterns(
    patterns: &[StasisPattern],
    key_indent: usize,
) -> Result<Vec<String>, Error> {
    let mut out = vec!["[".to_owned()];
    for pattern in patterns {
        out.push(format!(
            "{}{}",
            " ".repeat(key_indent + 2),
            pattern.render_rune()?
        ));
    }
    out.push(format!("{}]", " ".repeat(key_indent)));
    Ok(out)
}

fn direct_content_indent(lines: &[String], span: &BlockSpan) -> Option<usize> {
    lines[span.header + 1..span.body_end]
        .iter()
        .find(|line| !lines::is_ignorable(line))
        .map(|line| lines::indent_of(line))
}

fn span_children(
    lines: &[String],
    parent: &BlockSpan,
    mut visit: impl FnMut(usize, &str) -> Result<bool, Error>,
) -> Result<(), Error> {
    let Some(content_indent) = direct_content_indent(lines, parent) else {
        return Ok(());
    };
    let mut index = parent.header + 1;
    while index < parent.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        if lines::indent_of(line) != content_indent {
            index += 1;
            continue;
        }
        if let Some(name) = header_name(line) {
            let span = scan_span(lines, index)?;
            if visit(index, name)? {
                return Ok(());
            }
            index = span.next;
            continue;
        }
        let Some((_, value_start)) = rune_assignment(line) else {
            index += 1;
            continue;
        };
        if line[value_start..].trim_start().starts_with('[') {
            let (_, end_line) = collect_array(lines, index, value_start, parent.indent)?;
            index = end_line + 1;
        } else {
            index += 1;
        }
    }
    Ok(())
}

fn find_child_block(
    lines: &[String],
    parent: &BlockSpan,
    name: &str,
) -> Result<Option<BlockSpan>, Error> {
    let mut found = None;
    let wanted = normalize_variable_key(name);
    span_children(lines, parent, |index, child_name| {
        if normalize_variable_key(child_name) == wanted {
            found = Some(scan_span(lines, index)?);
            return Ok(true);
        }
        Ok(false)
    })?;
    Ok(found)
}

fn find_direct_key(
    lines: &[String],
    parent: &BlockSpan,
    key: &str,
) -> Result<Option<(usize, usize, usize)>, Error> {
    let Some(content_indent) = direct_content_indent(lines, parent) else {
        return Ok(None);
    };
    let mut index = parent.header + 1;
    while index < parent.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        if lines::indent_of(line) != content_indent {
            index += 1;
            continue;
        }
        if header_name(line).is_some() {
            let span = scan_span(lines, index)?;
            index = span.next;
            continue;
        }
        let Some((found, value_start)) = rune_assignment(line) else {
            index += 1;
            continue;
        };
        let is_array = line[value_start..].trim_start().starts_with('[');
        let end_line = if is_array {
            let (_, end_line) = collect_array(lines, index, value_start, parent.indent)?;
            end_line
        } else {
            index
        };
        if normalize_variable_key(found) == normalize_variable_key(key) {
            return Ok(Some((index, value_start, end_line)));
        }
        index = end_line + 1;
    }
    Ok(None)
}

fn insert_line_position(lines: &[String], span: &BlockSpan) -> usize {
    let mut position = span.end_marker.unwrap_or(span.body_end).min(lines.len());
    while position > span.header + 1 && lines[position - 1].trim().is_empty() {
        position -= 1;
    }
    position
}

fn remove_block(lines: &mut Vec<String>, span: &BlockSpan) {
    let end = if span.end_marker.is_some() {
        span.next
    } else {
        span.content_end.max(span.header + 1)
    };
    lines.drain(span.header..end.min(lines.len()));
}

fn set_scalar_in_block(
    lines: &mut Vec<String>,
    parent: &BlockSpan,
    key: &str,
    rendered: Option<&str>,
) -> Result<(), Error> {
    match (find_direct_key(lines, parent, key)?, rendered) {
        (Some((index, value_start, _)), Some(rendered)) => {
            let line = &lines[index];
            let prefix = &line[..value_start];
            let old = &line[value_start..];
            lines[index] = format!("{prefix}{}", rune_with_comment(rendered, old));
        }
        (Some((index, _, end_line)), None) => {
            lines.drain(index..=end_line);
        }
        (None, Some(rendered)) => {
            let indent = direct_content_indent(lines, parent).unwrap_or(parent.indent + 2);
            let position = insert_line_position(lines, parent);
            lines.insert(position, format!("{}{key} {rendered}", " ".repeat(indent)));
        }
        (None, None) => {}
    }
    Ok(())
}

fn block_comment_lines(lines: &[String], start: usize, end: usize) -> Vec<String> {
    let mut comments = Vec::new();
    for line in &lines[start..end] {
        if line.trim_start().starts_with('#') {
            comments.push(line.clone());
        } else if let Some(comment) = rune_trailing_comment(line) {
            let indent = lines::indent_of(line);
            comments.push(format!("{}{}", " ".repeat(indent), comment));
        }
    }
    comments
}

fn set_list_in_block(
    lines: &mut Vec<String>,
    parent: &BlockSpan,
    key: &str,
    rendered: Option<&[StasisPattern]>,
) -> Result<(), Error> {
    let existing = find_direct_key(lines, parent, key)?;
    match (existing, rendered) {
        (Some((index, value_start, end_line)), Some(patterns)) => {
            let line = &lines[index];
            let key_indent = lines::indent_of(line);
            let prefix = line[..value_start].to_owned();
            let old = &line[value_start..];
            if end_line > index {
                let head_comment =
                    rune_comment_start(old).map(|offset| old[offset..].trim_end().to_owned());
                let inner_comments = block_comment_lines(lines, index + 1, end_line);
                let tail_comment = rune_trailing_comment(&lines[end_line]);
                let mut replacement = render_multiline_patterns(patterns, key_indent)?;
                replacement[0] = format!("{prefix}{}", replacement[0]);
                if let Some(comment) = head_comment {
                    replacement[0].push(' ');
                    replacement[0].push_str(&comment);
                }
                if !inner_comments.is_empty()
                    && let Some(last) = replacement.pop()
                {
                    replacement.extend(inner_comments);
                    replacement.push(last);
                }
                if let Some(comment) = tail_comment
                    && let Some(last) = replacement.last_mut()
                {
                    last.push(' ');
                    last.push_str(&comment);
                }
                lines.splice(index..=end_line, replacement);
            } else {
                let rendered = render_patterns(patterns)?;
                let value = format!("{prefix}{}", rune_with_comment(&rendered, old));
                lines[index] = value;
            }
        }
        (Some((index, value_start, end_line)), None) => {
            let preserved = if end_line > index {
                let mut preserved = Vec::new();
                let old = &lines[index][value_start..];
                if let Some(offset) = rune_comment_start(old) {
                    let key_indent = lines::indent_of(&lines[index]);
                    preserved.push(format!(
                        "{}{}",
                        " ".repeat(key_indent),
                        old[offset..].trim_end()
                    ));
                }
                preserved.extend(block_comment_lines(lines, index + 1, end_line));
                if let Some(comment) = rune_trailing_comment(&lines[end_line]) {
                    let indent = lines::indent_of(&lines[end_line]);
                    preserved.push(format!("{}{}", " ".repeat(indent), comment));
                }
                preserved
            } else {
                let old = &lines[index][value_start..];
                let mut preserved = Vec::new();
                if let Some(offset) = rune_comment_start(old) {
                    let key_indent = lines::indent_of(&lines[index]);
                    preserved.push(format!(
                        "{}{}",
                        " ".repeat(key_indent),
                        old[offset..].trim_end()
                    ));
                }
                preserved
            };
            lines.splice(index..=end_line, preserved);
        }
        (None, Some(patterns)) => {
            let indent = direct_content_indent(lines, parent).unwrap_or(parent.indent + 2);
            let position = insert_line_position(lines, parent);
            lines.insert(
                position,
                format!("{}{key} {}", " ".repeat(indent), render_patterns(patterns)?),
            );
        }
        (None, None) => {}
    }
    Ok(())
}

fn render_action_block(
    action: &StasisAction,
    indent: usize,
    step: usize,
) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let field_indent = " ".repeat(indent + step);
    out.push(format!("{}{}:", " ".repeat(indent), action.name));
    if let Some(timeout) = action.timeout {
        out.push(format!("{field_indent}timeout {timeout}"));
    }
    for (key, value) in [
        ("command", action.command.as_deref()),
        ("resume_command", action.resume_command.as_deref()),
        ("notification", action.notification.as_deref()),
        ("notification_icon", action.notification_icon.as_deref()),
    ] {
        if let Some(value) = value {
            out.push(format!("{field_indent}{key} {}", render_quoted(value)?));
        }
    }
    if let Some(seconds) = action.notify_seconds_before {
        out.push(format!("{field_indent}notify_seconds_before {seconds}"));
    }
    out.push(format!("{}end", " ".repeat(indent)));
    Ok(out)
}

fn rendered_text_change(
    old: Option<&str>,
    new: Option<&str>,
) -> Result<Option<Option<String>>, Error> {
    if old == new {
        return Ok(None);
    }
    Ok(Some(new.map(render_quoted).transpose()?))
}

fn action_field_values(
    key: &str,
    old: &StasisAction,
    new: &StasisAction,
) -> Result<Option<Option<String>>, Error> {
    match key {
        "timeout" => {
            Ok((old.timeout != new.timeout).then(|| new.timeout.map(|value| value.to_string())))
        }
        "command" => rendered_text_change(old.command.as_deref(), new.command.as_deref()),
        "resume_command" => {
            rendered_text_change(old.resume_command.as_deref(), new.resume_command.as_deref())
        }
        "notification" => {
            rendered_text_change(old.notification.as_deref(), new.notification.as_deref())
        }
        "notification_icon" => rendered_text_change(
            old.notification_icon.as_deref(),
            new.notification_icon.as_deref(),
        ),
        "notify_seconds_before" => Ok((old.notify_seconds_before != new.notify_seconds_before)
            .then(|| new.notify_seconds_before.map(|value| value.to_string()))),
        _ => Ok(None),
    }
}

fn update_action_block(
    lines: &mut Vec<String>,
    block: &BlockSpan,
    old: &StasisAction,
    new: &StasisAction,
) -> Result<(), Error> {
    for key in ACTION_FIELDS {
        let Some(rendered) = action_field_values(key, old, new)? else {
            continue;
        };
        let current = scan_span(lines, block.header)?;
        set_scalar_in_block(lines, &current, key, rendered.as_deref())?;
    }
    Ok(())
}

fn insert_action_block(
    lines: &mut Vec<String>,
    container: &BlockSpan,
    action: &StasisAction,
    step: usize,
) -> Result<(), Error> {
    let indent = direct_content_indent(lines, container).unwrap_or(container.indent + step);
    let rendered = render_action_block(action, indent, step)?;
    let position = insert_line_position(lines, container);
    lines.splice(position..position, rendered);
    Ok(())
}

fn ensure_chassis_container(
    lines: &mut Vec<String>,
    section: &BlockSpan,
    name: &str,
    step: usize,
) -> Result<BlockSpan, Error> {
    if let Some(child) = find_child_block(lines, section, name)? {
        return Ok(child);
    }
    let indent = direct_content_indent(lines, section).unwrap_or(section.indent + step);
    let position = insert_line_position(lines, section);
    let rendered = vec![
        format!("{}{name}:", " ".repeat(indent)),
        format!("{}end", " ".repeat(indent)),
    ];
    lines.splice(position..position, rendered);
    scan_span(lines, position)
}

fn action_fields_equal(left: &StasisAction, right: &StasisAction) -> bool {
    left.timeout == right.timeout
        && left.command == right.command
        && left.resume_command == right.resume_command
        && left.notification == right.notification
        && left.notification_icon == right.notification_icon
        && left.notify_seconds_before == right.notify_seconds_before
}

fn action_parent(
    lines: &[String],
    section_header: usize,
    container_name: Option<&str>,
    section_name: &str,
) -> Result<Option<BlockSpan>, Error> {
    let section = scan_span(lines, section_header)?;
    if section.header != section_header {
        return Err(invalid(format!("missing {section_name}: section")));
    }
    if let Some(chassis) = container_name {
        find_child_block(lines, &section, chassis)
    } else {
        Ok(Some(section))
    }
}

fn reorder_action_blocks(
    lines: &mut Vec<String>,
    section_header: usize,
    container_name: Option<&str>,
    section_name: &str,
    new_actions: &[StasisAction],
) -> Result<(), Error> {
    if new_actions.len() < 2 {
        return Ok(());
    }
    let Some(parent) = action_parent(lines, section_header, container_name, section_name)? else {
        return Ok(());
    };
    let mut found = Vec::new();
    for action in new_actions {
        let Some(span) = find_child_block(lines, &parent, &action.name)? else {
            return Ok(());
        };
        found.push((action.name.as_str(), span));
    }
    found.sort_by_key(|(_, span)| span.header);
    let current_order: Vec<&str> = found.iter().map(|(name, _)| *name).collect();
    let desired_order: Vec<&str> = new_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    if current_order == desired_order {
        return Ok(());
    }
    let mut chunks = BTreeMap::new();
    let mut slots = Vec::with_capacity(found.len());
    let mut previous_end = parent.header + 1;
    for (name, span) in &found {
        let mut start = span.header;
        while start > previous_end && start > parent.header + 1 {
            if lines[start - 1].trim_start().starts_with('#') {
                start -= 1;
            } else {
                break;
            }
        }
        let end = if span.end_marker.is_some() {
            span.next.min(lines.len())
        } else {
            span.content_end.max(span.header + 1).min(lines.len())
        };
        if start >= end {
            return Ok(());
        }
        chunks.insert((*name).to_owned(), lines[start..end].to_vec());
        slots.push((start, end));
        previous_end = end;
    }
    let mut rebuilt = Vec::with_capacity(lines.len());
    let mut index = 0;
    let mut slot_index = 0;
    while index < lines.len() {
        if slot_index < slots.len() && index == slots[slot_index].0 {
            let (_, end) = slots[slot_index];
            let Some(chunk) = chunks.get(desired_order[slot_index]) else {
                return Ok(());
            };
            rebuilt.extend(chunk.iter().cloned());
            index = end;
            slot_index += 1;
            continue;
        }
        rebuilt.push(lines[index].clone());
        index += 1;
    }
    *lines = rebuilt;
    Ok(())
}

fn update_action_list(
    lines: &mut Vec<String>,
    section_header: usize,
    container_name: Option<&str>,
    old_actions: &[StasisAction],
    new_actions: &[StasisAction],
    section_name: &str,
    step: usize,
) -> Result<(), Error> {
    if old_actions == new_actions {
        return Ok(());
    }
    let old_names: BTreeSet<&str> = old_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    let new_names: BTreeSet<&str> = new_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    for new in new_actions {
        if !valid_action_name(&new.name) {
            return Err(invalid(format!("invalid action block name {}", new.name)));
        }
    }
    let duplicate = new_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect::<BTreeSet<_>>()
        .len()
        != new_actions.len();
    if duplicate {
        return Err(invalid("duplicate action block name"));
    }

    let mut old_remaining: Vec<&StasisAction> = old_actions
        .iter()
        .filter(|action| !new_names.contains(action.name.as_str()))
        .collect();
    let unmatched_new: Vec<&StasisAction> = new_actions
        .iter()
        .filter(|action| !old_names.contains(action.name.as_str()))
        .collect();
    let mut rename_pairs: Vec<(String, String)> = Vec::new();
    let mut new_remaining: Vec<&StasisAction> = Vec::new();
    for new in unmatched_new {
        if let Some(position) = old_remaining
            .iter()
            .position(|old| action_fields_equal(old, new))
        {
            let old = old_remaining.remove(position);
            rename_pairs.push((old.name.clone(), new.name.clone()));
        } else {
            new_remaining.push(new);
        }
    }
    let mut still_new: Vec<&StasisAction> = Vec::new();
    for new in new_remaining {
        let Some(new_position) = new_actions.iter().position(|item| item.name == new.name) else {
            continue;
        };
        let matched = old_remaining.iter().position(|old| {
            old_actions.iter().position(|item| item.name == old.name) == Some(new_position)
        });
        if let Some(position) = matched {
            let old = old_remaining.remove(position);
            rename_pairs.push((old.name.clone(), new.name.clone()));
        } else {
            still_new.push(new);
        }
    }

    for new in new_actions {
        if let Some(old) = old_actions.iter().find(|action| action.name == new.name) {
            if old == new {
                continue;
            }
            let parent = action_parent(lines, section_header, container_name, section_name)?
                .ok_or_else(|| invalid("missing section"))?;
            let block = find_child_block(lines, &parent, &new.name)?
                .ok_or_else(|| invalid(format!("missing action block {}", new.name)))?;
            update_action_block(lines, &block, old, new)?;
        } else if let Some((old_name, _)) = rename_pairs
            .iter()
            .find(|(_, new_name)| new_name == &new.name)
        {
            let Some(old) = old_actions.iter().find(|action| &action.name == old_name) else {
                continue;
            };
            let parent = action_parent(lines, section_header, container_name, section_name)?
                .ok_or_else(|| invalid("missing section"))?;
            let block = find_child_block(lines, &parent, old_name)?
                .ok_or_else(|| invalid(format!("missing action block {old_name}")))?;
            lines[block.header] = rename_header_line(&lines[block.header], &new.name)?;
            if old != new {
                update_action_block(lines, &block, old, new)?;
            }
        }
    }
    for old in old_remaining {
        let Some(parent) = action_parent(lines, section_header, container_name, section_name)?
        else {
            continue;
        };
        if let Some(block) = find_child_block(lines, &parent, &old.name)? {
            remove_block(lines, &block);
        }
    }
    for new in still_new {
        let section = scan_span(lines, section_header)?;
        let parent = if let Some(chassis) = container_name {
            ensure_chassis_container(lines, &section, chassis, step)?
        } else {
            section
        };
        insert_action_block(lines, &parent, new, step)?;
    }
    reorder_action_blocks(
        lines,
        section_header,
        container_name,
        section_name,
        new_actions,
    )
}

fn update_section_values(
    lines: &mut Vec<String>,
    section_name: &str,
    section_header: usize,
    old: &StasisDefaults,
    new: &StasisDefaults,
    step: usize,
) -> Result<(), Error> {
    let mut scalar_changes: Vec<(&'static str, Option<String>)> = Vec::new();
    let mut bool_change = |key: &'static str, old: Option<bool>, new: Option<bool>| {
        if old != new {
            scalar_changes.push((key, new.map(|value| value.to_string())));
        }
    };
    bool_change(
        "enable_loginctl_integration",
        old.enable_loginctl_integration,
        new.enable_loginctl_integration,
    );
    bool_change(
        "enable_dbus_inhibit",
        old.enable_dbus_inhibit,
        new.enable_dbus_inhibit,
    );
    bool_change("monitor_gamepad", old.monitor_gamepad, new.monitor_gamepad);
    bool_change("monitor_games", old.monitor_games, new.monitor_games);
    bool_change(
        "pause_on_lid_close",
        old.pause_on_lid_close,
        new.pause_on_lid_close,
    );
    bool_change("monitor_media", old.monitor_media, new.monitor_media);
    bool_change(
        "ignore_remote_media",
        old.ignore_remote_media,
        new.ignore_remote_media,
    );
    bool_change(
        "notify_on_unpause",
        old.notify_on_unpause,
        new.notify_on_unpause,
    );
    bool_change(
        "notify_before_action",
        old.notify_before_action,
        new.notify_before_action,
    );
    bool_change(
        "low_power_when_idle",
        old.low_power_when_idle,
        new.low_power_when_idle,
    );
    let mut int_change = |key: &'static str, old: Option<u64>, new: Option<u64>| {
        if old != new {
            scalar_changes.push((key, new.map(|value| value.to_string())));
        }
    };
    int_change(
        "debounce_seconds",
        old.debounce_seconds,
        new.debounce_seconds,
    );
    int_change(
        "low_power_when_idle_timeout",
        old.low_power_when_idle_timeout,
        new.low_power_when_idle_timeout,
    );
    let mut text_change =
        |key: &'static str, old: Option<&str>, new: Option<&str>| -> Result<(), Error> {
            if let Some(rendered) = rendered_text_change(old, new)? {
                scalar_changes.push((key, rendered));
            }
            Ok(())
        };
    text_change(
        "pre_suspend_command",
        old.pre_suspend_command.as_deref(),
        new.pre_suspend_command.as_deref(),
    )?;
    text_change(
        "prepare_sleep_command",
        old.prepare_sleep_command.as_deref(),
        new.prepare_sleep_command.as_deref(),
    )?;
    text_change(
        "lid_close_action",
        old.lid_close_action.as_deref(),
        new.lid_close_action.as_deref(),
    )?;
    text_change(
        "lid_open_action",
        old.lid_open_action.as_deref(),
        new.lid_open_action.as_deref(),
    )?;
    text_change(
        "notification_icon",
        old.notification_icon.as_deref(),
        new.notification_icon.as_deref(),
    )?;
    for (key, rendered) in scalar_changes {
        let section = scan_span(lines, section_header)?;
        set_scalar_in_block(lines, &section, key, rendered.as_deref())?;
    }
    type PatternChange<'a> = (
        &'a str,
        &'a Option<Vec<StasisPattern>>,
        &'a Option<Vec<StasisPattern>>,
    );
    let list_keys: [PatternChange<'_>; 6] = [
        ("game_blacklist", &old.game_blacklist, &new.game_blacklist),
        ("extra_games", &old.extra_games, &new.extra_games),
        (
            "media_blacklist",
            &old.media_blacklist,
            &new.media_blacklist,
        ),
        ("inhibit_apps", &old.inhibit_apps, &new.inhibit_apps),
        (
            "suspend_inhibit_apps",
            &old.suspend_inhibit_apps,
            &new.suspend_inhibit_apps,
        ),
        (
            "suspend_inhibit_media",
            &old.suspend_inhibit_media,
            &new.suspend_inhibit_media,
        ),
    ];
    for (key, old_list, new_list) in list_keys {
        if old_list == new_list {
            continue;
        }
        let section = scan_span(lines, section_header)?;
        set_list_in_block(lines, &section, key, new_list.as_deref())?;
    }
    update_action_list(
        lines,
        section_header,
        None,
        &old.actions,
        &new.actions,
        section_name,
        step,
    )?;
    for (name, old_chassis, new_chassis) in [
        ("ac", &old.ac, &new.ac),
        ("battery", &old.battery, &new.battery),
    ] {
        match (old_chassis, new_chassis) {
            (None, None) => {}
            (Some(old_actions), Some(new_actions)) => {
                if old_actions == new_actions {
                    continue;
                }
                let section = scan_span(lines, section_header)?;
                if find_child_block(lines, &section, name)?.is_none() && !new_actions.is_empty() {
                    ensure_chassis_container(lines, &section, name, step)?;
                }
                let section = scan_span(lines, section_header)?;
                if find_child_block(lines, &section, name)?.is_some() {
                    update_action_list(
                        lines,
                        section_header,
                        Some(name),
                        old_actions,
                        new_actions,
                        section_name,
                        step,
                    )?;
                }
            }
            (Some(_), None) => {
                let section = scan_span(lines, section_header)?;
                if let Some(block) = find_child_block(lines, &section, name)? {
                    remove_block(lines, &block);
                }
            }
            (None, Some(new_actions)) => {
                let section = scan_span(lines, section_header)?;
                ensure_chassis_container(lines, &section, name, step)?;
                for action in new_actions {
                    let section = scan_span(lines, section_header)?;
                    let parent = find_child_block(lines, &section, name)?
                        .ok_or_else(|| invalid(format!("missing {name} block")))?;
                    insert_action_block(lines, &parent, action, step)?;
                }
            }
        }
    }
    Ok(())
}

fn render_section_body(
    values: &StasisDefaults,
    indent: usize,
    step: usize,
) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let line = |key: &str, rendered: String| format!("{}{key} {rendered}", " ".repeat(indent));
    if let Some(value) = values.enable_loginctl_integration {
        out.push(line("enable_loginctl_integration", value.to_string()));
    }
    if let Some(value) = values.enable_dbus_inhibit {
        out.push(line("enable_dbus_inhibit", value.to_string()));
    }
    if let Some(value) = &values.pre_suspend_command {
        out.push(line("pre_suspend_command", render_quoted(value)?));
    }
    if let Some(value) = &values.prepare_sleep_command {
        out.push(line("prepare_sleep_command", render_quoted(value)?));
    }
    if let Some(value) = values.monitor_gamepad {
        out.push(line("monitor_gamepad", value.to_string()));
    }
    if let Some(value) = values.monitor_games {
        out.push(line("monitor_games", value.to_string()));
    }
    if let Some(value) = values.pause_on_lid_close {
        out.push(line("pause_on_lid_close", value.to_string()));
    }
    if let Some(value) = values.monitor_media {
        out.push(line("monitor_media", value.to_string()));
    }
    if let Some(value) = values.ignore_remote_media {
        out.push(line("ignore_remote_media", value.to_string()));
    }
    if let Some(value) = values.debounce_seconds {
        out.push(line("debounce_seconds", value.to_string()));
    }
    if let Some(value) = &values.lid_close_action {
        out.push(line("lid_close_action", render_quoted(value)?));
    }
    if let Some(value) = &values.lid_open_action {
        out.push(line("lid_open_action", render_quoted(value)?));
    }
    if let Some(value) = values.notify_on_unpause {
        out.push(line("notify_on_unpause", value.to_string()));
    }
    if let Some(value) = values.notify_before_action {
        out.push(line("notify_before_action", value.to_string()));
    }
    if let Some(value) = &values.notification_icon {
        out.push(line("notification_icon", render_quoted(value)?));
    }
    if let Some(value) = values.low_power_when_idle {
        out.push(line("low_power_when_idle", value.to_string()));
    }
    if let Some(value) = values.low_power_when_idle_timeout {
        out.push(line("low_power_when_idle_timeout", value.to_string()));
    }
    for (key, list) in [
        ("game_blacklist", &values.game_blacklist),
        ("extra_games", &values.extra_games),
        ("media_blacklist", &values.media_blacklist),
        ("inhibit_apps", &values.inhibit_apps),
        ("suspend_inhibit_apps", &values.suspend_inhibit_apps),
        ("suspend_inhibit_media", &values.suspend_inhibit_media),
    ] {
        if let Some(list) = list {
            out.push(line(key, render_patterns(list)?));
        }
    }
    for action in &values.actions {
        out.extend(render_action_block(action, indent, step)?);
    }
    for (name, chassis) in [("ac", &values.ac), ("battery", &values.battery)] {
        if let Some(actions) = chassis {
            out.push(format!("{}{name}:", " ".repeat(indent)));
            for action in actions {
                let action_indent = indent + step;
                out.extend(render_action_block(action, action_indent, step)?);
            }
            out.push(format!("{}end", " ".repeat(indent)));
        }
    }
    Ok(out)
}

fn profile_block(name: &str, profile: &StasisProfile, step: usize) -> Result<Vec<String>, Error> {
    let mut out = vec![format!("{name}:")];
    if let Some(mode) = &profile.mode {
        out.push(format!("{}mode {}", " ".repeat(step), render_quoted(mode)?));
    }
    out.extend(render_section_body(&profile.values, step, step)?);
    out.push("end".to_owned());
    Ok(out)
}

fn insert_top_block(lines: &mut Vec<String>, block: Vec<String>) {
    let mut position = lines.len();
    if position > 0 && !lines[position - 1].trim().is_empty() {
        lines.push(String::new());
    }
    position = lines.len();
    lines.splice(position..position, block);
}

fn action_has_fields(action: &StasisAction) -> bool {
    action.timeout.is_some()
        || action.command.is_some()
        || action.resume_command.is_some()
        || action.notification.is_some()
        || action.notification_icon.is_some()
        || action.notify_seconds_before.is_some()
}

fn validate_action_list(actions: &[StasisAction], container: &str) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for action in actions {
        if !valid_action_name(&action.name) {
            return Err(invalid(format!(
                "{container}: invalid action block name {}",
                action.name
            )));
        }
        if !seen.insert(action.name.as_str()) {
            return Err(invalid(format!(
                "{container}: duplicate action block name {}",
                action.name
            )));
        }
        if !ACTION_NAMES.contains(&action.name.as_str()) && !action_has_fields(action) {
            return Err(invalid(format!(
                "{container}: custom action block {} needs at least one field",
                action.name
            )));
        }
        for (field, value) in [
            ("command", action.command.as_deref()),
            ("resume_command", action.resume_command.as_deref()),
            ("notification", action.notification.as_deref()),
            ("notification_icon", action.notification_icon.as_deref()),
        ] {
            if let Some(value) = value {
                render_quoted(value).map_err(|error| {
                    invalid(format!("{container}.{}.{field}: {error}", action.name))
                })?;
            }
        }
    }
    Ok(())
}

fn defaults_have_managed_values(values: &StasisDefaults) -> bool {
    values.enable_loginctl_integration.is_some()
        || values.enable_dbus_inhibit.is_some()
        || values.pre_suspend_command.is_some()
        || values.prepare_sleep_command.is_some()
        || values.monitor_gamepad.is_some()
        || values.monitor_games.is_some()
        || values.pause_on_lid_close.is_some()
        || values.monitor_media.is_some()
        || values.ignore_remote_media.is_some()
        || values.debounce_seconds.is_some()
        || values.lid_close_action.is_some()
        || values.lid_open_action.is_some()
        || values.notify_on_unpause.is_some()
        || values.notify_before_action.is_some()
        || values.notification_icon.is_some()
        || values.low_power_when_idle.is_some()
        || values.low_power_when_idle_timeout.is_some()
        || values.game_blacklist.is_some()
        || values.extra_games.is_some()
        || values.media_blacklist.is_some()
        || values.inhibit_apps.is_some()
        || values.suspend_inhibit_apps.is_some()
        || values.suspend_inhibit_media.is_some()
        || !values.actions.is_empty()
        || values.ac.is_some()
        || values.battery.is_some()
}

fn validate_defaults_values(values: &StasisDefaults, container: &str) -> Result<(), Error> {
    for (field, value) in [
        ("pre_suspend_command", values.pre_suspend_command.as_deref()),
        (
            "prepare_sleep_command",
            values.prepare_sleep_command.as_deref(),
        ),
        ("lid_close_action", values.lid_close_action.as_deref()),
        ("lid_open_action", values.lid_open_action.as_deref()),
        ("notification_icon", values.notification_icon.as_deref()),
    ] {
        if let Some(value) = value {
            render_quoted(value)
                .map_err(|error| invalid(format!("{container}.{field}: {error}")))?;
        }
    }
    for (field, list) in [
        ("game_blacklist", &values.game_blacklist),
        ("extra_games", &values.extra_games),
        ("media_blacklist", &values.media_blacklist),
        ("inhibit_apps", &values.inhibit_apps),
        ("suspend_inhibit_apps", &values.suspend_inhibit_apps),
        ("suspend_inhibit_media", &values.suspend_inhibit_media),
    ] {
        if let Some(list) = list {
            for pattern in list {
                pattern
                    .render_rune()
                    .map_err(|error| invalid(format!("{container}.{field}: {error}")))?;
            }
        }
    }
    validate_action_list(&values.actions, &format!("{container}.actions"))?;
    for (name, list) in [("ac", &values.ac), ("battery", &values.battery)] {
        if let Some(actions) = list {
            validate_action_list(actions, &format!("{container}.{name}"))?;
        }
    }
    Ok(())
}

fn validate_values(values: &StasisValues) -> Result<(), Error> {
    validate_defaults_values(&values.default, "default")?;
    for (name, profile) in &values.profiles {
        if !valid_profile_name(name) {
            return Err(invalid(format!("invalid profile name {name}")));
        }
        if let Some(mode) = &profile.mode
            && !matches!(mode.as_str(), "overlay" | "fresh")
        {
            return Err(invalid(format!("invalid profile mode {mode}")));
        }
        if profile.mode.is_none() && !defaults_have_managed_values(&profile.values) {
            return Err(invalid(format!("profile {name} has no managed settings")));
        }
        validate_defaults_values(&profile.values, name)?;
    }
    Ok(())
}

fn top_block_index(lines: &[String]) -> Result<BTreeMap<String, BlockSpan>, Error> {
    let mut blocks = BTreeMap::new();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if lines::is_ignorable(line) || lines::indent_of(line) != 0 {
            index += 1;
            continue;
        }
        let trimmed = rune_strip_comment(line).trim();
        if trimmed.starts_with('@') {
            let (_, end_line) = collect_metadata_line(lines, index)?;
            index = end_line + 1;
            continue;
        }
        if is_end_marker(line) {
            index += 1;
            continue;
        }
        if let Some(name) = header_name(line) {
            let span = scan_span(lines, index)?;
            blocks.insert(name.to_owned(), span);
            index = span.next;
            continue;
        }
        index += 1;
    }
    Ok(blocks)
}

pub(crate) fn apply_values(
    source: &str,
    old: &StasisValues,
    new: &StasisValues,
) -> Result<String, Error> {
    validate_values(new)?;
    if old == new {
        return Ok(source.to_owned());
    }
    let (mut lines, trailing, newline) = lines::split_for_edit(source)?;
    let step = detect_indent_step(&lines).unwrap_or(2);
    let default_header = top_block_index(&lines)?
        .get("default")
        .map(|span| span.header)
        .ok_or_else(|| invalid("missing default: section"))?;
    update_section_values(
        &mut lines,
        "default",
        default_header,
        &old.default,
        &new.default,
        step,
    )?;

    let old_names: BTreeSet<&String> = old.profiles.keys().collect();
    let new_names: BTreeSet<&String> = new.profiles.keys().collect();
    let removed: Vec<String> = old_names
        .difference(&new_names)
        .map(|name| (*name).clone())
        .collect();
    let added: Vec<String> = new_names
        .difference(&old_names)
        .map(|name| (*name).clone())
        .collect();
    let mut renamed_removed = vec![false; removed.len()];
    let mut renames: BTreeMap<String, String> = BTreeMap::new();
    for new_name in &added {
        let new_profile = &new.profiles[new_name];
        let matched = removed
            .iter()
            .enumerate()
            .find_map(|(removed_index, old_name)| {
                (!renamed_removed[removed_index] && &old.profiles[old_name] == new_profile)
                    .then_some(removed_index)
            });
        if let Some(removed_index) = matched {
            renamed_removed[removed_index] = true;
            renames.insert(removed[removed_index].clone(), new_name.clone());
        }
    }
    let mut previous: BTreeMap<&str, &StasisProfile> = BTreeMap::new();
    for (name, profile) in &old.profiles {
        if new.profiles.contains_key(name) {
            previous.insert(name.as_str(), profile);
        }
    }
    for (old_name, new_name) in &renames {
        if let Some(profile) = old.profiles.get(old_name) {
            previous.insert(new_name.as_str(), profile);
        }
    }

    let top_blocks = top_block_index(&lines)?;
    for name in new.profiles.keys() {
        if old.profiles.contains_key(name) {
            if !top_blocks.contains_key(name) {
                return Err(invalid(format!("missing profile block {name}")));
            }
        } else if top_blocks.contains_key(name) {
            return Err(invalid(format!(
                "cannot create profile {name}: top-level block {name} already exists"
            )));
        }
    }

    for (old_name, new_name) in &renames {
        let span = top_blocks
            .get(old_name)
            .ok_or_else(|| invalid(format!("missing profile block {old_name}")))?;
        lines[span.header] = rename_header_line(&lines[span.header], new_name)?;
    }
    let mut removal_spans = Vec::new();
    for (index, old_name) in removed.iter().enumerate() {
        if renamed_removed[index] {
            continue;
        }
        let span = top_blocks
            .get(old_name)
            .ok_or_else(|| invalid(format!("missing profile block {old_name}")))?;
        removal_spans.push(*span);
    }
    removal_spans.sort_by_key(|span| std::cmp::Reverse(span.header));
    for span in &removal_spans {
        remove_block(&mut lines, span);
    }

    let top_blocks = top_block_index(&lines)?;
    let mut updates: Vec<(usize, &String, &StasisProfile, &StasisProfile)> = Vec::new();
    for (name, new_profile) in &new.profiles {
        let Some(old_profile) = previous.get(name.as_str()) else {
            continue;
        };
        if *old_profile == new_profile {
            continue;
        }
        let span = top_blocks
            .get(name)
            .ok_or_else(|| invalid(format!("missing profile block {name}")))?;
        updates.push((span.header, name, *old_profile, new_profile));
    }
    updates.sort_by_key(|(header, _, _, _)| std::cmp::Reverse(*header));
    for (header, name, old_profile, new_profile) in updates {
        if old_profile.mode != new_profile.mode {
            let section = scan_span(&lines, header)?;
            let rendered = new_profile.mode.as_deref().map(render_quoted).transpose()?;
            set_scalar_in_block(&mut lines, &section, "mode", rendered.as_deref())?;
        }
        update_section_values(
            &mut lines,
            name,
            header,
            &old_profile.values,
            &new_profile.values,
            step,
        )?;
    }
    for (name, new_profile) in &new.profiles {
        if previous.contains_key(name.as_str()) {
            continue;
        }
        let block = profile_block(name, new_profile, step)?;
        insert_top_block(&mut lines, block);
    }
    let rendered = lines::join(&lines, trailing, newline);
    let verified = parse(&rendered).map_err(|error| {
        invalid(format!(
            "applied Stasis RUNE failed to reparse after edit: {error}"
        ))
    })?;
    if &verified != new {
        return Err(invalid(
            "applied Stasis RUNE did not preserve the managed values",
        ));
    }
    Ok(rendered)
}

fn detect_indent_step(lines: &[String]) -> Option<usize> {
    for (index, line) in lines.iter().enumerate() {
        if lines::is_ignorable(line) {
            continue;
        }
        let own = lines::indent_of(line);
        if header_name(line).is_some() {
            for child in lines.iter().skip(index + 1) {
                if lines::is_ignorable(child) {
                    continue;
                }
                let child_indent = lines::indent_of(child);
                if child_indent > own {
                    return Some(child_indent - own);
                }
                break;
            }
        }
    }
    None
}
