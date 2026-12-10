//! Lossless Raffi YAML applier.

use super::read::RaffiConfig;
use super::values::RaffiValues;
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
    );
    lines::push_int(&mut changes, "font_size", old.font_size, new.font_size);
    lines::push_text(
        &mut changes,
        "font_family",
        old.font_family.as_deref(),
        new.font_family.as_deref(),
        false,
    );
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
    );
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
    );
    lines::push_text(
        &mut changes,
        "ui_type",
        old.ui_type.as_deref(),
        new.ui_type.as_deref(),
        false,
    );
    lines::push_text(
        &mut changes,
        "default_script_shell",
        old.default_script_shell.as_deref(),
        new.default_script_shell.as_deref(),
        false,
    );
    lines::push_bool(&mut changes, "no_icons", old.no_icons, new.no_icons);
    lines::push_bool(&mut changes, "blur", old.blur, new.blur);
    lines::push_text(
        &mut changes,
        "renderer",
        old.renderer.as_deref(),
        new.renderer.as_deref(),
        false,
    );
    lines::push_text(
        &mut changes,
        "main_view_chips",
        old.main_view_chips.as_deref(),
        new.main_view_chips.as_deref(),
        false,
    );
    lines::push_text(
        &mut changes,
        "clipboard_history",
        old.clipboard_history.as_deref(),
        new.clipboard_history.as_deref(),
        false,
    );
    lines::push_bool(&mut changes, "show_tips", old.show_tips, new.show_tips);
    lines::push_bool(&mut changes, "vim_mode", old.vim_mode, new.vim_mode);
    if changes.is_empty() {
        return Ok(config.source.clone());
    }
    lines::set_keys(&config.source, "general:", ": ", &changes)
}
