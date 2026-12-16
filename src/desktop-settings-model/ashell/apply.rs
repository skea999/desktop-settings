//! Lossless Ashell TOML applier.
//!
//! The typed values are serialized to a clean document, then diffed against the
//! values read from the original. Only changed keys are written into the
//! original document, so comments, ordering, and unknown keys survive.

use super::read::{AshellConfig, validate_rendered};
use super::values::AshellValues;
use crate::error::Error;
use crate::toml::{TomlRenderCache, apply_checked_cached};

/// Render `values` into the document, changing only keys that differ.
pub fn apply(config: &AshellConfig, values: &AshellValues) -> Result<String, Error> {
    if values == &config.values {
        return Ok(config.source.clone());
    }
    let rendered = crate::toml::render(&config.document, &config.values, values)?;
    validate_rendered(&rendered)?;
    Ok(rendered)
}

/// Render `values` using a cached serialized baseline document.
pub fn apply_cached(
    config: &AshellConfig,
    cache: &mut TomlRenderCache,
    values: &AshellValues,
) -> Result<String, Error> {
    apply_checked_cached(config, cache, values, |_| Ok(()), validate_rendered)
}
