//! Lossless Raffi YAML applier.

use super::read::RaffiConfig;
use super::values::{MainView, Preview, PreviewColors, RaffiValues, ThemeColors};
use super::yaml;
use crate::error::Error;
use crate::lines;

/// Render only the changed managed scalars into the original source.
pub fn apply(config: &RaffiConfig, values: &RaffiValues) -> Result<String, Error> {
    let old = &config.values.general;
    let new = &values.general;
    let mut changes = Vec::new();
    lines::push_text(
        &mut changes,
        "theme",
        old.theme.as_deref(),
        new.theme.as_deref(),
        false,
    )?;
    lines::push_int(&mut changes, "font_size", old.font_size, new.font_size);
    lines::push_text(
        &mut changes,
        "font_family",
        old.font_family.as_deref(),
        new.font_family.as_deref(),
        false,
    )?;
    lines::push_int(
        &mut changes,
        "window_width",
        old.window_width,
        new.window_width,
    );
    lines::push_int(
        &mut changes,
        "window_height",
        old.window_height,
        new.window_height,
    );
    lines::push_int(&mut changes, "padding", old.padding, new.padding);
    lines::push_float(&mut changes, "opacity", old.opacity, new.opacity);
    lines::push_bool(
        &mut changes,
        "show_preview",
        old.show_preview,
        new.show_preview,
    );
    lines::push_bool(
        &mut changes,
        "close_on_action",
        old.close_on_action,
        new.close_on_action,
    );
    lines::push_text(
        &mut changes,
        "launch",
        old.launch.as_deref(),
        new.launch.as_deref(),
        false,
    )?;
    lines::push_bool(
        &mut changes,
        "raise_running",
        old.raise_running,
        new.raise_running,
    );
    lines::push_int(
        &mut changes,
        "max_history",
        old.max_history,
        new.max_history,
    );
    lines::push_text(
        &mut changes,
        "sort_mode",
        old.sort_mode.as_deref(),
        new.sort_mode.as_deref(),
        false,
    )?;
    lines::push_text(
        &mut changes,
        "ui_type",
        old.ui_type.as_deref(),
        new.ui_type.as_deref(),
        false,
    )?;
    lines::push_text(
        &mut changes,
        "default_script_shell",
        old.default_script_shell.as_deref(),
        new.default_script_shell.as_deref(),
        false,
    )?;
    lines::push_bool(&mut changes, "no_icons", old.no_icons, new.no_icons);
    lines::push_bool(&mut changes, "blur", old.blur, new.blur);
    lines::push_text(
        &mut changes,
        "renderer",
        old.renderer.as_deref(),
        new.renderer.as_deref(),
        false,
    )?;
    lines::push_text(
        &mut changes,
        "main_view_chips",
        old.main_view_chips.as_deref(),
        new.main_view_chips.as_deref(),
        false,
    )?;
    lines::push_text(
        &mut changes,
        "clipboard_history",
        old.clipboard_history.as_deref(),
        new.clipboard_history.as_deref(),
        false,
    )?;
    lines::push_bool(&mut changes, "show_tips", old.show_tips, new.show_tips);
    lines::push_bool(&mut changes, "vim_mode", old.vim_mode, new.vim_mode);
    let mut source = if changes.is_empty() {
        config.source.clone()
    } else {
        let prepared = yaml::prepare_top_block(&config.source, "general")?;
        lines::set_keys(&prepared, "general:", ": ", &changes)?
    };
    source = apply_theme_colors(&source, old, new)?;
    source = apply_preview(&source, old, new)?;
    source = apply_lists(&source, old, new)?;
    if config.values.web_searches != values.web_searches {
        source = super::websearch::replace(&source, &values.web_searches)?;
    }
    let reparsed = RaffiConfig::parse(source.clone())?;
    if reparsed.values() != &normalized(values) {
        return Err(Error::Invalid(
            "applied Raffi YAML did not preserve managed values".to_owned(),
        ));
    }
    Ok(source)
}

fn normalized(values: &RaffiValues) -> RaffiValues {
    let mut values = values.clone();
    let general = &mut values.general;
    if general
        .theme_colors
        .as_ref()
        .is_some_and(|colors| *colors == ThemeColors::default())
    {
        general.theme_colors = None;
    }
    let empty_preview = if let Some(preview) = general.preview.as_mut() {
        if preview
            .colors
            .as_ref()
            .is_some_and(|colors| *colors == PreviewColors::default())
        {
            preview.colors = None;
        }
        *preview == Preview::default()
    } else {
        false
    };
    if empty_preview {
        general.preview = None;
    }
    if general
        .main_view
        .as_ref()
        .is_some_and(|view| *view == MainView::default())
    {
        general.main_view = None;
    }
    values
}

fn apply_text(
    source: &str,
    path: &[&str],
    old: Option<&str>,
    new: Option<&str>,
) -> Result<String, Error> {
    if old == new {
        return Ok(source.to_owned());
    }
    let rendered = new.map(lines::render_string).transpose()?;
    yaml::set(source, path, rendered.as_deref())
}

fn apply_number(
    source: &str,
    path: &[&str],
    old: Option<f64>,
    new: Option<f64>,
) -> Result<String, Error> {
    if old == new {
        return Ok(source.to_owned());
    }
    let rendered = new.map(|value| value.to_string());
    yaml::set(source, path, rendered.as_deref())
}

fn apply_theme_colors(
    source: &str,
    old: &super::values::RaffiGeneral,
    new: &super::values::RaffiGeneral,
) -> Result<String, Error> {
    let old = old.theme_colors.as_ref();
    let new = new.theme_colors.as_ref();
    let mut source = source.to_owned();
    for (key, old, new) in [
        (
            "bg_base",
            old.and_then(|c| c.bg_base.as_deref()),
            new.and_then(|c| c.bg_base.as_deref()),
        ),
        (
            "bg_input",
            old.and_then(|c| c.bg_input.as_deref()),
            new.and_then(|c| c.bg_input.as_deref()),
        ),
        (
            "accent",
            old.and_then(|c| c.accent.as_deref()),
            new.and_then(|c| c.accent.as_deref()),
        ),
        (
            "accent_hover",
            old.and_then(|c| c.accent_hover.as_deref()),
            new.and_then(|c| c.accent_hover.as_deref()),
        ),
        (
            "text_main",
            old.and_then(|c| c.text_main.as_deref()),
            new.and_then(|c| c.text_main.as_deref()),
        ),
        (
            "text_muted",
            old.and_then(|c| c.text_muted.as_deref()),
            new.and_then(|c| c.text_muted.as_deref()),
        ),
        (
            "selection_bg",
            old.and_then(|c| c.selection_bg.as_deref()),
            new.and_then(|c| c.selection_bg.as_deref()),
        ),
        (
            "border",
            old.and_then(|c| c.border.as_deref()),
            new.and_then(|c| c.border.as_deref()),
        ),
    ] {
        source = apply_text(&source, &["general", "theme_colors", key], old, new)?;
    }
    Ok(source)
}

fn apply_preview(
    source: &str,
    old: &super::values::RaffiGeneral,
    new: &super::values::RaffiGeneral,
) -> Result<String, Error> {
    let old_preview = old.preview.as_ref();
    let new_preview = new.preview.as_ref();
    let mut source = source.to_owned();
    source = apply_number(
        &source,
        &["general", "preview", "font_size"],
        old_preview.and_then(|p| p.font_size).map(|v| v as f64),
        new_preview.and_then(|p| p.font_size).map(|v| v as f64),
    )?;
    source = apply_text(
        &source,
        &["general", "preview", "font_family"],
        old_preview.and_then(|p| p.font_family.as_deref()),
        new_preview.and_then(|p| p.font_family.as_deref()),
    )?;
    source = apply_text(
        &source,
        &["general", "preview", "mono_font_family"],
        old_preview.and_then(|p| p.mono_font_family.as_deref()),
        new_preview.and_then(|p| p.mono_font_family.as_deref()),
    )?;
    source = apply_number(
        &source,
        &["general", "preview", "width_percent"],
        old_preview.and_then(|p| p.width_percent),
        new_preview.and_then(|p| p.width_percent),
    )?;
    for (key, old, new) in [
        (
            "bg",
            old_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.bg.as_deref()),
            new_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.bg.as_deref()),
        ),
        (
            "bg_block",
            old_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.bg_block.as_deref()),
            new_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.bg_block.as_deref()),
        ),
        (
            "text_main",
            old_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.text_main.as_deref()),
            new_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.text_main.as_deref()),
        ),
        (
            "text_muted",
            old_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.text_muted.as_deref()),
            new_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.text_muted.as_deref()),
        ),
        (
            "accent",
            old_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.accent.as_deref()),
            new_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.accent.as_deref()),
        ),
        (
            "border",
            old_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.border.as_deref()),
            new_preview
                .and_then(|p| p.colors.as_ref())
                .and_then(|c| c.border.as_deref()),
        ),
    ] {
        source = apply_text(&source, &["general", "preview", "colors", key], old, new)?;
    }
    Ok(source)
}

fn apply_lists(
    source: &str,
    old: &super::values::RaffiGeneral,
    new: &super::values::RaffiGeneral,
) -> Result<String, Error> {
    let mut source = source.to_owned();
    if old.fallbacks != new.fallbacks {
        source = yaml::set_list(&source, &["general", "fallbacks"], &new.fallbacks)?;
    }
    if old.terminal_classes != new.terminal_classes {
        source = yaml::set_list(
            &source,
            &["general", "terminal_classes"],
            &new.terminal_classes,
        )?;
    }
    let old_view = old.main_view.as_ref();
    let new_view = new.main_view.as_ref();
    let old_entries = old_view
        .map(|view| view.entries.as_slice())
        .unwrap_or_default();
    let new_entries = new_view
        .map(|view| view.entries.as_slice())
        .unwrap_or_default();
    let old_exclude = old_view
        .map(|view| view.exclude.as_slice())
        .unwrap_or_default();
    let new_exclude = new_view
        .map(|view| view.exclude.as_slice())
        .unwrap_or_default();
    if old_entries != new_entries {
        if new_entries.is_empty() {
            source = yaml::set(&source, &["general", "main_view", "entries"], None)?;
        } else {
            source = yaml::set_list(&source, &["general", "main_view", "entries"], new_entries)?;
        }
    }
    if old_exclude != new_exclude {
        if new_exclude.is_empty() {
            source = yaml::set(&source, &["general", "main_view", "exclude"], None)?;
        } else {
            source = yaml::set_list(&source, &["general", "main_view", "exclude"], new_exclude)?;
        }
    }
    Ok(source)
}
