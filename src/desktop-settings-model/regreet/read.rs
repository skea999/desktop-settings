//! Lossless ReGreet TOML reader.

use toml_edit::DocumentMut;

use super::values::{Background, Clock, Commands, Gtk, RegreetValues};
use crate::error::{Error, invalid};
use crate::lines;

/// Parsed ReGreet document plus typed values.
#[derive(Debug, Clone)]
pub struct RegreetConfig {
    pub(crate) source: String,
    pub(crate) document: DocumentMut,
    pub(crate) values: RegreetValues,
}

crate::toml::impl_toml_config!(RegreetConfig, RegreetValues);

impl RegreetConfig {
    /// Parse ReGreet TOML, read typed values, and enforce semantic validity.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let config = Self::parse_unvalidated(source)?;
        validate_values(&config.values)?;
        Ok(config)
    }

    /// Parse ReGreet TOML and read typed values without semantic validation.
    ///
    /// This is reserved for preserving an editable baseline when an existing
    /// file is invalid; every CLI, GUI apply, and helper path calls [`Self::parse`].
    #[doc(hidden)]
    pub fn parse_unvalidated(source: impl Into<String>) -> Result<Self, Error> {
        crate::toml::parse_lossless(source, "ReGreet")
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

fn validate_background(background: &Background) -> Result<(), Error> {
    lines::validate_optional_text(background.path.as_ref(), "background.path")?;
    if let Some(fit) = &background.fit
        && !matches!(
            fit.to_ascii_lowercase().as_str(),
            "fill" | "contain" | "cover" | "scaledown" | "scale-down"
        )
    {
        return Err(invalid(
            "invalid ReGreet background.fit; expected Fill, Contain, Cover, or ScaleDown",
        ));
    }
    Ok(())
}

fn validate_gtk(gtk: &Gtk) -> Result<(), Error> {
    lines::validate_optional_text(gtk.cursor_theme_name.as_ref(), "GTK.cursor_theme_name")?;
    lines::validate_optional_text(gtk.font_name.as_ref(), "GTK.font_name")?;
    lines::validate_optional_text(gtk.icon_theme_name.as_ref(), "GTK.icon_theme_name")?;
    lines::validate_optional_text(gtk.theme_name.as_ref(), "GTK.theme_name")
}

fn validate_command_list(value: Option<&Vec<String>>, context: &str) -> Result<(), Error> {
    let Some(words) = value else {
        return Ok(());
    };
    if words.is_empty() {
        return Err(invalid(format!("{context} cannot be empty")));
    }
    for word in words {
        lines::validate_text(word, context, true)?;
    }
    Ok(())
}

fn validate_commands(commands: &Commands) -> Result<(), Error> {
    validate_command_list(commands.reboot.as_ref(), "commands.reboot")?;
    validate_command_list(commands.poweroff.as_ref(), "commands.poweroff")?;
    validate_command_list(commands.x11_prefix.as_ref(), "commands.x11_prefix")
}

fn valid_duration(value: &str) -> bool {
    let mut total = 0_u128;
    let mut found = false;
    for token in value.split_whitespace() {
        let split = token
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(token.len());
        if split == 0 || split == token.len() {
            return false;
        }
        let Ok(number) = token[..split].parse::<u128>() else {
            return false;
        };
        let multiplier = match token[split..].to_ascii_lowercase().as_str() {
            "ns" => 1_u128,
            "us" | "µs" => 1_000,
            "ms" => 1_000_000,
            "s" | "sec" | "secs" | "second" | "seconds" => 1_000_000_000,
            "m" | "min" | "mins" | "minute" | "minutes" => 60 * 1_000_000_000,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3_600 * 1_000_000_000,
            "d" | "day" | "days" => 86_400 * 1_000_000_000,
            _ => return false,
        };
        let Some(part) = number.checked_mul(multiplier) else {
            return false;
        };
        let Some(next) = total.checked_add(part) else {
            return false;
        };
        total = next;
        found = true;
    }
    found && total > 0
}

fn valid_iana_text(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.ends_with('/')
        && !value.contains("..")
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '+' | '/')
        })
}

fn valid_locale_text(value: &str) -> bool {
    !value.is_empty()
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '.' | '@')
        })
}

const JUSTIFICATIONS: &[&str] = &["left", "center", "right", "fill"];
const VALID_ALIGNMENTS: &[&str] = &[
    "top", "bottom", "start", "end", "left", "right", "center", "fill",
];

fn validate_clock(clock: &Clock) -> Result<(), Error> {
    lines::validate_optional_text(clock.format.as_ref(), "widget.clock.format")?;
    if let Some(resolution) = &clock.resolution {
        lines::validate_text(resolution, "widget.clock.resolution", true)?;
        if !valid_duration(resolution) {
            return Err(invalid(
                "widget.clock.resolution must be a positive duration such as 500ms",
            ));
        }
    }
    if let Some(timezone) = &clock.timezone {
        lines::validate_text(timezone, "widget.clock.timezone", true)?;
        if !valid_iana_text(timezone) {
            return Err(invalid("widget.clock.timezone is not a valid IANA name"));
        }
    }
    if let Some(width) = clock.label_width
        && !(0..=i64::from(u32::MAX)).contains(&width)
    {
        return Err(invalid("widget.clock.label_width must be 0..=4294967295"));
    }
    if let Some(locale) = &clock.locale {
        lines::validate_text(locale, "widget.clock.locale", true)?;
        if !valid_locale_text(locale) {
            return Err(invalid("widget.clock.locale is not a valid locale name"));
        }
    }
    if let Some(value) = &clock.justification
        && !JUSTIFICATIONS.contains(&value.to_ascii_lowercase().as_str())
    {
        return Err(invalid(
            "widget.clock.justification must be left, center, right, or fill",
        ));
    }
    if let Some(value) = &clock.valign
        && !VALID_ALIGNMENTS.contains(&value.to_ascii_lowercase().as_str())
    {
        return Err(invalid(
            "widget.clock.valign must be top, bottom, start, end, center, or fill",
        ));
    }
    if let Some(value) = &clock.halign
        && !VALID_ALIGNMENTS.contains(&value.to_ascii_lowercase().as_str())
    {
        return Err(invalid(
            "widget.clock.halign must be left, right, start, end, center, or fill",
        ));
    }
    Ok(())
}

fn has_managed_content(values: &RegreetValues) -> bool {
    let background = values
        .background
        .as_ref()
        .is_some_and(|background| background.path.is_some() || background.fit.is_some());
    let appearance = values
        .appearance
        .as_ref()
        .is_some_and(|appearance| appearance.greeting_msg.is_some());
    let gtk = values.gtk.as_ref().is_some_and(|gtk| {
        gtk.application_prefer_dark_theme.is_some()
            || gtk.cursor_theme_name.is_some()
            || gtk.cursor_blink.is_some()
            || gtk.font_name.is_some()
            || gtk.icon_theme_name.is_some()
            || gtk.theme_name.is_some()
    });
    let commands = values.commands.as_ref().is_some_and(|commands| {
        commands.reboot.is_some() || commands.poweroff.is_some() || commands.x11_prefix.is_some()
    });
    let clock = values
        .widget
        .as_ref()
        .and_then(|widget| widget.clock.as_ref())
        .is_some_and(|clock| {
            clock.format.is_some()
                || clock.resolution.is_some()
                || clock.timezone.is_some()
                || clock.label_width.is_some()
                || clock.locale.is_some()
                || clock.justification.is_some()
                || clock.valign.is_some()
                || clock.halign.is_some()
        });
    values.skip_selection.is_some()
        || background
        || values.env.as_ref().is_some_and(|env| !env.is_empty())
        || appearance
        || gtk
        || commands
        || clock
}

/// Reparse rendered source and enforce semantic validity without cloning it.
pub(crate) fn validate_rendered(source: &str) -> Result<(), Error> {
    let values = crate::toml::parse_values::<RegreetValues>(source, "ReGreet")?;
    validate_values(&values)
}

/// Strict semantic validation shared by CLI, GUI validation, apply, and helper.
pub(crate) fn validate_values(values: &RegreetValues) -> Result<(), Error> {
    if !has_managed_content(values) {
        return Err(invalid("ReGreet config has no managed settings"));
    }
    if let Some(background) = &values.background {
        validate_background(background)?;
    }
    if let Some(env) = &values.env {
        for (key, value) in env {
            if key.contains('=') {
                return Err(invalid("env variable name cannot contain '='"));
            }
            lines::validate_text(key, "env variable name", true)?;
            lines::validate_text(value, "env variable value", false)?;
        }
    }
    if let Some(appearance) = &values.appearance {
        lines::validate_optional_text(appearance.greeting_msg.as_ref(), "appearance.greeting_msg")?;
    }
    if let Some(gtk) = &values.gtk {
        validate_gtk(gtk)?;
    }
    if let Some(commands) = &values.commands {
        validate_commands(commands)?;
    }
    if let Some(clock) = values
        .widget
        .as_ref()
        .and_then(|widget| widget.clock.as_ref())
    {
        validate_clock(clock)?;
    }
    Ok(())
}
