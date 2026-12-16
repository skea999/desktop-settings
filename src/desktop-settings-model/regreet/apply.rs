//! Lossless ReGreet TOML applier.

use super::read::{RegreetConfig, validate_rendered, validate_values};
use super::values::RegreetValues;
use crate::error::Error;
use crate::toml::apply_checked;

/// Render values into the ReGreet document, changing only differing keys.
pub fn apply(config: &RegreetConfig, values: &RegreetValues) -> Result<String, Error> {
    apply_checked(config, values, validate_values, validate_rendered)
}
