//! Lossless ReGreet TOML reader.

use toml_edit::DocumentMut;

use super::values::RegreetValues;
use crate::error::Error;

/// Parsed ReGreet document plus typed values.
#[derive(Debug, Clone)]
pub struct RegreetConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: RegreetValues,
}

impl RegreetConfig {
    /// Parse ReGreet TOML and read typed values.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let document = source
            .parse::<DocumentMut>()
            .map_err(|error| Error::Invalid(format!("invalid ReGreet TOML: {error}")))?;
        let values = toml_edit::de::from_document(document.clone())
            .map_err(|error| Error::Invalid(format!("invalid ReGreet config: {error}")))?;
        Ok(Self {
            source,
            document,
            values,
        })
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn values(&self) -> &RegreetValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> RegreetValues {
        self.values
    }
}
