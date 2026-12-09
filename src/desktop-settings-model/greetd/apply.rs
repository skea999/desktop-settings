//! Lossless greetd TOML applier.

use super::read::GreetdConfig;
use super::values::GreetdValues;
use crate::error::Error;

/// Render values into the greetd document, changing only differing keys.
pub fn apply(config: &GreetdConfig, values: &GreetdValues) -> Result<String, Error> {
    crate::toml::apply_values(&config.source, &config.document, &config.values, values)
}
