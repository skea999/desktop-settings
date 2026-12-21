// SPDX-License-Identifier: GPL-3.0-or-later
// Validation flow adapted from Veila 0.6.0 `config/mod.rs`,
// `config/validation/mod.rs`, and `config/include.rs`
// (commit bce390b5073dd5891b884ae4b7d69cc48523af71).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use toml::Value;

use crate::report::{ValidationIssue, ValidationReport, push_capped};
use crate::{MAX_INCLUDE_FILES, MAX_TOTAL_INCLUDE_BYTES, read_bounded_file_nofollow, schema};

const MIN_IDLE_LOCK_AFTER_SECONDS: i64 = 5;
const MAX_IDLE_LOCK_AFTER_SECONDS: i64 = 86_400;

const BUNDLED_THEMES: &[&str] = &[
    "boracay",
    "catppuccin",
    "default",
    "diagonal",
    "dusk",
    "kitty",
    "neon",
    "normandy",
    "samurai",
    "santorini",
    "seceda",
    "skyline",
    "window",
];

enum ThemeSource {
    File(PathBuf),
    BundledMissing,
}

pub(crate) fn validate_content(content: &str, config_dir: Option<&Path>) -> ValidationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let table = match parse_toml(content) {
        Ok(value) => value,
        Err(message) => return ValidationReport::invalid(message),
    };
    let user = Value::Table(table.clone());

    schema::check_unknown_keys(&None, &user, &mut warnings);

    let theme = match extract_theme(&table, &mut errors) {
        Ok(theme) => theme,
        Err(()) => {
            return ValidationReport::from_issues(errors, warnings);
        }
    };
    let include_paths = match extract_includes(&table, &mut errors) {
        Ok(paths) => paths,
        Err(()) => return ValidationReport::from_issues(errors, warnings),
    };

    let mut merged = toml::Table::new();
    let mut layer_contents: Vec<(String, Value)> = Vec::new();
    let needs_layers = theme.is_some() || !include_paths.is_empty();
    let root = if needs_layers {
        match config_root(config_dir) {
            Ok(root) => Some(root),
            Err(message) => {
                push_capped(&mut errors, ValidationIssue::new(message));
                return ValidationReport::from_issues(errors, warnings);
            }
        }
    } else {
        None
    };

    let mut seen_paths = BTreeSet::new();
    let mut total_bytes = 0_u64;

    if let Some(root) = root.as_deref() {
        if let Some(name) = theme {
            match resolve_theme(&name, config_dir, root) {
                Ok(ThemeSource::BundledMissing) => {}
                Ok(ThemeSource::File(path)) => push_layer(
                    path,
                    &mut seen_paths,
                    &mut errors,
                    &mut warnings,
                    &mut total_bytes,
                    &mut layer_contents,
                ),
                Err(message) => push_capped(&mut errors, ValidationIssue::new(message)),
            }
        }

        for (label, raw) in &include_paths {
            match resolve_include(raw, root) {
                Ok(Some(path)) => push_layer(
                    path,
                    &mut seen_paths,
                    &mut errors,
                    &mut warnings,
                    &mut total_bytes,
                    &mut layer_contents,
                ),
                Ok(None) => {}
                Err(message) => {
                    push_capped(&mut errors, ValidationIssue::at(label.clone(), message))
                }
            }
        }
    }

    // Merge theme, includes, then the user document, matching upstream
    // precedence. Metadata keys are stripped before typed validation.
    for (_, value) in &layer_contents {
        if let Value::Table(mut table) = value.clone() {
            remove_metadata(&mut table);
            merge_tables(&mut merged, table);
        }
    }
    let mut user_table = table;
    remove_metadata(&mut user_table);
    merge_tables(&mut merged, user_table);

    let merged_value = Value::Table(merged);
    schema::validate_typed(&merged_value, &mut errors);
    check_idle_range(&merged_value, &mut errors);

    ValidationReport::from_issues(errors, warnings)
}

fn push_layer(
    path: PathBuf,
    seen_paths: &mut BTreeSet<PathBuf>,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
    total_bytes: &mut u64,
    layer_contents: &mut Vec<(String, Value)>,
) {
    if seen_paths.insert(path.clone())
        && let Some(value) = load_layer(&path, errors, warnings, total_bytes)
    {
        layer_contents.push((path.display().to_string(), value));
    }
}

fn parse_toml(content: &str) -> Result<toml::Table, String> {
    toml::from_str::<toml::Table>(content)
        .map_err(|error| format!("invalid Veila TOML: {}", error.message()))
}

fn config_root(config_dir: Option<&Path>) -> Result<PathBuf, String> {
    let dir = config_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::canonicalize(&dir)
        .map_err(|error| format!("cannot resolve configuration directory: {error}"))
}

fn load_layer(
    path: &Path,
    errors: &mut Vec<ValidationIssue>,
    warnings: &mut Vec<ValidationIssue>,
    total_bytes: &mut u64,
) -> Option<Value> {
    let bytes = match read_bounded_file_nofollow(path) {
        Ok(bytes) => bytes,
        Err(message) => {
            push_capped(errors, ValidationIssue::new(message));
            return None;
        }
    };
    let next_total = total_bytes.saturating_add(bytes.len() as u64);
    if next_total > MAX_TOTAL_INCLUDE_BYTES {
        push_capped(
            errors,
            ValidationIssue::new(format!(
                "included configuration exceeds {MAX_TOTAL_INCLUDE_BYTES} bytes total"
            )),
        );
        return None;
    }
    *total_bytes = next_total;
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => {
            push_capped(
                errors,
                ValidationIssue::new(format!("{} is not valid UTF-8", path.display())),
            );
            return None;
        }
    };
    let table = match parse_toml(&text) {
        Ok(table) => table,
        Err(_) => {
            push_capped(
                errors,
                ValidationIssue::new(format!("{}: invalid TOML syntax", path.display())),
            );
            return None;
        }
    };
    let value = Value::Table(table);
    schema::check_unknown_keys(&Some(path.display().to_string()), &value, warnings);
    Some(value)
}

fn extract_theme(
    table: &toml::Table,
    errors: &mut Vec<ValidationIssue>,
) -> Result<Option<String>, ()> {
    let Some(value) = table.get("theme") else {
        return Ok(None);
    };
    let Some(text) = value.as_str() else {
        push_capped(
            errors,
            ValidationIssue::at(
                "theme",
                "`theme` must be a string containing only letters, digits, '-' or '_'",
            ),
        );
        return Err(());
    };
    let name = text.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if !valid_theme_name(name) {
        push_capped(
            errors,
            ValidationIssue::at("theme", format!("invalid theme name `{name}`")),
        );
        return Err(());
    }
    Ok(Some(name.to_owned()))
}

fn valid_theme_name(name: &str) -> bool {
    name.chars()
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

fn extract_includes(
    table: &toml::Table,
    errors: &mut Vec<ValidationIssue>,
) -> Result<Vec<(String, String)>, ()> {
    let Some(value) = table.get("include") else {
        return Ok(Vec::new());
    };
    match value {
        Value::String(path) => Ok(vec![("include".to_owned(), path.clone())]),
        Value::Array(items) => {
            if items.len() > MAX_INCLUDE_FILES {
                push_capped(
                    errors,
                    ValidationIssue::at(
                        "include",
                        format!(
                            "too many include entries ({}, maximum {MAX_INCLUDE_FILES})",
                            items.len()
                        ),
                    ),
                );
                return Err(());
            }
            let mut paths = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                let label = format!("include[{index}]");
                let Some(path) = item.as_str() else {
                    push_capped(
                        errors,
                        ValidationIssue::at(label, "include entries must be strings"),
                    );
                    return Err(());
                };
                paths.push((label, path.to_owned()));
            }
            Ok(paths)
        }
        _ => {
            push_capped(
                errors,
                ValidationIssue::at("include", "include must be a string or array of strings"),
            );
            Err(())
        }
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    let mut absolute = false;
    for component in path.components() {
        match component {
            Component::RootDir => absolute = true,
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(part) => parts.push(part.to_os_string()),
            Component::Prefix(_) => {}
        }
    }
    let mut out = PathBuf::new();
    if absolute {
        out.push(Path::new("/"));
    }
    for part in parts {
        out.push(part);
    }
    out
}

fn resolve_confined(candidate: &Path, root: &Path, kind: &str) -> Result<Option<PathBuf>, String> {
    match fs::canonicalize(candidate) {
        Ok(canonical) => {
            if canonical.starts_with(root) {
                Ok(Some(canonical))
            } else {
                Err(format!("{kind} path escapes configuration root"))
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut existing = candidate;
            let canonical_existing = loop {
                match fs::canonicalize(existing) {
                    Ok(canonical) => break canonical,
                    Err(parent_error) if parent_error.kind() == io::ErrorKind::NotFound => {
                        match existing.parent() {
                            Some(parent) if parent != existing => existing = parent,
                            _ => {
                                let normalized = normalize_lexical(candidate);
                                return if normalized.starts_with(root) {
                                    Ok(None)
                                } else {
                                    Err(format!("{kind} path escapes configuration root"))
                                };
                            }
                        }
                    }
                    Err(parent_error) => {
                        return Err(format!("cannot resolve {kind}: {parent_error}"));
                    }
                }
            };
            if !canonical_existing.starts_with(root) {
                return Err(format!("{kind} path escapes configuration root"));
            }
            let missing_suffix = candidate.strip_prefix(existing).unwrap_or(candidate);
            let resolved_missing = normalize_lexical(&canonical_existing.join(missing_suffix));
            if resolved_missing.starts_with(root) {
                Ok(None)
            } else {
                Err(format!("{kind} path escapes configuration root"))
            }
        }
        Err(error) => Err(format!("cannot resolve {kind}: {error}")),
    }
}

fn resolve_include(raw: &str, root: &Path) -> Result<Option<PathBuf>, String> {
    let expanded = expand_home(Path::new(raw));
    let candidate = if expanded.is_absolute() {
        expanded
    } else {
        root.join(expanded)
    };
    resolve_confined(&candidate, root, "include")
}

fn expand_home(path: &Path) -> PathBuf {
    let Ok(rest) = path.strip_prefix("~") else {
        return path.to_path_buf();
    };
    let Some(home) = std::env::var_os("HOME") else {
        return path.to_path_buf();
    };
    if rest.as_os_str().is_empty() {
        PathBuf::from(home)
    } else {
        PathBuf::from(home).join(rest)
    }
}

fn resolve_theme(
    name: &str,
    config_dir: Option<&Path>,
    root: &Path,
) -> Result<ThemeSource, String> {
    let file_name = format!("{name}.toml");
    if config_dir.is_some() {
        let candidate = root.join("themes").join(&file_name);
        if let Some(path) = resolve_confined(&candidate, root, "theme")? {
            return Ok(ThemeSource::File(path));
        }
    }
    let asset_root = first_existing_asset_root();
    if let Some(asset_root) = &asset_root {
        let candidate = asset_root.join("themes").join(&file_name);
        if let Some(path) = resolve_confined(&candidate, asset_root, "theme")? {
            return Ok(ThemeSource::File(path));
        }
    }
    if asset_root.is_none() && BUNDLED_THEMES.contains(&name) {
        return Ok(ThemeSource::BundledMissing);
    }
    Err(format!("theme not found: {name}"))
}

fn first_existing_asset_root() -> Option<PathBuf> {
    asset_roots()
        .into_iter()
        .find(|dir| dir.exists())
        .and_then(|dir| fs::canonicalize(dir).ok())
}

fn asset_roots() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(root) = std::env::var_os("VEILA_ASSET_DIR")
        && !root.is_empty()
    {
        dirs.push(PathBuf::from(root));
    }
    dirs.push(PathBuf::from("/usr/local/share/veila"));
    dirs.push(PathBuf::from("/usr/share/veila"));
    dirs
}

fn remove_metadata(table: &mut toml::Table) {
    table.remove("theme");
    table.remove("include");
}

fn merge_tables(base: &mut toml::Table, overrides: toml::Table) {
    for (key, value) in overrides {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(base_table)), Value::Table(override_table)) => {
                merge_tables(base_table, override_table);
            }
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

fn check_idle_range(value: &Value, errors: &mut Vec<ValidationIssue>) {
    let Some(seconds) = value
        .get("idle")
        .and_then(Value::as_table)
        .and_then(|table| table.get("lock_after_seconds"))
        .and_then(Value::as_integer)
    else {
        return;
    };
    if (MIN_IDLE_LOCK_AFTER_SECONDS..=MAX_IDLE_LOCK_AFTER_SECONDS).contains(&seconds) {
        return;
    }
    push_capped(
        errors,
        ValidationIssue::at(
            "idle.lock_after_seconds",
            format!(
                "`lock_after_seconds` is outside {MIN_IDLE_LOCK_AFTER_SECONDS}..={MAX_IDLE_LOCK_AFTER_SECONDS}; the idle watcher clamps it to the nearest limit"
            ),
        ),
    );
}
