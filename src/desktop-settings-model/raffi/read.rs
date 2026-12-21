//! Lossless Raffi YAML reader for the managed scalar subset.

use super::values::{MainView, Preview, PreviewColors, RaffiGeneral, RaffiValues, ThemeColors};
use super::yaml;
use crate::error::Error;
use yaml_rust2::yaml::{Hash, Yaml};

/// Parsed Raffi source plus typed values.
#[derive(Debug, Clone)]
pub struct RaffiConfig {
    pub(crate) source: String,
    pub(crate) values: RaffiValues,
}

impl RaffiConfig {
    /// Parse the managed values from `raffi.yaml` using a real YAML parser.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        yaml::reject_flow_mappings(&source)?;
        yaml::reject_block_scalars(&source)?;
        let document = yaml::parse_document(&source)?;
        let root = document
            .as_hash()
            .ok_or_else(|| Error::Invalid("YAML root must be a mapping".to_owned()))?;
        validate_version(root)?;
        let addons = yaml::optional_hash(root, "addons", "config")?;
        if let Some(addons) = addons {
            validate_addons(addons)?;
        }
        let empty = Hash::new();
        let general = match yaml::lookup(root, "general") {
            None => return Err(Error::Invalid("missing general: mapping".to_owned())),
            Some(Yaml::Hash(map)) => map,
            Some(Yaml::Null) => &empty,
            Some(other) => {
                return Err(Error::Invalid(format!(
                    "general must be a mapping, found {}",
                    yaml::type_name(other)
                )));
            }
        };
        let context = "general";
        let general_values = RaffiGeneral {
            theme: yaml::optional_string(general, "theme", context)?,
            font_size: yaml::optional_u64(general, "font_size", context)?,
            font_family: yaml::optional_string(general, "font_family", context)?,
            window_width: yaml::optional_u64(general, "window_width", context)?,
            window_height: yaml::optional_u64(general, "window_height", context)?,
            padding: yaml::optional_u64(general, "padding", context)?,
            opacity: yaml::optional_f64(general, "opacity", context)?,
            show_preview: yaml::optional_bool(general, "show_preview", context)?,
            close_on_action: yaml::optional_bool(general, "close_on_action", context)?,
            launch: yaml::optional_string(general, "launch", context)?,
            raise_running: yaml::optional_bool(general, "raise_running", context)?,
            max_history: yaml::optional_u64(general, "max_history", context)?,
            sort_mode: yaml::optional_string(general, "sort_mode", context)?,
            ui_type: yaml::optional_string(general, "ui_type", context)?,
            default_script_shell: yaml::optional_string(general, "default_script_shell", context)?,
            no_icons: yaml::optional_bool(general, "no_icons", context)?,
            blur: yaml::optional_bool(general, "blur", context)?,
            renderer: yaml::optional_string(general, "renderer", context)?,
            main_view_chips: yaml::optional_string(general, "main_view_chips", context)?,
            clipboard_history: yaml::optional_string(general, "clipboard_history", context)?,
            show_tips: yaml::optional_bool(general, "show_tips", context)?,
            vim_mode: yaml::optional_bool(general, "vim_mode", context)?,
            theme_colors: yaml::optional_hash(general, "theme_colors", context)?
                .map(theme_colors)
                .transpose()?
                .filter(|colors| *colors != ThemeColors::default()),
            preview: yaml::optional_hash(general, "preview", context)?
                .map(preview)
                .transpose()?
                .filter(|preview| *preview != Preview::default()),
            main_view: yaml::optional_hash(general, "main_view", context)?
                .map(main_view)
                .transpose()?
                .filter(|view| *view != MainView::default()),
            fallbacks: yaml::string_list(general, "fallbacks", context)?,
            terminal_classes: yaml::string_list(general, "terminal_classes", context)?,
        };
        let web_searches = super::websearch::parse_addons(addons)?;
        Ok(Self {
            source,
            values: RaffiValues {
                general: general_values,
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

fn validate_version(root: &Hash) -> Result<(), Error> {
    let Some(version) = yaml::lookup(root, "version") else {
        return Ok(());
    };
    match version {
        Yaml::Integer(value) if (0..=i64::from(u32::MAX)).contains(value) => Ok(()),
        _ => Err(Error::Invalid(
            "version must be a non-negative 32-bit integer".to_owned(),
        )),
    }
}

fn validate_addons(addons: &Hash) -> Result<(), Error> {
    for (key, value) in addons {
        let Some(name) = key.as_str() else {
            return Err(Error::Invalid("addons keys must be strings".to_owned()));
        };
        match name {
            "web_searches" => {}
            "keyword_min_chars" => {
                yaml::optional_u64(addons, name, "addons")?;
            }
            "script_filters" | "text_snippets" => {
                if !matches!(value, Yaml::Null | Yaml::Array(_)) {
                    return Err(Error::Invalid(format!(
                        "addons.{name} must be a list, found {}",
                        yaml::type_name(value)
                    )));
                }
            }
            _ => match value {
                Yaml::Null => {}
                Yaml::Hash(map) => {
                    let context = format!("addons.{name}");
                    yaml::optional_bool(map, "enabled", &context)?;
                }
                other => {
                    return Err(Error::Invalid(format!(
                        "addons.{name} must be a mapping, found {}",
                        yaml::type_name(other)
                    )));
                }
            },
        }
    }
    Ok(())
}

fn theme_colors(map: &Hash) -> Result<ThemeColors, Error> {
    let context = "general.theme_colors";
    Ok(ThemeColors {
        bg_base: yaml::optional_string(map, "bg_base", context)?,
        bg_input: yaml::optional_string(map, "bg_input", context)?,
        accent: yaml::optional_string(map, "accent", context)?,
        accent_hover: yaml::optional_string(map, "accent_hover", context)?,
        text_main: yaml::optional_string(map, "text_main", context)?,
        text_muted: yaml::optional_string(map, "text_muted", context)?,
        selection_bg: yaml::optional_string(map, "selection_bg", context)?,
        border: yaml::optional_string(map, "border", context)?,
    })
}

fn preview(map: &Hash) -> Result<Preview, Error> {
    let context = "general.preview";
    let colors = yaml::optional_hash(map, "colors", context)?
        .map(preview_colors)
        .transpose()?
        .filter(|colors| *colors != PreviewColors::default());
    Ok(Preview {
        font_size: yaml::optional_u64(map, "font_size", context)?,
        font_family: yaml::optional_string(map, "font_family", context)?,
        mono_font_family: yaml::optional_string(map, "mono_font_family", context)?,
        width_percent: yaml::optional_f64(map, "width_percent", context)?,
        colors,
    })
}

fn preview_colors(map: &Hash) -> Result<PreviewColors, Error> {
    let context = "general.preview.colors";
    Ok(PreviewColors {
        bg: yaml::optional_string(map, "bg", context)?,
        bg_block: yaml::optional_string(map, "bg_block", context)?,
        text_main: yaml::optional_string(map, "text_main", context)?,
        text_muted: yaml::optional_string(map, "text_muted", context)?,
        accent: yaml::optional_string(map, "accent", context)?,
        border: yaml::optional_string(map, "border", context)?,
    })
}

fn main_view(map: &Hash) -> Result<MainView, Error> {
    let context = "general.main_view";
    Ok(MainView {
        entries: yaml::string_list(map, "entries", context)?,
        exclude: yaml::string_list(map, "exclude", context)?,
    })
}
