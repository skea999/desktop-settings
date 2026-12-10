//! Typed Raffi configuration values.
//!
//! The managed subset reads and writes scalar entries under the top-level
//! `general:` mapping. Addons, launchers, and unknown keys stay untouched.

use serde::{Deserialize, Serialize};

/// Typed `raffi.yaml` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RaffiValues {
    pub general: RaffiGeneral,
}

/// Scalar entries under `general:`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RaffiGeneral {
    /// `light` or `dark`.
    pub theme: Option<String>,
    pub font_size: Option<u64>,
    pub font_family: Option<String>,
    pub window_width: Option<u64>,
    pub window_height: Option<u64>,
    pub padding: Option<u64>,
    pub opacity: Option<f64>,
    pub show_preview: Option<bool>,
    pub close_on_action: Option<bool>,
    /// `auto` or `direct`.
    pub launch: Option<String>,
    pub raise_running: Option<bool>,
    pub max_history: Option<u64>,
    /// `hybrid`, `frequency`, or `recency`.
    pub sort_mode: Option<String>,
    /// `native` or `fuzzel`.
    pub ui_type: Option<String>,
    pub default_script_shell: Option<String>,
    pub no_icons: Option<bool>,
    pub blur: Option<bool>,
    /// `auto`, `cpu`, or `gpu`.
    pub renderer: Option<String>,
    /// `name`, `keyword`, or `off`.
    pub main_view_chips: Option<String>,
    /// `auto`, `cliphist`, `copyq`, `clipman`, or `none`.
    pub clipboard_history: Option<String>,
    pub show_tips: Option<bool>,
    pub vim_mode: Option<bool>,
}
