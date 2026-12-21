//! Raffi web-search entries under `addons.web_searches`.

use serde::{Deserialize, Serialize};
use yaml_rust2::yaml::{Hash, Yaml};

use super::yaml;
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

pub(crate) fn parse_addons(addons: Option<&Hash>) -> Result<Vec<WebSearch>, Error> {
    let Some(addons) = addons else {
        return Ok(Vec::new());
    };
    match yaml::lookup(addons, "web_searches") {
        None | Some(Yaml::Null) => Ok(Vec::new()),
        Some(Yaml::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let context = format!("addons.web_searches[{index}]");
                let Some(map) = item.as_hash() else {
                    return Err(Error::Invalid(format!(
                        "{context} must be a mapping, found {}",
                        yaml::type_name(item)
                    )));
                };
                Ok(WebSearch {
                    name: yaml::required_string(map, "name", &context)?,
                    keyword: yaml::required_string(map, "keyword", &context)?,
                    url: yaml::required_string(map, "url", &context)?,
                    icon: yaml::optional_string(map, "icon", &context)?,
                    close_on_action: yaml::optional_bool(map, "close_on_action", &context)?,
                })
            })
            .collect(),
        Some(other) => Err(Error::Invalid(format!(
            "addons.web_searches must be a list, found {}",
            yaml::type_name(other)
        ))),
    }
}

fn scalar(value: &str) -> Result<String, Error> {
    lines::render_string(value)
}

fn render_block(
    items: &[WebSearch],
    header_indent: usize,
    item_indent: usize,
) -> Result<Vec<String>, Error> {
    let mut rendered = vec![format!("{}web_searches:", " ".repeat(header_indent))];
    let item_prefix = " ".repeat(item_indent);
    let field_prefix = " ".repeat(item_indent + 2);
    for item in items {
        rendered.push(format!("{item_prefix}- name: {}", scalar(&item.name)?));
        rendered.push(format!("{field_prefix}keyword: {}", scalar(&item.keyword)?));
        rendered.push(format!("{field_prefix}url: {}", scalar(&item.url)?));
        if let Some(icon) = &item.icon {
            rendered.push(format!("{field_prefix}icon: {}", scalar(icon)?));
        }
        if let Some(close) = item.close_on_action {
            rendered.push(format!("{field_prefix}close_on_action: {close}"));
        }
    }
    Ok(rendered)
}

/// Replace the whole `addons.web_searches` block. Comment-only lines and
/// inline comments inside the replaced block are preserved.
pub fn replace(source: &str, items: &[WebSearch]) -> Result<String, Error> {
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    let step = yaml::indent_step(&lines_list);
    let Some(addons) = yaml::find_top_key(&lines_list, "addons") else {
        if items.is_empty() {
            return Ok(lines::join(&lines_list, trailing, newline));
        }
        if !lines_list.is_empty() && !lines_list.last().is_some_and(|line| line.trim().is_empty()) {
            lines_list.push(String::new());
        }
        lines_list.push("addons:".to_owned());
        lines_list.extend(render_block(items, step, step + step)?);
        return yaml::finish_edit(&lines_list, trailing, newline);
    };
    let (_, addons_end, child_indent) = yaml::block_layout(&mut lines_list, addons, step)?;
    if let Some(header) = yaml::find_key_at(
        &lines_list,
        addons + 1,
        addons_end,
        child_indent,
        "web_searches",
    ) {
        let header_indent = lines::indent_of(&lines_list[header]);
        let header_comment = yaml::line_comment_text(&lines_list[header]).map(str::to_owned);
        yaml::ensure_not_block_scalar(&lines_list[header])?;
        let end = yaml::value_block_end(&lines_list, header);
        let block_comments = yaml::preserved_comment_lines(&lines_list, header + 1, end);
        let mut replacement = if items.is_empty() {
            header_comment
                .map(|comment| vec![format!("{}{}", " ".repeat(header_indent), comment)])
                .unwrap_or_default()
        } else {
            let mut rendered = render_block(items, header_indent, header_indent + step)?;
            if let Some(comment) = header_comment {
                rendered[0].push(' ');
                rendered[0].push_str(&comment);
            }
            rendered
        };
        replacement.extend(block_comments);
        lines_list.splice(header..end, replacement);
        return yaml::finish_edit(&lines_list, trailing, newline);
    }
    if items.is_empty() {
        return Ok(lines::join(&lines_list, trailing, newline));
    }
    let mut position = addons_end.min(lines_list.len());
    while position > addons + 1 && lines_list[position - 1].trim().is_empty() {
        position -= 1;
    }
    let rendered = render_block(items, child_indent, child_indent + step)?;
    for (offset, line) in rendered.into_iter().enumerate() {
        lines_list.insert(position + offset, line);
    }
    yaml::finish_edit(&lines_list, trailing, newline)
}
