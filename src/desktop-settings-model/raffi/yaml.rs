//! YAML validation plus indentation-aware lossless scalar path editing.
//!
//! Only simple `key: scalar` entries are managed. Lists and flow mappings are
//! parsed by a real YAML parser on read and rewritten in place on edit.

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
        Some(hash) => format!("{prefix} {value} {}", &old[hash..]),
        None => format!("{prefix} {value}"),
    }
}

/// End of the value block attached to the key at `index`, including
/// indentless sequences that sit at the same indentation as the key.
pub(crate) fn value_block_end(lines_list: &[String], index: usize) -> usize {
    let base = lines::indent_of(&lines_list[index]);
    let mut end = index + 1;
    while end < lines_list.len() {
        let line = &lines_list[end];
        if lines::is_ignorable(line) {
            end += 1;
            continue;
        }
        let indent = lines::indent_of(line);
        let trimmed = line.trim_start();
        let indentless_item = indent == base && (trimmed.starts_with("- ") || trimmed == "-");
        if indent > base || indentless_item {
            end += 1;
            continue;
        }
        break;
    }
    while end > index + 1 && lines_list[end - 1].trim().is_empty() {
        end -= 1;
    }
    end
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
) {
    if path.is_empty() {
        return;
    }
    if let Some(index) = find_key_at(lines_list, start, end, wanted, path[0]) {
        if path.len() == 1 {
            match value {
                Some(value) => lines_list[index] = replace_value(&lines_list[index], value),
                None => {
                    let inline = value_text(&lines_list[index]);
                    let drain_end = if inline.is_empty() {
                        value_block_end(lines_list, index)
                    } else {
                        index + 1
                    };
                    lines_list.drain(index..drain_end);
                }
            }
        } else {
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
            );
        }
        return;
    }
    if let Some(value) = value {
        insert_chain(lines_list, start, end, wanted, step, path, value);
    }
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
        let end = value_block_end(&lines_list, index);
        lines_list.drain(index + 1..end);
        lines_list[index] = replace_value(&lines_list[index], &rendered);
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
    set_in_block(&mut lines_list, 0, end, 0, step, path, value);
    Ok(lines::join(&lines_list, trailing, newline))
}
