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

/// Split into lines and remember whether the source ended with a newline.
pub(crate) fn split(source: &str) -> (Vec<String>, bool) {
    let trailing = source.ends_with('\n');
    (source.lines().map(str::to_owned).collect(), trailing)
}

/// Join lines back into the original shape.
pub(crate) fn join(lines: &[String], trailing: bool) -> String {
    let mut joined = lines.join("\n");
    if trailing {
        joined.push('\n');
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

/// Find `<header>` at top level and the body that follows it.
pub(crate) fn find_block(lines: &[String], header: &str) -> Option<Block> {
    let start = lines
        .iter()
        .position(|line| line.trim() == header && indent_of(line) == 0)?;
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
    let key_len = rest.find(|character: char| character.is_whitespace() || character == ':')?;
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
    if value_start < line.len() && bytes[value_start] == b':' {
        value_start += 1;
        while value_start < line.len() && matches!(bytes[value_start], b' ' | b'\t') {
            value_start += 1;
        }
    }
    Some((key, value_start))
}

/// Locate the value start of `key` inside a block body.
fn key_value_start(lines: &[String], block: &Block, key: &str) -> Option<(usize, usize)> {
    for (index, line) in lines
        .iter()
        .enumerate()
        .take(block.end)
        .skip(block.start + 1)
    {
        if is_ignorable(line) {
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

/// Index of the first `#` that starts a comment, ignoring quoted text.
pub(crate) fn comment_start(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        match character {
            '\\' if escaped => escaped = false,
            '\\' => escaped = true,
            '"' if !escaped => quote = if quote == Some('"') { None } else { Some('"') },
            '#' if quote.is_none() => return Some(index),
            _ => escaped = false,
        }
    }
    None
}

/// Strip a trailing comment, then trim the value.
pub(crate) fn value_text(line: &str, value_start: usize) -> &str {
    let rest = &line[value_start..];
    let end = comment_start(rest).unwrap_or(rest.len());
    rest[..end].trim()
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
        let (mut lines, trailing) = split(&source);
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
                lines.insert(
                    position,
                    format!("{}{key}{separator}{rendered}", " ".repeat(block.indent + 2)),
                );
            }
            (None, None) => {}
        }
        source = join(&lines, trailing);
    }
    Ok(source)
}

/// Unquote a scalar, accepting double quotes and returning the inner text.
pub(crate) fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        return trimmed[1..trimmed.len() - 1].to_owned();
    }
    if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        return trimmed[1..trimmed.len() - 1].to_owned();
    }
    trimmed.to_owned()
}

/// Render a string for RUNE or YAML, quoting only when required.
pub(crate) fn render_string(value: &str) -> String {
    let safe = !value.is_empty()
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(
                    character,
                    ' ' | '/' | '.' | '_' | '-' | ':' | '$' | '%' | '@' | '+'
                )
        });
    if safe {
        value.to_owned()
    } else {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Always-quoted rendering for command strings.
pub(crate) fn render_quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Read one managed scalar from a section.
pub(crate) fn read(source: &str, header: &str, key: &str) -> Option<String> {
    let (lines, _) = split(source);
    let block = find_block(&lines, header)?;
    let (index, start) = key_value_start(&lines, &block, key)?;
    Some(value_text(&lines[index], start).to_owned())
}

/// Parse a boolean scalar.
pub(crate) fn bool_value(raw: Option<String>) -> Result<Option<bool>, Error> {
    raw.map(|raw| {
        raw.parse::<bool>()
            .map_err(|_| Error::Invalid(format!("invalid boolean: {raw}")))
    })
    .transpose()
}

/// Parse an unsigned integer scalar.
pub(crate) fn int_value(raw: Option<String>) -> Result<Option<u64>, Error> {
    raw.map(|raw| {
        raw.parse::<u64>()
            .map_err(|_| Error::Invalid(format!("invalid integer: {raw}")))
    })
    .transpose()
}

/// Parse a floating-point scalar.
pub(crate) fn float_value(raw: Option<String>) -> Result<Option<f64>, Error> {
    raw.map(|raw| {
        raw.parse::<f64>()
            .map_err(|_| Error::Invalid(format!("invalid number: {raw}")))
    })
    .transpose()
}

/// Parse a string scalar, mapping the RUNE `None` sentinel to an absent value.
pub(crate) fn text_value(raw: Option<String>) -> Option<String> {
    let text = unquote(&raw?);
    if text.eq_ignore_ascii_case("none") || text.eq_ignore_ascii_case("null") {
        None
    } else {
        Some(text)
    }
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
) {
    if old != new {
        changes.push((
            key,
            new.map(|value| {
                if quoted {
                    render_quoted(value)
                } else {
                    render_string(value)
                }
            }),
        ));
    }
}
