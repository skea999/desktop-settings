//! Lossless Raffi YAML reader for the managed scalar subset.

use super::values::{RaffiGeneral, RaffiValues};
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
        };
        Ok(Self {
            source,
            values: RaffiValues { general },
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
