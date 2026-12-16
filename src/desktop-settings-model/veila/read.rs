//! Lossless Veila TOML reader.

use toml_edit::DocumentMut;

use super::values::VeilaValues;
use crate::error::Error;

/// Parsed Veila document plus typed values.
#[derive(Debug, Clone)]
pub struct VeilaConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: VeilaValues,
}

crate::toml::impl_toml_config!(VeilaConfig, VeilaValues);

impl VeilaConfig {
    /// Parse Veila TOML and read typed values.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let document = source
            .parse::<DocumentMut>()
            .map_err(|error| Error::Invalid(format!("invalid Veila TOML: {error}")))?;
        let values = crate::toml::parse_values::<VeilaValues>(&source, "Veila")?;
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
    pub fn values(&self) -> &VeilaValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> VeilaValues {
        self.values
    }
}

/// Reparse rendered source without cloning it.
pub(crate) fn validate_rendered(source: &str) -> Result<(), Error> {
    crate::toml::parse_values::<VeilaValues>(source, "Veila").map(|_| ())
}
