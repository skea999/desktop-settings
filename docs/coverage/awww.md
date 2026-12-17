# awww coverage

Upstream: current awww. Status: **action-only** (FeralOS awww session by
default; legacy Niri startup-entry integration is explicit opt-in).

awww has no configuration file. There are two independent flows.

## FeralOS awww session (default)

- Detection: `awww` executable on `PATH`; it does not require Niri or any
  legacy startup marker, and it is independent of the legacy opt-in.
- GUI section: `FeralOS awww` sidebar section with image path input, guided
  image picker (reset directory/entries from the current path or home, clears
  stale errors, and renders errors through the `awww-session-error` key),
  confirmation window, pending state, and error/notice status. Selecting an
  available section uses the standard component visibility rules.
- Apply runs only `wallpaper::set`: `awww img -- <canonical absolute image>`
  with the shared timeout, through the GUI worker. It never reads or edits
  Niri config or `spawn-at-startup` entries.
- After a successful `awww img`, the parent directories (`0700`) and empty
  marker `~/.config/wayle/.wallpaper-seeded` (`0600`, opened
  `O_NOFOLLOW|O_CREAT|O_APPEND`, checked regular via `fstat`) are ensured for
  the FeralOS `awww-session` seed guard. Marker/parent failures (including
  symlink swaps and degenerate `/`/non-normal HOME values) are surfaced as
  errors consistently by GUI and CLI; a successful wallpaper change is not
  reported as fully complete.
- CLI parity: `dsctl awww-session --image PATH [--json]` validates HOME and the
  image, invokes the detected `awww` binary, creates the marker, and exits `0`
  on success or `2` for a missing/invalid image, invalid HOME, missing `awww`,
  runtime failure, or marker failure. The JSON form reports the canonical image
  path and marker path.
- Image paths are canonicalized to regular absolute files; directories,
  missing files, and leading-hyphen filenames are handled safely with `--`.

## Legacy awww/Niri integration (opt-in)

The legacy flow is preserved intact but disabled by default as if `awww` were
absent. Set `DESKTOP_SETTINGS_LEGACY_AWWW=1` to enable detection, the legacy
GUI section, and `dsctl awww`.

- Legacy detection requires `awww` on `PATH` with the opt-in enabled; the GUI
  section is also hidden unless `niri` is available.
- The legacy GUI flow provides a picker and direct path entry, validates and
  persists the Niri startup entry before running `awww img`, and reports
  external-change confirmations, validation failures before runtime, and
  partial runtime failures clearly.
- Startup entry updates rewrite every matching `awww img` or legacy `swww img`
  entry; a malformed entry missing its path (such as `awww img`) keeps `img`
  and gets the path appended instead of corrupting the command. Missing
  entries add `awww-daemon` plus the image entry; removal deletes every
  matching wallpaper and daemon entry.
- CLI: `dsctl awww --image PATH [--config PATH] [--overwrite]` and
  `dsctl awww --remove`; without `DESKTOP_SETTINGS_LEGACY_AWWW=1` the command
  refuses with a clear opt-in message and touches nothing.

## Tests

Core detection matrix, wallpaper marker, GUI confirmation/pending/error and
marker behavior, CLI success/error/JSON/refusal paths, Niri startup rewriting,
and i18n parity are covered by fixtures using a fake `awww` binary that logs
`img --` invocations and can fail on demand. FeralOS awww-session tests verify
Niri config stays untouched.

Missing: image thumbnails and transition controls. Both are optional UX, not
configuration coverage.
