//! Lossless greetd TOML reader.

use toml_edit::DocumentMut;

use super::values::GreetdValues;
use crate::error::Error;

/// Parsed greetd document plus typed values.
#[derive(Debug, Clone)]
pub struct GreetdConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: GreetdValues,
}

impl GreetdConfig {
    /// Parse greetd TOML and read typed values.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let document = source
            .parse::<DocumentMut>()
            .map_err(|error| Error::Invalid(format!("invalid greetd TOML: {error}")))?;
        let values = toml_edit::de::from_document(document.clone())
            .map_err(|error| Error::Invalid(format!("invalid greetd config: {error}")))?;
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
    pub fn values(&self) -> &GreetdValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> GreetdValues {
        self.values
    }
}
