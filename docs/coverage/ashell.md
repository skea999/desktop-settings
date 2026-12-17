# ashell coverage

Upstream: tag `0.12.1` (upstream manifest version `0.12.1`; commit
`b5302b1fa813e83036728fdfa782498041a8d545`). Status: **complete**.

Implemented groups: position, layer, region/language, logging, modules,
custom modules, settings, media player, workspace, window title, system info,
clock, battery, network, bluetooth, audio, power, updates, tray, keyboard
layout, idle inhibitor, notification, OSD, clipboard, and custom buttons.

The validator and hand-written `AshellValues` model are synchronized to tag
`0.12.1`: post-tag-only fields are not part of the schema. Unknown top-level or
section keys such as `keyboard_locks` and `settings.wifi_password_agent` stay
warnings so Apply remains lossless; post-tag-only enum values such as
`Cover`/`CoverAndText` and post-tag-only builtin module style tables such as
`minimap`/`keyboard_locks` are hard errors. The FeralOS shipped
`ashell-config/config.toml` is a regression fixture: tag-schema fixes were
`appearance.bar.surface = "solid"` (named enum, replacing a surface table) and
`appearance.bar.radius = "lg"` (named radius token with upstream default 16 px,
replacing `radius = 16`); no other invalid fields were found.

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
key and preserves unknown entries, comments, and decorations. Raw CLI
`dsctl set ashell` preserves item decorations and trailing comments, traverses
nested inline tables through `ashell-validate`, and validates the result.
`dsctl apply ashell --data` deep-merges partial objects; explicit empty
objects clear maps and `appearance.icons` / `workspace.labels` replace
wholesale.

Open: upstream `ashell config validate` proposal; until then the standalone
validator is used.
