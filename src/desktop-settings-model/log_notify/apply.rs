//! Lossless log-notify TOML applier.

use super::read::{LogNotifyConfig, validate_rendered, validate_values};
use super::values::LogNotifyValues;
use crate::error::Error;
use crate::toml::{TomlRenderCache, apply_checked_cached};

/// Render values into the log-notify document, changing only differing keys.
pub fn apply(config: &LogNotifyConfig, values: &LogNotifyValues) -> Result<String, Error> {
    let mut cache = TomlRenderCache::new();
    apply_checked_cached(
        config,
        &mut cache,
        values,
        validate_values,
        validate_rendered,
    )
}

/// Render values into the log-notify document using a cached baseline document.
pub fn apply_cached(
    config: &LogNotifyConfig,
    cache: &mut TomlRenderCache,
    values: &LogNotifyValues,
) -> Result<String, Error> {
    apply_checked_cached(config, cache, values, validate_values, validate_rendered)
}
