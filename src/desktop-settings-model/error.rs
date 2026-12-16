//! Model errors.

/// A model read, apply, or validation error.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid configuration: {0}")]
    Invalid(String),
    #[error("invalid KDL: {0}")]
    Kdl(String),
}

/// Construct a semantic validation error.
pub(crate) fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}
