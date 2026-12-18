//! Root-owned system feature configuration in `/etc/desktop-settings/config.yaml`.
//!
//! The file maps `features:` to booleans. Unknown keys, comments, ordering, and
//! top-level customizations are preserved by the line editor. Missing files use
//! safe defaults; unreadable or malformed files return a clear error and
//! detection fails closed while surfacing the error in Settings.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use yaml_rust2::YamlLoader;
use yaml_rust2::yaml::Yaml;

use crate::fs::apply::ApplyOutcome;
use crate::fs::guard::{self, MAX_CONFIG_BYTES};
use crate::fs::{atomic, backup};
use crate::privilege::{self, PrivilegedComponent};

/// Fixed directory containing the system configuration.
pub const SYSTEM_CONFIG_DIR: &str = "/etc/desktop-settings";

/// Fixed file name of the system configuration.
pub const SYSTEM_CONFIG_FILE: &str = "config.yaml";

/// Fixed path of the root-owned system configuration.
pub const SYSTEM_CONFIG_PATH: &str = "/etc/desktop-settings/config.yaml";

/// A toggleable desktop-settings feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Feature {
    Ashell,
    Niri,
    Greetd,
    Regreet,
    Veila,
    Stasis,
    Raffi,
    AwwwSession,
    LegacyAwww,
    Theming,
    Applications,
}

impl Feature {
    /// Every known feature in stable display order.
    pub const ALL: [Self; 11] = [
        Self::Ashell,
        Self::Niri,
        Self::Greetd,
        Self::Regreet,
        Self::Veila,
        Self::Stasis,
        Self::Raffi,
        Self::AwwwSession,
        Self::LegacyAwww,
        Self::Theming,
        Self::Applications,
    ];

    /// YAML key under `features:`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ashell => "ashell",
            Self::Niri => "niri",
            Self::Greetd => "greetd",
            Self::Regreet => "regreet",
            Self::Veila => "veila",
            Self::Stasis => "stasis",
            Self::Raffi => "raffi",
            Self::AwwwSession => "awww_session",
            Self::LegacyAwww => "legacy_awww",
            Self::Theming => "theming",
            Self::Applications => "applications",
        }
    }

    /// Parse a YAML feature key.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|feature| feature.key() == value)
    }

    /// Default when the key is absent from the configuration.
    #[must_use]
    pub const fn default_enabled(self) -> bool {
        !matches!(self, Self::LegacyAwww)
    }
}

/// Parsed feature flags with defaults applied for absent known keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemConfig {
    features: BTreeMap<Feature, bool>,
}

impl Default for SystemConfig {
    fn default() -> Self {
        Self::defaults()
    }
}

impl SystemConfig {
    /// Safe defaults: every known feature is enabled except `legacy_awww`.
    #[must_use]
    pub fn defaults() -> Self {
        let features = Feature::ALL
            .into_iter()
            .map(|feature| (feature, feature.default_enabled()))
            .collect();
        Self { features }
    }

    /// Fail-closed configuration: every known feature is disabled.
    #[must_use]
    pub fn disabled() -> Self {
        let features = Feature::ALL
            .into_iter()
            .map(|feature| (feature, false))
            .collect();
        Self { features }
    }

    /// Parse and validate a YAML system configuration.
    ///
    /// The root must be a mapping. `features:` must be a mapping when present;
    /// known feature values must be booleans. Unknown keys and nested custom
    /// configuration are accepted and preserved by edits.
    pub fn parse(source: &str) -> Result<Self, SystemConfigError> {
        let documents = YamlLoader::load_from_str(source)
            .map_err(|error| SystemConfigError::Parse(format!("invalid YAML: {error}")))?;
        if documents.is_empty() {
            return Ok(Self::defaults());
        }
        if documents.len() != 1 {
            return Err(SystemConfigError::Parse(
                "multiple YAML documents are not supported".to_owned(),
            ));
        }
        let document = &documents[0];
        let root = match document {
            Yaml::Hash(root) => root,
            Yaml::Null => return Ok(Self::defaults()),
            _ => {
                return Err(SystemConfigError::Parse(
                    "root must be a mapping".to_owned(),
                ));
            }
        };
        let mut config = Self::defaults();
        if let Some((_, features)) = root
            .iter()
            .find(|(key, _)| key.as_str() == Some("features"))
        {
            match features {
                Yaml::Hash(map) => {
                    for (key, value) in map {
                        let Some(name) = key.as_str() else {
                            continue;
                        };
                        let Some(feature) = Feature::parse(name) else {
                            continue;
                        };
                        let Some(enabled) = value.as_bool() else {
                            return Err(SystemConfigError::Parse(format!(
                                "feature `{name}` must be true or false"
                            )));
                        };
                        config.features.insert(feature, enabled);
                    }
                }
                Yaml::Null => {}
                Yaml::String(value) if is_null_scalar(value) => {}
                _ => {
                    return Err(SystemConfigError::Parse(
                        "`features` must be a mapping".to_owned(),
                    ));
                }
            }
        }
        Ok(config)
    }

    /// Whether a feature is enabled.
    #[must_use]
    pub fn enabled(&self, feature: Feature) -> bool {
        self.features
            .get(&feature)
            .copied()
            .unwrap_or_else(|| feature.default_enabled())
    }

    /// Change one feature flag in memory.
    pub fn set(&mut self, feature: Feature, enabled: bool) {
        self.features.insert(feature, enabled);
    }

    /// All known feature flags.
    #[must_use]
    pub fn features(&self) -> &BTreeMap<Feature, bool> {
        &self.features
    }

    /// Render a canonical block-style YAML document for all known features.
    #[must_use]
    pub fn render(&self) -> String {
        let mut rendered = String::from("features:\n");
        for feature in Feature::ALL {
            rendered.push_str("  ");
            rendered.push_str(feature.key());
            rendered.push_str(if self.enabled(feature) {
                ": true\n"
            } else {
                ": false\n"
            });
        }
        rendered
    }

    /// Load the fixed system configuration path with strict ownership checks.
    pub fn load_default() -> Result<Self, SystemConfigError> {
        Self::load_from_strict(Path::new(SYSTEM_CONFIG_PATH))
    }

    /// Load from an explicit path. The fixed system path keeps root ownership
    /// enforcement; explicit overrides still reject symlinks, non-regular
    /// files, oversized files, and group/world-writable modes.
    pub fn load_from(path: &Path) -> Result<Self, SystemConfigError> {
        load_file(path).map(|loaded| loaded.config)
    }

    /// Load from an explicit path while enforcing root ownership too.
    pub fn load_from_strict(path: &Path) -> Result<Self, SystemConfigError> {
        load_file_strict(path).map(|loaded| loaded.config)
    }
}

/// A loaded system configuration document with its original source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSystemConfig {
    pub path: PathBuf,
    pub source: String,
    pub config: SystemConfig,
}

/// Load a system configuration file, treating a missing file as safe defaults.
pub fn load_file(path: &Path) -> Result<LoadedSystemConfig, SystemConfigError> {
    let strict_owner = path == Path::new(SYSTEM_CONFIG_PATH);
    load_file_with_policy(path, strict_owner)
}

/// Load a system configuration file while enforcing root ownership even for a
/// test override path.
pub fn load_file_strict(path: &Path) -> Result<LoadedSystemConfig, SystemConfigError> {
    load_file_with_policy(path, true)
}

fn load_file_with_policy(
    path: &Path,
    strict_owner: bool,
) -> Result<LoadedSystemConfig, SystemConfigError> {
    let bytes = read_checked(path, strict_owner)?.unwrap_or_default();
    let source = String::from_utf8(bytes).map_err(|_| SystemConfigError::NotUtf8 {
        path: path.to_path_buf(),
    })?;
    let config = SystemConfig::parse(&source).map_err(|error| match error {
        SystemConfigError::Parse(message) => {
            SystemConfigError::Parse(format!("{}: {message}", path.display()))
        }
        other => other,
    })?;
    Ok(LoadedSystemConfig {
        path: path.to_path_buf(),
        source,
        config,
    })
}

fn read_checked(path: &Path, strict_owner: bool) -> Result<Option<Vec<u8>>, SystemConfigError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(SystemConfigError::Symlink {
                    path: path.to_path_buf(),
                });
            }
            if !metadata.file_type().is_file() {
                return Err(SystemConfigError::NotRegular {
                    path: path.to_path_buf(),
                });
            }
            validate_metadata(path, &metadata, strict_owner)?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(SystemConfigError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC);
    }
    let file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) if error.raw_os_error() == Some(libc::ELOOP) => {
            return Err(SystemConfigError::Symlink {
                path: path.to_path_buf(),
            });
        }
        Err(error) if error.raw_os_error() == Some(libc::ENXIO) => {
            return Err(SystemConfigError::NotRegular {
                path: path.to_path_buf(),
            });
        }
        Err(source) => {
            return Err(SystemConfigError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let metadata = file.metadata().map_err(|source| SystemConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if !metadata.file_type().is_file() {
        return Err(SystemConfigError::NotRegular {
            path: path.to_path_buf(),
        });
    }
    validate_metadata(path, &metadata, strict_owner)?;
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(SystemConfigError::TooLarge {
            path: path.to_path_buf(),
            size: metadata.len(),
        });
    }
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|source| SystemConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(SystemConfigError::TooLarge {
            path: path.to_path_buf(),
            size: bytes.len() as u64,
        });
    }
    Ok(Some(bytes))
}

fn validate_apply_metadata(path: &Path, metadata: &fs::Metadata) -> Result<(), SystemConfigError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = metadata.mode() & 0o777;
        if mode & 0o022 != 0 {
            return Err(SystemConfigError::Writable {
                path: path.to_path_buf(),
                mode,
            });
        }
        let strict_owner = path == Path::new(SYSTEM_CONFIG_PATH);
        if strict_owner && metadata.uid() != 0 {
            return Err(SystemConfigError::Owner {
                path: path.to_path_buf(),
                uid: metadata.uid(),
            });
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (path, metadata);
    }
    Ok(())
}

fn validate_metadata(
    path: &Path,
    metadata: &fs::Metadata,
    strict_owner: bool,
) -> Result<(), SystemConfigError> {
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(SystemConfigError::TooLarge {
            path: path.to_path_buf(),
            size: metadata.len(),
        });
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let mode = metadata.mode() & 0o777;
        if mode & 0o022 != 0 {
            return Err(SystemConfigError::Writable {
                path: path.to_path_buf(),
                mode,
            });
        }
        if strict_owner && metadata.uid() != 0 {
            return Err(SystemConfigError::Owner {
                path: path.to_path_buf(),
                uid: metadata.uid(),
            });
        }
    }
    #[cfg(not(unix))]
    let _ = strict_owner;
    Ok(())
}

/// Update one feature in place, preserving comments, ordering, unknown keys,
/// and unrelated top-level customizations.
pub fn update_feature(
    source: &str,
    feature: Feature,
    enabled: bool,
) -> Result<String, SystemConfigError> {
    let current = SystemConfig::parse(source)?;
    if current.enabled(feature) == enabled {
        return Ok(source.to_owned());
    }
    let rendered = edit_feature_source(source, feature, enabled)?;
    let checked = SystemConfig::parse(&rendered)?;
    if checked.enabled(feature) != enabled {
        return Err(SystemConfigError::Update(format!(
            "feature `{}` could not be updated",
            feature.key()
        )));
    }
    Ok(rendered)
}

/// Apply all changed known features from `target` to `source`.
pub fn update_features(source: &str, target: &SystemConfig) -> Result<String, SystemConfigError> {
    let current = SystemConfig::parse(source)?;
    let mut rendered = source.to_owned();
    for feature in Feature::ALL {
        if current.enabled(feature) != target.enabled(feature) {
            rendered = update_feature(&rendered, feature, target.enabled(feature))?;
        }
    }
    Ok(rendered)
}

fn edit_feature_source(
    source: &str,
    feature: Feature,
    enabled: bool,
) -> Result<String, SystemConfigError> {
    let mut lines = split_lines(source);
    let features_index = lines.iter().enumerate().find_map(|(index, line)| {
        parse_mapping_line(&line.text)
            .filter(|(indent, key, _)| *indent == 0 && key == "features")
            .map(|(_, _, colon)| (index, colon))
    });
    let Some((index, colon)) = features_index else {
        return append_features_block(source, feature, enabled);
    };
    let after = &lines[index].text[colon + 1..];
    let (value, comment) = split_inline_comment(after);
    let trimmed = value.trim();
    if trimmed.starts_with('{') {
        lines[index].text = update_flow_features(&lines[index].text, colon, feature, enabled)?;
        return join_lines(&lines);
    }
    if !trimmed.is_empty() {
        if !is_null_scalar(trimmed) {
            return Err(SystemConfigError::Update(
                "`features` uses an unsupported YAML layout".to_owned(),
            ));
        }
        let mut replacement = lines[index].text[..=colon].to_owned();
        if let Some(comment) = comment {
            replacement.push(' ');
            replacement.push_str(comment);
        }
        lines[index].text = replacement;
        return update_block_features(&mut lines, index, feature, enabled);
    }
    update_block_features(&mut lines, index, feature, enabled)
}

fn is_null_scalar(value: &str) -> bool {
    matches!(value, "~" | "null" | "Null" | "NULL")
}

fn update_block_features(
    lines: &mut Vec<Line>,
    features_index: usize,
    feature: Feature,
    enabled: bool,
) -> Result<String, SystemConfigError> {
    let mut block_end = lines.len();
    let mut child_indent = None::<usize>;
    let mut last_content = None::<usize>;
    for (index, line) in lines.iter().enumerate().skip(features_index + 1) {
        let text = &line.text;
        if text.trim().is_empty() || text.trim_start().starts_with('#') {
            continue;
        }
        let indent = leading_indent(text);
        if indent == 0 {
            block_end = index;
            break;
        }
        child_indent = Some(child_indent.map_or(indent, |current| current.min(indent)));
        last_content = Some(index);
    }
    let indent = child_indent.unwrap_or(2);
    let mut existing = None;
    for (index, line) in lines
        .iter()
        .enumerate()
        .take(block_end)
        .skip(features_index + 1)
    {
        if leading_indent(&line.text) != indent {
            continue;
        }
        if let Some((_, key, colon)) = parse_mapping_line(&line.text)
            && key == feature.key()
        {
            existing = Some((index, colon));
        }
    }
    if let Some((index, colon)) = existing {
        lines[index].text = set_line_bool(&lines[index].text, colon, enabled);
    } else {
        let newline = if lines[features_index].ending.is_empty() {
            detect_newline(lines)
        } else {
            lines[features_index].ending.clone()
        };
        if lines[features_index].ending.is_empty() {
            lines[features_index].ending = newline.clone();
        }
        let insertion = last_content.map_or(features_index + 1, |index| index + 1);
        if insertion > 0 && lines[insertion - 1].ending.is_empty() {
            lines[insertion - 1].ending = newline.clone();
        }
        lines.insert(
            insertion,
            Line {
                text: format!(
                    "{}{}: {}",
                    " ".repeat(indent),
                    feature.key(),
                    bool_text(enabled)
                ),
                ending: newline,
            },
        );
    }
    join_lines(lines)
}

fn append_features_block(
    source: &str,
    feature: Feature,
    enabled: bool,
) -> Result<String, SystemConfigError> {
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut rendered = source.to_owned();
    if !rendered.is_empty() && !rendered.ends_with('\n') {
        rendered.push_str(newline);
    }
    rendered.push_str("features:");
    rendered.push_str(newline);
    rendered.push_str("  ");
    rendered.push_str(feature.key());
    rendered.push_str(": ");
    rendered.push_str(bool_text(enabled));
    rendered.push_str(newline);
    Ok(rendered)
}

fn update_flow_features(
    line: &str,
    colon: usize,
    feature: Feature,
    enabled: bool,
) -> Result<String, SystemConfigError> {
    let open = line[colon + 1..]
        .find('{')
        .map(|offset| colon + 1 + offset)
        .ok_or_else(|| SystemConfigError::Update("invalid `features` mapping".to_owned()))?;
    let close = matching_brace(line, open)
        .ok_or_else(|| SystemConfigError::Update("invalid `features` mapping".to_owned()))?;
    let inner = &line[open + 1..close];
    let spans = flow_entry_spans(inner);
    for (start, end) in spans.iter().copied() {
        let entry = &inner[start..end];
        let Some((_, key, entry_colon)) = parse_flow_mapping_line(entry) else {
            continue;
        };
        if key == feature.key() {
            let updated = set_line_bool(entry, entry_colon, enabled);
            let mut rendered = String::new();
            rendered.push_str(&line[..open + 1]);
            rendered.push_str(&inner[..start]);
            rendered.push_str(&updated);
            rendered.push_str(&inner[end..]);
            rendered.push_str(&line[close..]);
            return Ok(rendered);
        }
    }
    let trimmed = inner.trim();
    let replacement = if trimmed.is_empty() {
        format!("{}: {}", feature.key(), bool_text(enabled))
    } else {
        let content_end = inner.trim_end().len();
        let content = &inner[..content_end];
        let trailing = &inner[content_end..];
        if let Some(content_without_comma) = content.strip_suffix(',') {
            format!(
                "{}, {}: {},{}",
                content_without_comma,
                feature.key(),
                bool_text(enabled),
                trailing
            )
        } else {
            format!(
                "{}, {}: {}{}",
                content,
                feature.key(),
                bool_text(enabled),
                trailing
            )
        }
    };
    let mut rendered = String::new();
    rendered.push_str(&line[..open + 1]);
    rendered.push_str(&replacement);
    rendered.push_str(&line[close..]);
    Ok(rendered)
}

fn matching_brace(line: &str, open: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut quote = None::<u8>;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut index = open;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if active == b'"' {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quote = None;
                }
            } else if byte == b'\'' {
                if bytes.get(index + 1) == Some(&b'\'') {
                    index += 2;
                    continue;
                }
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'{' {
            depth += 1;
        } else if byte == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
        index += 1;
    }
    None
}

fn flow_entry_spans(inner: &str) -> Vec<(usize, usize)> {
    let bytes = inner.as_bytes();
    let mut spans = Vec::new();
    let mut quote = None::<u8>;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if active == b'"' {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quote = None;
                }
            } else if byte == b'\'' {
                if bytes.get(index + 1) == Some(&b'\'') {
                    index += 2;
                    continue;
                }
                quote = None;
            }
        } else {
            match byte {
                b'"' | b'\'' => quote = Some(byte),
                b'{' | b'[' => depth += 1,
                b'}' | b']' => depth = depth.saturating_sub(1),
                b',' if depth == 0 => {
                    spans.push((start, index));
                    start = index + 1;
                }
                _ => {}
            }
        }
        index += 1;
    }
    if start < inner.len() {
        spans.push((start, inner.len()));
    }
    spans
}

fn parse_mapping_line(text: &str) -> Option<(usize, String, usize)> {
    parse_mapping_line_with(text, false)
}

fn parse_flow_mapping_line(text: &str) -> Option<(usize, String, usize)> {
    parse_mapping_line_with(text, true)
}

fn parse_mapping_line_with(text: &str, flow: bool) -> Option<(usize, String, usize)> {
    let indent = leading_indent(text);
    let rest = &text[indent..];
    if rest.is_empty()
        || rest.starts_with('#')
        || rest.starts_with('-')
        || matches!(rest, "---" | "...")
    {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut quote = None::<u8>;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if active == b'"' {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quote = None;
                }
            } else if byte == b'\'' {
                if bytes.get(index + 1) == Some(&b'\'') {
                    index += 2;
                    continue;
                }
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b':' {
            let next = bytes.get(index + 1).copied();
            if flow || next.is_none() || matches!(next, Some(b' ' | b'\t')) {
                let raw_key = rest[..index].trim();
                if raw_key.is_empty() {
                    return None;
                }
                let key = unquote_key(raw_key)?;
                return Some((indent, key, indent + index));
            }
        }
        index += 1;
    }
    None
}

fn unquote_key(raw: &str) -> Option<String> {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        Some(raw[1..raw.len() - 1].to_owned())
    } else if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        Some(raw[1..raw.len() - 1].replace("''", "'"))
    } else {
        Some(raw.to_owned())
    }
}

fn set_line_bool(line: &str, colon: usize, enabled: bool) -> String {
    let after = &line[colon + 1..];
    let (value_region, comment) = split_inline_comment(after);
    let leading_len = value_region
        .bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count();
    let leading = &value_region[..leading_len];
    let rest = &value_region[leading_len..];
    let value_len = rest.trim_end_matches([' ', '\t']).len();
    let trailing = &rest[value_len..];
    let mut rendered = String::from(&line[..=colon]);
    rendered.push_str(leading);
    if leading.is_empty() {
        rendered.push(' ');
    }
    rendered.push_str(bool_text(enabled));
    if let Some(comment) = comment {
        if trailing.is_empty() {
            rendered.push(' ');
        } else {
            rendered.push_str(trailing);
        }
        rendered.push_str(comment);
    } else {
        rendered.push_str(trailing);
    }
    rendered
}

fn split_inline_comment(text: &str) -> (&str, Option<&str>) {
    let bytes = text.as_bytes();
    let mut quote = None::<u8>;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if active == b'"' {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    quote = None;
                }
            } else if byte == b'\'' {
                if bytes.get(index + 1) == Some(&b'\'') {
                    index += 2;
                    continue;
                }
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'#' && (index == 0 || bytes[index - 1].is_ascii_whitespace()) {
            return (&text[..index], Some(&text[index..]));
        }
        index += 1;
    }
    (text, None)
}

const fn bool_text(enabled: bool) -> &'static str {
    if enabled { "true" } else { "false" }
}

fn leading_indent(text: &str) -> usize {
    text.bytes().take_while(|byte| *byte == b' ').count()
}

struct Line {
    text: String,
    ending: String,
}

fn split_lines(source: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let bytes = source.as_bytes();
    let mut start = 0usize;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'\n' {
            continue;
        }
        let (text_end, ending) = if index > start && bytes[index - 1] == b'\r' {
            (index - 1, "\r\n")
        } else {
            (index, "\n")
        };
        lines.push(Line {
            text: source[start..text_end].to_owned(),
            ending: ending.to_owned(),
        });
        start = index + 1;
    }
    if start < source.len() {
        lines.push(Line {
            text: source[start..].to_owned(),
            ending: String::new(),
        });
    }
    lines
}

fn join_lines(lines: &[Line]) -> Result<String, SystemConfigError> {
    let mut rendered = String::new();
    for line in lines {
        rendered.push_str(&line.text);
        rendered.push_str(&line.ending);
    }
    Ok(rendered)
}

fn detect_newline(lines: &[Line]) -> String {
    lines
        .iter()
        .find(|line| !line.ending.is_empty())
        .map_or_else(|| "\n".to_owned(), |line| line.ending.clone())
}

/// Apply a proposed system configuration through pkexec when the target parent
/// is not writable, or directly for writable override/test paths.
pub fn apply_system_config(
    path: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
) -> Result<ApplyOutcome, SystemConfigApplyError> {
    if proposed.len() as u64 > MAX_CONFIG_BYTES {
        return Err(SystemConfigApplyError::Config(
            SystemConfigError::TooLarge {
                path: path.to_path_buf(),
                size: proposed.len() as u64,
            },
        ));
    }
    let text = std::str::from_utf8(proposed).map_err(|_| {
        SystemConfigApplyError::Config(SystemConfigError::NotUtf8 {
            path: path.to_path_buf(),
        })
    })?;
    SystemConfig::parse(text)?;
    if can_write_directly(path) {
        apply_direct(path, original, proposed, overwrite)
    } else {
        privilege::apply_with_pkexec(
            PrivilegedComponent::Settings,
            path,
            original,
            proposed,
            overwrite,
        )
        .map_err(SystemConfigApplyError::Privileged)
    }
}

fn can_write_directly(path: &Path) -> bool {
    let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    else {
        return privilege::directory_writable(Path::new("."));
    };
    let mut ancestor = parent;
    loop {
        if ancestor.exists() {
            return ancestor.is_dir() && privilege::directory_writable(ancestor);
        }
        let Some(next) = ancestor
            .parent()
            .filter(|next| !next.as_os_str().is_empty())
        else {
            return false;
        };
        ancestor = next;
    }
}

fn apply_direct(
    path: &Path,
    original: &[u8],
    proposed: &[u8],
    overwrite: bool,
) -> Result<ApplyOutcome, SystemConfigApplyError> {
    if proposed.len() as u64 > MAX_CONFIG_BYTES {
        return Err(SystemConfigApplyError::Config(
            SystemConfigError::TooLarge {
                path: path.to_path_buf(),
                size: proposed.len() as u64,
            },
        ));
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(SystemConfigApplyError::Config(SystemConfigError::Symlink {
                path: path.to_path_buf(),
            }));
        }
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(SystemConfigApplyError::Config(
                SystemConfigError::NotRegular {
                    path: path.to_path_buf(),
                },
            ));
        }
        Ok(metadata) => validate_apply_metadata(path, &metadata)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(SystemConfigApplyError::Config(SystemConfigError::Io {
                path: path.to_path_buf(),
                source,
            }));
        }
    }
    let target = guard::resolve_target(path)?;
    let current = guard::read(&target)?;
    if !overwrite && current != original {
        return Err(SystemConfigApplyError::ExternalChange);
    }
    if proposed == current {
        return Ok(ApplyOutcome {
            target,
            backup: None,
            written: 0,
        });
    }
    if !overwrite && guard::changed(&target, original)? {
        return Err(SystemConfigApplyError::ExternalChange);
    }
    let backup = backup::create(&target)?;
    let result = if overwrite {
        atomic::write_with_parent_mode(&target, proposed, 0o640, 0o755)
    } else {
        atomic::write_if_unchanged_with_parent_mode(&target, proposed, 0o640, original, 0o755)
    };
    result.map_err(|error| match error {
        atomic::AtomicError::ExternalChange { .. } => SystemConfigApplyError::ExternalChange,
        error => SystemConfigApplyError::Atomic(error),
    })?;
    Ok(ApplyOutcome {
        target,
        backup,
        written: proposed.len(),
    })
}

/// Failure while loading, parsing, or editing the system configuration.
#[derive(Debug, thiserror::Error)]
pub enum SystemConfigError {
    #[error("cannot read system config {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("system config {path} must not be a symlink")]
    Symlink { path: PathBuf },
    #[error("system config {path} must be a regular file")]
    NotRegular { path: PathBuf },
    #[error("system config {path} is larger than 1 MiB ({size} bytes)")]
    TooLarge { path: PathBuf, size: u64 },
    #[error("system config {path} must not be group- or world-writable (mode {mode:o})")]
    Writable { path: PathBuf, mode: u32 },
    #[error("system config {path} must be owned by root (uid 0), not uid {uid}")]
    Owner { path: PathBuf, uid: u32 },
    #[error("system config {path} is not valid UTF-8")]
    NotUtf8 { path: PathBuf },
    #[error("invalid system config: {0}")]
    Parse(String),
    #[error("system config update failed: {0}")]
    Update(String),
}

/// Failure while applying a system configuration update.
#[derive(Debug, thiserror::Error)]
pub enum SystemConfigApplyError {
    #[error(transparent)]
    Config(#[from] SystemConfigError),
    #[error("configuration changed on disk; reload and retry")]
    ExternalChange,
    #[error(transparent)]
    Guard(#[from] guard::GuardError),
    #[error(transparent)]
    Backup(#[from] backup::BackupError),
    #[error(transparent)]
    Atomic(#[from] atomic::AtomicError),
    #[error("{0}")]
    Privileged(String),
}
