//! Lossless Stasis RUNE applier.

use super::read::StasisConfig;
use super::rune;
use super::values::StasisValues;
use crate::error::Error;

/// Render only changed managed values and blocks into the original source.
pub fn apply(config: &StasisConfig, values: &StasisValues) -> Result<String, Error> {
    rune::apply_values(&config.source, &config.values, values)
}
