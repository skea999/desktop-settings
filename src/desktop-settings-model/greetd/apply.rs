//! Lossless greetd TOML applier.

use super::read::{GreetdConfig, validate_rendered, validate_values};
use super::values::GreetdValues;
use crate::error::Error;
use crate::toml::{TomlRenderCache, apply_checked_cached};

/// Render values into the greetd document, changing only differing keys.
pub fn apply(config: &GreetdConfig, values: &GreetdValues) -> Result<String, Error> {
    let mut cache = TomlRenderCache::new();
    apply_checked_cached(
        config,
        &mut cache,
        values,
        validate_values,
        validate_rendered,
    )
}

/// Render values into the greetd document using a cached baseline document.
pub fn apply_cached(
    config: &GreetdConfig,
    cache: &mut TomlRenderCache,
    values: &GreetdValues,
) -> Result<String, Error> {
    apply_checked_cached(config, cache, values, validate_values, validate_rendered)
}
