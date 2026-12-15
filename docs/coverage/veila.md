# Veila coverage

Upstream: current Veila. Status: **complete** (typed model, GUI, and per-item
CLI for all declared groups); upstream runtime validation remains deferred.

Implemented groups:

| Group | Coverage |
|---|---|
| `theme` | Text field, CLI `set` |
| `[lock]` | All declared fields, GUI, CLI `set` |
| `[idle]` | All declared fields, GUI, CLI `set` |
| `[battery]` | All declared fields, GUI, CLI `set` |
| `[fingerprint]` | All declared fields, GUI, CLI `set` |
| `[weather]` | All declared fields, GUI, CLI `set` |
| `[background]` | mode, path, video_path, color, scaling, gradient, radial, blur/dim/tint, layered base/gradient/radial, output rows, slideshow fields/files; GUI plus per-item CLI for `background-outputs`, `slideshow-files`, `layered-blobs` |
| `[visuals]` | input, avatar, username, clock, date, placeholder, reveal, status, eye, caps_lock, keyboard, battery, power_status, power (suspend/reboot/poweroff), grid, weather (icon/temperature/location), backdrop rows, layer rows, now_playing (artwork/artist/title), outputs, palette; flattened position fields; GUI plus per-item CLI for `visuals-backdrop`, `visuals-layer` |
| `[now_playing]` | include_players, exclude_players; GUI rows plus per-item CLI `now-playing-include`, `now-playing-exclude` |

Write behavior: editing a managed key inside a TOML inline table merges the
key and preserves unknown entries, comments, and decorations.

Deferred / limitations:

- Theme and include files remain read-only; `desktop-settings` edits
  `veila/config.toml` only.
- Sentinel/runtime validation stays in the backlog until upstream provides it.
  Local validation is typed TOML parsing, so enum values are stored as
  validated-shape strings rather than rejected against a closed enum list.
- Colors are edited as text (`#RRGGBB`, `#RRGGBBAA`, `rgb()`, `rgba()`). RGB
  array color syntax accepted by upstream is not parsed by the typed model.
