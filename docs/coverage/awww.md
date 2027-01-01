# awww coverage

Upstream: current awww. Status: **action-only** (FeralOS awww session by
default; legacy Niri startup-entry integration is config-gated).

awww has no configuration file. There are two independent flows, each controlled
by a boolean in `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`
(see [system-settings.md](../system-settings.md)).

## FeralOS awww session (default)

- Feature flag: `features.awww_session` (default `true`).
- Detection: `awww` executable on `PATH`; it does not require Niri or any
  legacy startup marker, and it is independent of the legacy feature flag.
- GUI section: `FeralOS awww` sidebar section with image path input, resize
  mode dropdown (`crop` default, `fit`, `stretch`, `no`), guided
  image picker (reset directory/entries from the current path or home, clears
  stale errors, and renders errors through the `awww-session-error` key),
  confirmation window, pending state, and error/notice status. Selecting an
  available section uses the standard component visibility rules. The selected
  resize mode is persisted in `desktop-settings/preferences.toml` as
  `awww_resize`; changing it takes effect immediately for the section and
  survives later runs.
- Apply runs only `wallpaper::set`: `awww img --resize <mode> -- <canonical
  absolute image>` with the shared timeout, through the GUI worker. It never
  reads or edits Niri config or `spawn-at-startup` entries.
- After a successful `awww img`, the parent directories (`0700`) and empty
  marker `~/.config/wayle/.wallpaper-seeded` (`0600`, opened
  `O_NOFOLLOW|O_CREAT|O_APPEND`, checked regular via `fstat`) are ensured for
  the FeralOS `awww-session` seed guard. Marker/parent failures (including
  symlink swaps and degenerate `/`/non-normal HOME values) are surfaced as
  errors consistently by GUI and CLI; a successful wallpaper change is not
  reported as fully complete.
- CLI parity: `dsctl awww-session --image PATH [--resize MODE] [--json]`
  validates HOME and the image, invokes the detected `awww` binary with the
  selected resize mode (stored preference by default, or `--resize` which also
  persists the preference), creates the marker, and exits `0` on success or `2`
  for a missing/invalid image, invalid HOME, missing `awww`, runtime failure,
  or marker failure. The JSON form reports the canonical image path, marker
  path, and resize mode. `dsctl preferences --awww-resize MODE` updates the
  stored mode without changing the wallpaper.
- Image paths are canonicalized to regular absolute files; directories,
  missing files, and leading-hyphen filenames are handled safely with `--`.

## Legacy awww/Niri integration (config-gated)

The legacy flow is preserved intact but disabled by default: enable
`features.legacy_awww: true` in
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` from the
Settings page or with `dsctl settings set legacy_awww true` (the previous
`DESKTOP_SETTINGS_LEGACY_AWWW` environment variable was removed). Without the
flag, legacy availability is false as if `awww` were absent for legacy
UI/CLI, while raw detection still reports the `awww` binary on `PATH`.

- Legacy availability requires `awww` on `PATH` plus
  `features.legacy_awww: true`; the GUI section is also hidden unless `niri` is
  available. `dsctl detect` reports the binary path and `awww available:
  disabled` when the flag is false.
- The legacy GUI flow provides a picker and direct path entry, the same resize
  mode dropdown (`crop` default, `fit`, `stretch`, `no`) backed by the shared
  persisted preference, validates and persists the Niri startup entry with
  `--resize <mode>` before running `awww img --resize <mode> -- <image>`, and
  reports external-change confirmations, validation failures before runtime,
  and partial runtime failures clearly.
- Startup entry updates rewrite every matching `awww img` or legacy `swww img`
  entry; a malformed entry missing its path (such as `awww img`) keeps `img`
  and gets the path appended instead of corrupting the command. Missing
  entries add `awww-daemon` plus the image entry; removal deletes every
  matching wallpaper and daemon entry.
- CLI: `dsctl awww --image PATH [--resize MODE] [--config PATH] [--overwrite]`
  and `dsctl awww --remove`; while `features.legacy_awww` is false (or
  overridden by `--settings-config PATH`) the command refuses with a clear
  message naming the config path and `legacy_awww` and touches nothing.

## Tests

Core detection matrix, feature-config parsing/edits/safety/direct apply,
greeter helper validation/creation/mode checks, GUI Settings page
toggle/confirm/worker/reload/error/all-disabled flows, legacy feature gating,
wallpaper marker, resize preference persistence and mode propagation, GUI
confirmation/pending/error and marker behavior, CLI settings
`show`/`set`/override and success/error/JSON/refusal paths, Niri startup
rewriting (including `--resize` normalization), and i18n parity are covered by
fixtures using a fake `awww` binary that logs `img --resize <mode> --`
invocations and can fail on demand. FeralOS awww-session tests verify Niri
config stays untouched.

Missing: image thumbnails and transition controls. Both are optional UX, not
configuration coverage.
