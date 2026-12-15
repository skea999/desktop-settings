# ashell coverage

Upstream: `0.12.1`. Status: **complete**.

Implemented groups: position, layer, region/language, logging, modules,
custom modules, settings, media player, workspace, window title, system info,
clock, battery, network, bluetooth, audio, power, updates, tray, keyboard
layout, idle inhibitor, notification, OSD, clipboard, and custom buttons.

The full-field fixture is read, applied, and passed through `ashell-validate`
in tests. No known missing field.

Per-item CLI parity covers every Ashell list/array editor through
`dsctl item ashell <kind> add|update|delete|move`: custom modules and custom
buttons (keyed by `name`), module layout lists `modules-left`,
`modules-center`, `modules-right` (single modules by name, groups by
`--index`), `notifications-blocklist`, `tray-blocklist`,
`system-info-disk-mounts`, `settings-indicators`, `workspaces-names`,
`system-info-indicators` (strings by value, disk entries by `Disk` path),
`tempo-formats`, `tempo-timezones`, `media-player-indicator-fields`,
`appearance-workspace-colors`, and
`appearance-special-workspace-colors` (strings by color, complete colors by
`base`). Item commands validate duplicates, missing identity, and bounds,
then use the typed model, lossless TOML apply, validation, and backup/atomic
write. `dsctl apply --data` remains bulk/recovery only.

Write behavior: editing a managed key inside a TOML inline table merges the
key and preserves unknown entries, comments, and decorations.

Open: upstream `ashell config validate` proposal; until then the standalone
validator is used.
