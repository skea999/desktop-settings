//! Lossless Stasis RUNE reader.

use super::rune;
use super::values::StasisValues;
use crate::error::Error;

/// Parsed Stasis source plus typed values.
#[derive(Debug, Clone)]
pub struct StasisConfig {
    pub(crate) source: String,
    pub(crate) values: StasisValues,
}

impl StasisConfig {
    /// Parse the managed subset from `stasis.rune`.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        let values = rune::parse(&source)?;
        Ok(Self { source, values })
    }

    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn values(&self) -> &StasisValues {
        &self.values
    }

    #[must_use]
    pub fn into_values(self) -> StasisValues {
        self.values
    }
}
