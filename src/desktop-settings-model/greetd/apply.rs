//! Lossless greetd TOML applier.

use super::read::{GreetdConfig, validate_rendered, validate_values};
use super::values::GreetdValues;
use crate::error::Error;
use crate::toml::apply_checked;

/// Render values into the greetd document, changing only differing keys.
pub fn apply(config: &GreetdConfig, values: &GreetdValues) -> Result<String, Error> {
    apply_checked(config, values, validate_values, validate_rendered)
}
