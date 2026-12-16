//! Lossless Veila TOML applier.

use super::read::{VeilaConfig, validate_rendered};
use super::values::VeilaValues;
use crate::error::Error;
use crate::toml::{TomlRenderCache, apply_checked_cached};

/// Render values into the Veila document, changing only differing keys.
pub fn apply(config: &VeilaConfig, values: &VeilaValues) -> Result<String, Error> {
    if values == &config.values {
        return Ok(config.source.clone());
    }
    validate(values)?;
    let rendered = crate::toml::render(&config.document, &config.values, values)?;
    validate_rendered(&rendered)?;
    Ok(rendered)
}

/// Render values using a cached serialized baseline document.
pub fn apply_cached(
    config: &VeilaConfig,
    cache: &mut TomlRenderCache,
    values: &VeilaValues,
) -> Result<String, Error> {
    apply_checked_cached(config, cache, values, validate, validate_rendered)
}

fn validate(values: &VeilaValues) -> Result<(), Error> {
    let serialized = toml::Value::try_from(values)
        .map_err(|error| Error::Invalid(format!("cannot serialize Veila values: {error}")))?;
    check_value(&serialized)?;
    let rendered = toml::to_string(values)
        .map_err(|error| Error::Invalid(format!("cannot serialize Veila values: {error}")))?;
    toml::from_str::<VeilaValues>(&rendered)
        .map_err(|error| Error::Invalid(format!("invalid Veila values: {error}")))?;
    Ok(())
}

fn check_value(value: &toml::Value) -> Result<(), Error> {
    match value {
        toml::Value::String(text) if text.chars().any(char::is_control) => Err(Error::Invalid(
            "Veila string value contains control characters".to_owned(),
        )),
        toml::Value::Array(items) => {
            for item in items {
                check_value(item)?;
            }
            Ok(())
        }
        toml::Value::Table(table) => {
            for item in table.values() {
                check_value(item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
