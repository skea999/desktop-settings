#![forbid(unsafe_code)]
//! Fluent catalogs and locale resolution for desktop-settings.

/// English catalog.
pub const EN_US: &str = include_str!("locales/en-US/desktop-settings.ftl");

/// Italian catalog.
pub const IT_IT: &str = include_str!("locales/it-IT/desktop-settings.ftl");
