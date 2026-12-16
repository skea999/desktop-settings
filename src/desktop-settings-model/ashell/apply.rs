//! Lossless Ashell TOML applier.
//!
//! The typed values are serialized to a clean document, then diffed against the
//! values read from the original. Only changed keys are written into the
//! original document, so comments, ordering, and unknown keys survive.

use super::read::AshellConfig;
use super::values::AshellValues;
use crate::error::Error;

/// Render `values` into the document, changing only keys that differ.
pub fn apply(config: &AshellConfig, values: &AshellValues) -> Result<String, Error> {
    let rendered =
        crate::toml::apply_values(&config.source, &config.document, &config.values, values)?;
    if rendered != config.source {
        AshellConfig::parse(rendered.clone())?;
    }
    Ok(rendered)
}
