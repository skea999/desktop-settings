//! Lossless ReGreet TOML applier.

use super::read::{RegreetConfig, validate_rendered, validate_values};
use super::values::RegreetValues;
use crate::error::Error;
use crate::toml::{TomlRenderCache, apply_checked_cached};

/// Render values into the ReGreet document, changing only differing keys.
pub fn apply(config: &RegreetConfig, values: &RegreetValues) -> Result<String, Error> {
    let mut cache = TomlRenderCache::new();
    apply_checked_cached(
        config,
        &mut cache,
        values,
        validate_values,
        validate_rendered,
    )
}

/// Render values into the ReGreet document using a cached baseline document.
pub fn apply_cached(
    config: &RegreetConfig,
    cache: &mut TomlRenderCache,
    values: &RegreetValues,
) -> Result<String, Error> {
    apply_checked_cached(config, cache, values, validate_values, validate_rendered)
}
