//! Lossless ReGreet TOML applier.

use super::read::RegreetConfig;
use super::values::RegreetValues;
use crate::error::Error;

/// Render values into the ReGreet document, changing only differing keys.
pub fn apply(config: &RegreetConfig, values: &RegreetValues) -> Result<String, Error> {
    crate::toml::apply_values(&config.source, &config.document, &config.values, values)
}
