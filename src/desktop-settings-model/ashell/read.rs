//! Lossless Ashell TOML reader.

use toml_edit::DocumentMut;

use super::values::AshellValues;
use crate::error::Error;

/// Parsed ashell document plus the typed values read from it.
#[derive(Debug, Clone)]
pub struct AshellConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: AshellValues,
}

crate::toml::impl_toml_config!(AshellConfig, AshellValues);

impl AshellConfig {
    /// Parse an ashell config and read the typed values.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let document = source
            .parse::<DocumentMut>()
            .map_err(|error| Error::Invalid(format!("invalid TOML: {error}")))?;
        let values = crate::toml::parse_values::<AshellValues>(&source, "ashell")?;
        Ok(Self {
            source,
            document,
            values,
        })
    }

    /// Original source text.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Typed values read from the source.
    #[must_use]
    pub fn values(&self) -> &AshellValues {
        &self.values
    }

    /// Consume the document and return the typed values.
    #[must_use]
    pub fn into_values(self) -> AshellValues {
        self.values
    }
}

/// Reparse rendered source without cloning it.
pub(crate) fn validate_rendered(source: &str) -> Result<(), Error> {
    crate::toml::parse_values::<AshellValues>(source, "ashell").map(|_| ())
}
