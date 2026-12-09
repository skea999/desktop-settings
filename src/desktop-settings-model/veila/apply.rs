//! Lossless Veila TOML applier.

use super::read::VeilaConfig;
use super::values::VeilaValues;
use crate::error::Error;

/// Render values into the Veila document, changing only differing keys.
pub fn apply(config: &VeilaConfig, values: &VeilaValues) -> Result<String, Error> {
    crate::toml::apply_values(&config.source, &config.document, &config.values, values)
}
