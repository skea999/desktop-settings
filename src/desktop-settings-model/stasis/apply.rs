//! Lossless Stasis RUNE applier.

use super::read::StasisConfig;
use super::values::StasisValues;
use crate::error::Error;
use crate::lines;

/// Render only the changed managed scalars into the original source.
pub fn apply(config: &StasisConfig, values: &StasisValues) -> Result<String, Error> {
    let old = &config.values.default;
    let new = &values.default;
    let mut changes = Vec::new();
    lines::push_bool(
        &mut changes,
        "enable_loginctl_integration",
        old.enable_loginctl_integration,
        new.enable_loginctl_integration,
    );
    lines::push_bool(
        &mut changes,
        "enable_dbus_inhibit",
        old.enable_dbus_inhibit,
        new.enable_dbus_inhibit,
    );
    lines::push_text(
        &mut changes,
        "pre_suspend_command",
        old.pre_suspend_command.as_deref(),
        new.pre_suspend_command.as_deref(),
        true,
    );
    lines::push_bool(
        &mut changes,
        "monitor_gamepad",
        old.monitor_gamepad,
        new.monitor_gamepad,
    );
    lines::push_bool(
        &mut changes,
        "monitor_games",
        old.monitor_games,
        new.monitor_games,
    );
    lines::push_bool(
        &mut changes,
        "pause_on_lid_close",
        old.pause_on_lid_close,
        new.pause_on_lid_close,
    );
    lines::push_bool(
        &mut changes,
        "monitor_media",
        old.monitor_media,
        new.monitor_media,
    );
    lines::push_bool(
        &mut changes,
        "ignore_remote_media",
        old.ignore_remote_media,
        new.ignore_remote_media,
    );
    lines::push_int(
        &mut changes,
        "debounce_seconds",
        old.debounce_seconds,
        new.debounce_seconds,
    );
    lines::push_text(
        &mut changes,
        "lid_close_action",
        old.lid_close_action.as_deref(),
        new.lid_close_action.as_deref(),
        true,
    );
    lines::push_text(
        &mut changes,
        "lid_open_action",
        old.lid_open_action.as_deref(),
        new.lid_open_action.as_deref(),
        true,
    );
    lines::push_bool(
        &mut changes,
        "notify_on_unpause",
        old.notify_on_unpause,
        new.notify_on_unpause,
    );
    lines::push_bool(
        &mut changes,
        "notify_before_action",
        old.notify_before_action,
        new.notify_before_action,
    );
    lines::push_bool(
        &mut changes,
        "low_power_when_idle",
        old.low_power_when_idle,
        new.low_power_when_idle,
    );
    lines::push_int(
        &mut changes,
        "low_power_when_idle_timeout",
        old.low_power_when_idle_timeout,
        new.low_power_when_idle_timeout,
    );
    if changes.is_empty() {
        return Ok(config.source.clone());
    }
    lines::set_keys(&config.source, "default:", " ", &changes)
}
