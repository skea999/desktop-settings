//! Minimal indentation-aware YAML scalar path editor.
//!
//! Only simple `key: scalar` entries are managed. Lists and flow mappings are
//! left untouched.

use crate::error::Error;
use crate::lines;

fn split_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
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

fn find_key(
    lines_list: &[String],
    start: usize,
    end: usize,
    depth: usize,
    key: &str,
) -> Option<usize> {
    let wanted = depth * 2;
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

fn replace_value(line: &str, value: &str) -> String {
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

fn insert_chain(
    lines_list: &mut Vec<String>,
    start: usize,
    end: usize,
    depth: usize,
    path: &[&str],
    value: &str,
) {
    let mut position = end;
    while position > start && lines_list[position - 1].trim().is_empty() {
        position -= 1;
    }
    for (offset, segment) in path.iter().enumerate() {
        let indent = (depth + offset) * 2;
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
    depth: usize,
    path: &[&str],
    value: Option<&str>,
) {
    if path.is_empty() {
        return;
    }
    if let Some(index) = find_key(lines_list, start, end, depth, path[0]) {
        if path.len() == 1 {
            match value {
                Some(value) => lines_list[index] = replace_value(&lines_list[index], value),
                None => {
                    lines_list.remove(index);
                }
            }
        } else {
            let child_end = lines::block_end(lines_list, index);
            set_in_block(
                lines_list,
                index + 1,
                child_end,
                depth + 1,
                &path[1..],
                value,
            );
        }
        return;
    }
    if let Some(value) = value {
        insert_chain(lines_list, start, end, depth, path, value);
    }
}

fn find_path(lines_list: &[String], path: &[&str]) -> Option<usize> {
    let mut start = 0;
    let mut end = lines_list.len();
    let mut found = None;
    for (depth, segment) in path.iter().enumerate() {
        let index = find_key(lines_list, start, end, depth, segment)?;
        found = Some(index);
        start = index + 1;
        end = lines::block_end(lines_list, index);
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
    let Some(index) = find_path(&lines_list, path) else {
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
        if lines::indent_of(line) <= base {
            break;
        }
        let trimmed = line.trim_start();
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
    if let Some(index) = find_path(&lines_list, path) {
        let base = lines::indent_of(&lines_list[index]);
        let mut end = index + 1;
        while end < lines_list.len() {
            let line = &lines_list[end];
            if !lines::is_ignorable(line) && lines::indent_of(line) <= base {
                break;
            }
            end += 1;
        }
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
    let mut start = 0;
    let mut end = lines_list.len();
    for (depth, segment) in path.iter().enumerate() {
        let index = find_key(&lines_list, start, end, depth, segment)?;
        if depth + 1 == path.len() {
            return Some(value_text(&lines_list[index]));
        }
        start = index + 1;
        end = lines::block_end(&lines_list, index);
    }
    None
}

/// Set or remove a scalar by path. `None` removes the key when present.
pub fn set(source: &str, path: &[&str], value: Option<&str>) -> Result<String, Error> {
    if path.is_empty() {
        return Err(Error::Invalid("empty YAML path".to_owned()));
    }
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    let end = lines_list.len();
    set_in_block(&mut lines_list, 0, end, 0, path, value);
    Ok(lines::join(&lines_list, trailing, newline))
}
