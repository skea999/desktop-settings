//! RUNE parser and line-preserving editor for the managed Stasis subset.

use std::collections::{BTreeMap, BTreeSet};

use super::values::{
    StasisAction, StasisDefaults, StasisPattern, StasisProfile, StasisValues, valid_action_name,
    valid_profile_name, validate_regex,
};
use crate::error::Error;
use crate::lines;

const ACTION_NAMES: &[&str] = &[
    "startup",
    "early_dpms",
    "lock_screen",
    "dpms",
    "suspend",
    "brightness",
];

const ACTION_FIELDS: &[&str] = &[
    "timeout",
    "command",
    "resume_command",
    "notification",
    "notification_icon",
    "notify_seconds_before",
];

const MANAGED_KEYS: &[&str] = &[
    "enable_loginctl_integration",
    "enable_dbus_inhibit",
    "pre_suspend_command",
    "prepare_sleep_command",
    "monitor_gamepad",
    "monitor_games",
    "pause_on_lid_close",
    "monitor_media",
    "ignore_remote_media",
    "debounce_seconds",
    "lid_close_action",
    "lid_open_action",
    "notify_on_unpause",
    "notify_before_action",
    "notification_icon",
    "low_power_when_idle",
    "low_power_when_idle_timeout",
    "game_blacklist",
    "extra_games",
    "media_blacklist",
    "inhibit_apps",
    "suspend_inhibit_apps",
    "suspend_inhibit_media",
];

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn is_action_field(key: &str) -> bool {
    ACTION_FIELDS.contains(&key)
}

fn is_managed_key(key: &str) -> bool {
    MANAGED_KEYS.contains(&key)
}

fn header_name(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    let name = trimmed.strip_suffix(':')?;
    if name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
    {
        return None;
    }
    Some(name)
}

#[derive(Debug, Clone, Copy)]
struct BlockSpan {
    header: usize,
    body_end: usize,
    content_end: usize,
    end_marker: Option<usize>,
    next: usize,
    indent: usize,
}

fn scan_span(lines: &[String], header: usize) -> Result<BlockSpan, Error> {
    if header_name(&lines[header]).is_none() {
        return Err(invalid(format!(
            "invalid block header at line {}",
            header + 1
        )));
    }
    let indent = lines::indent_of(&lines[header]);
    let mut last_content = header + 1;
    let mut index = header + 1;
    while index < lines.len() {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        let line_indent = lines::indent_of(line);
        if line_indent <= indent {
            if line.trim() == "end" && line_indent == indent {
                return Ok(BlockSpan {
                    header,
                    body_end: index,
                    content_end: last_content,
                    end_marker: Some(index),
                    next: index + 1,
                    indent,
                });
            }
            return Ok(BlockSpan {
                header,
                body_end: index,
                content_end: last_content,
                end_marker: None,
                next: index,
                indent,
            });
        }
        last_content = index + 1;
        index += 1;
    }
    Ok(BlockSpan {
        header,
        body_end: lines.len(),
        content_end: last_content,
        end_marker: None,
        next: lines.len(),
        indent,
    })
}

fn parse_direct_indent(
    lines: &[String],
    span: &BlockSpan,
    content_indent: &mut Option<usize>,
    index: usize,
) -> Result<(), Error> {
    let line = &lines[index];
    let indent = lines::indent_of(line);
    if indent <= span.indent {
        return Err(invalid(format!("bad indentation at line {}", index + 1)));
    }
    match content_indent {
        Some(expected) if *expected != indent => Err(invalid(format!(
            "inconsistent indentation at line {}",
            index + 1
        ))),
        Some(_) => Ok(()),
        None => {
            *content_indent = Some(indent);
            Ok(())
        }
    }
}

/// Collect an array value starting on `line_idx`, returning the bracket text and last line.
fn collect_array(
    lines: &[String],
    line_idx: usize,
    value_start: usize,
    block_indent: usize,
) -> Result<(String, usize), Error> {
    let key_indent = lines::indent_of(&lines[line_idx]);
    let mut combined = String::new();
    let mut current = line_idx;
    let mut start_col = value_start;
    let mut depth = 0usize;
    loop {
        let segment = &lines[current][start_col..];
        let mut quote = false;
        let mut regex = false;
        let mut escaped = false;
        let mut close_at = None;
        let mut cut = segment.len();
        for (offset, character) in segment.char_indices() {
            if regex {
                if character == '/' {
                    regex = false;
                }
                continue;
            }
            match character {
                '\\' if escaped => escaped = false,
                '\\' if quote => escaped = true,
                '"' if !escaped => {
                    quote = !quote;
                    escaped = false;
                }
                '/' if !quote => {
                    regex = true;
                    escaped = false;
                }
                '#' if !quote => {
                    cut = offset;
                    break;
                }
                '[' if !quote => depth += 1,
                ']' if !quote => {
                    if depth == 0 {
                        return Err(invalid(format!(
                            "unexpected closing bracket at line {}",
                            current + 1
                        )));
                    }
                    depth -= 1;
                    if depth == 0 {
                        close_at = Some(offset);
                        cut = offset + character.len_utf8();
                        break;
                    }
                }
                _ => escaped = false,
            }
        }
        combined.push_str(&segment[..cut]);
        if let Some(close_offset) = close_at {
            let tail = &segment[close_offset + 1..];
            let tail_trimmed = tail.trim_start();
            if !tail_trimmed.is_empty() && !tail_trimmed.starts_with('#') {
                return Err(invalid(format!(
                    "unexpected text after array at line {}",
                    current + 1
                )));
            }
            return Ok((combined, current));
        }
        let next = current + 1;
        if next >= lines.len() {
            return Err(invalid("unterminated array value"));
        }
        if !lines::is_ignorable(&lines[next]) {
            let next_indent = lines::indent_of(&lines[next]);
            let next_trimmed = lines[next].trim_start();
            if next_indent <= block_indent {
                return Err(invalid(format!(
                    "unterminated array at line {}",
                    current + 1
                )));
            }
            if next_indent <= key_indent && !next_trimmed.starts_with(']') {
                return Err(invalid(format!(
                    "bad array indentation at line {}",
                    next + 1
                )));
            }
        }
        combined.push('\n');
        current = next;
        start_col = 0;
    }
}

fn parse_quoted(text: &str, context: &str) -> Result<String, Error> {
    if text.len() < 2 || !text.starts_with('"') || !text.ends_with('"') {
        return Err(invalid(format!("{context}: expected a quoted string")));
    }
    let inner = &text[1..text.len() - 1];
    let decoded =
        lines::decode_escapes(inner).map_err(|error| invalid(format!("{context}: {error}")))?;
    lines::validate_quoted_text(&decoded, context)?;
    Ok(decoded)
}

fn parse_optional_string(raw: &str, context: &str) -> Result<Option<String>, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid(format!("{context}: missing value")));
    }
    if trimmed.eq_ignore_ascii_case("none") || trimmed.eq_ignore_ascii_case("null") {
        return Ok(None);
    }
    Ok(Some(parse_quoted(trimmed, context)?))
}

fn parse_bool(raw: &str, context: &str) -> Result<bool, Error> {
    match raw.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(invalid(format!(
            "{context}: expected true or false, got {other}"
        ))),
    }
}

fn parse_u64(raw: &str, context: &str) -> Result<u64, Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|character| character.is_ascii_digit()) {
        return Err(invalid(format!(
            "{context}: expected an unsigned integer, got {trimmed}"
        )));
    }
    trimmed
        .parse::<u64>()
        .map_err(|_| invalid(format!("{context}: integer out of range")))
}

fn find_quoted_end(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        match character {
            '\\' => escaped = !escaped,
            '"' if !escaped => return Some(index),
            _ => escaped = false,
        }
    }
    None
}

fn parse_patterns(text: &str, context: &str) -> Result<Vec<StasisPattern>, Error> {
    let trimmed = text.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err(invalid(format!("{context}: expected an array")));
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let mut out = Vec::new();
    let mut rest = inner;
    loop {
        rest = rest
            .trim_start_matches(|character: char| character.is_whitespace() || character == ',');
        if rest.is_empty() {
            break;
        }
        if let Some(after) = rest.strip_prefix("r\"") {
            let Some(end) = find_quoted_end(after) else {
                return Err(invalid(format!("{context}: unterminated regex")));
            };
            let pattern = &after[..end];
            validate_regex(pattern).map_err(|error| invalid(format!("{context}: {error}")))?;
            out.push(StasisPattern::Regex(pattern.to_owned()));
            rest = &after[end + 1..];
            continue;
        }
        if rest.starts_with('"') {
            let mut escaped = false;
            let mut end = None;
            for (index, character) in rest[1..].char_indices() {
                match character {
                    '\\' if escaped => escaped = false,
                    '\\' => escaped = true,
                    '"' if !escaped => {
                        end = Some(index + 1);
                        break;
                    }
                    _ => escaped = false,
                }
            }
            let Some(end) = end else {
                return Err(invalid(format!("{context}: unterminated string")));
            };
            out.push(StasisPattern::Literal(parse_quoted(
                &rest[..=end],
                context,
            )?));
            rest = &rest[end + 1..];
            continue;
        }
        if let Some(after) = rest.strip_prefix('/') {
            let Some(end) = after.find('/') else {
                return Err(invalid(format!("{context}: unterminated regex")));
            };
            let pattern = &after[..end];
            validate_regex(pattern).map_err(|error| invalid(format!("{context}: {error}")))?;
            out.push(StasisPattern::Regex(pattern.to_owned()));
            rest = &after[end + 1..];
            continue;
        }
        return Err(invalid(format!(
            "{context}: expected string or regex entry, got {}",
            rest.split_whitespace().next().unwrap_or(rest)
        )));
    }
    Ok(out)
}

fn parse_array(raw: &str, context: &str) -> Result<Vec<StasisPattern>, Error> {
    if !raw.trim_start().starts_with('[') {
        return Err(invalid(format!("{context}: expected an array")));
    }
    parse_patterns(raw, context)
}

#[derive(Default)]
struct SectionCollect {
    values: StasisDefaults,
    seen: BTreeSet<String>,
    actions_seen: BTreeSet<String>,
    chassis_seen: BTreeSet<String>,
    mode: Option<String>,
    managed: bool,
}

fn parse_section_key(
    key: &str,
    raw: &str,
    is_array: bool,
    profile: bool,
    collect: &mut SectionCollect,
    line_no: usize,
) -> Result<(), Error> {
    if !collect.seen.insert(key.to_owned()) {
        return Err(invalid(format!("duplicate {key} at line {}", line_no + 1)));
    }
    let context = key.to_owned();
    let out = &mut collect.values;
    match key {
        "mode" => {
            if !profile {
                return Err(invalid(format!(
                    "mode is only valid in profiles (line {})",
                    line_no + 1
                )));
            }
            if is_array {
                return Err(invalid("mode: expected a string"));
            }
            let mode = parse_optional_string(raw, "mode")?
                .ok_or_else(|| invalid("mode: expected overlay or fresh"))?;
            let lowered = mode.to_ascii_lowercase();
            if lowered != "overlay" && lowered != "fresh" {
                return Err(invalid(format!(
                    "mode: expected overlay or fresh, got {mode}"
                )));
            }
            collect.mode = Some(lowered);
            collect.managed = true;
        }
        "enable_loginctl_integration" => {
            out.enable_loginctl_integration = Some(parse_bool(raw, &context)?);
        }
        "enable_dbus_inhibit" => {
            out.enable_dbus_inhibit = Some(parse_bool(raw, &context)?);
        }
        "pre_suspend_command" => {
            out.pre_suspend_command = parse_optional_string(raw, &context)?;
        }
        "prepare_sleep_command" => {
            out.prepare_sleep_command = parse_optional_string(raw, &context)?;
        }
        "monitor_gamepad" => out.monitor_gamepad = Some(parse_bool(raw, &context)?),
        "monitor_games" => out.monitor_games = Some(parse_bool(raw, &context)?),
        "pause_on_lid_close" => out.pause_on_lid_close = Some(parse_bool(raw, &context)?),
        "monitor_media" => out.monitor_media = Some(parse_bool(raw, &context)?),
        "ignore_remote_media" => out.ignore_remote_media = Some(parse_bool(raw, &context)?),
        "debounce_seconds" => out.debounce_seconds = Some(parse_u64(raw, &context)?),
        "lid_close_action" => out.lid_close_action = parse_optional_string(raw, &context)?,
        "lid_open_action" => out.lid_open_action = parse_optional_string(raw, &context)?,
        "notify_on_unpause" => out.notify_on_unpause = Some(parse_bool(raw, &context)?),
        "notify_before_action" => out.notify_before_action = Some(parse_bool(raw, &context)?),
        "notification_icon" => out.notification_icon = parse_optional_string(raw, &context)?,
        "low_power_when_idle" => out.low_power_when_idle = Some(parse_bool(raw, &context)?),
        "low_power_when_idle_timeout" => {
            out.low_power_when_idle_timeout = Some(parse_u64(raw, &context)?);
        }
        "game_blacklist" => {
            if !is_array {
                return Err(invalid(format!("{context}: expected an array")));
            }
            out.game_blacklist = Some(parse_array(raw, &context)?);
        }
        "extra_games" => {
            if !is_array {
                return Err(invalid(format!("{context}: expected an array")));
            }
            out.extra_games = Some(parse_array(raw, &context)?);
        }
        "media_blacklist" => {
            if !is_array {
                return Err(invalid(format!("{context}: expected an array")));
            }
            out.media_blacklist = Some(parse_array(raw, &context)?);
        }
        "inhibit_apps" => {
            if !is_array {
                return Err(invalid(format!("{context}: expected an array")));
            }
            out.inhibit_apps = Some(parse_array(raw, &context)?);
        }
        "suspend_inhibit_apps" => {
            if !is_array {
                return Err(invalid(format!("{context}: expected an array")));
            }
            out.suspend_inhibit_apps = Some(parse_array(raw, &context)?);
        }
        "suspend_inhibit_media" => {
            if !is_array {
                return Err(invalid(format!("{context}: expected an array")));
            }
            out.suspend_inhibit_media = Some(parse_array(raw, &context)?);
        }
        other if is_action_field(other) => {
            return Err(invalid(format!(
                "{other} is only valid inside an action block (line {})",
                line_no + 1
            )));
        }
        other if !is_managed_key(other) => {
            collect.seen.remove(key);
            return Ok(());
        }
        _ => unreachable!("managed key handled above"),
    }
    collect.managed = true;
    Ok(())
}

fn parse_section(
    lines: &[String],
    span: &BlockSpan,
    profile: bool,
) -> Result<SectionCollect, Error> {
    let mut collect = SectionCollect::default();
    let mut content_indent = None;
    let mut index = span.header + 1;
    while index < span.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        parse_direct_indent(lines, span, &mut content_indent, index)?;
        let trimmed = line.trim();
        if trimmed == "end" {
            return Err(invalid(format!("misplaced end at line {}", index + 1)));
        }
        if let Some(name) = header_name(line) {
            let child = scan_span(lines, index)?;
            if name == "ac" || name == "battery" {
                if !collect.chassis_seen.insert(name.to_owned()) {
                    return Err(invalid(format!("duplicate {name} block")));
                }
                let actions = parse_chassis(lines, &child)?;
                if name == "ac" {
                    collect.values.ac = Some(actions);
                } else {
                    collect.values.battery = Some(actions);
                }
                collect.managed = true;
            } else if let Some(action) = parse_action_dispatch(lines, &child, name)? {
                if !collect.actions_seen.insert(name.to_owned()) {
                    return Err(invalid(format!("duplicate action block {name}")));
                }
                collect.values.actions.push(action);
                collect.managed = true;
            }
            index = child.next;
            continue;
        }
        if trimmed.ends_with(':') {
            return Err(invalid(format!(
                "invalid block header at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = lines::key_and_value_start(line) else {
            return Err(invalid(format!(
                "invalid declaration at line {}",
                index + 1
            )));
        };
        let raw_after = &line[value_start..];
        let (raw, is_array, end_line) = if raw_after.trim_start().starts_with('[') {
            let (text, end_line) = collect_array(lines, index, value_start, span.indent)?;
            (text, true, end_line)
        } else {
            (
                lines::value_text(line, value_start).to_owned(),
                false,
                index,
            )
        };
        parse_section_key(key, &raw, is_array, profile, &mut collect, index)?;
        index = end_line + 1;
    }
    Ok(collect)
}

fn parse_chassis(lines: &[String], span: &BlockSpan) -> Result<Vec<StasisAction>, Error> {
    let mut actions = Vec::new();
    let mut seen = BTreeSet::new();
    let mut content_indent = None;
    let mut index = span.header + 1;
    while index < span.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        parse_direct_indent(lines, span, &mut content_indent, index)?;
        let trimmed = line.trim();
        if trimmed == "end" {
            return Err(invalid(format!("misplaced end at line {}", index + 1)));
        }
        if let Some(name) = header_name(line) {
            let child = scan_span(lines, index)?;
            if name == "ac" || name == "battery" {
                return Err(invalid(format!(
                    "nested {name} block is not valid inside a chassis block"
                )));
            }
            if let Some(action) = parse_action_dispatch(lines, &child, name)? {
                if !seen.insert(name.to_owned()) {
                    return Err(invalid(format!("duplicate action block {name}")));
                }
                actions.push(action);
            }
            index = child.next;
            continue;
        }
        if trimmed.ends_with(':') {
            return Err(invalid(format!(
                "invalid block header at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = lines::key_and_value_start(line) else {
            return Err(invalid(format!(
                "invalid declaration at line {}",
                index + 1
            )));
        };
        if is_managed_key(key) || is_action_field(key) || key == "mode" {
            return Err(invalid(format!(
                "{key} is not valid inside a chassis block (line {})",
                index + 1
            )));
        }
        if line[value_start..].trim_start().starts_with('[') {
            let (_, end_line) = collect_array(lines, index, value_start, span.indent)?;
            index = end_line + 1;
        } else {
            index += 1;
        }
    }
    Ok(actions)
}

fn has_action_fields(lines: &[String], span: &BlockSpan) -> bool {
    for line in &lines[span.header + 1..span.body_end] {
        if lines::is_ignorable(line) {
            continue;
        }
        if let Some((key, _)) = lines::key_and_value_start(line)
            && is_action_field(key)
        {
            return true;
        }
    }
    false
}

fn parse_action_dispatch(
    lines: &[String],
    span: &BlockSpan,
    name: &str,
) -> Result<Option<StasisAction>, Error> {
    let known = ACTION_NAMES.contains(&name);
    if !known && !has_action_fields(lines, span) {
        return Ok(None);
    }
    if header_name(&lines[span.header]).is_none() || !valid_action_name(name) {
        return Err(invalid(format!("invalid action block name {name}")));
    }
    let mut action = StasisAction {
        name: name.to_owned(),
        ..StasisAction::default()
    };
    let mut seen = BTreeSet::new();
    let mut content_indent = None;
    let mut index = span.header + 1;
    while index < span.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        parse_direct_indent(lines, span, &mut content_indent, index)?;
        if line.trim() == "end" {
            return Err(invalid(format!("misplaced end at line {}", index + 1)));
        }
        if header_name(line).is_some() {
            return Err(invalid(format!(
                "unexpected nested block inside action {name} at line {}",
                index + 1
            )));
        }
        let Some((key, value_start)) = lines::key_and_value_start(line) else {
            return Err(invalid(format!(
                "invalid declaration at line {}",
                index + 1
            )));
        };
        let raw_after = &line[value_start..];
        if raw_after.trim_start().starts_with('[') {
            return Err(invalid(format!(
                "{key} inside action {name} cannot be an array"
            )));
        }
        let raw = lines::value_text(line, value_start).to_owned();
        let context = format!("{name}.{key}");
        let is_field = is_action_field(key);
        if is_field && !seen.insert(key.to_owned()) {
            return Err(invalid(format!("duplicate {context}")));
        }
        match key {
            "timeout" => action.timeout = Some(parse_u64(&raw, &context)?),
            "command" => action.command = parse_optional_string(&raw, &context)?,
            "resume_command" => action.resume_command = parse_optional_string(&raw, &context)?,
            "notification" => action.notification = parse_optional_string(&raw, &context)?,
            "notification_icon" => {
                action.notification_icon = parse_optional_string(&raw, &context)?;
            }
            "notify_seconds_before" => {
                action.notify_seconds_before = Some(parse_u64(&raw, &context)?);
            }
            other if is_managed_key(other) || other == "mode" => {
                return Err(invalid(format!(
                    "{other} is not valid inside action block {name} (line {})",
                    index + 1
                )));
            }
            _ => {}
        }
        index += 1;
    }
    Ok(Some(action))
}

/// Parse the managed Stasis RUNE subset.
pub(crate) fn parse(source: &str) -> Result<StasisValues, Error> {
    let (lines, _) = lines::split(source);
    let mut values = StasisValues::default();
    let mut default_seen = false;
    let mut profile_names = BTreeSet::new();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        if lines::indent_of(line) != 0 {
            return Err(invalid(format!(
                "unexpected indentation at line {}",
                index + 1
            )));
        }
        let trimmed = line.trim();
        if trimmed.starts_with('@') {
            index += 1;
            continue;
        }
        if trimmed == "end" {
            return Err(invalid(format!("unexpected end at line {}", index + 1)));
        }
        if let Some(name) = header_name(line) {
            let span = scan_span(&lines, index)?;
            if name == "default" {
                if default_seen {
                    return Err(invalid("duplicate default block"));
                }
                let collect = parse_section(&lines, &span, false)?;
                values.default = collect.values;
                default_seen = true;
            } else {
                if !valid_profile_name(name) {
                    return Err(invalid(format!("invalid profile name {name}")));
                }
                if !profile_names.insert(name.to_owned()) {
                    return Err(invalid(format!("duplicate profile {name}")));
                }
                let collect = parse_section(&lines, &span, true)?;
                if collect.managed {
                    let profile = StasisProfile {
                        mode: collect.mode,
                        values: collect.values,
                    };
                    values.profiles.insert(name.to_owned(), profile);
                }
            }
            index = span.next;
            continue;
        }
        if trimmed.ends_with(':') {
            return Err(invalid(format!(
                "invalid block header at line {}",
                index + 1
            )));
        }
        let Some((key, _)) = lines::key_and_value_start(line) else {
            return Err(invalid(format!(
                "invalid top-level declaration at line {}",
                index + 1
            )));
        };
        if is_managed_key(key) || is_action_field(key) || key == "mode" {
            return Err(invalid(format!(
                "{key} is outside a default or profile block (line {})",
                index + 1
            )));
        }
        index += 1;
    }
    if !default_seen {
        return Err(invalid("missing default: section"));
    }
    Ok(values)
}

// ---------------------------------------------------------------------------
// Line-preserving apply
// ---------------------------------------------------------------------------

fn render_patterns(patterns: &[StasisPattern]) -> Result<String, Error> {
    if patterns.is_empty() {
        return Ok("[ ]".to_owned());
    }
    let mut out = String::from("[ ");
    for (index, pattern) in patterns.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        out.push_str(&pattern.render_rune()?);
    }
    out.push_str(" ]");
    Ok(out)
}

fn render_multiline_patterns(
    patterns: &[StasisPattern],
    key_indent: usize,
) -> Result<Vec<String>, Error> {
    let mut out = vec!["[".to_owned()];
    for pattern in patterns {
        out.push(format!(
            "{}{}",
            " ".repeat(key_indent + 2),
            pattern.render_rune()?
        ));
    }
    out.push(format!("{}]", " ".repeat(key_indent)));
    Ok(out)
}

fn direct_content_indent(lines: &[String], span: &BlockSpan) -> Option<usize> {
    lines[span.header + 1..span.body_end]
        .iter()
        .find(|line| !lines::is_ignorable(line))
        .map(|line| lines::indent_of(line))
}

fn span_children(
    lines: &[String],
    parent: &BlockSpan,
    mut visit: impl FnMut(usize, &str) -> Result<bool, Error>,
) -> Result<(), Error> {
    let Some(content_indent) = direct_content_indent(lines, parent) else {
        return Ok(());
    };
    let mut index = parent.header + 1;
    while index < parent.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        if lines::indent_of(line) != content_indent {
            index += 1;
            continue;
        }
        if let Some(name) = header_name(line) {
            let span = scan_span(lines, index)?;
            if visit(index, name)? {
                return Ok(());
            }
            index = span.next;
            continue;
        }
        let Some((key, value_start)) = lines::key_and_value_start(line) else {
            index += 1;
            continue;
        };
        if line[value_start..].trim_start().starts_with('[') {
            let (_, end_line) = collect_array(lines, index, value_start, parent.indent)?;
            if key == "__never__" {
                return Ok(());
            }
            index = end_line + 1;
        } else {
            index += 1;
        }
    }
    Ok(())
}

fn find_child_block(
    lines: &[String],
    parent: &BlockSpan,
    name: &str,
) -> Result<Option<BlockSpan>, Error> {
    let mut found = None;
    span_children(lines, parent, |index, child_name| {
        if child_name == name {
            found = Some(scan_span(lines, index)?);
            return Ok(true);
        }
        Ok(false)
    })?;
    Ok(found)
}

fn find_direct_key(
    lines: &[String],
    parent: &BlockSpan,
    key: &str,
) -> Result<Option<(usize, usize, usize)>, Error> {
    let Some(content_indent) = direct_content_indent(lines, parent) else {
        return Ok(None);
    };
    let mut index = parent.header + 1;
    while index < parent.body_end {
        let line = &lines[index];
        if lines::is_ignorable(line) {
            index += 1;
            continue;
        }
        if lines::indent_of(line) != content_indent {
            index += 1;
            continue;
        }
        if header_name(line).is_some() {
            let span = scan_span(lines, index)?;
            index = span.next;
            continue;
        }
        let Some((found, value_start)) = lines::key_and_value_start(line) else {
            index += 1;
            continue;
        };
        let is_array = line[value_start..].trim_start().starts_with('[');
        let end_line = if is_array {
            let (_, end_line) = collect_array(lines, index, value_start, parent.indent)?;
            end_line
        } else {
            index
        };
        if found == key {
            return Ok(Some((index, value_start, end_line)));
        }
        index = end_line + 1;
    }
    Ok(None)
}

fn insert_line_position(lines: &[String], span: &BlockSpan) -> usize {
    let mut position = span.end_marker.unwrap_or(span.body_end).min(lines.len());
    while position > span.header + 1 && lines[position - 1].trim().is_empty() {
        position -= 1;
    }
    position
}

fn remove_block(lines: &mut Vec<String>, span: &BlockSpan) {
    let end = if span.end_marker.is_some() {
        span.next
    } else {
        span.content_end.max(span.header + 1)
    };
    lines.drain(span.header..end.min(lines.len()));
}

fn set_scalar_in_block(
    lines: &mut Vec<String>,
    parent: &BlockSpan,
    key: &str,
    rendered: Option<&str>,
) -> Result<(), Error> {
    match (find_direct_key(lines, parent, key)?, rendered) {
        (Some((index, value_start, _)), Some(rendered)) => {
            let line = &lines[index];
            let prefix = &line[..value_start];
            let old = &line[value_start..];
            lines[index] = format!("{prefix}{}", lines::with_comment(rendered, old));
        }
        (Some((index, _, end_line)), None) => {
            lines.drain(index..=end_line);
        }
        (None, Some(rendered)) => {
            let indent = direct_content_indent(lines, parent).unwrap_or(parent.indent + 2);
            let position = insert_line_position(lines, parent);
            lines.insert(position, format!("{}{key} {rendered}", " ".repeat(indent)));
        }
        (None, None) => {}
    }
    Ok(())
}

fn set_list_in_block(
    lines: &mut Vec<String>,
    parent: &BlockSpan,
    key: &str,
    rendered: Option<&[StasisPattern]>,
) -> Result<(), Error> {
    let existing = find_direct_key(lines, parent, key)?;
    match (existing, rendered) {
        (Some((index, value_start, end_line)), Some(patterns)) => {
            let line = &lines[index];
            let key_indent = lines::indent_of(line);
            let prefix = &line[..value_start];
            let multiline = end_line > index;
            let tail_comment = {
                let last = &lines[end_line];
                let last_value_start = if end_line == index { value_start } else { 0 };
                let rest = &last[last_value_start..];
                let close = rest.rfind(']').map(|position| position + 1);
                close
                    .and_then(|position| lines::comment_start(&rest[position..]))
                    .map(|position| rest[position..].trim_end().to_owned())
            };
            if multiline {
                let mut replacement = Vec::new();
                let mut render = render_multiline_patterns(patterns, key_indent)?;
                render[0] = format!("{prefix}{}", render[0]);
                if let Some(comment) = tail_comment
                    && let Some(last) = render.last_mut()
                {
                    last.push(' ');
                    last.push_str(&comment);
                }
                replacement.extend(render);
                lines.splice(index..=end_line, replacement);
            } else {
                let old = &line[value_start..];
                let rendered = render_patterns(patterns)?;
                let mut value = format!("{prefix}{}", lines::with_comment(&rendered, old));
                if !value.contains('#')
                    && let Some(comment) = tail_comment
                {
                    value.push(' ');
                    value.push_str(&comment);
                }
                lines[index] = value;
            }
        }
        (Some((index, _, end_line)), None) => {
            lines.drain(index..=end_line);
        }
        (None, Some(patterns)) => {
            let indent = direct_content_indent(lines, parent).unwrap_or(parent.indent + 2);
            let position = insert_line_position(lines, parent);
            lines.insert(
                position,
                format!("{}{key} {}", " ".repeat(indent), render_patterns(patterns)?),
            );
        }
        (None, None) => {}
    }
    Ok(())
}

fn render_action_block(
    action: &StasisAction,
    indent: usize,
    step: usize,
) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let field_indent = " ".repeat(indent + step);
    out.push(format!("{}{}:", " ".repeat(indent), action.name));
    if let Some(timeout) = action.timeout {
        out.push(format!("{field_indent}timeout {timeout}"));
    }
    for (key, value) in [
        ("command", action.command.as_deref()),
        ("resume_command", action.resume_command.as_deref()),
        ("notification", action.notification.as_deref()),
        ("notification_icon", action.notification_icon.as_deref()),
    ] {
        if let Some(value) = value {
            out.push(format!(
                "{field_indent}{key} {}",
                lines::render_quoted(value)?
            ));
        }
    }
    if let Some(seconds) = action.notify_seconds_before {
        out.push(format!("{field_indent}notify_seconds_before {seconds}"));
    }
    out.push(format!("{}end", " ".repeat(indent)));
    Ok(out)
}

fn rendered_text_change(
    old: Option<&str>,
    new: Option<&str>,
) -> Result<Option<Option<String>>, Error> {
    if old == new {
        return Ok(None);
    }
    Ok(Some(new.map(lines::render_quoted).transpose()?))
}

fn action_field_values(
    key: &str,
    old: &StasisAction,
    new: &StasisAction,
) -> Result<Option<Option<String>>, Error> {
    match key {
        "timeout" => {
            Ok((old.timeout != new.timeout).then(|| new.timeout.map(|value| value.to_string())))
        }
        "command" => rendered_text_change(old.command.as_deref(), new.command.as_deref()),
        "resume_command" => {
            rendered_text_change(old.resume_command.as_deref(), new.resume_command.as_deref())
        }
        "notification" => {
            rendered_text_change(old.notification.as_deref(), new.notification.as_deref())
        }
        "notification_icon" => rendered_text_change(
            old.notification_icon.as_deref(),
            new.notification_icon.as_deref(),
        ),
        "notify_seconds_before" => Ok((old.notify_seconds_before != new.notify_seconds_before)
            .then(|| new.notify_seconds_before.map(|value| value.to_string()))),
        _ => Ok(None),
    }
}

fn update_action_block(
    lines: &mut Vec<String>,
    block: &BlockSpan,
    old: &StasisAction,
    new: &StasisAction,
) -> Result<(), Error> {
    for key in ACTION_FIELDS {
        let Some(rendered) = action_field_values(key, old, new)? else {
            continue;
        };
        let current = scan_span(lines, block.header)?;
        set_scalar_in_block(lines, &current, key, rendered.as_deref())?;
    }
    Ok(())
}

fn insert_action_block(
    lines: &mut Vec<String>,
    container: &BlockSpan,
    action: &StasisAction,
    step: usize,
) -> Result<(), Error> {
    let indent = direct_content_indent(lines, container).unwrap_or(container.indent + step);
    let rendered = render_action_block(action, indent, step)?;
    let position = insert_line_position(lines, container);
    lines.splice(position..position, rendered);
    Ok(())
}

fn ensure_chassis_container(
    lines: &mut Vec<String>,
    section: &BlockSpan,
    name: &str,
    step: usize,
) -> Result<BlockSpan, Error> {
    if let Some(child) = find_child_block(lines, section, name)? {
        return Ok(child);
    }
    let indent = direct_content_indent(lines, section).unwrap_or(section.indent + step);
    let position = insert_line_position(lines, section);
    let rendered = vec![
        format!("{}{name}:", " ".repeat(indent)),
        format!("{}end", " ".repeat(indent)),
    ];
    lines.splice(position..position, rendered);
    scan_span(lines, position)
}

fn update_action_list(
    lines: &mut Vec<String>,
    container_name: Option<&str>,
    old_actions: &[StasisAction],
    new_actions: &[StasisAction],
    section_name: &str,
    step: usize,
) -> Result<(), Error> {
    if old_actions == new_actions {
        return Ok(());
    }
    let old_names: BTreeSet<&str> = old_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    let new_names: BTreeSet<&str> = new_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect();
    for new in new_actions {
        if !valid_action_name(&new.name) {
            return Err(invalid(format!("invalid action block name {}", new.name)));
        }
    }
    let duplicate = new_actions
        .iter()
        .map(|action| action.name.as_str())
        .collect::<BTreeSet<_>>()
        .len()
        != new_actions.len();
    if duplicate {
        return Err(invalid("duplicate action block name"));
    }
    let remove_names: Vec<&str> = old_names
        .iter()
        .filter(|name| !new_names.contains(*name))
        .copied()
        .collect();
    for name in remove_names {
        let section =
            find_top_block(lines, section_name)?.ok_or_else(|| invalid("missing section"))?;
        let parent = if let Some(chassis) = container_name {
            match find_child_block(lines, &section, chassis)? {
                Some(span) => span,
                None => continue,
            }
        } else {
            section
        };
        if let Some(block) = find_child_block(lines, &parent, name)? {
            remove_block(lines, &block);
        }
    }
    for new in new_actions {
        if let Some(old) = old_actions.iter().find(|action| action.name == new.name) {
            if old == new {
                continue;
            }
            let section =
                find_top_block(lines, section_name)?.ok_or_else(|| invalid("missing section"))?;
            let parent = if let Some(chassis) = container_name {
                find_child_block(lines, &section, chassis)?
                    .ok_or_else(|| invalid(format!("missing {chassis} block")))?
            } else {
                section
            };
            let block = find_child_block(lines, &parent, &new.name)?
                .ok_or_else(|| invalid(format!("missing action block {}", new.name)))?;
            update_action_block(lines, &block, old, new)?;
        }
    }
    for new in new_actions {
        if old_actions.iter().any(|action| action.name == new.name) {
            continue;
        }
        let section =
            find_top_block(lines, section_name)?.ok_or_else(|| invalid("missing section"))?;
        let parent = if let Some(chassis) = container_name {
            ensure_chassis_container(lines, &section, chassis, step)?
        } else {
            section
        };
        insert_action_block(lines, &parent, new, step)?;
    }
    Ok(())
}

fn find_top_block(lines: &[String], name: &str) -> Result<Option<BlockSpan>, Error> {
    let header = format!("{name}:");
    for (index, line) in lines.iter().enumerate() {
        if lines::indent_of(line) == 0 && line.trim() == header {
            return Ok(Some(scan_span(lines, index)?));
        }
    }
    Ok(None)
}

fn update_section_values(
    lines: &mut Vec<String>,
    section_name: &str,
    old: &StasisDefaults,
    new: &StasisDefaults,
    step: usize,
) -> Result<(), Error> {
    let mut scalar_changes: Vec<(&'static str, Option<String>)> = Vec::new();
    let mut bool_change = |key: &'static str, old: Option<bool>, new: Option<bool>| {
        if old != new {
            scalar_changes.push((key, new.map(|value| value.to_string())));
        }
    };
    bool_change(
        "enable_loginctl_integration",
        old.enable_loginctl_integration,
        new.enable_loginctl_integration,
    );
    bool_change(
        "enable_dbus_inhibit",
        old.enable_dbus_inhibit,
        new.enable_dbus_inhibit,
    );
    bool_change("monitor_gamepad", old.monitor_gamepad, new.monitor_gamepad);
    bool_change("monitor_games", old.monitor_games, new.monitor_games);
    bool_change(
        "pause_on_lid_close",
        old.pause_on_lid_close,
        new.pause_on_lid_close,
    );
    bool_change("monitor_media", old.monitor_media, new.monitor_media);
    bool_change(
        "ignore_remote_media",
        old.ignore_remote_media,
        new.ignore_remote_media,
    );
    bool_change(
        "notify_on_unpause",
        old.notify_on_unpause,
        new.notify_on_unpause,
    );
    bool_change(
        "notify_before_action",
        old.notify_before_action,
        new.notify_before_action,
    );
    bool_change(
        "low_power_when_idle",
        old.low_power_when_idle,
        new.low_power_when_idle,
    );
    let mut int_change = |key: &'static str, old: Option<u64>, new: Option<u64>| {
        if old != new {
            scalar_changes.push((key, new.map(|value| value.to_string())));
        }
    };
    int_change(
        "debounce_seconds",
        old.debounce_seconds,
        new.debounce_seconds,
    );
    int_change(
        "low_power_when_idle_timeout",
        old.low_power_when_idle_timeout,
        new.low_power_when_idle_timeout,
    );
    let mut text_change =
        |key: &'static str, old: Option<&str>, new: Option<&str>| -> Result<(), Error> {
            if let Some(rendered) = rendered_text_change(old, new)? {
                scalar_changes.push((key, rendered));
            }
            Ok(())
        };
    text_change(
        "pre_suspend_command",
        old.pre_suspend_command.as_deref(),
        new.pre_suspend_command.as_deref(),
    )?;
    text_change(
        "prepare_sleep_command",
        old.prepare_sleep_command.as_deref(),
        new.prepare_sleep_command.as_deref(),
    )?;
    text_change(
        "lid_close_action",
        old.lid_close_action.as_deref(),
        new.lid_close_action.as_deref(),
    )?;
    text_change(
        "lid_open_action",
        old.lid_open_action.as_deref(),
        new.lid_open_action.as_deref(),
    )?;
    text_change(
        "notification_icon",
        old.notification_icon.as_deref(),
        new.notification_icon.as_deref(),
    )?;
    for (key, rendered) in scalar_changes {
        let section = find_top_block(lines, section_name)?
            .ok_or_else(|| invalid(format!("missing {section_name}: section")))?;
        set_scalar_in_block(lines, &section, key, rendered.as_deref())?;
    }
    type PatternChange<'a> = (
        &'a str,
        &'a Option<Vec<StasisPattern>>,
        &'a Option<Vec<StasisPattern>>,
    );
    let list_keys: [PatternChange<'_>; 6] = [
        ("game_blacklist", &old.game_blacklist, &new.game_blacklist),
        ("extra_games", &old.extra_games, &new.extra_games),
        (
            "media_blacklist",
            &old.media_blacklist,
            &new.media_blacklist,
        ),
        ("inhibit_apps", &old.inhibit_apps, &new.inhibit_apps),
        (
            "suspend_inhibit_apps",
            &old.suspend_inhibit_apps,
            &new.suspend_inhibit_apps,
        ),
        (
            "suspend_inhibit_media",
            &old.suspend_inhibit_media,
            &new.suspend_inhibit_media,
        ),
    ];
    for (key, old_list, new_list) in list_keys {
        if old_list == new_list {
            continue;
        }
        let section = find_top_block(lines, section_name)?
            .ok_or_else(|| invalid(format!("missing {section_name}: section")))?;
        set_list_in_block(lines, &section, key, new_list.as_deref())?;
    }
    update_action_list(lines, None, &old.actions, &new.actions, section_name, step)?;
    for (name, old_chassis, new_chassis) in [
        ("ac", &old.ac, &new.ac),
        ("battery", &old.battery, &new.battery),
    ] {
        match (old_chassis, new_chassis) {
            (None, None) => {}
            (Some(old_actions), Some(new_actions)) => {
                if old_actions == new_actions {
                    continue;
                }
                let section = find_top_block(lines, section_name)?
                    .ok_or_else(|| invalid(format!("missing {section_name}: section")))?;
                if find_child_block(lines, &section, name)?.is_none() && !new_actions.is_empty() {
                    ensure_chassis_container(lines, &section, name, step)?;
                }
                if find_child_block(lines, &section, name)?.is_some() {
                    update_action_list(
                        lines,
                        Some(name),
                        old_actions,
                        new_actions,
                        section_name,
                        step,
                    )?;
                }
            }
            (Some(_), None) => {
                let section = find_top_block(lines, section_name)?
                    .ok_or_else(|| invalid(format!("missing {section_name}: section")))?;
                if let Some(block) = find_child_block(lines, &section, name)? {
                    remove_block(lines, &block);
                }
            }
            (None, Some(new_actions)) => {
                let section = find_top_block(lines, section_name)?
                    .ok_or_else(|| invalid(format!("missing {section_name}: section")))?;
                ensure_chassis_container(lines, &section, name, step)?;
                for action in new_actions {
                    let section = find_top_block(lines, section_name)?
                        .ok_or_else(|| invalid(format!("missing {section_name}: section")))?;
                    let parent = find_child_block(lines, &section, name)?
                        .ok_or_else(|| invalid(format!("missing {name} block")))?;
                    insert_action_block(lines, &parent, action, step)?;
                }
            }
        }
    }
    Ok(())
}

fn render_section_body(
    values: &StasisDefaults,
    indent: usize,
    step: usize,
) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    let line = |key: &str, rendered: String| format!("{}{key} {rendered}", " ".repeat(indent));
    if let Some(value) = values.enable_loginctl_integration {
        out.push(line("enable_loginctl_integration", value.to_string()));
    }
    if let Some(value) = values.enable_dbus_inhibit {
        out.push(line("enable_dbus_inhibit", value.to_string()));
    }
    if let Some(value) = &values.pre_suspend_command {
        out.push(line("pre_suspend_command", lines::render_quoted(value)?));
    }
    if let Some(value) = &values.prepare_sleep_command {
        out.push(line("prepare_sleep_command", lines::render_quoted(value)?));
    }
    if let Some(value) = values.monitor_gamepad {
        out.push(line("monitor_gamepad", value.to_string()));
    }
    if let Some(value) = values.monitor_games {
        out.push(line("monitor_games", value.to_string()));
    }
    if let Some(value) = values.pause_on_lid_close {
        out.push(line("pause_on_lid_close", value.to_string()));
    }
    if let Some(value) = values.monitor_media {
        out.push(line("monitor_media", value.to_string()));
    }
    if let Some(value) = values.ignore_remote_media {
        out.push(line("ignore_remote_media", value.to_string()));
    }
    if let Some(value) = values.debounce_seconds {
        out.push(line("debounce_seconds", value.to_string()));
    }
    if let Some(value) = &values.lid_close_action {
        out.push(line("lid_close_action", lines::render_quoted(value)?));
    }
    if let Some(value) = &values.lid_open_action {
        out.push(line("lid_open_action", lines::render_quoted(value)?));
    }
    if let Some(value) = values.notify_on_unpause {
        out.push(line("notify_on_unpause", value.to_string()));
    }
    if let Some(value) = values.notify_before_action {
        out.push(line("notify_before_action", value.to_string()));
    }
    if let Some(value) = &values.notification_icon {
        out.push(line("notification_icon", lines::render_quoted(value)?));
    }
    if let Some(value) = values.low_power_when_idle {
        out.push(line("low_power_when_idle", value.to_string()));
    }
    if let Some(value) = values.low_power_when_idle_timeout {
        out.push(line("low_power_when_idle_timeout", value.to_string()));
    }
    for (key, list) in [
        ("game_blacklist", &values.game_blacklist),
        ("extra_games", &values.extra_games),
        ("media_blacklist", &values.media_blacklist),
        ("inhibit_apps", &values.inhibit_apps),
        ("suspend_inhibit_apps", &values.suspend_inhibit_apps),
        ("suspend_inhibit_media", &values.suspend_inhibit_media),
    ] {
        if let Some(list) = list {
            out.push(line(key, render_patterns(list)?));
        }
    }
    for action in &values.actions {
        out.extend(render_action_block(action, indent, step)?);
    }
    for (name, chassis) in [("ac", &values.ac), ("battery", &values.battery)] {
        if let Some(actions) = chassis {
            out.push(format!("{}{name}:", " ".repeat(indent)));
            for action in actions {
                let action_indent = indent + step;
                out.extend(render_action_block(action, action_indent, step)?);
            }
            out.push(format!("{}end", " ".repeat(indent)));
        }
    }
    Ok(out)
}

fn profile_block(name: &str, profile: &StasisProfile, step: usize) -> Result<Vec<String>, Error> {
    let mut out = vec![format!("{name}:")];
    if let Some(mode) = &profile.mode {
        out.push(format!(
            "{}mode {}",
            " ".repeat(step),
            lines::render_quoted(mode)?
        ));
    }
    out.extend(render_section_body(&profile.values, step, step)?);
    out.push("end".to_owned());
    Ok(out)
}

fn insert_top_block(lines: &mut Vec<String>, block: Vec<String>) {
    let mut position = lines.len();
    if position > 0 && !lines[position - 1].trim().is_empty() {
        lines.push(String::new());
    }
    position = lines.len();
    lines.splice(position..position, block);
}

fn action_has_fields(action: &StasisAction) -> bool {
    action.timeout.is_some()
        || action.command.is_some()
        || action.resume_command.is_some()
        || action.notification.is_some()
        || action.notification_icon.is_some()
        || action.notify_seconds_before.is_some()
}

fn validate_action_list(actions: &[StasisAction], container: &str) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for action in actions {
        if !valid_action_name(&action.name) {
            return Err(invalid(format!(
                "{container}: invalid action block name {}",
                action.name
            )));
        }
        if !seen.insert(action.name.as_str()) {
            return Err(invalid(format!(
                "{container}: duplicate action block name {}",
                action.name
            )));
        }
        if !ACTION_NAMES.contains(&action.name.as_str()) && !action_has_fields(action) {
            return Err(invalid(format!(
                "{container}: custom action block {} needs at least one field",
                action.name
            )));
        }
        for (field, value) in [
            ("command", action.command.as_deref()),
            ("resume_command", action.resume_command.as_deref()),
            ("notification", action.notification.as_deref()),
            ("notification_icon", action.notification_icon.as_deref()),
        ] {
            if let Some(value) = value {
                lines::render_quoted(value).map_err(|error| {
                    invalid(format!("{container}.{}.{field}: {error}", action.name))
                })?;
            }
        }
    }
    Ok(())
}

fn defaults_have_managed_values(values: &StasisDefaults) -> bool {
    values.enable_loginctl_integration.is_some()
        || values.enable_dbus_inhibit.is_some()
        || values.pre_suspend_command.is_some()
        || values.prepare_sleep_command.is_some()
        || values.monitor_gamepad.is_some()
        || values.monitor_games.is_some()
        || values.pause_on_lid_close.is_some()
        || values.monitor_media.is_some()
        || values.ignore_remote_media.is_some()
        || values.debounce_seconds.is_some()
        || values.lid_close_action.is_some()
        || values.lid_open_action.is_some()
        || values.notify_on_unpause.is_some()
        || values.notify_before_action.is_some()
        || values.notification_icon.is_some()
        || values.low_power_when_idle.is_some()
        || values.low_power_when_idle_timeout.is_some()
        || values.game_blacklist.is_some()
        || values.extra_games.is_some()
        || values.media_blacklist.is_some()
        || values.inhibit_apps.is_some()
        || values.suspend_inhibit_apps.is_some()
        || values.suspend_inhibit_media.is_some()
        || !values.actions.is_empty()
        || values.ac.is_some()
        || values.battery.is_some()
}

fn validate_defaults_values(values: &StasisDefaults, container: &str) -> Result<(), Error> {
    for (field, value) in [
        ("pre_suspend_command", values.pre_suspend_command.as_deref()),
        (
            "prepare_sleep_command",
            values.prepare_sleep_command.as_deref(),
        ),
        ("lid_close_action", values.lid_close_action.as_deref()),
        ("lid_open_action", values.lid_open_action.as_deref()),
        ("notification_icon", values.notification_icon.as_deref()),
    ] {
        if let Some(value) = value {
            lines::render_quoted(value)
                .map_err(|error| invalid(format!("{container}.{field}: {error}")))?;
        }
    }
    for (field, list) in [
        ("game_blacklist", &values.game_blacklist),
        ("extra_games", &values.extra_games),
        ("media_blacklist", &values.media_blacklist),
        ("inhibit_apps", &values.inhibit_apps),
        ("suspend_inhibit_apps", &values.suspend_inhibit_apps),
        ("suspend_inhibit_media", &values.suspend_inhibit_media),
    ] {
        if let Some(list) = list {
            for pattern in list {
                pattern
                    .render_rune()
                    .map_err(|error| invalid(format!("{container}.{field}: {error}")))?;
            }
        }
    }
    validate_action_list(&values.actions, &format!("{container}.actions"))?;
    for (name, list) in [("ac", &values.ac), ("battery", &values.battery)] {
        if let Some(actions) = list {
            validate_action_list(actions, &format!("{container}.{name}"))?;
        }
    }
    Ok(())
}

fn validate_values(values: &StasisValues) -> Result<(), Error> {
    validate_defaults_values(&values.default, "default")?;
    for (name, profile) in &values.profiles {
        if !valid_profile_name(name) {
            return Err(invalid(format!("invalid profile name {name}")));
        }
        if let Some(mode) = &profile.mode
            && !matches!(mode.as_str(), "overlay" | "fresh")
        {
            return Err(invalid(format!("invalid profile mode {mode}")));
        }
        if profile.mode.is_none() && !defaults_have_managed_values(&profile.values) {
            return Err(invalid(format!("profile {name} has no managed settings")));
        }
        validate_defaults_values(&profile.values, name)?;
    }
    Ok(())
}

pub(crate) fn apply_values(
    source: &str,
    old: &StasisValues,
    new: &StasisValues,
) -> Result<String, Error> {
    validate_values(new)?;
    if old == new {
        return Ok(source.to_owned());
    }
    let (mut lines, trailing, newline) = lines::split_for_edit(source)?;
    let step = detect_indent_step(&lines).unwrap_or(2);
    update_section_values(&mut lines, "default", &old.default, &new.default, step)?;

    let old_names: BTreeSet<&String> = old.profiles.keys().collect();
    let new_names: BTreeSet<&String> = new.profiles.keys().collect();
    let removed: Vec<String> = old_names
        .difference(&new_names)
        .map(|name| (*name).clone())
        .collect();
    let added: Vec<String> = new_names
        .difference(&old_names)
        .map(|name| (*name).clone())
        .collect();
    let mut renamed_removed = vec![false; removed.len()];
    let mut renames: BTreeMap<String, String> = BTreeMap::new();
    for new_name in &added {
        let new_profile = &new.profiles[new_name];
        let matched = removed
            .iter()
            .enumerate()
            .find_map(|(removed_index, old_name)| {
                (!renamed_removed[removed_index] && &old.profiles[old_name] == new_profile)
                    .then_some(removed_index)
            });
        if let Some(removed_index) = matched {
            renamed_removed[removed_index] = true;
            renames.insert(removed[removed_index].clone(), new_name.clone());
        }
    }
    let mut previous: BTreeMap<&str, &StasisProfile> = BTreeMap::new();
    for (name, profile) in &old.profiles {
        if new.profiles.contains_key(name) {
            previous.insert(name.as_str(), profile);
        }
    }
    for (old_name, new_name) in &renames {
        if let Some(profile) = old.profiles.get(old_name) {
            previous.insert(new_name.as_str(), profile);
        }
    }

    for name in new.profiles.keys() {
        if old.profiles.contains_key(name) {
            if find_top_block(&lines, name)?.is_none() {
                return Err(invalid(format!("missing profile block {name}")));
            }
        } else if find_top_block(&lines, name)?.is_some() {
            return Err(invalid(format!(
                "cannot create profile {name}: top-level block {name} already exists"
            )));
        }
    }

    for (old_name, new_name) in &renames {
        let span = find_top_block(&lines, old_name)?
            .ok_or_else(|| invalid(format!("missing profile block {old_name}")))?;
        lines[span.header] = format!("{new_name}:");
    }
    for (index, old_name) in removed.iter().enumerate() {
        if renamed_removed[index] {
            continue;
        }
        let span = find_top_block(&lines, old_name)?
            .ok_or_else(|| invalid(format!("missing profile block {old_name}")))?;
        remove_block(&mut lines, &span);
    }
    for (name, new_profile) in &new.profiles {
        if let Some(old_profile) = previous.get(name.as_str()) {
            if *old_profile == new_profile {
                continue;
            }
            let Some(section) = find_top_block(&lines, name)? else {
                return Err(invalid(format!("missing profile block {name}")));
            };
            if old_profile.mode != new_profile.mode {
                let rendered = new_profile
                    .mode
                    .as_deref()
                    .map(lines::render_quoted)
                    .transpose()?;
                set_scalar_in_block(&mut lines, &section, "mode", rendered.as_deref())?;
            }
            update_section_values(
                &mut lines,
                name,
                &old_profile.values,
                &new_profile.values,
                step,
            )?;
        } else {
            let block = profile_block(name, new_profile, step)?;
            insert_top_block(&mut lines, block);
        }
    }
    let rendered = lines::join(&lines, trailing, newline);
    let reparsed = parse(&rendered)?;
    if &reparsed != new {
        return Err(invalid(
            "rendered Stasis configuration did not round-trip managed values",
        ));
    }
    Ok(rendered)
}

fn detect_indent_step(lines: &[String]) -> Option<usize> {
    for (index, line) in lines.iter().enumerate() {
        if lines::is_ignorable(line) {
            continue;
        }
        let own = lines::indent_of(line);
        if header_name(line).is_some() {
            for child in lines.iter().skip(index + 1) {
                if lines::is_ignorable(child) {
                    continue;
                }
                let child_indent = lines::indent_of(child);
                if child_indent > own {
                    return Some(child_indent - own);
                }
                break;
            }
        }
    }
    None
}
