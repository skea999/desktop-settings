//! Installed desktop entries for default-application choices.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::fs::guard;

const MAX_SCAN_DEPTH: usize = 16;
const MAX_SCAN_ENTRIES: usize = 10_000;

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
    let data_home = std::env::var_os("XDG_DATA_HOME");
    let data_dirs = std::env::var_os("XDG_DATA_DIRS");
    discover_from_env_values(
        home().as_deref(),
        data_home.as_deref(),
        data_dirs.as_deref(),
    )
}

/// Discover applications from raw XDG environment values.
///
/// Relative XDG paths are ignored per the XDG Base Directory specification.
#[doc(hidden)]
#[must_use]
pub fn discover_from_env_values(
    home: Option<&Path>,
    data_home: Option<&OsStr>,
    data_dirs: Option<&OsStr>,
) -> Vec<DesktopApp> {
    let data_home = resolve_data_home(data_home, home);
    let data_dirs = resolve_dirs(data_dirs, &["/usr/local/share", "/usr/share"]);
    discover_in(data_home.as_deref(), &data_dirs)
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn data_home() -> Option<PathBuf> {
    let value = std::env::var_os("XDG_DATA_HOME");
    resolve_data_home(value.as_deref(), home().as_deref())
}

fn config_home() -> Option<PathBuf> {
    let value = std::env::var_os("XDG_CONFIG_HOME");
    let home = home();
    resolve_config_home(value.as_deref(), home.as_deref())
}

fn resolve_config_home(value: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    absolute_path(value).or_else(|| absolute_home(home).map(|home| home.join(".config")))
}

/// Resolve `XDG_DATA_HOME`, accepting only an absolute path.
#[doc(hidden)]
#[must_use]
pub fn resolve_data_home(value: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    absolute_path(value).or_else(|| absolute_home(home).map(|home| home.join(".local/share")))
}

fn absolute_home(home: Option<&Path>) -> Option<&Path> {
    home.filter(|home| home.is_absolute() && !home.as_os_str().is_empty())
}

fn absolute_path(value: Option<&OsStr>) -> Option<PathBuf> {
    let value = value?;
    let path = PathBuf::from(value);
    (path.is_absolute() && !path.as_os_str().is_empty()).then_some(path)
}

fn env_dirs(variable: &str, defaults: &[&str]) -> Vec<PathBuf> {
    let value = std::env::var_os(variable);
    resolve_dirs(value.as_deref(), defaults)
}

/// Resolve an XDG directory list, ignoring relative entries.
#[doc(hidden)]
#[must_use]
pub fn resolve_dirs(value: Option<&OsStr>, defaults: &[&str]) -> Vec<PathBuf> {
    match value {
        Some(value) if !value.is_empty() => std::env::split_paths(value)
            .filter(|path| path.is_absolute() && !path.as_os_str().is_empty())
            .collect(),
        _ => defaults.iter().map(PathBuf::from).collect(),
    }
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
    let mut state = ScanState::default();
    for root in roots {
        scan_root(&root, &root, &mut state);
    }
    state.found.into_values().collect()
}

#[derive(Default)]
struct ScanState {
    found: BTreeMap<String, DesktopApp>,
    seen: HashSet<String>,
    visited: HashSet<(u64, u64)>,
    entries: usize,
}

fn scan_root(root: &Path, directory: &Path, state: &mut ScanState) {
    if !mark_visited(directory, state) {
        return;
    }
    scan_dir(root, directory, state, 0);
}

fn scan_dir(root: &Path, directory: &Path, state: &mut ScanState, depth: usize) {
    if depth > MAX_SCAN_DEPTH || state.entries >= MAX_SCAN_ENTRIES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        if state.entries >= MAX_SCAN_ENTRIES {
            return;
        }
        state.entries += 1;
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            if entry.metadata().is_ok_and(|metadata| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    mark_dev_ino(metadata.dev(), metadata.ino(), state)
                }
                #[cfg(not(unix))]
                {
                    let _ = metadata;
                    true
                }
            }) {
                scan_dir(root, &path, state, depth + 1);
            }
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("desktop") {
            continue;
        }
        // Flatpak export dirs publish each .desktop entry as a symlink into the
        // app's per-version export tree. Follow final-component symlinks while
        // still skipping dangling links, directories, FIFOs, and other
        // non-regular targets.
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let id = relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "-");
        if state.seen.contains(&id) {
            continue;
        }
        match parse_entry(&path, id.clone()) {
            ParsedEntry::Application(app) => {
                state.seen.insert(id);
                state.found.insert(app.id.clone(), app);
            }
            ParsedEntry::Shadow => {
                state.seen.insert(id);
            }
            ParsedEntry::Ignore => {}
        }
    }
}

fn mark_visited(directory: &Path, state: &mut ScanState) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(directory) else {
        return false;
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        mark_dev_ino(metadata.dev(), metadata.ino(), state)
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        true
    }
}

#[cfg_attr(not(unix), allow(unused_variables))]
fn mark_dev_ino(dev: u64, ino: u64, state: &mut ScanState) -> bool {
    #[cfg(unix)]
    {
        state.visited.insert((dev, ino))
    }
    #[cfg(not(unix))]
    {
        true
    }
}

enum ParsedEntry {
    Application(DesktopApp),
    Shadow,
    Ignore,
}

fn parse_entry(path: &Path, id: String) -> ParsedEntry {
    let Ok(Some(bytes)) = guard::read_optional(path) else {
        return ParsedEntry::Ignore;
    };
    let Ok(source) = String::from_utf8(bytes) else {
        return ParsedEntry::Ignore;
    };
    let mut name = None;
    let mut localized = None;
    let mut mime_types = Vec::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut type_seen = false;
    let mut application = false;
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
            key if key.starts_with("Name[") => {
                if localized.is_none() {
                    localized = Some(value.to_owned());
                }
            }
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
            "Type" => {
                type_seen = true;
                application = value == "Application";
            }
            _ => {}
        }
    }
    if !type_seen {
        // A missing Type is invalid and must not mask a lower-priority entry.
        return ParsedEntry::Ignore;
    }
    if no_display || hidden || !application {
        return ParsedEntry::Shadow;
    }
    let Some(name) = name.or(localized) else {
        return ParsedEntry::Ignore;
    };
    ParsedEntry::Application(DesktopApp {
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
        let Ok(Some(bytes)) = guard::read_optional(source) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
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
