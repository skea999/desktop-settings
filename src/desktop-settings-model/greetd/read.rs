//! Lossless greetd TOML reader.

use toml_edit::DocumentMut;

use super::values::{GreetdValues, Session, Terminal};
use crate::error::{Error, invalid};
use crate::lines;

/// Parsed greetd document plus typed values.
#[derive(Debug, Clone)]
pub struct GreetdConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: GreetdValues,
}

crate::toml::impl_toml_config!(GreetdConfig, GreetdValues);

impl GreetdConfig {
    /// Parse greetd TOML, read typed values, and enforce semantic validity.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let config = Self::parse_unvalidated(source)?;
        validate_values(&config.values)?;
        Ok(config)
    }

    /// Parse greetd TOML and read typed values without semantic validation.
    ///
    /// This is reserved for preserving an editable baseline when an existing
    /// file is invalid; every CLI, GUI apply, and helper path calls [`Self::parse`].
    #[doc(hidden)]
    pub fn parse_unvalidated(source: impl Into<String>) -> Result<Self, Error> {
        crate::toml::parse_lossless(source, "greetd")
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

fn validate_vt(value: &toml::Value) -> Result<(), Error> {
    match value {
        toml::Value::Integer(number) if (1..=63).contains(number) => Ok(()),
        toml::Value::Integer(_) => Err(invalid(
            "greetd terminal.vt integer is out of range (1..=63)",
        )),
        toml::Value::String(text) if matches!(text.as_str(), "next" | "current" | "none") => Ok(()),
        toml::Value::String(_) => Err(invalid(
            "greetd terminal.vt must be \"next\", \"current\", \"none\", or a VT number",
        )),
        _ => Err(invalid(
            "greetd terminal.vt must be a string keyword or integer VT number",
        )),
    }
}

fn validate_required_text(value: Option<&String>, context: &str) -> Result<(), Error> {
    let value = value.ok_or_else(|| invalid(format!("{context} is required")))?;
    lines::validate_text(value, context, true)
}

fn validate_terminal(terminal: &Terminal) -> Result<(), Error> {
    let vt = terminal
        .vt
        .as_ref()
        .ok_or_else(|| invalid("greetd terminal.vt is required"))?;
    validate_vt(vt)
}

fn validate_session(session: &Session, name: &str, require_user: bool) -> Result<(), Error> {
    validate_required_text(session.command.as_ref(), &format!("{name}.command"))?;
    if require_user {
        validate_required_text(session.user.as_ref(), &format!("{name}.user"))?;
    } else {
        lines::validate_optional_text(session.user.as_ref(), &format!("{name}.user"))?;
    }
    lines::validate_optional_text(session.service.as_ref(), &format!("{name}.service"))
}

/// Reparse rendered source and enforce semantic validity without cloning it.
pub(crate) fn validate_rendered(source: &str) -> Result<(), Error> {
    let values = crate::toml::parse_values::<GreetdValues>(source, "greetd")?;
    validate_values(&values)
}

/// Strict semantic validation shared by CLI, GUI validation, apply, and helper.
pub(crate) fn validate_values(values: &GreetdValues) -> Result<(), Error> {
    let terminal = values
        .terminal
        .as_ref()
        .ok_or_else(|| invalid("greetd config is missing required [terminal] section"))?;
    validate_terminal(terminal)?;
    let default_session = values
        .default_session
        .as_ref()
        .ok_or_else(|| invalid("greetd config is missing required [default_session] section"))?;
    validate_session(default_session, "default_session", false)?;
    if let Some(initial) = &values.initial_session {
        validate_session(initial, "initial_session", true)?;
    }
    if let Some(general) = &values.general {
        lines::validate_optional_text(general.runfile.as_ref(), "general.runfile")?;
        lines::validate_optional_text(general.service.as_ref(), "general.service")?;
    }
    Ok(())
}
