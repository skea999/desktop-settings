# log-notify coverage

`log-notify` is the owner project at `https://github.com/skea999/log-notify`
(ISC). It tails configured log files, matches per-source regex patterns, and
emits freedesktop notifications.

## Config paths

- Userspace config edited by desktop-settings:
  `${XDG_CONFIG_HOME:-$HOME/.config}/log-notify/log-notify.toml`.
- System config is read-only:
  `/etc/log-notify/log-notify.toml`. The GUI and
  `dsctl copy-system-config log-notify` can copy it into the userspace path when
  the user config does not exist; nothing ever writes the system file.

## Managed schema

- `[general]`: `line_cap_bytes` (1..=1,048,576, default 8192),
  `dropped_log` (absolute path; default resolves to
  `$XDG_STATE_HOME/log-notify/dropped.log`, then
  `~/.local/state/log-notify/dropped.log`, then `/var/log/log-notify.log`; must
  not equal a source path), `dropped_log_max_bytes` (`0` disables rotation or
  `1..=67,108,864`, default `1,048,576`), and `dropped_log_backups`
  (`0..=10`, default `3`).
- `[[source]]` list: `path` (required absolute), `pattern` (required regex,
  reserved capture `line` rejected), `summary` (required), optional `body`,
  `urgency` (`low`/`normal`/`critical`), `cooldown_secs`, `queue_capacity`
  (1..=100), and `enabled` (default true). Duplicate paths are rejected.
  Regex/template validation runs both in the desktop-settings model and
  upstream `log-notify --config PATH --validate`.

## GUI and CLI

- GUI section `log-notify` uses the lossless TOML model, adds/removes/moves
  sources, edits all fields, shows missing-config guidance, and offers the
  **Copy system config** button.
- `dsctl show|validate|set|apply|item|copy-system-config log-notify` provides
  the matching headless surface; `item log-notify sources` covers per-item
  add/update/delete/move operations.

## Upstream validation

`log-notify` v0.3.0 adds `--validate` (parse, regex compile, template and
bounds validation) and exits without opening logs or starting the daemon.
