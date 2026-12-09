//! Lossless Stasis RUNE reader for the managed scalar subset.

use super::values::{StasisDefaults, StasisValues};
use crate::error::Error;
use crate::lines;

/// Parsed Stasis source plus typed values.
#[derive(Debug, Clone)]
pub struct StasisConfig {
    pub(crate) source: String,
    pub(crate) values: StasisValues,
}

impl StasisConfig {
    /// Parse the managed scalars from `stasis.rune`.
    pub fn parse(source: impl Into<String>) -> Result<Self, Error> {
        let source = source.into();
        if lines::find_block(&lines::split(&source).0, "default:").is_none() {
            return Err(Error::Invalid("missing default: section".to_owned()));
        }
        let raw = |key: &str| lines::read(&source, "default:", key);
        let defaults = StasisDefaults {
            enable_loginctl_integration: lines::bool_value(raw("enable_loginctl_integration"))?,
            enable_dbus_inhibit: lines::bool_value(raw("enable_dbus_inhibit"))?,
            pre_suspend_command: lines::text_value(raw("pre_suspend_command")),
            monitor_gamepad: lines::bool_value(raw("monitor_gamepad"))?,
            monitor_games: lines::bool_value(raw("monitor_games"))?,
            pause_on_lid_close: lines::bool_value(raw("pause_on_lid_close"))?,
            monitor_media: lines::bool_value(raw("monitor_media"))?,
            ignore_remote_media: lines::bool_value(raw("ignore_remote_media"))?,
            debounce_seconds: lines::int_value(raw("debounce_seconds"))?,
            lid_close_action: lines::text_value(raw("lid_close_action")),
            lid_open_action: lines::text_value(raw("lid_open_action")),
            notify_on_unpause: lines::bool_value(raw("notify_on_unpause"))?,
            notify_before_action: lines::bool_value(raw("notify_before_action"))?,
            low_power_when_idle: lines::bool_value(raw("low_power_when_idle"))?,
            low_power_when_idle_timeout: lines::int_value(raw("low_power_when_idle_timeout"))?,
        };
        Ok(Self {
            source,
            values: StasisValues { default: defaults },
        })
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
