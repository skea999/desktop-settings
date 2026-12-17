// SPDX-License-Identifier: GPL-3.0-only
// RUNE parsing and Stasis schema validation adapted from Stasis
// `src/config/mod.rs` (tag v1.6.3, FeralOS pin) and the reference 1.7.0
// schema additions, plus RUNE syntax rules from rune-cfg 0.5.0.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;

use crate::report::{ValidationIssue, ValidationReport};

const GLOBAL_BOOLS: &[&str] = &[
    "enable_loginctl_integration",
    "enable_dbus_inhibit",
    "monitor_media",
    "ignore_remote_media",
    "notify_on_unpause",
    "notify_before_action",
    "low_power_when_idle",
    "pause_on_lid_close",
    "monitor_gamepad",
    "monitor_games",
];

const GLOBAL_STRINGS: &[&str] = &["pre_suspend_command", "prepare_sleep_command"];
const GLOBAL_ACTIONS: &[&str] = &["lid_close_action", "lid_open_action"];
const GLOBAL_U64S: &[&str] = &["low_power_when_idle_timeout", "debounce_seconds"];
const GLOBAL_PATTERN_LISTS: &[&str] = &[
    "game_blacklist",
    "extra_games",
    "media_blacklist",
    "inhibit_apps",
    "suspend_inhibit_apps",
    "suspend_inhibit_media",
];

const ACTION_FIELDS: &[&str] = &[
    "timeout",
    "command",
    "resume_command",
    "notification",
    "notification_icon",
    "notify_seconds_before",
];

/// Bound recursive parsing and variable resolution so hostile input cannot
/// overflow the validator stack.
const MAX_NESTING_DEPTH: usize = 64;

#[derive(Debug, Clone)]
enum Value {
    Str(String),
    Bool,
    Int(i64),
    Float,
    Null,
    Regex,
    Array(Vec<Value>),
    Ref(String),
}

#[derive(Debug, Clone)]
struct Assignment {
    line: usize,
    key: String,
    value: Value,
}

#[derive(Debug, Clone)]
enum Entry {
    Assign(Assignment),
    Block(Block),
}

#[derive(Debug, Clone)]
struct Block {
    name: String,
    line: usize,
    entries: Vec<Entry>,
}

#[derive(Debug, Default)]
struct Document {
    globals: Vec<Assignment>,
    blocks: Vec<Block>,
}

struct LogicalLine {
    number: usize,
    indent: usize,
    text: String,
}

pub(crate) fn validate_source(source: &str) -> ValidationReport {
    let lines = match preprocess(source) {
        Ok(lines) => lines,
        Err(message) => return ValidationReport::invalid(message),
    };
    let document = match parse_document(&lines) {
        Ok(document) => document,
        Err(message) => return ValidationReport::invalid(message),
    };
    let document = match resolve_document(document) {
        Ok(document) => document,
        Err(message) => return ValidationReport::invalid(message),
    };
    validate_document(&document)
}

fn preprocess(source: &str) -> Result<Vec<LogicalLine>, String> {
    let mut result = Vec::new();
    let mut pending: Option<LogicalLine> = None;
    let mut depth = 0usize;
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let mut indent = 0usize;
        let mut chars = line.chars().peekable();
        while let Some(&ch) = chars.peek() {
            match ch {
                ' ' => {
                    indent += 1;
                    chars.next();
                }
                '\t' => {
                    return Err(format!(
                        "line {number}: tabs are not allowed in indentation"
                    ));
                }
                _ => break,
            }
        }
        let remainder: String = chars.collect();
        let (text, new_depth) = strip_comment(&remainder, number, depth)?;
        depth = new_depth;
        let trimmed = text.trim_end();
        if pending.is_none() {
            if trimmed.trim().is_empty() && depth == 0 {
                continue;
            }
            pending = Some(LogicalLine {
                number,
                indent,
                text: trimmed.trim_start().to_owned(),
            });
        } else if let Some(line) = pending.as_mut() {
            line.text.push('\n');
            line.text.push_str(trimmed.trim());
        }
        if depth == 0
            && let Some(line) = pending.take()
        {
            result.push(line);
        }
    }
    if let Some(line) = pending {
        return Err(format!(
            "line {}: unterminated array or string",
            line.number
        ));
    }
    Ok(result)
}

fn strip_comment(
    line: &str,
    line_number: usize,
    starting_depth: usize,
) -> Result<(String, usize), String> {
    let mut out = String::new();
    let mut depth = starting_depth;
    let mut chars = line.chars().peekable();
    let mut previous = '\0';
    while let Some(ch) = chars.next() {
        if ch == '#' {
            break;
        }
        if matches!(ch, '"' | '\'') {
            let quote = ch;
            out.push(ch);
            let mut closed = false;
            while let Some(next) = chars.next() {
                out.push(next);
                if next == '\\' {
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    } else {
                        return Err(format!("line {line_number}: unterminated quoted string"));
                    }
                } else if next == quote {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err(format!("line {line_number}: unterminated quoted string"));
            }
            previous = quote;
            continue;
        }
        if ch == 'r'
            && chars.peek() == Some(&'"')
            && !(previous.is_ascii_alphanumeric() || matches!(previous, '_' | '-'))
        {
            out.push(ch);
            out.push(chars.next().expect("peeked quote"));
            let mut closed = false;
            while let Some(next) = chars.next() {
                out.push(next);
                if next == '\\' {
                    if let Some(escaped) = chars.next() {
                        out.push(escaped);
                    } else {
                        return Err(format!("line {line_number}: unterminated regex literal"));
                    }
                } else if next == '"' {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err(format!("line {line_number}: unterminated regex literal"));
            }
            previous = '"';
            continue;
        }
        if ch == '[' {
            depth += 1;
        } else if ch == ']' && depth > 0 {
            depth -= 1;
        }
        out.push(ch);
        previous = ch;
    }
    Ok((out, depth))
}

fn parse_document(lines: &[LogicalLine]) -> Result<Document, String> {
    let mut document = Document::default();
    let mut block_names = BTreeSet::new();
    let mut global_keys = BTreeSet::new();
    let mut index = 0usize;
    while index < lines.len() {
        let line = &lines[index];
        if line.indent != 0 {
            return Err(format!(
                "line {}: unexpected top-level indentation",
                line.number
            ));
        }
        let text = line.text.as_str();
        if text.starts_with('@') {
            let (key, rest) = split_token(text).map_err(|message| with_line(line, message))?;
            if key.len() == 1 {
                return Err(format!(
                    "line {}: expected metadata name after @",
                    line.number
                ));
            }
            let name = &key[1..];
            if !valid_identifier(name) {
                return Err(format!(
                    "line {}: invalid metadata name `{name}`",
                    line.number
                ));
            }
            let _ = parse_value(rest, line.number)?;
            index += 1;
            continue;
        }
        if text == "end" {
            return Err(format!("line {}: unexpected `end`", line.number));
        }
        if let Some(name) = header_name(text) {
            let name = name.to_owned();
            if !block_names.insert(name.clone()) {
                if name == "default" {
                    return Err(format!("line {}: duplicate default block", line.number));
                }
                return Err(format!("line {}: duplicate block `{name}`", line.number));
            }
            let (block, next) = parse_block(lines, index, 0, &name, line.number, 0)?;
            document.blocks.push(block);
            index = next;
            continue;
        }
        let assignment = parse_assignment(text, line.number)?;
        if !global_keys.insert(normalize_key(&assignment.key)) {
            return Err(format!(
                "line {}: duplicate top-level variable `{}`",
                line.number, assignment.key
            ));
        }
        if is_schema_key(&assignment.key) {
            return Err(format!(
                "line {}: `{}` is only valid inside `default:` or a profile block",
                line.number, assignment.key
            ));
        }
        document.globals.push(assignment);
        index += 1;
    }
    Ok(document)
}

fn parse_block(
    lines: &[LogicalLine],
    header_index: usize,
    header_indent: usize,
    name: &str,
    header_line: usize,
    depth: usize,
) -> Result<(Block, usize), String> {
    if depth >= MAX_NESTING_DEPTH {
        return Err(format!(
            "line {header_line}: block nesting exceeds maximum depth {MAX_NESTING_DEPTH}"
        ));
    }
    let mut entries = Vec::new();
    let mut seen_keys = BTreeSet::new();
    let mut index = header_index + 1;
    let mut body_indent: Option<usize> = None;
    while index < lines.len() {
        let line = &lines[index];
        if line.indent <= header_indent {
            if line.indent == header_indent && line.text == "end" {
                return Ok((
                    Block {
                        name: name.to_owned(),
                        line: header_line,
                        entries,
                    },
                    index + 1,
                ));
            }
            return Err(format!(
                "line {header_line}: unclosed block `{name}`; expected `end`"
            ));
        }
        if let Some(expected) = body_indent {
            if line.indent != expected {
                return Err(format!(
                    "line {}: inconsistent indentation inside `{name}`",
                    line.number
                ));
            }
        } else {
            body_indent = Some(line.indent);
        }
        if line.text == "end" {
            return Err(format!("line {}: unexpected `end`", line.number));
        }
        if line.text.starts_with('@') {
            return Err(format!(
                "line {}: metadata is only allowed at top level",
                line.number
            ));
        }
        if let Some(child_name) = header_name(&line.text) {
            if !valid_identifier(child_name) {
                return Err(format!(
                    "line {}: invalid block name `{child_name}`",
                    line.number
                ));
            }
            let (child, next) = parse_block(
                lines,
                index,
                line.indent,
                child_name,
                line.number,
                depth + 1,
            )?;
            entries.push(Entry::Block(child));
            index = next;
            continue;
        }
        let assignment = parse_assignment(&line.text, line.number)?;
        if !seen_keys.insert(normalize_key(&assignment.key)) {
            return Err(format!(
                "line {}: duplicate key `{}` in `{name}`",
                line.number, assignment.key
            ));
        }
        entries.push(Entry::Assign(assignment));
        index += 1;
    }
    Err(format!(
        "line {header_line}: unclosed block `{name}`; expected `end`"
    ))
}

fn parse_assignment(text: &str, line: usize) -> Result<Assignment, String> {
    let (key, rest) = split_token(text).map_err(|message| with_line_number(line, message))?;
    if !valid_identifier(key) {
        return Err(format!("line {line}: invalid key `{key}`"));
    }
    let value = parse_value(rest, line)?;
    Ok(Assignment {
        line,
        key: key.to_owned(),
        value,
    })
}

fn header_name(text: &str) -> Option<&str> {
    let trimmed = text.trim_end();
    let name = trimmed.strip_suffix(':')?.trim_end();
    if valid_identifier(name) {
        Some(name)
    } else {
        None
    }
}

fn split_token(text: &str) -> Result<(&str, &str), String> {
    let text = text.trim_start();
    if text.is_empty() {
        return Err("expected a name".to_owned());
    }
    let end = text
        .char_indices()
        .find_map(|(index, ch)| ch.is_whitespace().then_some(index))
        .unwrap_or(text.len());
    let (token, rest) = text.split_at(end);
    Ok((token, rest.trim_start()))
}

fn valid_identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
}

fn valid_action_name(name: &str) -> bool {
    valid_identifier(name) && !matches!(name, "ac" | "battery" | "end" | "default")
}

fn valid_profile_name(name: &str) -> bool {
    valid_identifier(name) && !matches!(name, "default" | "ac" | "battery" | "end")
}

fn normalize_key(key: &str) -> String {
    key.trim().replace('-', "_").to_ascii_lowercase()
}

fn is_schema_key(key: &str) -> bool {
    let normalized = normalize_key(key);
    normalized == "mode"
        || GLOBAL_BOOLS.contains(&normalized.as_str())
        || GLOBAL_STRINGS.contains(&normalized.as_str())
        || GLOBAL_ACTIONS.contains(&normalized.as_str())
        || GLOBAL_U64S.contains(&normalized.as_str())
        || GLOBAL_PATTERN_LISTS.contains(&normalized.as_str())
        || normalized == "notification_icon"
        || ACTION_FIELDS.contains(&normalized.as_str())
}

fn with_line(line: &LogicalLine, message: impl AsRef<str>) -> String {
    format!("line {}: {}", line.number, message.as_ref())
}

fn with_line_number(line: usize, message: impl AsRef<str>) -> String {
    format!("line {line}: {}", message.as_ref())
}

fn parse_value(text: &str, line: usize) -> Result<Value, String> {
    let mut parser = ValueParser {
        input: text,
        position: 0,
        line,
    };
    let value = parser.parse_value_at(0)?;
    parser.skip_space();
    if parser.position != parser.input.len() {
        return Err(format!(
            "line {line}: unexpected trailing text `{}`",
            &parser.input[parser.position..]
        ));
    }
    Ok(value)
}

struct ValueParser<'a> {
    input: &'a str,
    position: usize,
    line: usize,
}

impl ValueParser<'_> {
    fn skip_space(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.position += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.position..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.position += ch.len_utf8();
        Some(ch)
    }

    fn parse_value_at(&mut self, depth: usize) -> Result<Value, String> {
        if depth >= MAX_NESTING_DEPTH {
            return Err(format!(
                "line {}: value nesting exceeds maximum depth {MAX_NESTING_DEPTH}",
                self.line
            ));
        }
        self.skip_space();
        let Some(ch) = self.peek() else {
            return Err(format!("line {}: expected a value", self.line));
        };
        match ch {
            '"' | '\'' => self.parse_string(ch).map(Value::Str),
            'r' if self.input[self.position..].starts_with("r\"") => self.parse_regex(),
            '[' => self.parse_array(depth),
            '-' | '0'..='9' => self.parse_number(),
            _ if ch.is_ascii_alphabetic() || ch == '_' || ch == '$' => self.parse_identifier(),
            other => Err(format!(
                "line {}: unexpected character `{other}` in value",
                self.line
            )),
        }
    }

    fn parse_string(&mut self, quote: char) -> Result<String, String> {
        self.bump();
        let mut out = String::new();
        loop {
            let Some(ch) = self.bump() else {
                return Err(format!("line {}: unterminated quoted string", self.line));
            };
            if ch == quote {
                return Ok(out);
            }
            if ch == '\\' {
                let Some(escaped) = self.bump() else {
                    return Err(format!("line {}: trailing backslash in string", self.line));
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
                out.push(mapped);
            } else {
                out.push(ch);
            }
        }
    }

    fn parse_regex(&mut self) -> Result<Value, String> {
        self.bump();
        self.bump();
        let mut out = String::new();
        loop {
            let Some(ch) = self.bump() else {
                return Err(format!("line {}: unterminated regex", self.line));
            };
            if ch == '"' {
                break;
            }
            if ch == '\\' {
                out.push('\\');
                let Some(escaped) = self.bump() else {
                    return Err(format!("line {}: trailing backslash in regex", self.line));
                };
                out.push(escaped);
            } else {
                out.push(ch);
            }
        }
        if out.contains('"') {
            return Err(format!(
                "line {}: regex cannot contain a double quote",
                self.line
            ));
        }
        Regex::new(&out)
            .map_err(|error| format!("line {}: invalid regex `{out}`: {error}", self.line))?;
        Ok(Value::Regex)
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, String> {
        self.bump();
        let mut items = Vec::new();
        loop {
            self.skip_space();
            match self.peek() {
                None => return Err(format!("line {}: unterminated array", self.line)),
                Some(']') => {
                    self.bump();
                    return Ok(Value::Array(items));
                }
                Some(',') => {
                    self.bump();
                }
                Some(_) => items.push(self.parse_value_at(depth + 1)?),
            }
        }
    }

    fn parse_number(&mut self) -> Result<Value, String> {
        let start = self.position;
        let mut seen_dot = false;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                self.bump();
            } else if ch == '.' && !seen_dot {
                seen_dot = true;
                self.bump();
            } else {
                break;
            }
        }
        let token = &self.input[start..self.position];
        if token == "-" || token.ends_with('.') {
            return Err(format!("line {}: invalid number `{token}`", self.line));
        }
        if seen_dot {
            token
                .parse::<f64>()
                .map(|_| Value::Float)
                .map_err(|_| format!("line {}: invalid number `{token}`", self.line))
        } else {
            token
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| format!("line {}: integer out of range `{token}`", self.line))
        }
    }

    fn parse_identifier(&mut self) -> Result<Value, String> {
        let start = self.position;
        if self.peek() == Some('$') {
            self.bump();
            let mut path = String::from("$");
            let Some(ch) = self.peek() else {
                return Err(format!("line {}: incomplete variable reference", self.line));
            };
            if !(ch.is_ascii_alphabetic() || ch == '_') {
                return Err(format!(
                    "line {}: invalid variable reference after `$`",
                    self.line
                ));
            }
            while let Some(ch) = self.peek() {
                if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
                    path.push(ch);
                    self.bump();
                } else {
                    break;
                }
            }
            return Ok(Value::Ref(path));
        }
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-') {
                self.bump();
            } else {
                break;
            }
        }
        let token = &self.input[start..self.position];
        match token {
            "true" | "false" => Ok(Value::Bool),
            "null" | "Null" | "none" | "None" => Ok(Value::Null),
            "if" | "else" | "elseif" | "else-if" | "endif" | "gather" => Err(format!(
                "line {}: RUNE `{token}` expressions are not supported in Stasis configs",
                self.line
            )),
            _ => Ok(Value::Ref(token.to_owned())),
        }
    }
}

fn resolve_document(mut document: Document) -> Result<Document, String> {
    let globals: BTreeMap<String, Value> = document
        .globals
        .iter()
        .map(|assignment| (normalize_key(&assignment.key), assignment.value.clone()))
        .collect();
    let mut resolved_globals = Vec::with_capacity(document.globals.len());
    for assignment in document.globals {
        let value = resolve_value(&assignment.value, &globals, &mut BTreeSet::new(), 0)
            .map_err(|message| format!("line {}: {message}", assignment.line))?;
        resolved_globals.push(Assignment {
            line: assignment.line,
            key: assignment.key,
            value,
        });
    }
    let blocks = document
        .blocks
        .into_iter()
        .map(|block| resolve_block(block, &globals, 0))
        .collect::<Result<Vec<_>, _>>()?;
    document.globals = resolved_globals;
    document.blocks = blocks;
    Ok(document)
}

fn resolve_block(
    block: Block,
    globals: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<Block, String> {
    if depth >= MAX_NESTING_DEPTH {
        return Err(format!(
            "line {}: block nesting exceeds maximum depth {MAX_NESTING_DEPTH}",
            block.line
        ));
    }
    let entries = block
        .entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Assign(mut assignment) => {
                assignment.value =
                    resolve_value(&assignment.value, globals, &mut BTreeSet::new(), 0)
                        .map_err(|message| format!("line {}: {message}", assignment.line))?;
                Ok(Entry::Assign(assignment))
            }
            Entry::Block(child) => resolve_block(child, globals, depth + 1).map(Entry::Block),
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Block {
        name: block.name,
        line: block.line,
        entries,
    })
}

fn resolve_value(
    value: &Value,
    globals: &BTreeMap<String, Value>,
    visiting: &mut BTreeSet<String>,
    depth: usize,
) -> Result<Value, String> {
    if depth >= MAX_NESTING_DEPTH {
        return Err(format!(
            "value or variable chain exceeds maximum depth {MAX_NESTING_DEPTH}"
        ));
    }
    match value {
        Value::Ref(name) => {
            if let Some(env_name) = name.strip_prefix("$env.") {
                return std::env::var(env_name)
                    .map(Value::Str)
                    .map_err(|_| format!("unknown environment variable `{env_name}`"));
            }
            let key = normalize_key(name.trim_start_matches('$'));
            let Some(next) = globals.get(&key) else {
                return Err(format!("unknown variable `{name}`"));
            };
            if !visiting.insert(key.clone()) {
                return Err(format!("recursive variable `{name}`"));
            }
            let resolved = resolve_value(next, globals, visiting, depth + 1)?;
            visiting.remove(&key);
            Ok(resolved)
        }
        Value::Array(items) => items
            .iter()
            .map(|item| resolve_value(item, globals, visiting, depth + 1))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        other => Ok(other.clone()),
    }
}

fn validate_document(document: &Document) -> ValidationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let Some(default) = document.blocks.iter().find(|block| block.name == "default") else {
        return ValidationReport::invalid("config must contain a `default:` block");
    };
    validate_section(default, false, "default", &mut errors, &mut warnings);
    for block in &document.blocks {
        if block.name == "default" {
            continue;
        }
        if !valid_profile_name(&block.name) {
            errors.push(ValidationIssue::at(
                block.name.clone(),
                format!("line {}: invalid profile name `{}`", block.line, block.name),
            ));
            continue;
        }
        if block.entries.is_empty() {
            errors.push(ValidationIssue::at(
                block.name.clone(),
                format!("line {}: profile `{}` is empty", block.line, block.name),
            ));
            continue;
        }
        validate_section(block, true, &block.name, &mut errors, &mut warnings);
    }
    ValidationReport::from_issues(errors, warnings)
}

fn validate_section(
    block: &Block,
    is_profile: bool,
    path: &str,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
) {
    let mut seen_keys = BTreeSet::new();
    let mut seen_actions = BTreeSet::new();
    let mut seen_chassis = BTreeSet::new();
    for entry in &block.entries {
        match entry {
            Entry::Assign(assignment) => {
                let key = normalize_key(&assignment.key);
                let key_path = format!("{path}.{}", assignment.key);
                if !seen_keys.insert(key.clone()) {
                    errors.push(ValidationIssue::at(
                        key_path,
                        format!("line {}: duplicate configuration key", assignment.line),
                    ));
                    continue;
                }
                validate_global(
                    &key,
                    &assignment.value,
                    assignment.line,
                    is_profile,
                    &key_path,
                    errors,
                    warnings,
                );
            }
            Entry::Block(child) => {
                let child_name = normalize_key(&child.name);
                if child_name == "ac" || child_name == "battery" {
                    if !seen_chassis.insert(child_name.clone()) {
                        errors.push(ValidationIssue::at(
                            format!("{path}.{}", child.name),
                            format!("line {}: duplicate {} block", child.line, child.name),
                        ));
                        continue;
                    }
                    validate_chassis(child, &format!("{path}.{}", child.name), errors, warnings);
                } else {
                    if !valid_action_name(&child.name) {
                        errors.push(ValidationIssue::at(
                            format!("{path}.{}", child.name),
                            format!(
                                "line {}: invalid action block name `{}`",
                                child.line, child.name
                            ),
                        ));
                        continue;
                    }
                    if !seen_actions.insert(child_name.clone()) {
                        errors.push(ValidationIssue::at(
                            format!("{path}.{}", child.name),
                            format!(
                                "line {}: duplicate action block `{}`",
                                child.line, child.name
                            ),
                        ));
                        continue;
                    }
                    validate_action_block(
                        child,
                        &format!("{path}.{}", child.name),
                        errors,
                        warnings,
                    );
                }
            }
        }
    }
}

fn validate_chassis(
    block: &Block,
    path: &str,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
) {
    let mut actions = BTreeSet::new();
    let mut count = 0usize;
    for entry in &block.entries {
        match entry {
            Entry::Assign(assignment) => {
                errors.push(ValidationIssue::at(
                    format!("{path}.{}", assignment.key),
                    format!(
                        "line {}: configuration keys are not allowed inside `{}`",
                        assignment.line, block.name
                    ),
                ));
            }
            Entry::Block(child) => {
                let name = normalize_key(&child.name);
                if name == "ac" || name == "battery" {
                    errors.push(ValidationIssue::at(
                        format!("{path}.{}", child.name),
                        format!(
                            "line {}: nested `{}` blocks are not allowed",
                            child.line, child.name
                        ),
                    ));
                    continue;
                }
                if !valid_action_name(&child.name) {
                    errors.push(ValidationIssue::at(
                        format!("{path}.{}", child.name),
                        format!(
                            "line {}: invalid action block name `{}`",
                            child.line, child.name
                        ),
                    ));
                    continue;
                }
                if !actions.insert(name) {
                    errors.push(ValidationIssue::at(
                        format!("{path}.{}", child.name),
                        format!(
                            "line {}: duplicate action block `{}`",
                            child.line, child.name
                        ),
                    ));
                    continue;
                }
                count += 1;
                validate_action_block(child, &format!("{path}.{}", child.name), errors, warnings);
            }
        }
    }
    if count == 0 {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!(
                "line {}: `{}` container has no action blocks",
                block.line, block.name
            ),
        ));
    }
}

fn validate_action_block(
    block: &Block,
    path: &str,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
) {
    let mut seen = BTreeSet::new();
    let mut field_count = 0usize;
    let mut had_unknown = false;
    for entry in &block.entries {
        match entry {
            Entry::Block(child) => {
                had_unknown = true;
                errors.push(ValidationIssue::at(
                    format!("{path}.{}", child.name),
                    format!(
                        "line {}: nested block is not allowed in action block",
                        child.line
                    ),
                ));
            }
            Entry::Assign(assignment) => {
                let key = normalize_key(&assignment.key);
                let key_path = format!("{path}.{}", assignment.key);
                if !seen.insert(key.clone()) {
                    errors.push(ValidationIssue::at(
                        key_path,
                        format!("line {}: duplicate action field", assignment.line),
                    ));
                    continue;
                }
                if key == "use_loginctl" {
                    if expect_bool(&assignment.value, assignment.line, &key_path, errors) {
                        field_count += 1;
                    }
                    warnings.push(ValidationIssue::at(
                        key_path,
                        format!(
                            "line {}: legacy `use_loginctl` is deprecated; use `default.enable_loginctl_integration`",
                            assignment.line
                        ),
                    ));
                    continue;
                }
                if !ACTION_FIELDS.contains(&key.as_str()) {
                    had_unknown = true;
                    errors.push(ValidationIssue::at(
                        key_path,
                        format!(
                            "line {}: unknown action field `{}`",
                            assignment.line, assignment.key
                        ),
                    ));
                    continue;
                }
                field_count += 1;
                match key.as_str() {
                    "timeout" | "notify_seconds_before" => {
                        let _ = expect_u64(&assignment.value, assignment.line, &key_path, errors);
                    }
                    "command" | "resume_command" | "notification" | "notification_icon" => {
                        let _ =
                            expect_string(&assignment.value, assignment.line, &key_path, errors);
                    }
                    _ => {}
                }
            }
        }
    }
    if field_count == 0 && !had_unknown {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!(
                "line {}: action block `{}` needs at least one field",
                block.line, block.name
            ),
        ));
    }
}

fn validate_global(
    key: &str,
    value: &Value,
    line: usize,
    is_profile: bool,
    path: &str,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
) {
    if key == "mode" {
        if !is_profile {
            errors.push(ValidationIssue::at(
                path.to_owned(),
                format!("line {line}: `mode` is only valid in profiles"),
            ));
            return;
        }
        match value {
            Value::Str(mode) => {
                let normalized = mode.trim().to_ascii_lowercase();
                if normalized != "overlay" && normalized != "fresh" {
                    errors.push(ValidationIssue::at(
                        path.to_owned(),
                        format!("line {line}: mode must be \"overlay\" or \"fresh\""),
                    ));
                }
            }
            _ => errors.push(ValidationIssue::at(
                path.to_owned(),
                format!("line {line}: expected a string mode"),
            )),
        }
        return;
    }
    if key == "enable_loginctl" || key == "listen_browser_dbus_inhibit" {
        let _ = expect_bool(value, line, path, errors);
        warnings.push(ValidationIssue::at(
            path.to_owned(),
            format!("line {line}: legacy key `{key}` is deprecated"),
        ));
        return;
    }
    if GLOBAL_BOOLS.contains(&key) {
        let _ = expect_bool(value, line, path, errors);
    } else if GLOBAL_STRINGS.contains(&key) {
        if !matches!(value, Value::Str(_) | Value::Null) {
            errors.push(ValidationIssue::at(
                path.to_owned(),
                format!("line {line}: expected a string or None"),
            ));
        }
    } else if GLOBAL_ACTIONS.contains(&key) || key == "notification_icon" {
        let _ = expect_string(value, line, path, errors);
    } else if GLOBAL_U64S.contains(&key) {
        let _ = expect_u64(value, line, path, errors);
    } else if GLOBAL_PATTERN_LISTS.contains(&key) {
        validate_pattern_list(value, line, path, errors);
    } else if ACTION_FIELDS.contains(&key) {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!("line {line}: `{key}` is only valid inside an action block"),
        ));
    } else {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!("line {line}: unknown configuration key `{key}`"),
        ));
    }
}

fn expect_bool(value: &Value, line: usize, path: &str, errors: &mut Vec<ValidationIssue>) -> bool {
    if matches!(value, Value::Bool) {
        true
    } else {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!("line {line}: expected true or false"),
        ));
        false
    }
}

fn expect_string(
    value: &Value,
    line: usize,
    path: &str,
    errors: &mut Vec<ValidationIssue>,
) -> bool {
    if matches!(value, Value::Str(_)) {
        true
    } else {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!("line {line}: expected a quoted string"),
        ));
        false
    }
}

fn expect_u64(value: &Value, line: usize, path: &str, errors: &mut Vec<ValidationIssue>) -> bool {
    match value {
        Value::Int(number) if *number >= 0 => true,
        Value::Int(number) => {
            errors.push(ValidationIssue::at(
                path.to_owned(),
                format!("line {line}: expected an unsigned integer, got {number}"),
            ));
            false
        }
        _ => {
            errors.push(ValidationIssue::at(
                path.to_owned(),
                format!("line {line}: expected an unsigned integer"),
            ));
            false
        }
    }
}

fn validate_pattern_list(
    value: &Value,
    line: usize,
    path: &str,
    errors: &mut Vec<ValidationIssue>,
) {
    let Value::Array(items) = value else {
        errors.push(ValidationIssue::at(
            path.to_owned(),
            format!("line {line}: expected an array of strings or regexes"),
        ));
        return;
    };
    for (index, item) in items.iter().enumerate() {
        if !matches!(item, Value::Str(_) | Value::Regex) {
            errors.push(ValidationIssue::at(
                format!("{path}[{index}]"),
                format!("line {line}: expected a string or regex entry"),
            ));
        }
    }
}
