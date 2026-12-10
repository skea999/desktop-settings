# Stasis coverage

Upstream: Stasis 1.4. Status: **partial**.

Implemented scalar keys under `default:`: enable_loginctl_integration,
enable_dbus_inhibit, pre_suspend_command, monitor_gamepad, monitor_games,
pause_on_lid_close, monitor_media, ignore_remote_media, debounce_seconds,
lid_close_action, lid_open_action, notify_on_unpause, notify_before_action,
low_power_when_idle, low_power_when_idle_timeout.

Missing:

| Area | Notes |
|---|---|
| list knobs | game_blacklist, extra_games, inhibit_apps, suspend_inhibit_apps, suspend_inhibit_media |
| action blocks | startup, early_dpms, lock_screen, dpms, suspend and custom blocks with timeout/command/resume/notification |
| profiles | profile blocks and `mode` selection |
| chassis variants | `default.ac`, `default.battery` |
| lid grace | lid grace-period example semantics |

Each list needs per-item CLI commands; blocks need structural RUNE editing.
