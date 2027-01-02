//! Logseq target: Logseq stores its UI theme in Chromium localStorage and does
//! not follow GTK colors. Its documented global config accepts an inline
//! `:custom-css-url` string (a non-http value is loaded as CSS data), so we
//! merge a marker-owned palette stylesheet into `~/.logseq/config/config.edn`
//! while preserving comments and unrelated keys.

use std::path::Path;

use super::apply::CSS_MARKER;
use super::color::{contrast_on, hsl_triplet, mix};
use super::write::{mkdir_under_home, read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError, font_enabled, font_px};

const KEY: &str = ":custom-css-url";
const COMMENT_KEY: &str = "desktop-settings-theme";

pub(super) enum Outcome {
    Wrote(String),
    Kept(String),
    Absent,
}

/// Whether Logseq (native or Flatpak) is present enough to carry its config.
pub(super) fn installed(roots: &ThemeRoots) -> bool {
    roots.home.join(".logseq").is_dir()
        || roots.config_home.join("Logseq").is_dir()
        || roots.home.join(".var/app/com.logseq.Logseq").is_dir()
        || roots
            .data_home
            .join("flatpak/app/com.logseq.Logseq")
            .is_dir()
        || Path::new("/var/lib/flatpak/app/com.logseq.Logseq").is_dir()
}

pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Outcome, ThemingError> {
    if !installed(roots) {
        return Ok(Outcome::Absent);
    }
    let css = logseq_css(snap);
    let encoded = serde_json::to_string(&css)
        .map_err(|error| ThemingError::Invalid(format!("encode Logseq CSS: {error}")))?;
    let path = roots.home.join(".logseq/config/config.edn");
    let parent = path
        .parent()
        .ok_or_else(|| ThemingError::Invalid("Logseq config path has no parent".to_string()))?;
    mkdir_under_home(&roots.home, parent)?;
    let existing = read_under_home(&roots.home, &path)?;
    match merge_custom_css_url(&existing, &encoded) {
        Merge::Written(text) => {
            write_under_home(&roots.home, &path, text.as_bytes())?;
            Ok(Outcome::Wrote(
                "Logseq config.edn custom CSS palette".to_string(),
            ))
        }
        Merge::Preserved => Ok(Outcome::Kept(
            "Logseq config.edn preserved (foreign custom-css-url or non-map)".to_string(),
        )),
    }
}

enum Merge {
    Written(String),
    Preserved,
}

fn merge_custom_css_url(existing: &str, value: &str) -> Merge {
    let bytes = existing.as_bytes();
    if existing.trim().is_empty() {
        return Merge::Written(format!("{{\n  ;; {COMMENT_KEY}\n  {KEY} {value}\n}}\n"));
    }
    let start = skip_ws_comments(bytes, 0);
    if start >= bytes.len() || bytes[start] != b'{' {
        return Merge::Preserved;
    }
    let Some(end) = matching_close(bytes, start) else {
        return Merge::Preserved;
    };
    match find_top_level_entry(bytes, start + 1, end, KEY) {
        Some((value_start, value_end)) => {
            if !existing[value_start..value_end].contains(CSS_MARKER) {
                return Merge::Preserved;
            }
            let mut out = String::with_capacity(existing.len() + value.len());
            out.push_str(&existing[..value_start]);
            out.push_str(value);
            out.push_str(&existing[value_end..]);
            Merge::Written(out)
        }
        None => {
            let mut out = String::with_capacity(existing.len() + value.len() + 64);
            out.push_str(&existing[..end]);
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("  ;; ");
            out.push_str(COMMENT_KEY);
            out.push('\n');
            out.push_str("  ");
            out.push_str(KEY);
            out.push(' ');
            out.push_str(value);
            out.push('\n');
            out.push_str(&existing[end..]);
            Merge::Written(out)
        }
    }
}

fn skip_ws_comments(bytes: &[u8], mut index: usize) -> usize {
    loop {
        while index < bytes.len() && matches!(bytes[index], b' ' | b'\t' | b'\r' | b'\n' | b',') {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b';' {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
        } else {
            return index;
        }
    }
}

fn skip_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return Some(index + 1),
            _ => index += 1,
        }
    }
    None
}

fn matching_close(bytes: &[u8], start: usize) -> Option<usize> {
    let mut stack: Vec<u8> = Vec::new();
    let mut index = start;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => index = skip_string(bytes, index)?,
            b';' => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'\\' => index += 2,
            b'{' => {
                stack.push(b'}');
                index += 1;
            }
            b'[' => {
                stack.push(b']');
                index += 1;
            }
            b'(' => {
                stack.push(b')');
                index += 1;
            }
            close @ (b'}' | b']' | b')') => {
                if stack.pop()? != close {
                    return None;
                }
                if stack.is_empty() {
                    return Some(index);
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    None
}

fn token_end(bytes: &[u8], start: usize, end: usize) -> usize {
    let mut index = start;
    while index < end
        && !matches!(
            bytes[index],
            b' ' | b'\t' | b'\r' | b'\n' | b',' | b';' | b'{' | b'}' | b'[' | b']' | b'(' | b')'
        )
    {
        index += 1;
    }
    index
}

fn skip_form(bytes: &[u8], start: usize, end: usize) -> Option<usize> {
    if start >= end {
        return None;
    }
    match bytes[start] {
        b'"' => skip_string(bytes, start).map(|next| next.min(end)),
        b'{' | b'[' | b'(' => {
            let close = matching_close(bytes, start)?;
            (close < end).then_some(close + 1)
        }
        b'\\' => Some((start + 2).min(end)),
        b'#' if start + 1 < end && matches!(bytes[start + 1], b'{' | b'(') => {
            let close = matching_close(bytes, start + 1)?;
            (close < end).then_some(close + 1)
        }
        _ => {
            let next = token_end(bytes, start, end);
            (next > start).then_some(next)
        }
    }
}

/// Find a top-level map key and return the byte range of its value form.
fn find_top_level_entry(
    bytes: &[u8],
    from: usize,
    end: usize,
    wanted: &str,
) -> Option<(usize, usize)> {
    let mut index = skip_ws_comments(bytes, from);
    while index < end {
        let key_end = token_end(bytes, index, end);
        if key_end == index {
            return None;
        }
        let is_wanted = &bytes[index..key_end] == wanted.as_bytes();
        index = skip_ws_comments(bytes, key_end);
        if index >= end {
            return None;
        }
        let value_end = skip_form(bytes, index, end)?;
        if is_wanted {
            return Some((index, value_end));
        }
        index = skip_ws_comments(bytes, value_end);
    }
    None
}

fn logseq_css(snap: &ThemeSnapshot) -> String {
    let c = &snap.colors;
    let scheme = if snap.dark { "dark" } else { "light" };
    let on_primary = contrast_on(&c.primary);
    let on_error = contrast_on(&c.error);
    let hover = mix(&c.primary, &c.foreground, 0.15);
    let hover_surface = mix(&c.surface, &c.foreground, 0.10);
    let soft_primary = mix(&c.primary, &c.background, 0.25);
    let muted_bg = mix(&c.background, &c.surface, 0.55);
    let border_soft = mix(&c.outline, &c.surface, 0.4);
    let tertiary = mix(&c.surface, &c.foreground, 0.06);
    let quaternary = mix(&c.surface, &c.foreground, 0.12);
    let quinary = mix(&c.surface, &c.foreground, 0.18);
    let senary = mix(&c.surface, &c.foreground, 0.24);
    let selected = mix(&c.primary, &c.surface, 0.35);
    let mut lines = vec![
        CSS_MARKER.to_string(),
        "/* Logseq palette generated from the Ashell snapshot. */".to_string(),
        format!(
            "html, html[data-theme='light'], html[data-theme='dark'] {{ color-scheme: {scheme} !important;"
        ),
        format!("  --background: {} !important;", hsl_triplet(&c.background)),
        format!("  --foreground: {} !important;", hsl_triplet(&c.foreground)),
        format!("  --card: {} !important;", hsl_triplet(&c.surface)),
        format!(
            "  --card-foreground: {} !important;",
            hsl_triplet(&c.foreground)
        ),
        format!("  --popover: {} !important;", hsl_triplet(&c.surface)),
        format!(
            "  --popover-foreground: {} !important;",
            hsl_triplet(&c.foreground)
        ),
        format!("  --primary: {} !important;", hsl_triplet(&c.primary)),
        format!(
            "  --primary-foreground: {} !important;",
            hsl_triplet(&on_primary)
        ),
        format!("  --secondary: {} !important;", hsl_triplet(&muted_bg)),
        format!(
            "  --secondary-foreground: {} !important;",
            hsl_triplet(&c.foreground)
        ),
        format!("  --muted: {} !important;", hsl_triplet(&muted_bg)),
        format!(
            "  --muted-foreground: {} !important;",
            hsl_triplet(&c.muted)
        ),
        format!("  --accent: {} !important;", hsl_triplet(&soft_primary)),
        format!(
            "  --accent-foreground: {} !important;",
            hsl_triplet(&c.foreground)
        ),
        format!("  --destructive: {} !important;", hsl_triplet(&c.error)),
        format!(
            "  --destructive-foreground: {} !important;",
            hsl_triplet(&on_error)
        ),
        format!("  --border: {} !important;", hsl_triplet(&c.outline)),
        format!("  --input: {} !important;", hsl_triplet(&c.outline)),
        format!("  --ring: {} !important;", hsl_triplet(&c.primary)),
        format!(
            "  --ls-primary-background-color: {} !important;",
            c.background
        ),
        format!(
            "  --ls-secondary-background-color: {} !important;",
            c.surface
        ),
        format!("  --ls-tertiary-background-color: {tertiary} !important;"),
        format!("  --ls-quaternary-background-color: {quaternary} !important;"),
        format!("  --ls-quinary-background-color: {quinary} !important;"),
        format!("  --ls-senary-background-color: {senary} !important;"),
        format!("  --ls-primary-text-color: {} !important;", c.foreground),
        format!("  --ls-secondary-text-color: {} !important;", c.muted),
        format!("  --ls-title-text-color: {} !important;", c.foreground),
        format!("  --ls-link-text-color: {} !important;", c.primary),
        format!("  --ls-link-text-hover-color: {hover} !important;"),
        format!("  --ls-link-ref-text-color: {} !important;", c.primary),
        format!(
            "  --ls-block-ref-link-text-color: {} !important;",
            c.primary
        ),
        format!("  --ls-active-primary-color: {} !important;", c.primary),
        format!("  --ls-active-secondary-color: {hover_surface} !important;"),
        format!("  --ls-border-color: {} !important;", c.outline),
        format!("  --ls-secondary-border-color: {border_soft} !important;"),
        format!("  --ls-tertiary-border-color: {border_soft} !important;"),
        format!("  --ls-guideline-color: {} !important;", c.outline),
        format!("  --ls-selection-background-color: {selected} !important;"),
        format!("  --ls-selection-text-color: {} !important;", c.foreground),
        format!("  --ls-page-checkbox-color: {} !important;", c.primary),
        format!(
            "  --ls-page-checkbox-border-color: {} !important;",
            c.primary
        ),
        format!("  --ls-focus-ring-color: {} !important;", c.primary),
        format!("  --ls-block-highlight-color: {soft_primary} !important;"),
        format!("  --ls-block-bullet-color: {} !important;", c.muted),
        format!(
            "  --ls-block-bullet-active-color: {} !important;",
            c.primary
        ),
        format!(
            "  --ls-block-bullet-border-color: {} !important;",
            c.outline
        ),
        format!("  --ls-block-left-color: {} !important;", c.outline),
        format!(
            "  --ls-block-properties-background-color: {} !important;",
            c.surface
        ),
        format!(
            "  --ls-page-properties-background-color: {} !important;",
            c.surface
        ),
        format!(
            "  --ls-page-inline-code-bg-color: {} !important;",
            c.surface
        ),
        format!(
            "  --ls-page-inline-code-color: {} !important;",
            c.foreground
        ),
        format!(
            "  --ls-table-tr-even-background-color: {} !important;",
            c.surface
        ),
        format!("  --ls-a-chosen-bg: {} !important;", c.surface),
        format!("  --ls-menu-hover-color: {hover_surface} !important;"),
        format!("  --ls-header-button-background: {} !important;", c.surface),
        format!("  --ls-icon-color: {} !important;", c.foreground),
        format!(
            "  --ls-left-sidebar-text-color: {} !important;",
            c.foreground
        ),
        format!(
            "  --ls-left-sidebar-border-color: {} !important;",
            c.outline
        ),
        format!(
            "  --ls-right-sidebar-topbar-color: {} !important;",
            c.surface
        ),
        format!(
            "  --ls-scrollbar-background-color: {} !important;",
            c.background
        ),
        format!(
            "  --ls-scrollbar-foreground-color: {} !important;",
            c.outline
        ),
        format!(
            "  --ls-scrollbar-thumb-hover-color: {} !important;",
            mix(&c.outline, &c.foreground, 0.3)
        ),
        format!("  --ls-search-icon-color: {} !important;", c.muted),
        format!(
            "  --ls-search-icon-hover-color: {} !important;",
            c.foreground
        ),
        format!("  --ls-page-blockquote-bg-color: {} !important;", c.surface),
        format!(
            "  --ls-page-blockquote-border-color: {} !important;",
            c.primary
        ),
        format!("  --ls-page-blockquote-color: {} !important;", c.foreground),
        format!("  --ls-page-mark-bg-color: {} !important;", c.warning),
        format!(
            "  --ls-page-mark-color: {} !important;",
            contrast_on(&c.warning)
        ),
        format!("  --ls-tag-text-color: {} !important;", c.primary),
        "  --ls-tag-text-opacity: 1 !important;".to_string(),
        "  --ls-tag-text-hover-opacity: 1 !important;".to_string(),
        format!(
            "  --ls-warning-background-color: {} !important;",
            mix(&c.warning, &c.background, 0.25)
        ),
        format!("  --ls-warning-text-color: {} !important;", c.warning),
        format!(
            "  --ls-error-background-color: {} !important;",
            mix(&c.error, &c.background, 0.25)
        ),
        format!("  --ls-error-text-color: {} !important;", c.error),
        format!(
            "  --ls-success-background-color: {} !important;",
            mix(&c.success, &c.background, 0.25)
        ),
        format!("  --ls-success-text-color: {} !important;", c.success),
        format!("  --ls-notification-background: {} !important;", c.surface),
        format!(
            "  --ls-notification-text-color: {} !important;",
            c.foreground
        ),
        format!("  --ls-create-button-color: {} !important;", c.primary),
        format!("  --ls-create-button-color-focus: {hover} !important;"),
        format!("  --ls-create-button-color-sm: {} !important;", c.primary),
        format!("  --ls-create-button-color-sm-focus: {hover} !important;"),
        format!("  --ls-bg-quaternary: {quaternary} !important;"),
        format!("  --ls-pie-bg-color: {} !important;", c.surface),
        format!("  --ls-pie-fg-color: {} !important;", c.primary),
    ];
    let grays = [
        c.background.clone(),
        c.surface.clone(),
        mix(&c.surface, &c.foreground, 0.05),
        mix(&c.surface, &c.foreground, 0.11),
        mix(&c.surface, &c.foreground, 0.17),
        mix(&c.surface, &c.foreground, 0.24),
        mix(&c.surface, &c.foreground, 0.32),
        mix(&c.surface, &c.foreground, 0.42),
        c.muted.clone(),
        mix(&c.muted, &c.foreground, 0.35),
        mix(&c.muted, &c.foreground, 0.65),
        c.foreground.clone(),
    ];
    for (index, color) in grays.iter().enumerate() {
        lines.push(format!("  --lx-gray-{index:02}: {color} !important;"));
    }
    let accents = [
        mix(&c.primary, &c.background, 0.86),
        mix(&c.primary, &c.background, 0.76),
        mix(&c.primary, &c.background, 0.66),
        mix(&c.primary, &c.background, 0.56),
        mix(&c.primary, &c.background, 0.46),
        mix(&c.primary, &c.background, 0.36),
        mix(&c.primary, &c.background, 0.26),
        mix(&c.primary, &c.background, 0.16),
        c.primary.clone(),
        mix(&c.primary, &c.foreground, 0.08),
        hover.clone(),
        mix(&c.primary, &c.foreground, 0.30),
    ];
    for (index, color) in accents.iter().enumerate() {
        lines.push(format!(
            "  --lx-accent-{:02}: {color} !important;",
            index + 1
        ));
    }
    if font_enabled(snap) {
        let family: String = snap
            .fonts
            .ui
            .chars()
            .filter(|ch| !ch.is_control() && !matches!(ch, '"' | '\\' | ';' | '}' | '{'))
            .collect();
        lines.push(format!(
            "  --ls-font-family: \"{family}\", sans-serif !important;"
        ));
        lines.push(format!(
            "  --ls-page-text-size: {}px !important;",
            font_px(16, snap.fonts.scale)
        ));
    }
    lines.extend([
        "}".to_string(),
        "html, body {".to_string(),
        format!("  background-color: {} !important;", c.background),
        format!("  color: {} !important;", c.foreground),
        "}".to_string(),
        ".theme-container, #app-container, #main-container, #left-container, main.theme-inner {".to_string(),
        format!("  background-color: {} !important;", c.background),
        format!("  color: {} !important;", c.foreground),
        "}".to_string(),
        ".cp__sidebar-left-layout, .left-sidebar-inner, .cp__right-sidebar, .cp__right-sidebar-inner {".to_string(),
        format!("  background-color: {} !important;", c.surface),
        format!("  color: {} !important;", c.foreground),
        format!("  border-color: {} !important;", c.outline),
        "}".to_string(),
        ".cp__header, #head, .head, .cp__header-inner, .navbar {".to_string(),
        format!("  background-color: {} !important;", c.background),
        format!("  color: {} !important;", c.foreground),
        format!("  border-color: {} !important;", c.outline),
        "}".to_string(),
    ]);
    format!("{}\n", lines.join("\n"))
}
