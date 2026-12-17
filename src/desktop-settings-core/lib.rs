#![forbid(unsafe_code)]
//! Framework-agnostic core: detection, paths, preferences, validation, apply.

pub mod applications;
pub mod detect;
pub mod fs;
pub mod paths;
pub mod prefs;
pub mod privilege;
pub mod subprocess;
pub mod system_config;
pub mod theming;
pub mod validate;
pub mod wallpaper;
