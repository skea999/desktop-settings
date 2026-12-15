//! Raffi web-search entries under `addons.web_searches`.

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::lines;

/// One web search.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WebSearch {
    pub name: String,
    pub keyword: String,
    pub url: String,
    pub icon: Option<String>,
    pub close_on_action: Option<bool>,
}

fn indent(line: &str) -> usize {
    lines::indent_of(line)
}

fn find(lines_list: &[String], start: usize, end: usize, depth: usize, key: &str) -> Option<usize> {
    let wanted = depth * 2;
    lines_list
        .iter()
        .enumerate()
        .take(end)
        .skip(start)
        .find(|(_, line)| {
            !lines::is_ignorable(line)
                && indent(line) == wanted
                && line
                    .trim_start()
                    .strip_prefix(key)
                    .is_some_and(|rest| rest.starts_with(':'))
        })
        .map(|(index, _)| index)
}

fn value(text: &str) -> String {
    let trimmed = text.trim();
    lines::unquote(trimmed)
}

/// Parse web-search entries, preserving order.
#[must_use]
pub fn parse(source: &str) -> Vec<WebSearch> {
    let (lines_list, _) = lines::split(source);
    let Some(addons) = find(&lines_list, 0, lines_list.len(), 0, "addons") else {
        return Vec::new();
    };
    let addons_end = lines::block_end(&lines_list, addons);
    let Some(header) = find(&lines_list, addons + 1, addons_end, 1, "web_searches") else {
        return Vec::new();
    };
    let end = lines::block_end(&lines_list, header);
    let mut items: Vec<WebSearch> = Vec::new();
    let mut current: Option<WebSearch> = None;
    for line in lines_list.iter().take(end).skip(header + 1) {
        if lines::is_ignorable(line) {
            continue;
        }
        let trimmed = line.trim_start();
        if indent(line) == 4 && trimmed.starts_with("- ") {
            if let Some(item) = current.take() {
                items.push(item);
            }
            current = Some(WebSearch::default());
            if let Some(item) = &mut current {
                apply_field(item, trimmed.trim_start_matches("- ").trim());
            }
        } else if indent(line) >= 6
            && let Some(item) = &mut current
        {
            apply_field(item, trimmed);
        }
    }
    if let Some(item) = current {
        items.push(item);
    }
    items
}

fn apply_field(item: &mut WebSearch, line: &str) {
    let Some((key, value_text)) = line.split_once(':') else {
        return;
    };
    let value = value(value_text);
    match key.trim() {
        "name" => item.name = value,
        "keyword" => item.keyword = value,
        "url" => item.url = value,
        "icon" => item.icon = Some(value),
        "close_on_action" => item.close_on_action = value.parse::<bool>().ok(),
        _ => {}
    }
}

fn scalar(value: &str) -> Result<String, Error> {
    lines::render_string(value)
}

fn render_block(items: &[WebSearch]) -> Result<Vec<String>, Error> {
    let mut rendered = vec!["  web_searches:".to_owned()];
    for item in items {
        rendered.push(format!("    - name: {}", scalar(&item.name)?));
        rendered.push(format!("      keyword: {}", scalar(&item.keyword)?));
        rendered.push(format!("      url: {}", scalar(&item.url)?));
        if let Some(icon) = &item.icon {
            rendered.push(format!("      icon: {}", scalar(icon)?));
        }
        if let Some(close) = item.close_on_action {
            rendered.push(format!("      close_on_action: {close}"));
        }
    }
    Ok(rendered)
}

/// Replace the whole `addons.web_searches` block. Comments inside the block
/// are not preserved; comments elsewhere are.
pub fn replace(source: &str, items: &[WebSearch]) -> Result<String, Error> {
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    let addons = find(&lines_list, 0, lines_list.len(), 0, "addons");
    let Some(addons) = addons else {
        if items.is_empty() {
            return Ok(lines::join(&lines_list, trailing, newline));
        }
        if !lines_list.is_empty() && !lines_list.last().is_some_and(|line| line.trim().is_empty()) {
            lines_list.push(String::new());
        }
        lines_list.push("addons:".to_owned());
        lines_list.extend(render_block(items)?);
        return Ok(lines::join(&lines_list, trailing, newline));
    };
    let addons_end = lines::block_end(&lines_list, addons);
    if let Some(header) = find(&lines_list, addons + 1, addons_end, 1, "web_searches") {
        let end = lines::block_end(&lines_list, header);
        lines_list.drain(header..end);
        if !items.is_empty() {
            let rendered = render_block(items)?;
            for (offset, line) in rendered.into_iter().enumerate() {
                lines_list.insert(header + offset, line);
            }
        }
        return Ok(lines::join(&lines_list, trailing, newline));
    }
    if items.is_empty() {
        return Ok(lines::join(&lines_list, trailing, newline));
    }
    let mut position = addons_end.min(lines_list.len());
    while position > addons + 1 && lines_list[position - 1].trim().is_empty() {
        position -= 1;
    }
    for (offset, line) in render_block(items)?.into_iter().enumerate() {
        lines_list.insert(position + offset, line);
    }
    Ok(lines::join(&lines_list, trailing, newline))
}
