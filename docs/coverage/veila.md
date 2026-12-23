# Veila coverage

Upstream: Veila `0.6.0` (reference commit `bce390b5`). Status: **complete**
(typed model, GUI, per-item CLI for all declared groups, and extracted
`veila-validate` runtime validator). Closed enums and color syntax are
validated in the typed model and by the standalone validator; theme/include
layers are validated by the validator.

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

Color fields accept `#RRGGBB`, `#RRGGBBAA`, `rgb()`, `rgba()`, and integer
`[r,g,b]`/`[r,g,b,a]` arrays. The original string or array representation is
preserved across reads and applies; unsupported syntax, bounds, non-finite
alpha values, and control characters are rejected.

Closed enum fields are validated against the upstream value sets in the model
and rejected by read, apply, CLI `set`, and GUI edits. GUI enum controls are
dropdowns matching the allowed values.

Validation: the mandatory `veila-validate` binary mirrors upstream
`crates/common/src/config/validation` schema traversal (unknown keys become
warnings under the lossless-unknown-key policy), `AppConfig` color/enum/type
rules, `[idle].lock_after_seconds` bounds `5..=86400`, and theme/include
resolution. `dsctl show|validate|set|item|apply` and GUI Validate/Apply run the
validator on a private temporary copy; draft validation passes the original
config directory as `--base-dir` so relative includes and user themes resolve.
Theme/include targets are confined to canonical paths under the config root
(or the trusted asset theme directory): absolute external includes, traversal,
and symlink escapes are rejected, while relative and absolute in-root includes
remain valid. Includes are capped at 64 entries and 4 MiB cumulative layer
bytes with deduplicated canonical paths; main and layer files open
non-blocking (`O_NONBLOCK|O_CLOEXEC`, layers also `O_NOFOLLOW`) before
regular/size checks, and included values are not echoed in diagnostics. A
missing validator or component hides the Veila section and fails
`show|validate|set|item|apply` closed. See `docs/validators.md` for the pinned
source paths and hashes.

Deferred / limitations:

- Theme and include files remain read-only; `desktop-settings` edits
  `veila/config.toml` only.
- The validator tracks reference `0.6.0`; the FeralOS `veila` APKBUILD in the
  reference checkout still pins `0.4.4`, so schema drift must be rechecked when
  that package is bumped.

Theming: the `veila` target merges the Ashell palette into
`veila/config.toml` through the lossless Veila model when Veila is present
(`veila` on `PATH` or `~/.config/veila` exists): background `color`,
`[visuals.palette]`, input/avatar/status/power/keyboard/battery/grid/weather/
now-playing/username/clock/date/reveal/eye/caps-lock colors, and when Ashell
supplies a UI font text/widget `font_family`/`font_weight`/`font_size`
including existing layer rows; `font_size` uses the scaled 11pt point size
clamped to 6–32. Comments, includes, unknown keys, theme selection,
lock/idle/battery/weather settings, backdrop/layer rows, and unrelated fields
are preserved. The GUI Veila theme section and CLI Veila commands show an
informational notice that manual Veila theme edits can be overwritten by
theming apply; the theming target detail carries the overwrite hint.
