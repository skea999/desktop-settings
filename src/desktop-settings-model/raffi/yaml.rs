//! YAML validation plus indentation-aware lossless scalar path editing.
//!
//! Only simple `key: scalar` entries are managed. Lists are parsed by a real
//! YAML parser on read and rewritten in place on edit. Empty flow mappings are
//! normalized to block mappings when edited; non-empty flow mappings are
//! rejected clearly instead of being rewritten incorrectly.

use crate::error::Error;
use crate::lines;
use yaml_rust2::YamlLoader;
use yaml_rust2::yaml::{Hash, Yaml};

/// Parse one YAML document whose root is a mapping.
pub(crate) fn parse_document(source: &str) -> Result<Yaml, Error> {
    let mut documents = YamlLoader::load_from_str(source)
        .map_err(|error| Error::Invalid(format!("invalid YAML: {error}")))?;
    if documents.len() != 1 {
        return Err(Error::Invalid(if documents.is_empty() {
            "expected a YAML document".to_owned()
        } else {
            "multiple YAML documents are not supported".to_owned()
        }));
    }
    let document = documents.remove(0);
    if document.as_hash().is_none() {
        return Err(Error::Invalid("YAML root must be a mapping".to_owned()));
    }
    Ok(document)
}

pub(crate) fn finish_edit(
    lines_list: &[String],
    trailing: bool,
    newline: lines::Newline,
) -> Result<String, Error> {
    let rendered = lines::join(lines_list, trailing, newline);
    parse_document(&rendered)?;
    Ok(rendered)
}

/// Reject non-empty YAML flow mappings, which the line editor cannot update
/// without dropping comments or unknown keys.
pub(crate) fn reject_flow_mappings(source: &str) -> Result<(), Error> {
    let chars: Vec<char> = source.chars().collect();
    let mut index = 0;
    let mut quote = None;
    let mut escaped = false;
    let mut in_comment = false;
    let mut line_start = true;
    while index < chars.len() {
        let character = chars[index];
        if character == '\n' || character == '\r' {
            quote = None;
            escaped = false;
            in_comment = false;
            line_start = true;
            index += 1;
            continue;
        }
        if in_comment {
            index += 1;
            continue;
        }
        if let Some(active) = quote {
            if active == '"' {
                if escaped {
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == '"' {
                    quote = None;
                }
            } else if character == '\'' {
                if chars.get(index + 1) == Some(&'\'') {
                    index += 2;
                    line_start = false;
                    continue;
                }
                quote = None;
            }
            line_start = false;
            index += 1;
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '#' if line_start
                || chars
                    .get(index.wrapping_sub(1))
                    .is_some_and(|previous| previous.is_whitespace()) =>
            {
                in_comment = true;
            }
            '{' if line_start
                || chars.get(index.wrapping_sub(1)).is_some_and(|previous| {
                    previous.is_whitespace() || matches!(previous, ':' | '[' | ',')
                }) =>
            {
                let mut next = index + 1;
                while next < chars.len() && chars[next].is_whitespace() {
                    next += 1;
                }
                if chars.get(next) != Some(&'}') {
                    return Err(Error::Invalid(
                        "YAML flow mappings are not supported; use block mappings".to_owned(),
                    ));
                }
                line_start = false;
                index = next + 1;
                continue;
            }
            _ => {}
        }
        line_start = false;
        index += 1;
    }
    Ok(())
}

const MANAGED_GENERAL_KEYS: &[&str] = &[
    "theme",
    "font_size",
    "font_family",
    "window_width",
    "window_height",
    "padding",
    "opacity",
    "show_preview",
    "close_on_action",
    "launch",
    "raise_running",
    "max_history",
    "sort_mode",
    "ui_type",
    "default_script_shell",
    "no_icons",
    "blur",
    "renderer",
    "main_view_chips",
    "clipboard_history",
    "show_tips",
    "vim_mode",
    "theme_colors",
    "preview",
    "main_view",
    "fallbacks",
    "terminal_classes",
];

const THEME_COLOR_KEYS: &[&str] = &[
    "bg_base",
    "bg_input",
    "accent",
    "accent_hover",
    "text_main",
    "text_muted",
    "selection_bg",
    "border",
];

const PREVIEW_COLOR_KEYS: &[&str] = &[
    "bg",
    "bg_block",
    "text_main",
    "text_muted",
    "accent",
    "border",
];

fn is_block_scalar_indicator(value: &str) -> bool {
    matches!(value.chars().next(), Some('|' | '>'))
}

fn is_managed_block_scalar_path(path: &[String]) -> bool {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    match parts.as_slice() {
        ["general"] | ["addons"] => true,
        ["general", key] => MANAGED_GENERAL_KEYS.contains(key),
        ["general", "theme_colors", key] => THEME_COLOR_KEYS.contains(key),
        ["general", "preview", key] => matches!(
            *key,
            "font_size" | "font_family" | "mono_font_family" | "width_percent" | "colors"
        ),
        ["general", "preview", "colors", key] => PREVIEW_COLOR_KEYS.contains(key),
        ["general", "main_view", key] => matches!(*key, "entries" | "exclude"),
        ["addons", "web_searches", key] => {
            matches!(
                *key,
                "name" | "keyword" | "url" | "icon" | "close_on_action"
            )
        }
        ["addons", _, "enabled"] => true,
        _ => false,
    }
}

fn is_managed_block_scalar_list_path(path: &[String]) -> bool {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    matches!(
        parts.as_slice(),
        ["general", "fallbacks"]
            | ["general", "terminal_classes"]
            | ["general", "main_view", "entries"]
            | ["general", "main_view", "exclude"]
            | ["general", "preview", "colors"]
            | ["addons", "web_searches"]
    )
}

fn block_scalar_error() -> Error {
    Error::Invalid(
        "YAML block scalars are not supported for managed keys; use a plain or quoted scalar"
            .to_owned(),
    )
}

fn check_managed_block_scalar(
    stack: &[(usize, String)],
    key: Option<&str>,
    value: &str,
    block_body_indent: &mut Option<usize>,
    indent: usize,
) -> Result<bool, Error> {
    if !is_block_scalar_indicator(value) {
        return Ok(false);
    }
    let mut path: Vec<String> = stack.iter().map(|(_, name)| name.clone()).collect();
    let managed = if let Some(key) = key {
        path.push(key.to_owned());
        is_managed_block_scalar_path(&path)
    } else {
        is_managed_block_scalar_list_path(&path)
    };
    if managed {
        return Err(block_scalar_error());
    }
    *block_body_indent = Some(indent);
    Ok(true)
}

/// Reject YAML block scalars on managed keys, which the line editor would
/// replace by rewriting only the header line and leaving the value body behind.
pub(crate) fn reject_block_scalars(source: &str) -> Result<(), Error> {
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut block_body_indent: Option<usize> = None;
    for raw in source.lines() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let indent = lines::indent_of(line);
        if let Some(body_indent) = block_body_indent {
            if indent > body_indent {
                continue;
            }
            block_body_indent = None;
        }
        let trimmed = line.trim_start();
        if let Some(after_dash) = trimmed.strip_prefix("- ") {
            while stack
                .last()
                .is_some_and(|(entry_indent, _)| *entry_indent >= indent)
            {
                stack.pop();
            }
            if let Some((key, colon)) = lines::line_key_colon(after_dash) {
                let old = &after_dash[colon + 1..];
                let end = lines::comment_start(old).unwrap_or(old.len());
                let value = old[..end].trim();
                let _ = check_managed_block_scalar(
                    &stack,
                    Some(key),
                    value,
                    &mut block_body_indent,
                    indent,
                )?;
                continue;
            }
            let end = lines::comment_start(after_dash).unwrap_or(after_dash.len());
            let value = after_dash[..end].trim();
            let _ =
                check_managed_block_scalar(&stack, None, value, &mut block_body_indent, indent)?;
            continue;
        }
        if trimmed == "-" {
            continue;
        }
        let Some((key, colon)) = lines::line_key_colon(line) else {
            continue;
        };
        while stack
            .last()
            .is_some_and(|(entry_indent, _)| *entry_indent >= indent)
        {
            stack.pop();
        }
        let old = &line[colon + 1..];
        let end = lines::comment_start(old).unwrap_or(old.len());
        let value = old[..end].trim();
        if check_managed_block_scalar(&stack, Some(key), value, &mut block_body_indent, indent)? {
            continue;
        }
        stack.push((indent, key.to_owned()));
    }
    Ok(())
}

pub(crate) fn ensure_not_block_scalar(line: &str) -> Result<(), Error> {
    if is_block_scalar_indicator(&value_text(line)) {
        return Err(block_scalar_error());
    }
    Ok(())
}

fn is_empty_flow_mapping(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed
        .strip_prefix('{')
        .and_then(|inner| inner.strip_suffix('}'))
        .is_some_and(|inner| inner.trim().is_empty())
}

/// Normalize a header line with an empty inline mapping or null value to a
/// block mapping, preserving its indentation, key, and trailing comment.
pub(crate) fn ensure_block_mapping_line(
    lines_list: &mut [String],
    index: usize,
) -> Result<(), Error> {
    let line = lines_list
        .get(index)
        .ok_or_else(|| Error::Invalid("missing YAML mapping header".to_owned()))?;
    let Some((_, colon)) = lines::line_key_colon(line) else {
        return Err(Error::Invalid(
            "expected a YAML mapping header with a colon".to_owned(),
        ));
    };
    let old = &line[colon + 1..];
    let end = lines::comment_start(old).unwrap_or(old.len());
    let value = old[..end].trim();
    if value.is_empty() {
        return Ok(());
    }
    if matches!(value, "null" | "Null" | "NULL" | "~") || is_empty_flow_mapping(value) {
        let head = line[..=colon].trim_end();
        let comment = lines::comment_start(old).map(|start| old[start..].trim_end());
        lines_list[index] = match comment {
            Some(comment) => format!("{head} {comment}"),
            None => head.to_owned(),
        };
        return Ok(());
    }
    if value.starts_with('{') {
        return Err(Error::Invalid(
            "YAML flow mappings are not supported; use block mappings".to_owned(),
        ));
    }
    Err(Error::Invalid(
        "expected a YAML block mapping after ':'".to_owned(),
    ))
}

/// Normalize a top-level mapping header before editing its children.
pub(crate) fn prepare_top_block(source: &str, key: &str) -> Result<String, Error> {
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    if let Some(index) = find_top_key(&lines_list, key) {
        ensure_block_mapping_line(&mut lines_list, index)?;
    }
    Ok(lines::join(&lines_list, trailing, newline))
}

/// Normalize an existing block mapping header and return `(indent, end,
/// child_indent)` for inserting or locating its children.
pub(crate) fn block_layout(
    lines_list: &mut [String],
    index: usize,
    step: usize,
) -> Result<(usize, usize, usize), Error> {
    ensure_block_mapping_line(lines_list, index)?;
    let indent = lines::indent_of(&lines_list[index]);
    let end = lines::block_end(lines_list, index);
    let child = child_indent(lines_list, index + 1, end, indent, step);
    Ok((indent, end, child))
}

pub(crate) fn type_name(value: &Yaml) -> &'static str {
    match value {
        Yaml::Real(_) => "a number",
        Yaml::Integer(_) => "an integer",
        Yaml::String(_) => "a string",
        Yaml::Boolean(_) => "a boolean",
        Yaml::Array(_) => "a list",
        Yaml::Hash(_) => "a mapping",
        Yaml::Alias(_) => "an alias",
        Yaml::Null | Yaml::BadValue => "null",
    }
}

fn wrong_type(path: &str, expected: &str, value: &Yaml) -> Error {
    Error::Invalid(format!(
        "{path} must be {expected}, found {}",
        type_name(value)
    ))
}

pub(crate) fn lookup<'a>(map: &'a Hash, key: &str) -> Option<&'a Yaml> {
    map.get(&Yaml::String(key.to_owned()))
}

fn field_path(context: &str, key: &str) -> String {
    format!("{context}.{key}")
}

pub(crate) fn optional_hash<'a>(
    map: &'a Hash,
    key: &str,
    context: &str,
) -> Result<Option<&'a Hash>, Error> {
    match lookup(map, key) {
        None | Some(Yaml::Null) => Ok(None),
        Some(Yaml::Hash(value)) => Ok(Some(value)),
        Some(other) => Err(wrong_type(&field_path(context, key), "a mapping", other)),
    }
}

pub(crate) fn optional_string(
    map: &Hash,
    key: &str,
    context: &str,
) -> Result<Option<String>, Error> {
    match lookup(map, key) {
        None | Some(Yaml::Null) => Ok(None),
        Some(Yaml::String(value)) => Ok(Some(value.clone())),
        Some(other) => Err(wrong_type(&field_path(context, key), "a string", other)),
    }
}

pub(crate) fn required_string(map: &Hash, key: &str, context: &str) -> Result<String, Error> {
    optional_string(map, key, context)?
        .ok_or_else(|| Error::Invalid(format!("{context}.{key} is required")))
}

pub(crate) fn optional_u64(map: &Hash, key: &str, context: &str) -> Result<Option<u64>, Error> {
    match lookup(map, key) {
        None | Some(Yaml::Null) => Ok(None),
        Some(Yaml::Integer(value)) if *value >= 0 => Ok(Some(*value as u64)),
        Some(Yaml::Integer(_)) => Err(Error::Invalid(format!(
            "{} must be a non-negative integer",
            field_path(context, key)
        ))),
        Some(other) => Err(wrong_type(
            &field_path(context, key),
            "a non-negative integer",
            other,
        )),
    }
}

pub(crate) fn optional_f64(map: &Hash, key: &str, context: &str) -> Result<Option<f64>, Error> {
    match lookup(map, key) {
        None | Some(Yaml::Null) => Ok(None),
        Some(Yaml::Integer(value)) => Ok(Some(*value as f64)),
        Some(value @ Yaml::Real(_)) => match value.as_f64() {
            Some(number) if number.is_finite() => Ok(Some(number)),
            _ => Err(Error::Invalid(format!(
                "{} must be a finite number",
                field_path(context, key)
            ))),
        },
        Some(other) => Err(wrong_type(&field_path(context, key), "a number", other)),
    }
}

pub(crate) fn optional_bool(map: &Hash, key: &str, context: &str) -> Result<Option<bool>, Error> {
    match lookup(map, key) {
        None | Some(Yaml::Null) => Ok(None),
        Some(Yaml::Boolean(value)) => Ok(Some(*value)),
        Some(other) => Err(wrong_type(&field_path(context, key), "a boolean", other)),
    }
}

pub(crate) fn string_list(map: &Hash, key: &str, context: &str) -> Result<Vec<String>, Error> {
    let path = field_path(context, key);
    match lookup(map, key) {
        None | Some(Yaml::Null) => Ok(Vec::new()),
        Some(Yaml::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| match item {
                Yaml::String(value) => Ok(value.clone()),
                other => Err(wrong_type(&format!("{path}[{index}]"), "a string", other)),
            })
            .collect(),
        Some(other) => Err(wrong_type(&path, "a list of strings", other)),
    }
}

/// Parse a CLI flow list such as `[a, "b"]` with the real YAML parser.
pub fn parse_string_list(value: &str) -> Result<Vec<String>, Error> {
    let documents = YamlLoader::load_from_str(value)
        .map_err(|error| Error::Invalid(format!("invalid YAML list: {error}")))?;
    let [Yaml::Array(items)] = documents.as_slice() else {
        return Err(Error::Invalid(
            "raffi list values must use [a, b] syntax".to_owned(),
        ));
    };
    items
        .iter()
        .map(|item| match item {
            Yaml::String(text) => Ok(text.clone()),
            other => Err(Error::Invalid(format!(
                "raffi list items must be strings, found {}",
                type_name(other)
            ))),
        })
        .collect()
}

/// Reject controls and Unicode line separators in raw CLI values.
pub fn validate_raw_value(value: &str) -> Result<(), Error> {
    lines::validate_raw_text(value, "raffi value")
}

fn split_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("- ") || trimmed == "-" {
        return None;
    }
    let index = trimmed.find(':')?;
    Some(trimmed[..index].trim())
}

fn value_text(line: &str) -> String {
    let trimmed = line.trim_start();
    let Some(index) = trimmed.find(':') else {
        return String::new();
    };
    let rest = &trimmed[index + 1..];
    let end = lines::comment_start(rest).unwrap_or(rest.len());
    rest[..end].trim().to_owned()
}

pub(crate) fn indent_step(lines_list: &[String]) -> usize {
    let mut step = None;
    for line in lines_list {
        if lines::is_ignorable(line) {
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") || trimmed == "-" || !trimmed.contains(':') {
            continue;
        }
        let indent = lines::indent_of(line);
        if indent > 0 && step.is_none_or(|current| indent < current) {
            step = Some(indent);
        }
    }
    step.unwrap_or(2).max(1)
}

pub(crate) fn child_indent(
    lines_list: &[String],
    start: usize,
    end: usize,
    parent: usize,
    step: usize,
) -> usize {
    let mut child = None;
    for line in lines_list.iter().take(end).skip(start) {
        if lines::is_ignorable(line) {
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("- ") || trimmed == "-" {
            continue;
        }
        let indent = lines::indent_of(line);
        if indent > parent && child.is_none_or(|current| indent < current) {
            child = Some(indent);
        }
    }
    child.unwrap_or(parent + step)
}

pub(crate) fn find_key_at(
    lines_list: &[String],
    start: usize,
    end: usize,
    wanted: usize,
    key: &str,
) -> Option<usize> {
    for (index, line) in lines_list.iter().enumerate().take(end).skip(start) {
        if lines::is_ignorable(line) || lines::indent_of(line) != wanted {
            continue;
        }
        if split_key(line) == Some(key) {
            return Some(index);
        }
    }
    None
}

pub(crate) fn find_top_key(lines_list: &[String], key: &str) -> Option<usize> {
    find_key_at(lines_list, 0, lines_list.len(), 0, key)
}

pub(crate) fn replace_value(line: &str, value: &str) -> String {
    let Some(colon) = line.find(':') else {
        return line.to_owned();
    };
    let prefix = &line[..=colon];
    let old = &line[colon + 1..];
    match lines::comment_start(old) {
        Some(hash) => format!("{prefix} {value} {}", &old[hash..].trim_end()),
        None => format!("{prefix} {value}"),
    }
}

pub(crate) fn line_comment_text(line: &str) -> Option<&str> {
    let indent = lines::indent_of(line);
    let trimmed = &line[indent..];
    if trimmed.starts_with('#') {
        return Some(trimmed.trim_end());
    }
    if trimmed == "-" {
        return None;
    }
    let content = trimmed.strip_prefix("- ").map_or(trimmed, str::trim_start);
    if let Some(colon) = content.find(':') {
        let key = content[..colon].trim();
        if !key.is_empty()
            && key.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
            })
        {
            let value = &content[colon + 1..];
            return lines::comment_start(value).map(|hash| value[hash..].trim_end());
        }
    }
    lines::comment_start(content).map(|hash| content[hash..].trim_end())
}

/// Comment-only lines and inline comments from a drained YAML block.
pub(crate) fn preserved_comment_lines(
    lines_list: &[String],
    start: usize,
    end: usize,
) -> Vec<String> {
    let mut preserved = Vec::new();
    for line in &lines_list[start..end] {
        if line.trim_start().starts_with('#') {
            preserved.push(line.trim_end().to_owned());
        } else if let Some(comment) = line_comment_text(line) {
            let indent = lines::indent_of(line);
            preserved.push(format!("{}{}", " ".repeat(indent), comment));
        }
    }
    preserved
}

/// End of the value block attached to the key at `index`, including
/// indentless sequences that sit at the same indentation as the key.
pub(crate) fn value_block_end(lines_list: &[String], index: usize) -> usize {
    let base = lines::indent_of(&lines_list[index]);
    let mut cursor = index + 1;
    let mut content_end = index + 1;
    while cursor < lines_list.len() {
        let line = &lines_list[cursor];
        if lines::is_ignorable(line) {
            cursor += 1;
            continue;
        }
        let indent = lines::indent_of(line);
        let trimmed = line.trim_start();
        let indentless_item = indent == base && (trimmed.starts_with("- ") || trimmed == "-");
        if indent > base || indentless_item {
            cursor += 1;
            content_end = cursor;
            continue;
        }
        break;
    }
    content_end
}

fn insert_chain(
    lines_list: &mut Vec<String>,
    start: usize,
    end: usize,
    first_indent: usize,
    step: usize,
    path: &[&str],
    value: &str,
) {
    let mut position = end;
    while position > start && lines_list[position - 1].trim().is_empty() {
        position -= 1;
    }
    for (offset, segment) in path.iter().enumerate() {
        let indent = first_indent + offset * step;
        let line = if offset + 1 == path.len() {
            format!("{}{segment}: {value}", " ".repeat(indent))
        } else {
            format!("{}{segment}:", " ".repeat(indent))
        };
        lines_list.insert(position, line);
        position += 1;
    }
}

fn set_in_block(
    lines_list: &mut Vec<String>,
    start: usize,
    end: usize,
    wanted: usize,
    step: usize,
    path: &[&str],
    value: Option<&str>,
) -> Result<(), Error> {
    if path.is_empty() {
        return Ok(());
    }
    if let Some(index) = find_key_at(lines_list, start, end, wanted, path[0]) {
        if path.len() == 1 {
            ensure_not_block_scalar(&lines_list[index])?;
            if value.is_some() {
                let inline = value_text(&lines_list[index]);
                if inline.starts_with('{') && !is_empty_flow_mapping(&inline) {
                    return Err(Error::Invalid(
                        "YAML flow mappings are not supported; use block mappings".to_owned(),
                    ));
                }
            }
            match value {
                Some(value) => lines_list[index] = replace_value(&lines_list[index], value),
                None => {
                    let inline = value_text(&lines_list[index]);
                    let drain_end = if inline.is_empty() {
                        value_block_end(lines_list, index)
                    } else {
                        index + 1
                    };
                    let preserved = if inline.is_empty() {
                        preserved_comment_lines(lines_list, index, drain_end)
                    } else {
                        Vec::new()
                    };
                    lines_list.drain(index..drain_end);
                    lines_list.splice(index..index, preserved);
                }
            }
        } else {
            ensure_block_mapping_line(lines_list, index)?;
            let child_end = lines::block_end(lines_list, index);
            let parent = lines::indent_of(&lines_list[index]);
            let child_wanted = child_indent(lines_list, index + 1, child_end, parent, step);
            set_in_block(
                lines_list,
                index + 1,
                child_end,
                child_wanted,
                step,
                &path[1..],
                value,
            )?;
        }
        return Ok(());
    }
    if let Some(value) = value {
        insert_chain(lines_list, start, end, wanted, step, path, value);
    }
    Ok(())
}

fn find_path(lines_list: &[String], path: &[&str], step: usize) -> Option<usize> {
    let mut start = 0;
    let mut end = lines_list.len();
    let mut wanted = 0;
    let mut found = None;
    for (depth, segment) in path.iter().enumerate() {
        let index = find_key_at(lines_list, start, end, wanted, segment)?;
        found = Some(index);
        if depth + 1 < path.len() {
            let parent = lines::indent_of(&lines_list[index]);
            start = index + 1;
            end = lines::block_end(lines_list, index);
            wanted = child_indent(lines_list, start, end, parent, step);
        }
    }
    found
}

fn split_flow_items(inner: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in inner.char_indices() {
        match character {
            '\\' if quote == Some('"') => escaped = !escaped,
            '"' | '\'' if !escaped => {
                if quote == Some(character) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(character);
                }
                escaped = false;
            }
            ',' if quote.is_none() => {
                items.push(inner[start..index].trim());
                start = index + 1;
                escaped = false;
            }
            _ => escaped = false,
        }
    }
    items.push(inner[start..].trim());
    items
}

fn parse_flow(value: &str) -> Vec<String> {
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(trimmed);
    split_flow_items(inner)
        .into_iter()
        .filter(|item| !item.is_empty())
        .map(lines::unquote)
        .collect()
}

fn render_flow(values: &[String]) -> Result<String, Error> {
    let items: Vec<String> = values
        .iter()
        .map(|value| lines::render_string(value))
        .collect::<Result<_, _>>()?;
    Ok(format!("[{}]", items.join(", ")))
}

/// Read a scalar list, accepting flow lists and block lists.
#[must_use]
pub fn get_list(source: &str, path: &[&str]) -> Vec<String> {
    let (lines_list, _) = lines::split(source);
    let step = indent_step(&lines_list);
    let Some(index) = find_path(&lines_list, path, step) else {
        return Vec::new();
    };
    let inline = value_text(&lines_list[index]);
    if !inline.is_empty() {
        return parse_flow(&inline);
    }
    let base = lines::indent_of(&lines_list[index]);
    let mut items = Vec::new();
    for line in lines_list.iter().skip(index + 1) {
        if lines::is_ignorable(line) {
            continue;
        }
        let indent = lines::indent_of(line);
        let trimmed = line.trim_start();
        let indentless_item = indent == base && trimmed.starts_with("- ");
        if indent < base || (indent == base && !indentless_item) {
            break;
        }
        if let Some(item) = trimmed.strip_prefix("- ") {
            items.push(lines::unquote(item.trim()));
        }
    }
    items
}

/// Write a scalar list as a flow list, replacing a block list when present.
pub fn set_list(source: &str, path: &[&str], values: &[String]) -> Result<String, Error> {
    let rendered = render_flow(values)?;
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    let step = indent_step(&lines_list);
    if let Some(index) = find_path(&lines_list, path, step) {
        ensure_not_block_scalar(&lines_list[index])?;
        let end = value_block_end(&lines_list, index);
        let preserved = preserved_comment_lines(&lines_list, index + 1, end);
        lines_list.drain(index + 1..end);
        lines_list[index] = replace_value(&lines_list[index], &rendered);
        if !preserved.is_empty() {
            lines_list.splice(index + 1..index + 1, preserved);
        }
        return Ok(lines::join(&lines_list, trailing, newline));
    }
    set(source, path, Some(&rendered))
}

/// Read a scalar by path, for example `["general", "theme_colors", "accent"]`.
#[must_use]
pub fn get(source: &str, path: &[&str]) -> Option<String> {
    let (lines_list, _) = lines::split(source);
    let step = indent_step(&lines_list);
    let index = find_path(&lines_list, path, step)?;
    Some(value_text(&lines_list[index]))
}

/// Set or remove a scalar by path. `None` removes the key when present.
pub fn set(source: &str, path: &[&str], value: Option<&str>) -> Result<String, Error> {
    if path.is_empty() {
        return Err(Error::Invalid("empty YAML path".to_owned()));
    }
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    let step = indent_step(&lines_list);
    let end = lines_list.len();
    set_in_block(&mut lines_list, 0, end, 0, step, path, value)?;
    Ok(lines::join(&lines_list, trailing, newline))
}
