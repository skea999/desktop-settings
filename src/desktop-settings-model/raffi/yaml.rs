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
    let (mut lines_list, trailing) = lines::split(source);
    let end = lines_list.len();
    set_in_block(&mut lines_list, 0, end, 0, path, value);
    Ok(lines::join(&lines_list, trailing))
}
