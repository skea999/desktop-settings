//! LibreOffice target: merge a palette-driven custom `ColorScheme` into the
//! user's `registrymodifications.xcu` without disturbing foreign items.
//!
//! LibreOffice stores user configuration overrides as `<item>` elements in
//! an `<oor:items>` XML document. Our entries live between XML comment
//! markers so repeated applies replace only what we own; every byte outside
//! the marker block (comments, unrelated items, user color schemes) passes
//! through untouched.

use std::path::PathBuf;

use super::apply::Applied;
use super::color::{contrast_on, mix, normalize_hex, without_alpha};
use super::write::{read_under_home, write_under_home};
use super::{ThemeRoots, ThemeSnapshot, ThemingError, font_enabled, font_point};

const BEGIN: &str = "<!-- desktop-settings-theme begin -->";
const END: &str = "<!-- desktop-settings-theme end -->";
const WRITTEN_MARKER: &str = "<!-- Written by desktop-settings (uniform theming) -->";
const ROOT_CLOSE: &str = "</oor:items>";
const SCHEME_PREFIX: &str = "desktop-settings-";
const MAX_SCHEME_NAME: usize = 160;

const NATIVE_PROFILE_DIR: &str = "libreoffice/4/user";
const FLATPAK_PROFILE_DIR: &str = "config/libreoffice/4/user";
const LEGACY_FLATPAK_PROFILE_DIR: &str = ".config/libreoffice/4/user";

/// Native LibreOffice profile under the resolved XDG config root.
pub(super) fn native_profile_dir(roots: &ThemeRoots) -> PathBuf {
    roots.config_home.join(NATIVE_PROFILE_DIR)
}

/// Flatpak LibreOffice profile under the app sandbox home.
pub(super) fn flatpak_profile_dir(roots: &ThemeRoots) -> PathBuf {
    roots
        .home
        .join(".var/app/org.libreoffice.LibreOffice")
        .join(FLATPAK_PROFILE_DIR)
}

fn legacy_flatpak_profile_dir(roots: &ThemeRoots) -> PathBuf {
    roots
        .home
        .join(".var/app/org.libreoffice.LibreOffice")
        .join(LEGACY_FLATPAK_PROFILE_DIR)
}

/// Available profile paths (existing profile directories only).
pub(super) fn profile_dirs(roots: &ThemeRoots) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for path in [
        native_profile_dir(roots),
        flatpak_profile_dir(roots),
        legacy_flatpak_profile_dir(roots),
    ] {
        if path.is_dir() && !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

/// Write the custom color scheme into every present LibreOffice profile.
pub(super) fn write(roots: &ThemeRoots, snap: &ThemeSnapshot) -> Result<Applied, ThemingError> {
    let profiles = profile_dirs(roots);
    if profiles.is_empty() {
        return Ok(Applied::Kept(
            "no LibreOffice profile (~/.config/libreoffice/4/user); skipped".to_string(),
        ));
    }
    let block = render_block(snap)?;
    let native = native_profile_dir(roots);
    let flatpak = flatpak_profile_dir(roots);
    let legacy_flatpak = legacy_flatpak_profile_dir(roots);
    let mut written = 0usize;
    let mut wrote_flatpak = false;
    for profile in &profiles {
        let path = profile.join("registrymodifications.xcu");
        let root = if profile == &native {
            &roots.config_home
        } else if profile == &flatpak || profile == &legacy_flatpak {
            &roots.home
        } else {
            return Err(ThemingError::Invalid(
                "unexpected LibreOffice profile path".to_string(),
            ));
        };
        let existing = read_under_home(root, &path)?;
        let merged = merge_registry(&existing, &block)?;
        write_under_home(root, &path, merged.as_bytes())?;
        written += 1;
        if profile == &flatpak || profile == &legacy_flatpak {
            wrote_flatpak = true;
        }
    }
    let scheme = color_scheme_name(snap)?;
    let layout = if profiles.len() == 1 && wrote_flatpak {
        "Flatpak profile"
    } else if profiles.len() > 1 {
        "native + Flatpak profiles"
    } else {
        "profile"
    };
    Ok(Applied::Wrote(format!(
        "LibreOffice registrymodifications.xcu {scheme} written ({written} {layout})"
    )))
}

/// Escaped text safe for XML element content and attribute values.
pub(super) fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn color_scheme_name(snap: &ThemeSnapshot) -> Result<String, ThemingError> {
    let name = format!("{SCHEME_PREFIX}{}", snap.name);
    if name.is_empty()
        || name.len() > MAX_SCHEME_NAME
        || name.trim() != name
        || name.bytes().any(|b| b.is_ascii_control())
    {
        return Err(ThemingError::Invalid(
            "invalid LibreOffice color scheme name".to_string(),
        ));
    }
    Ok(name)
}

/// `#rrggbb[aa]` -> LibreOffice decimal RGB integer (alpha ignored).
fn color_value(hex: &str) -> Result<u32, ThemingError> {
    let normalized = normalize_hex(hex)?;
    if !matches!(normalized.len(), 7 | 9) {
        return Err(ThemingError::Invalid(
            "invalid LibreOffice color value".to_string(),
        ));
    }
    let rgb = without_alpha(&normalized);
    let body = rgb.trim_start_matches('#');
    u32::from_str_radix(body, 16)
        .map_err(|_| ThemingError::Invalid("invalid LibreOffice color value".to_string()))
}

struct ColorEntry {
    name: &'static str,
    color: u32,
    visible: Option<bool>,
}

fn push_color(
    entries: &mut Vec<ColorEntry>,
    name: &'static str,
    hex: &str,
    visible: Option<bool>,
) -> Result<(), ThemingError> {
    entries.push(ColorEntry {
        name,
        color: color_value(hex)?,
        visible,
    });
    Ok(())
}

fn palette_entries(snap: &ThemeSnapshot) -> Result<Vec<ColorEntry>, ThemingError> {
    let c = &snap.colors;
    let visited = mix(&c.primary, &c.foreground, 0.4);
    let disabled_bg = mix(&c.background, &c.foreground, 0.5);
    let shadow = mix(&c.background, &c.foreground, 0.08);
    let subtle = mix(&c.background, &c.surface, 0.5);
    let on_primary = contrast_on(&c.primary);
    let mut entries = Vec::new();
    for (name, hex, visible) in [
        ("DocColor", c.surface.as_str(), None),
        ("DocBoundaries", c.outline.as_str(), None),
        ("AppBackground", c.background.as_str(), None),
        ("TableBoundaries", c.outline.as_str(), None),
        ("FontColor", c.foreground.as_str(), None),
        ("Links", c.primary.as_str(), Some(true)),
        ("LinksVisited", visited.as_str(), Some(true)),
        ("Spell", c.error.as_str(), None),
        ("Grammar", c.warning.as_str(), None),
        ("SmartTags", c.primary.as_str(), None),
        ("Shadow", shadow.as_str(), Some(true)),
        ("WriterTextGrid", c.outline.as_str(), None),
        ("WriterFieldShadings", c.outline.as_str(), Some(true)),
        ("WriterIdxShadings", c.outline.as_str(), Some(true)),
        ("WriterDirectCursor", c.primary.as_str(), Some(true)),
        ("WriterScriptIndicator", c.primary.as_str(), None),
        ("WriterSectionBoundaries", c.outline.as_str(), None),
        ("WriterHeaderFooterMark", c.outline.as_str(), None),
        ("WriterPageBreaks", c.primary.as_str(), None),
        ("WriterNonPrintChars", c.muted.as_str(), None),
        ("HTMLSGML", c.primary.as_str(), None),
        ("HTMLComment", c.muted.as_str(), None),
        ("HTMLKeyword", c.primary.as_str(), None),
        ("HTMLUnknown", c.error.as_str(), None),
        ("CalcGrid", c.outline.as_str(), None),
        ("CalcCellFocus", c.primary.as_str(), None),
        ("CalcPageBreak", c.primary.as_str(), None),
        ("CalcPageBreakManual", c.primary.as_str(), None),
        ("CalcPageBreakAutomatic", c.outline.as_str(), None),
        ("CalcHiddenColRow", c.foreground.as_str(), Some(false)),
        ("CalcTextOverflow", c.warning.as_str(), Some(true)),
        ("CalcComments", c.warning.as_str(), None),
        ("CalcDetective", c.primary.as_str(), None),
        ("CalcDetectiveError", c.error.as_str(), None),
        ("CalcReference", c.primary.as_str(), None),
        ("CalcNotesBackground", c.surface.as_str(), None),
        ("CalcValue", c.foreground.as_str(), None),
        ("CalcFormula", c.foreground.as_str(), None),
        ("CalcText", c.foreground.as_str(), None),
        ("CalcProtectedBackground", c.surface.as_str(), None),
        ("DrawGrid", c.outline.as_str(), Some(true)),
        ("Author1", c.primary.as_str(), None),
        ("Author2", c.success.as_str(), None),
        ("Author3", c.warning.as_str(), None),
        ("Author4", c.error.as_str(), None),
        ("Author5", c.secondary.as_str(), None),
        ("Author6", c.outline.as_str(), None),
        ("Author7", c.muted.as_str(), None),
        ("Author8", subtle.as_str(), None),
        ("Author9", c.surface.as_str(), None),
        ("BASICEditor", c.background.as_str(), None),
        ("BASICIdentifier", c.foreground.as_str(), None),
        ("BASICComment", c.muted.as_str(), None),
        ("BASICNumber", c.warning.as_str(), None),
        ("BASICString", c.success.as_str(), None),
        ("BASICOperator", c.primary.as_str(), None),
        ("BASICKeyword", c.primary.as_str(), None),
        ("BASICError", c.error.as_str(), None),
        ("SQLIdentifier", c.foreground.as_str(), None),
        ("SQLNumber", c.warning.as_str(), None),
        ("SQLString", c.success.as_str(), None),
        ("SQLOperator", c.primary.as_str(), None),
        ("SQLKeyword", c.primary.as_str(), None),
        ("SQLParameter", c.secondary.as_str(), None),
        ("SQLComment", c.muted.as_str(), None),
        ("WindowColor", c.background.as_str(), None),
        ("WindowTextColor", c.foreground.as_str(), None),
        ("BaseColor", c.surface.as_str(), None),
        ("ButtonColor", c.background.as_str(), None),
        ("ButtonTextColor", c.foreground.as_str(), None),
        ("AccentColor", c.primary.as_str(), None),
        ("DisabledColor", disabled_bg.as_str(), None),
        ("DisabledTextColor", c.muted.as_str(), None),
        ("ShadowColor", c.outline.as_str(), None),
        ("SeparatorColor", c.outline.as_str(), None),
        ("FaceColor", c.background.as_str(), None),
        ("ActiveColor", c.primary.as_str(), None),
        ("ActiveTextColor", on_primary.as_str(), None),
        ("ActiveBorderColor", c.primary.as_str(), None),
        ("FieldColor", c.surface.as_str(), None),
        ("MenuBarColor", c.background.as_str(), None),
        ("MenuBarTextColor", c.foreground.as_str(), None),
        ("MenuBarHighlightColor", c.primary.as_str(), None),
        ("MenuBarHighlightTextColor", on_primary.as_str(), None),
        ("MenuColor", c.surface.as_str(), None),
        ("MenuTextColor", c.foreground.as_str(), None),
        ("MenuHighlightColor", c.primary.as_str(), None),
        ("MenuHighlightTextColor", on_primary.as_str(), None),
        ("MenuBorderColor", c.outline.as_str(), None),
        ("InactiveColor", c.background.as_str(), None),
        ("InactiveTextColor", c.muted.as_str(), None),
        ("InactiveBorderColor", c.outline.as_str(), None),
    ] {
        push_color(&mut entries, name, hex, visible)?;
    }
    Ok(entries)
}

fn render_block(snap: &ThemeSnapshot) -> Result<String, ThemingError> {
    let scheme = color_scheme_name(snap)?;
    let escaped_scheme = escape_xml(&scheme);
    let entries = palette_entries(snap)?;
    let mut lines = vec![BEGIN.to_string(), WRITTEN_MARKER.to_string()];
    if font_enabled(snap) {
        let family = escape_xml(&snap.fonts.ui);
        let point = font_point(snap.fonts.scale);
        for prop in ["Standard", "Heading", "List", "Caption", "Index"] {
            lines.push(format!(
                "<item oor:path=\"/org.openoffice.Office.Writer/DefaultFont\"><prop oor:name=\"{prop}\" oor:op=\"fuse\"><value>{family}</value></prop></item>"
            ));
            lines.push(format!(
                "<item oor:path=\"/org.openoffice.Office.Writer/DefaultFont\"><prop oor:name=\"{prop}Height\" oor:op=\"fuse\"><value>{point}</value></prop></item>"
            ));
        }
    }
    // LibreOffice ships `LibreOfficeTheme=0` (disabled) by default; without
    // enabling it the selected ColorScheme is never fed into GTK/Qt colors.
    lines.push(
        "<item oor:path=\"/org.openoffice.Office.Common/Appearance\"><prop oor:name=\"LibreOfficeTheme\" oor:op=\"fuse\"><value>1</value></prop></item>"
            .to_string(),
    );
    let appearance = if snap.dark { 2 } else { 1 };
    lines.push(format!(
        "<item oor:path=\"/org.openoffice.Office.Common/Appearance\"><prop oor:name=\"ApplicationAppearance\" oor:op=\"fuse\"><value>{appearance}</value></prop></item>"
    ));
    lines.push(format!(
        "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme\"><prop oor:name=\"CurrentColorScheme\" oor:op=\"fuse\"><value>{escaped_scheme}</value></prop></item>"
    ));
    lines.push(format!(
        "<item oor:path=\"/org.openoffice.Office.UI/ColorScheme/ColorSchemes\"><node oor:name=\"{escaped_scheme}\" oor:op=\"replace\">"
    ));
    for entry in entries {
        let visible = match entry.visible {
            Some(value) => format!(
                "<prop oor:name=\"IsVisible\" oor:op=\"fuse\"><value>{value}</value></prop>"
            ),
            None => String::new(),
        };
        lines.push(format!(
            "<node oor:name=\"{}\"><prop oor:name=\"Color\" oor:op=\"fuse\"><value>{}</value></prop>{visible}</node>",
            entry.name, entry.color
        ));
    }
    lines.push("</node></item>".to_string());
    lines.push(END.to_string());
    Ok(lines.join("\n"))
}

fn minimal_xcu(block: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n{block}\n{ROOT_CLOSE}\n"
    )
}

struct RootInfo {
    open_start: usize,
    open_end: usize,
    self_closing: bool,
}

fn find_tag_end(xml: &str, start: usize) -> Result<usize, ThemingError> {
    let mut quote: Option<char> = None;
    for (offset, ch) in xml[start..].char_indices() {
        match ch {
            '"' | '\'' if quote.is_none() => quote = Some(ch),
            current if quote == Some(current) => quote = None,
            '>' if quote.is_none() => return Ok(start + offset + 1),
            _ => {}
        }
    }
    Err(ThemingError::Invalid(
        "unterminated XML tag in LibreOffice registry".to_string(),
    ))
}

fn find_until(xml: &str, start: usize, needle: &str) -> Result<usize, ThemingError> {
    xml[start..].find(needle).map_or_else(
        || {
            Err(ThemingError::Invalid(format!(
                "unterminated XML construct in LibreOffice registry (missing {needle})"
            )))
        },
        |offset| Ok(start + offset + needle.len()),
    )
}

#[derive(Clone, Copy)]
enum TagKind {
    Start { self_closing: bool },
    End,
}

struct XmlTag<'a> {
    start: usize,
    end: usize,
    name: &'a str,
    kind: TagKind,
}

/// Find the next XML start/end tag, skipping comments, CDATA, processing
/// instructions, declarations, and character data.
fn next_tag(xml: &str, from: usize) -> Result<Option<XmlTag<'_>>, ThemingError> {
    let bytes = xml.as_bytes();
    let mut index = from;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        let rest = &xml[index..];
        if rest.starts_with("<!--") {
            index = find_until(xml, index + 4, "-->")?;
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            index = find_until(xml, index + 9, "]]>")?;
            continue;
        }
        if rest.starts_with("<?") {
            index = find_until(xml, index + 2, "?>")?;
            continue;
        }
        if rest.starts_with("<!") {
            index = find_tag_end(xml, index)?;
            continue;
        }
        if rest.starts_with("</") {
            let end = find_tag_end(xml, index)?;
            let inside = xml[index + 2..end - 1].trim();
            let name_end = inside.find(char::is_whitespace).unwrap_or(inside.len());
            return Ok(Some(XmlTag {
                start: index,
                end,
                name: &inside[..name_end],
                kind: TagKind::End,
            }));
        }
        let end = find_tag_end(xml, index)?;
        let inside = &xml[index + 1..end - 1];
        let trimmed = inside.trim_end();
        let self_closing = trimmed.ends_with('/');
        let body = if self_closing {
            &trimmed[..trimmed.len() - 1]
        } else {
            trimmed
        };
        let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
        return Ok(Some(XmlTag {
            start: index,
            end,
            name: &body[..name_end],
            kind: TagKind::Start { self_closing },
        }));
    }
    Ok(None)
}

fn find_root(xml: &str) -> Result<RootInfo, ThemingError> {
    let tag = next_tag(xml, 0)?.ok_or_else(|| {
        ThemingError::Invalid("LibreOffice registry has no <oor:items> root".to_string())
    })?;
    match tag.kind {
        TagKind::End => Err(ThemingError::Invalid(
            "LibreOffice registry has a closing tag before its root".to_string(),
        )),
        TagKind::Start { self_closing } => {
            if tag.name != "oor:items" {
                return Err(ThemingError::Invalid(format!(
                    "unexpected LibreOffice registry root element `{}`",
                    tag.name
                )));
            }
            Ok(RootInfo {
                open_start: tag.start,
                open_end: tag.end,
                self_closing,
            })
        }
    }
}

fn find_root_close(xml: &str, from: usize) -> Result<Option<(usize, usize)>, ThemingError> {
    let mut index = from;
    while let Some(tag) = next_tag(xml, index)? {
        if matches!(tag.kind, TagKind::End) && tag.name == "oor:items" {
            return Ok(Some((tag.start, tag.end)));
        }
        index = tag.end;
    }
    Ok(None)
}

/// Replace all marker-owned blocks with `block`, or inject one before the root
/// close tag. Returns an error (without writing anything) on malformed roots
/// or unbalanced markers so an existing registry is never corrupted.
fn merge_registry(existing: &str, block: &str) -> Result<String, ThemingError> {
    if existing.trim().is_empty() {
        return Ok(minimal_xcu(block));
    }
    if existing.contains('\0') {
        return Err(ThemingError::Invalid(
            "LibreOffice registry contains NUL bytes".to_string(),
        ));
    }
    let root = find_root(existing)?;
    if root.self_closing {
        if existing.contains(BEGIN) || existing.contains(END) {
            return Err(ThemingError::Invalid(
                "LibreOffice registry markers outside root".to_string(),
            ));
        }
        if find_root_close(existing, root.open_end)?.is_some() {
            return Err(ThemingError::Invalid(
                "LibreOffice registry has self-closing root and closing tag".to_string(),
            ));
        }
        let raw_open = &existing[root.open_start..root.open_end];
        let open = format!("{}>", raw_open[..raw_open.len() - 2].trim_end());
        let mut out = String::new();
        out.push_str(&existing[..root.open_start]);
        out.push_str(&open);
        out.push('\n');
        out.push_str(block);
        out.push('\n');
        out.push_str(ROOT_CLOSE);
        out.push_str(&existing[root.open_end..]);
        return Ok(out);
    }
    let Some((close_start, _close_end)) = find_root_close(existing, root.open_end)? else {
        return Err(ThemingError::Invalid(
            "LibreOffice registry is missing </oor:items>".to_string(),
        ));
    };
    let ranges = marker_ranges(existing, root.open_end, close_start)?;
    if let Some(first) = ranges.first().copied() {
        let mut out = String::new();
        out.push_str(&existing[..first.0]);
        out.push_str(block);
        let mut cursor = first.1;
        for (start, end) in ranges.into_iter().skip(1) {
            out.push_str(&existing[cursor..start]);
            cursor = end;
        }
        out.push_str(&existing[cursor..]);
        return Ok(out);
    }
    let mut out = String::new();
    out.push_str(&existing[..close_start]);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(block);
    out.push('\n');
    out.push_str(&existing[close_start..]);
    Ok(out)
}

fn marker_ranges(
    xml: &str,
    root_body_start: usize,
    root_body_end: usize,
) -> Result<Vec<(usize, usize)>, ThemingError> {
    let region = &xml[root_body_start..root_body_end];
    let mut ranges = Vec::new();
    let mut index = 0usize;
    loop {
        let Some(begin_rel) = region[index..].find(BEGIN) else {
            if region[index..].contains(END) {
                return Err(ThemingError::Invalid(
                    "LibreOffice registry has an end marker without begin".to_string(),
                ));
            }
            break;
        };
        let begin = index + begin_rel;
        if region[index..begin].contains(END) {
            return Err(ThemingError::Invalid(
                "LibreOffice registry has an end marker without begin".to_string(),
            ));
        }
        let after_begin = begin + BEGIN.len();
        let Some(end_rel) = region[after_begin..].find(END) else {
            return Err(ThemingError::Invalid(
                "LibreOffice registry has an unterminated marker block".to_string(),
            ));
        };
        let end = after_begin + end_rel + END.len();
        ranges.push((root_body_start + begin, root_body_start + end));
        index = end;
    }
    // Reject markers found outside the root element.
    if xml[..root_body_start].contains(BEGIN)
        || xml[..root_body_start].contains(END)
        || xml[root_body_end..].contains(BEGIN)
        || xml[root_body_end..].contains(END)
    {
        return Err(ThemingError::Invalid(
            "LibreOffice registry markers outside root".to_string(),
        ));
    }
    Ok(ranges)
}
