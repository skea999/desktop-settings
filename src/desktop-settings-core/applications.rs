//! Installed desktop entries for default-application choices.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One visible application from the XDG data directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    /// Desktop file ID, for example `firefox.desktop`.
    pub id: String,
    /// Display name from `[Desktop Entry]`.
    pub name: String,
    /// Declared MIME types.
    pub mime_types: Vec<String>,
}

impl DesktopApp {
    /// File name shown in the UI and written to mimeapps files.
    #[must_use]
    pub fn file_name(&self) -> &str {
        &self.id
    }
}

/// Discover applications from `XDG_DATA_HOME` and `XDG_DATA_DIRS`.
#[must_use]
pub fn discover() -> Vec<DesktopApp> {
    let data_home = data_home();
    let data_dirs = env_dirs("XDG_DATA_DIRS", &["/usr/local/share", "/usr/share"]);
    discover_in(data_home.as_deref(), &data_dirs)
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|home| home.join(".local/share")))
}

fn config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home().map(|home| home.join(".config")))
}

fn env_dirs(variable: &str, defaults: &[&str]) -> Vec<PathBuf> {
    std::env::var_os(variable)
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_else(|| defaults.iter().map(PathBuf::from).collect())
}

/// Discover applications from explicit roots; the first root wins on duplicate IDs.
#[must_use]
pub fn discover_in(data_home: Option<&Path>, data_dirs: &[PathBuf]) -> Vec<DesktopApp> {
    let mut roots = Vec::new();
    if let Some(home) = data_home {
        roots.push(home.join("applications"));
    }
    for directory in data_dirs {
        roots.push(directory.join("applications"));
    }
    let mut found: BTreeMap<String, DesktopApp> = BTreeMap::new();
    for root in roots {
        scan_root(&root, &root, &mut found);
    }
    found.into_values().collect()
}

fn scan_root(root: &Path, directory: &Path, found: &mut BTreeMap<String, DesktopApp>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_root(root, &path, found);
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let id = relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "-");
        if found.contains_key(&id) {
            continue;
        }
        if let Some(app) = parse_entry(&path, id) {
            found.insert(app.id.clone(), app);
        }
    }
}

fn parse_entry(path: &Path, id: String) -> Option<DesktopApp> {
    let source = std::fs::read_to_string(path).ok()?;
    let mut name = None;
    let mut localized = None;
    let mut mime_types = Vec::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut application = true;
    let mut in_entry = false;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_entry = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" => name = Some(value.to_owned()),
            key if key.starts_with("Name[") => localized = Some(value.to_owned()),
            "MimeType" => {
                mime_types = value
                    .split(';')
                    .map(str::trim)
                    .filter(|mime| !mime.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            "NoDisplay" => no_display = value == "true",
            "Hidden" => hidden = value == "true",
            "Type" => application = value == "Application",
            _ => {}
        }
    }
    if no_display || hidden || !application {
        return None;
    }
    let name = name.or(localized)?;
    Some(DesktopApp {
        id,
        name,
        mime_types,
    })
}

/// Effective default associations from user, config-dir, legacy, and system
/// mimeapps files. `write_path` always has the highest priority.
#[must_use]
pub fn effective_defaults(write_path: &Path) -> desktop_settings_model::mimeapps::MimeappsValues {
    let mut sources = vec![write_path.to_path_buf()];
    sources.extend(other_mimeapps_sources(write_path));
    merge_sources(&sources)
}

/// Merge mimeapps files in priority order: the first file defining a key wins.
#[must_use]
pub fn merge_sources(sources: &[PathBuf]) -> desktop_settings_model::mimeapps::MimeappsValues {
    let mut values = desktop_settings_model::mimeapps::MimeappsValues::default();
    for source in sources {
        let Ok(text) = std::fs::read_to_string(source) else {
            continue;
        };
        let Ok(config) = desktop_settings_model::mimeapps::MimeappsConfig::parse(text) else {
            continue;
        };
        for (key, desktop) in &config.values().defaults {
            values
                .defaults
                .entry(key.clone())
                .or_insert_with(|| desktop.clone());
        }
    }
    values
}

fn other_mimeapps_sources(write_path: &Path) -> Vec<PathBuf> {
    let config_home = config_home();
    let data_home = data_home();
    let config_dirs = env_dirs("XDG_CONFIG_DIRS", &["/etc/xdg"]);
    let data_dirs = env_dirs("XDG_DATA_DIRS", &["/usr/local/share", "/usr/share"]);
    let mut sources = Vec::new();
    if let Some(config_home) = config_home {
        let path = config_home.join("mimeapps.list");
        if path != write_path {
            sources.push(path);
        }
    }
    sources.extend(config_dirs.into_iter().map(|dir| dir.join("mimeapps.list")));
    if let Some(data_home) = data_home {
        sources.push(data_home.join("applications/mimeapps.list"));
    }
    sources.extend(
        data_dirs
            .into_iter()
            .map(|dir| dir.join("applications/mimeapps.list")),
    );
    sources
}
