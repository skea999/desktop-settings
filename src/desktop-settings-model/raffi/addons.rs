//! Enable-only Raffi addon toggles (ADR 0006).

use crate::error::Error;
use crate::lines;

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

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Read `addons.<name>.enabled`. Missing means false unless the addon is
/// enabled by upstream defaults (only `apps` is opt-in, so absent is false).
#[must_use]
pub fn addon_enabled(source: &str, name: &str) -> bool {
    let (lines, _) = lines::split(source);
    let mut in_addons = false;
    let mut in_addon = false;
    for line in &lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if indent(line) == 0 {
            in_addons = trimmed == "addons:";
            in_addon = false;
            continue;
        }
        if !in_addons {
            continue;
        }
        if indent(line) == 2 && trimmed == format!("{name}:") {
            in_addon = true;
            continue;
        }
        if in_addon && indent(line) <= 2 {
            in_addon = false;
        }
        if in_addon
            && indent(line) == 4
            && let Some(value) = trimmed.strip_prefix("enabled:")
        {
            return value.trim().eq_ignore_ascii_case("true");
        }
    }
    false
}

/// Set `addons.<name>.enabled`, creating the addon block when necessary.
pub fn set_addon_enabled(source: &str, name: &str, enabled: bool) -> Result<String, Error> {
    let (mut lines, trailing, newline) = lines::split_for_edit(source)?;
    let value = if enabled { "true" } else { "false" };
    let mut addons_start = None;
    let mut addons_end = lines.len();
    for (index, line) in lines.iter().enumerate() {
        if indent(line) == 0 {
            if line.trim() == "addons:" {
                addons_start = Some(index);
            } else if addons_start.is_some() {
                addons_end = index;
                break;
            }
        }
    }
    let Some(addons_start) = addons_start else {
        if !lines.is_empty() && !lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("addons:".to_owned());
        lines.push(format!("  {name}:"));
        lines.push(format!("    enabled: {value}"));
        return Ok(lines::join(&lines, trailing, newline));
    };

    let mut addon_start = None;
    let mut addon_end = addons_end;
    for (index, line) in lines
        .iter()
        .enumerate()
        .take(addons_end)
        .skip(addons_start + 1)
    {
        if indent(line) == 2 && line.trim() == format!("{name}:") {
            addon_start = Some(index);
        } else if addon_start.is_some() && indent(line) <= 2 && !line.trim().is_empty() {
            addon_end = index;
            break;
        }
    }

    if let Some(addon_start) = addon_start {
        for (index, line) in lines
            .iter()
            .enumerate()
            .take(addon_end)
            .skip(addon_start + 1)
        {
            if indent(line) == 4 && line.trim_start().starts_with("enabled:") {
                lines[index] = format!("    enabled: {value}");
                return Ok(lines::join(&lines, trailing, newline));
            }
        }
        lines.insert(addon_start + 1, format!("    enabled: {value}"));
        return Ok(lines::join(&lines, trailing, newline));
    }

    let insert_at = addons_end;
    lines.insert(insert_at, format!("  {name}:"));
    lines.insert(insert_at + 1, format!("    enabled: {value}"));
    Ok(lines::join(&lines, trailing, newline))
}
