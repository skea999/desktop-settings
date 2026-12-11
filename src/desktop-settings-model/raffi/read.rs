//! Lossless Raffi YAML reader for the managed scalar subset.

use super::values::{MainView, Preview, PreviewColors, RaffiGeneral, RaffiValues, ThemeColors};
use super::yaml;
use crate::error::Error;
use crate::lines;

/// Parsed Raffi source plus typed values.
#[derive(Debug, Clone)]
pub struct RaffiConfig {
    pub(crate) source: String,
    pub(crate) values: RaffiValues,
}

impl RaffiConfig {
    /// Parse the managed scalars from `raffi.yaml`.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        if lines::find_block(&lines::split(&source).0, "general:").is_none() {
            return Err(Error::Invalid("missing general: mapping".to_owned()));
        }
        let raw = |key: &str| lines::read(&source, "general:", key);
        let general = RaffiGeneral {
            theme: lines::text_value(raw("theme")),
            font_size: lines::int_value(raw("font_size"))?,
            font_family: lines::text_value(raw("font_family")),
            window_width: lines::int_value(raw("window_width"))?,
            window_height: lines::int_value(raw("window_height"))?,
            padding: lines::int_value(raw("padding"))?,
            opacity: lines::float_value(raw("opacity"))?,
            show_preview: lines::bool_value(raw("show_preview"))?,
            close_on_action: lines::bool_value(raw("close_on_action"))?,
            launch: lines::text_value(raw("launch")),
            raise_running: lines::bool_value(raw("raise_running"))?,
            max_history: lines::int_value(raw("max_history"))?,
            sort_mode: lines::text_value(raw("sort_mode")),
            ui_type: lines::text_value(raw("ui_type")),
            default_script_shell: lines::text_value(raw("default_script_shell")),
            no_icons: lines::bool_value(raw("no_icons"))?,
            blur: lines::bool_value(raw("blur"))?,
            renderer: lines::text_value(raw("renderer")),
            main_view_chips: lines::text_value(raw("main_view_chips")),
            clipboard_history: lines::text_value(raw("clipboard_history")),
            show_tips: lines::bool_value(raw("show_tips"))?,
            vim_mode: lines::bool_value(raw("vim_mode"))?,
            theme_colors: theme_colors(&source),
            preview: preview(&source),
            main_view: main_view(&source),
            fallbacks: yaml::get_list(&source, &["general", "fallbacks"]),
            terminal_classes: yaml::get_list(&source, &["general", "terminal_classes"]),
        };
        let web_searches = super::websearch::parse(&source);
        Ok(Self {
            source,
            values: RaffiValues {
                general,
                web_searches,
            },
        })
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn values(&self) -> &RaffiValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> RaffiValues {
        self.values
    }
}

fn theme_colors(source: &str) -> Option<ThemeColors> {
    let get = |key: &str| {
        yaml::get(source, &["general", "theme_colors", key]).map(|value| lines::unquote(&value))
    };
    let colors = ThemeColors {
        bg_base: get("bg_base"),
        bg_input: get("bg_input"),
        accent: get("accent"),
        accent_hover: get("accent_hover"),
        text_main: get("text_main"),
        text_muted: get("text_muted"),
        selection_bg: get("selection_bg"),
        border: get("border"),
    };
    (colors != ThemeColors::default()).then_some(colors)
}

fn preview(source: &str) -> Option<Preview> {
    let get = |key: &str| {
        yaml::get(source, &["general", "preview", key]).map(|value| lines::unquote(&value))
    };
    let colors = |key: &str| {
        yaml::get(source, &["general", "preview", "colors", key])
            .map(|value| lines::unquote(&value))
    };
    let preview = Preview {
        font_size: lines::int_value(get("font_size")).ok().flatten(),
        font_family: get("font_family"),
        mono_font_family: get("mono_font_family"),
        width_percent: lines::float_value(get("width_percent")).ok().flatten(),
        colors: {
            let colors = PreviewColors {
                bg: colors("bg"),
                bg_block: colors("bg_block"),
                text_main: colors("text_main"),
                text_muted: colors("text_muted"),
                accent: colors("accent"),
                border: colors("border"),
            };
            (colors != PreviewColors::default()).then_some(colors)
        },
    };
    (preview != Preview::default()).then_some(preview)
}

fn main_view(source: &str) -> Option<MainView> {
    let entries = yaml::get_list(source, &["general", "main_view", "entries"]);
    let exclude = yaml::get_list(source, &["general", "main_view", "exclude"]);
    (!entries.is_empty() || !exclude.is_empty()).then_some(MainView { entries, exclude })
}
