//! Line-preserving scalar edits for non-TOML configuration formats.
//!
//! RUNE and YAML files are edited in place: only the values of managed keys
//! change. Comments, ordering, blank lines, and unknown declarations survive.

use crate::error::Error;

/// Half-open line range of a section body.
pub(crate) struct Block {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) indent: usize,
}

/// Line ending used by a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Newline {
    Lf,
    CrLf,
}

impl Newline {
    fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// Split into lines and remember whether the source ended with a newline.
pub(crate) fn split(source: &str) -> (Vec<String>, bool) {
    let trailing = source.ends_with('\n');
    (source.lines().map(str::to_owned).collect(), trailing)
}

/// Split for editing and detect the original line-ending style.
///
/// Mixed or bare-CR endings are rejected instead of being silently rewritten.
pub(crate) fn split_for_edit(source: &str) -> Result<(Vec<String>, bool, Newline), Error> {
    let (lines, trailing) = split(source);
    Ok((lines, trailing, detect_newline(source)?))
}

fn detect_newline(source: &str) -> Result<Newline, Error> {
    let bytes = source.as_bytes();
    let mut detected = None;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                if bytes.get(index + 1) != Some(&b'\n') {
                    return Err(Error::Invalid(
                        "unsupported bare carriage return in line endings".to_owned(),
                    ));
                }
                set_newline(&mut detected, Newline::CrLf)?;
                index += 2;
            }
            b'\n' => {
                set_newline(&mut detected, Newline::Lf)?;
                index += 1;
            }
            _ => index += 1,
        }
    }
    Ok(detected.unwrap_or(Newline::Lf))
}

fn set_newline(current: &mut Option<Newline>, next: Newline) -> Result<(), Error> {
    if let Some(previous) = current
        && *previous != next
    {
        return Err(Error::Invalid(
            "mixed line endings are not supported".to_owned(),
        ));
    }
    *current = Some(next);
    Ok(())
}

/// Join lines back into the original shape.
pub(crate) fn join(lines: &[String], trailing: bool, newline: Newline) -> String {
    let separator = newline.text();
    let mut joined = lines.join(separator);
    if trailing {
        joined.push_str(separator);
    }
    joined
}

pub(crate) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

pub(crate) fn is_ignorable(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// First line after the block opened at `index` that is not indented deeper.
pub(crate) fn block_end(lines: &[String], index: usize) -> usize {
    let base = indent_of(&lines[index]);
    for (offset, line) in lines.iter().enumerate().skip(index + 1) {
        if is_ignorable(line) {
            continue;
        }
        if indent_of(line) <= base {
            return offset;
        }
    }
    lines.len()
}

/// Key and colon column of a simple mapping line.
pub(crate) fn line_key_colon(line: &str) -> Option<(&str, usize)> {
    let offset = line.len() - line.trim_start().len();
    let rest = &line[offset..];
    if rest.starts_with("- ") || rest == "-" {
        return None;
    }
    let colon = rest.find(':')?;
    let key = rest[..colon].trim();
    if key.is_empty()
        || !key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return None;
    }
    Some((key, offset + colon))
}

/// Find `<header>` at top level and the body that follows it.
///
/// The header may carry a trailing comment, for example `general: # settings`.
pub(crate) fn find_block(lines: &[String], header: &str) -> Option<Block> {
    let wanted = header.trim_end_matches(':');
    let start = lines.iter().position(|line| {
        indent_of(line) == 0 && line_key_colon(line).is_some_and(|(key, _)| key == wanted)
    })?;
    let indent = indent_of(&lines[start]);
    let mut end = lines.len();
    for (offset, line) in lines.iter().enumerate().skip(start + 1) {
        if is_ignorable(line) {
            continue;
        }
        if indent_of(line) <= indent {
            end = offset;
            break;
        }
    }
    Some(Block { start, end, indent })
}

/// Split a key/value line into its key and the value start column.
pub(crate) fn key_and_value_start(line: &str) -> Option<(&str, usize)> {
    let offset = line.len() - line.trim_start().len();
    let rest = &line[offset..];
    let key_len =
        rest.find(|character: char| character.is_whitespace() || matches!(character, ':' | '='))?;
    let key = &rest[..key_len];
    if key.is_empty()
        || !key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return None;
    }
    let mut value_start = offset + key_len;
    let bytes = line.as_bytes();
    while value_start < line.len() && matches!(bytes[value_start], b' ' | b'\t') {
        value_start += 1;
    }
    if value_start < line.len() && matches!(bytes[value_start], b':' | b'=') {
        value_start += 1;
        while value_start < line.len() && matches!(bytes[value_start], b' ' | b'\t') {
            value_start += 1;
        }
    }
    Some((key, value_start))
}

fn block_child_indent(lines: &[String], block: &Block) -> usize {
    let is_child = |line: &String| {
        !is_ignorable(line)
            && indent_of(line) > block.indent
            && !line.trim_start().starts_with("- ")
    };
    let direct = lines
        .iter()
        .take(block.end)
        .skip(block.start + 1)
        .filter(|line| is_child(line))
        .map(|line| indent_of(line))
        .min();
    direct
        .or_else(|| {
            lines
                .iter()
                .filter(|line| is_child(line))
                .map(|line| indent_of(line))
                .min()
        })
        .unwrap_or(block.indent + 2)
}

/// Locate the value start of `key` among the direct children of a block.
fn key_value_start(lines: &[String], block: &Block, key: &str) -> Option<(usize, usize)> {
    let wanted = block_child_indent(lines, block);
    for (index, line) in lines
        .iter()
        .enumerate()
        .take(block.end)
        .skip(block.start + 1)
    {
        if is_ignorable(line) || indent_of(line) != wanted {
            continue;
        }
        if let Some((found, value_start)) = key_and_value_start(line)
            && found == key
        {
            return Some((index, value_start));
        }
    }
    None
}

/// Index of the first `#` that starts a comment in a YAML scalar.
///
/// YAML opens a quoted scalar only when the quote is the first content
/// character (after optional spaces or a `- ` sequence indicator). A plain
/// scalar may contain apostrophes such as `O'Reilly`, and a `#` only starts a
/// comment at the scalar start or after whitespace. Double-quoted strings
/// honor backslash escapes; single-quoted strings honor YAML's doubled `''`
/// escape.
pub(crate) fn comment_start(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut escaped = false;
    let mut scalar_started = false;
    let mut after_dash = false;
    let mut flow_depth = 0usize;
    let mut previous_was_space = true;
    let mut previous_char = None;
    let mut chars = text.char_indices().peekable();
    while let Some((index, character)) = chars.next() {
        if let Some(active) = quote {
            match active {
                '"' => {
                    if escaped {
                        escaped = false;
                    } else if character == '\\' {
                        escaped = true;
                    } else if character == '"' {
                        quote = None;
                        scalar_started = true;
                        previous_was_space = false;
                        previous_char = Some(active);
                    }
                }
                '\'' => {
                    if character == '\'' {
                        if chars.peek().is_some_and(|(_, next)| *next == '\'') {
                            chars.next();
                        } else {
                            quote = None;
                            scalar_started = true;
                            previous_was_space = false;
                            previous_char = Some(active);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if !scalar_started {
            if character.is_whitespace() {
                continue;
            }
            if after_dash {
                after_dash = false;
            } else if character == '-' && chars.peek().is_none_or(|(_, next)| next.is_whitespace())
            {
                after_dash = true;
                continue;
            }
            match character {
                '#' => return Some(index),
                '"' | '\'' => {
                    quote = Some(character);
                    escaped = false;
                }
                '[' | '{' => {
                    scalar_started = true;
                    flow_depth = 1;
                    previous_was_space = false;
                    previous_char = Some(character);
                }
                _ => {
                    scalar_started = true;
                    previous_was_space = false;
                    previous_char = Some(character);
                }
            }
            continue;
        }
        if flow_depth > 0
            && matches!(character, '"' | '\'')
            && (previous_was_space || matches!(previous_char, Some('[' | '{' | ',' | ':')))
        {
            quote = Some(character);
            escaped = false;
            previous_was_space = false;
            previous_char = Some(character);
            continue;
        }
        if character == '#' && previous_was_space {
            return Some(index);
        }
        if flow_depth > 0 {
            match character {
                '[' | '{' => flow_depth += 1,
                ']' | '}' => flow_depth -= 1,
                _ => {}
            }
        }
        previous_was_space = character.is_whitespace();
        previous_char = Some(character);
    }
    None
}

pub(crate) fn with_comment(value: &str, old: &str) -> String {
    match comment_start(old) {
        Some(index) => {
            let comment = old[index..].trim_end();
            format!("{value} {comment}")
        }
        None => value.to_owned(),
    }
}

/// Replace, remove, or insert managed keys in one section.
///
/// `changes` holds `(key, rendered value)` pairs; `None` removes the line.
/// `separator` is used when the key is absent, for example `" "` or `": "`.
pub(crate) fn set_keys(
    source: &str,
    header: &str,
    separator: &str,
    changes: &[(&str, Option<String>)],
) -> Result<String, Error> {
    let mut source = source.to_owned();
    for (key, rendered) in changes {
        let (mut lines, trailing, newline) = split_for_edit(&source)?;
        let Some(block) = find_block(&lines, header) else {
            return Err(Error::Invalid(format!("missing {header} section")));
        };
        match (key_value_start(&lines, &block, key), rendered) {
            (Some((index, value_start)), Some(rendered)) => {
                let line = &lines[index];
                let prefix = &line[..value_start];
                let old = &line[value_start..];
                lines[index] = format!("{prefix}{}", with_comment(rendered, old));
            }
            (Some((index, _)), None) => {
                lines.remove(index);
            }
            (None, Some(rendered)) => {
                let mut position = block.end.min(lines.len());
                while position > block.start + 1 && lines[position - 1].trim().is_empty() {
                    position -= 1;
                }
                let child_indent = block_child_indent(&lines, &block);
                lines.insert(
                    position,
                    format!("{}{key}{separator}{rendered}", " ".repeat(child_indent)),
                );
            }
            (None, None) => {}
        }
        source = join(&lines, trailing, newline);
    }
    Ok(source)
}

/// Decode the escapes supported by quoted RUNE and YAML strings.
pub(crate) fn decode_escapes(inner: &str) -> Result<String, &'static str> {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => return Err("trailing escape"),
        }
    }
    Ok(out)
}

/// Unquote a scalar, accepting double or single quotes and decoding escapes.
pub(crate) fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        return decode_escapes(inner).unwrap_or_else(|_| inner.to_owned());
    }
    if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        return trimmed[1..trimmed.len() - 1].replace("''", "'");
    }
    trimmed.to_owned()
}

/// Unicode format controls (bidirectional overrides and BOM) that must not be
/// emitted raw into configuration text.
pub(crate) fn is_format_control(character: char) -> bool {
    matches!(
        character,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

fn forbidden_control(character: char) -> bool {
    matches!(character, '\u{2028}' | '\u{2029}')
        || is_format_control(character)
        || (character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
}

/// Reject controls that quoted rendering cannot encode safely.
pub(crate) fn validate_quoted_text(value: &str, context: &str) -> Result<(), Error> {
    if value.chars().any(forbidden_control) {
        return Err(Error::Invalid(format!(
            "{context} contains unsupported control or line-separator characters"
        )));
    }
    Ok(())
}

/// Reject any control character or line separator for raw tokens.
pub(crate) fn validate_raw_text(value: &str, context: &str) -> Result<(), Error> {
    if value.chars().any(|character| {
        character.is_control()
            || matches!(character, '\u{2028}' | '\u{2029}')
            || is_format_control(character)
    }) {
        return Err(Error::Invalid(format!(
            "{context} contains control or line-separator characters"
        )));
    }
    Ok(())
}

/// Validate a managed scalar string for empty required values and unsafe
/// control or line/format separator characters.
pub(crate) fn validate_text(value: &str, context: &str, required: bool) -> Result<(), Error> {
    if required && value.trim().is_empty() {
        return Err(Error::Invalid(format!("{context} cannot be empty")));
    }
    if value.chars().any(|character| {
        character.is_control()
            || matches!(character, '\u{2028}' | '\u{2029}')
            || is_format_control(character)
    }) {
        return Err(Error::Invalid(format!(
            "{context} contains unsupported control or line-separator characters"
        )));
    }
    Ok(())
}

/// Validate an optional managed string when present.
pub(crate) fn validate_optional_text(value: Option<&String>, context: &str) -> Result<(), Error> {
    if let Some(value) = value {
        validate_text(value, context, true)?;
    }
    Ok(())
}

fn quoted(value: &str, context: &str) -> Result<String, Error> {
    quoted_with_extras(value, context, false)
}

/// Render a Stasis RUNE quoted string, escaping interpolation sigils.
pub(crate) fn render_stasis_quoted(value: &str, context: &str) -> Result<String, Error> {
    quoted_with_extras(value, context, true)
}

fn quoted_with_extras(value: &str, context: &str, stasis: bool) -> Result<String, Error> {
    validate_quoted_text(value, context)?;
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '$' if stasis => out.push_str("\\$"),
            '{' if stasis => out.push_str("\\{"),
            '}' if stasis => out.push_str("\\}"),
            other => out.push(other),
        }
    }
    out.push('"');
    Ok(out)
}

fn yaml_plain_safe(value: &str) -> bool {
    let Some(first) = value.chars().next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || matches!(first, '_' | '/')) {
        return false;
    }
    if !value.chars().all(|character| {
        character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '/')
    }) {
        return false;
    }
    const RESERVED: [&str; 11] = [
        "true", "false", "null", "yes", "no", "on", "off", "y", "n", "nan", "inf",
    ];
    !RESERVED.iter().any(|word| value.eq_ignore_ascii_case(word))
}

/// Render a string for YAML, quoting whenever the scalar is ambiguous.
pub(crate) fn render_string(value: &str) -> Result<String, Error> {
    validate_quoted_text(value, "string value")?;
    if yaml_plain_safe(value) {
        Ok(value.to_owned())
    } else {
        quoted(value, "string value")
    }
}

/// Always-quoted RUNE rendering for command strings.
pub(crate) fn render_quoted(value: &str) -> Result<String, Error> {
    quoted(value, "string value")
}

/// Record a changed boolean.
pub(crate) fn push_bool(
    changes: &mut Vec<(&'static str, Option<String>)>,
    key: &'static str,
    old: Option<bool>,
    new: Option<bool>,
) {
    if old != new {
        changes.push((key, new.map(|value| value.to_string())));
    }
}

/// Record a changed integer.
pub(crate) fn push_int(
    changes: &mut Vec<(&'static str, Option<String>)>,
    key: &'static str,
    old: Option<u64>,
    new: Option<u64>,
) {
    if old != new {
        changes.push((key, new.map(|value| value.to_string())));
    }
}

/// Record a changed floating-point number.
pub(crate) fn push_float(
    changes: &mut Vec<(&'static str, Option<String>)>,
    key: &'static str,
    old: Option<f64>,
    new: Option<f64>,
) {
    if old != new {
        changes.push((key, new.map(|value| value.to_string())));
    }
}

/// Record a changed string. RUNE uses quoted strings; YAML accepts both.
pub(crate) fn push_text(
    changes: &mut Vec<(&'static str, Option<String>)>,
    key: &'static str,
    old: Option<&str>,
    new: Option<&str>,
    quoted: bool,
) -> Result<(), Error> {
    if old != new {
        let rendered = new
            .map(|value| {
                if quoted {
                    render_quoted(value)
                } else {
                    render_string(value)
                }
            })
            .transpose()?;
        changes.push((key, rendered));
    }
    Ok(())
}
