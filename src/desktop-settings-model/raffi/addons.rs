//! Enable-only Raffi addon toggles (ADR 0006).

use super::yaml;
use crate::error::Error;
use crate::lines;
use yaml_rust2::yaml::Yaml;

/// Known addon names from the upstream schema.
pub const ADDONS: [&str; 26] = [
    "currency",
    "calculator",
    "units",
    "color",
    "world_clock",
    "file_browser",
    "emoji",
    "clipboard",
    "system",
    "windows",
    "browser_tabs",
    "bookmarks",
    "browser_history",
    "media",
    "audio",
    "apps",
    "terminal",
    "kill",
    "bluetooth",
    "pass",
    "bitwarden",
    "slack",
    "script_filters",
    "text_snippets",
    "web_searches",
    "devtools",
];

/// Read `addons.<name>.enabled`. Missing means false unless the addon is
/// enabled by upstream defaults (only `apps` is opt-in, so absent is false).
#[must_use]
pub fn addon_enabled(source: &str, name: &str) -> bool {
    let Ok(document) = yaml::parse_document(source) else {
        return false;
    };
    let Some(root) = document.as_hash() else {
        return false;
    };
    let Some(addons) = yaml::lookup(root, "addons").and_then(Yaml::as_hash) else {
        return false;
    };
    let Some(addon) = yaml::lookup(addons, name).and_then(Yaml::as_hash) else {
        return false;
    };
    yaml::lookup(addon, "enabled")
        .and_then(Yaml::as_bool)
        .unwrap_or(false)
}

/// Set `addons.<name>.enabled`, creating the addon block when necessary.
pub fn set_addon_enabled(source: &str, name: &str, enabled: bool) -> Result<String, Error> {
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return Err(Error::Invalid("invalid raffi addon name".to_owned()));
    }
    let (mut lines_list, trailing, newline) = lines::split_for_edit(source)?;
    let value = if enabled { "true" } else { "false" };
    let step = yaml::indent_step(&lines_list);
    let Some(addons) = yaml::find_top_key(&lines_list, "addons") else {
        if !lines_list.is_empty() && !lines_list.last().is_some_and(|line| line.trim().is_empty()) {
            lines_list.push(String::new());
        }
        lines_list.push("addons:".to_owned());
        lines_list.push(format!("{}{name}:", " ".repeat(step)));
        lines_list.push(format!("{}enabled: {value}", " ".repeat(step + step)));
        return yaml::finish_edit(&lines_list, trailing, newline);
    };
    let addons_indent = lines::indent_of(&lines_list[addons]);
    let addons_end = lines::block_end(&lines_list, addons);
    let addon_indent = yaml::child_indent(&lines_list, addons + 1, addons_end, addons_indent, step);
    if let Some(addon) = yaml::find_key_at(&lines_list, addons + 1, addons_end, addon_indent, name)
    {
        let addon_header_indent = lines::indent_of(&lines_list[addon]);
        let addon_end = lines::block_end(&lines_list, addon);
        let enabled_indent =
            yaml::child_indent(&lines_list, addon + 1, addon_end, addon_header_indent, step);
        if let Some(index) =
            yaml::find_key_at(&lines_list, addon + 1, addon_end, enabled_indent, "enabled")
        {
            lines_list[index] = yaml::replace_value(&lines_list[index], value);
            return yaml::finish_edit(&lines_list, trailing, newline);
        }
        let mut position = addon_end.min(lines_list.len());
        while position > addon + 1 && lines_list[position - 1].trim().is_empty() {
            position -= 1;
        }
        lines_list.insert(
            position,
            format!("{}enabled: {value}", " ".repeat(enabled_indent)),
        );
        return yaml::finish_edit(&lines_list, trailing, newline);
    }
    let mut insert_at = addons_end.min(lines_list.len());
    while insert_at > addons + 1 && lines_list[insert_at - 1].trim().is_empty() {
        insert_at -= 1;
    }
    lines_list.insert(insert_at, format!("{}{name}:", " ".repeat(addon_indent)));
    lines_list.insert(
        insert_at + 1,
        format!("{}enabled: {value}", " ".repeat(addon_indent + step)),
    );
    yaml::finish_edit(&lines_list, trailing, newline)
}
