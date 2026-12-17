# desktop-settings — Product Specification

**Status:** implemented; v0.67.0 released
**Version:** 0.67.0
**Date:** 2026-12-16
**Intent:** [`docs/intent/desktop-settings.md`](intent/desktop-settings.md)
**Plan:** [`docs/TASKS.md`](TASKS.md)

## 1. Vision

A small, reliable desktop application that edits the configuration of ashell,
Niri, and the additional FeralOS desktop integrations without a daemon. It
behaves like a native settings app: open a window, change values, review
validation, press Apply. Files remain human-editable TOML, KDL, RUNE, and YAML.

## 2. Users

- Primary: skea999 on Niri 25.11-r2 with ashell, Alpine 3.24.
- Secondary: ashell and Niri users who want a graphical config editor without
  a background service.
- Not for: Hyprland users, users who want live runtime control of ashell, or
  users who want to edit Niri window and layer rules.

## 3. Goals

1. Full configuration coverage for pinned ashell tag `0.12.1` (upstream
   manifest version `0.12.1`).
2. Ursine-parity Niri coverage for the managed subset.
3. Hide a component section when its binary is absent from `PATH`.
4. Lossless edits: comments, ordering, includes, and unknown keys survive.
5. Blocking validation before any write.
6. Explicit Apply per component, with backup and atomic replace.
7. Multi-window UI for confirmations and long lists.
8. No daemon, no IPC server, no auto-start, no network.
9. Upstream schema updates are visible and mechanical.
10. Full Ursine blocking gate plus Nix packaging.

## 4. Non-Goals

- Niri window rules, layer rules, debug options, includes, or raw text editing.
- Hyprland or other compositors.
- Ashell process control or IPC actions.
- Auto-save.
- APK packaging.
- Screenshot or visual regression tests.
- Live preview of the ashell bar or Niri layout.

## 5. Functional Requirements

### 5.1 Startup and detection

- **DS-001** The app opens one main window titled `Desktop Settings`.
- **DS-002** On startup, detect `ashell`, `ashell-validate`, `niri`,
  `greetd`, `regreet`, `veila`, `veila-validate`, `stasis`,
  `stasis-validate`, `raffi`, and `awww` by looking for executable files on
  `PATH`. The detection can be refreshed manually.
- **DS-003** The Ashell section is absent unless **both** `ashell` and
  `ashell-validate` are found. Veila requires `veila` plus `veila-validate`;
  Stasis requires `stasis` plus `stasis-validate`. A missing validator hides
  the section exactly like a missing component and fails validation/apply
  closed.
- **DS-004** If `niri` is not found, the Niri section is absent from the
  navigation and no Niri editor is reachable.
- **DS-005** If neither binary is found, the main window shows a single empty
  state listing the searched commands and a Refresh action.
- **DS-006** Config-file existence never enables a section. A binary with no
  config file enables the section and offers to create the config.
- **DS-007** The About window shows the detected binary and validator paths,
  the pinned ashell, Veila, and Stasis schema versions, and the supported Niri
  range.

### 5.2 Ashell editor

- **DS-010** Cover every field in the pinned ashell tag `0.12.1` (upstream
  manifest version `0.12.1`) `config.toml` through the hand-written typed model
  `AshellValues`: general options, logging, module layout, custom modules,
  updates, workspaces, window title, keyboard layout, system info,
  notifications, tray, tempo, settings, appearance, media player, animations,
  OSD, and `enable_esc_key`.
- **DS-011** Load `~/.config/ashell/config.toml` by default. A missing file
  loads defaults. The path can be overridden with `--ashell-config` for tests.
- **DS-012** Parse the file into `AshellValues` with the model crate's own
  lossless TOML reader. Unknown fields are warnings and are preserved on write.
- **DS-013** Validate the proposed file by running the standalone
  `ashell-validate` binary on a private temporary copy. Exit `1` blocks Apply.
  Unknown fields and semantic normalizations are shown as warnings; a
  normalization that changes a user value requires confirmation.
- **DS-014** Write with `toml_edit` through the model's applier. Only fields
  changed by the user are modified. Comments, ordering, blank lines, and
  unknown keys survive.
- **DS-015** Offer an explicit `Reset to defaults` action that rewrites the file
  canonically after confirmation.
- **DS-016** After Apply, ashell hot reloads the file. The app shows a short
  confirmation and never starts, stops, or signals ashell.

### 5.3 Niri editor

- **DS-020** Cover exactly the Ursine managed subset:

| Section | Fields |
|---------|--------|
| `layout` | `gaps`, `border.width`, `focus-ring.width`, `struts` left/right/top/bottom |
| `animations` | `off`, `slowdown`, `window-open` duration and curve, `window-close` duration and curve |
| `input.keyboard` | `xkb.layout`, `repeat-delay`, `repeat-rate`, `track-layout`, `numlock` |
| `input.touchpad` | `tap`, `natural-scroll`, `dwt`, `accel-speed`, `accel-profile` |
| `input.mouse` | `accel-speed`, `accel-profile`, `natural-scroll` |
| `cursor` | `size`, `theme` |
| `screenshot` | `path` |
| `hotkey-overlay` | `skip-at-startup` |
| `outputs` | name, mode, scale, position, transform, variable refresh rate |
| `environment` | name/value pairs |
| `spawn-at-startup` | argv lists |
| `binds` | key plus one action from the Ursine list or a custom action, with args |
| `gestures` | hot corners, `hot-corners-off`, `dnd-edge-view-scroll`, `dnd-edge-workspace-switch` |

- **DS-021** Load `~/.config/niri/config.kdl` by default. A missing file loads
  defaults. The path can be overridden with `--niri-config` for tests.
- **DS-022** Read and write the root file only. Included files are preserved
  untouched. Nodes inherited from an include are not edited.
- **DS-023** Preserve comments, includes, unknown nodes, and ordering by editing
  only the text ranges of touched nodes and values.
- **DS-024** Validate the complete proposed file with
  `niri validate -c <temporary file>`. A non-zero exit blocks Apply and shows the
  parsed error with line information when available.
- **DS-025** Support Niri 25.11.x, the version shipped by Alpine 3.24 as
  `25.11-r2`. Other versions show a warning; the installed binary remains the
  validator.
- **DS-026** After Apply, Niri hot reloads the file. The app shows a short
  confirmation and never controls the compositor.

### 5.4 Apply pipeline

- **DS-030** Edits stay in memory. Each component has its own dirty state and
  Apply button.
- **DS-031** Apply is disabled while validation is running, when the component is
  not dirty, or when a hard validation error exists.
- **DS-032** Before writing, create a timestamped sibling backup:
  `<file>.desktop-settings-backup-YYYYMMDDTHHMMSS`. Keep the last five backups
  per file and delete older ones. Rotation matches only regular files with the
  exact backup suffix (`[-N]` allowed for same-second collisions).
- **DS-033** Write to a temporary file in the same directory, flush it, preserve
  the existing mode, then rename it over the target. Resolve symlinks and write
  the target, so dotfile symlinks stay intact.
- **DS-034** If the file changed on disk since it was loaded, block Apply and
  offer `Reload` or `Overwrite`. Overwrite requires confirmation.
- **DS-035** Failed validation or failed writes leave the original file
  untouched.
- **DS-036** Destructive actions require a confirmation child window: reset the
  Ashell config to defaults, overwrite an externally modified file, delete a
  custom module, and delete a key binding. Reset to defaults exists only for
  Ashell: emptying Niri or integration configs can make the session or the
  greeter unusable.

### 5.5 Multi-window behavior

- **DS-040** The main window contains the sidebar, the active section, and the
  global status bar.
- **DS-041** Confirmations open in a child window with a clear action name and
  Cancel.
- **DS-042** Long lists open in dedicated child windows: custom modules, module
  layout, workspace names, notification blocklist, ashell color lists, Niri
  outputs, environment, spawn commands, key bindings, and gestures.
- **DS-043** Closing a child window discards unapplied edits in that child unless
  the user confirms.
- **DS-044** The app keeps window state in one `App`; no daemon or separate
  process is used.

### 5.6 Internationalization

- **DS-050** All user-visible strings come from Fluent catalogs.
- **DS-051** Ship `en-US` and `it-IT`. Fall back to `en-US`.
- **DS-052** The initial language follows explicit `--lang`, stored
  preferences, `LC_ALL`, `LC_MESSAGES`, `LANG`, then `en-US`.
- **DS-053** A language switch is available in Preferences and is stored in
  `~/.config/desktop-settings/preferences.toml`.
- **DS-054** A test asserts that every key exists in both catalogs.

### 5.7 Upstream maintenance

- **DS-060** Pin ashell tag `0.12.1` (upstream manifest version `0.12.1`) and
  Niri `25.11`. Record repository, tag, commit, source path, and sha256 in
  `UPSTREAM.toml`.
- **DS-061** Ashell-derived code lives only in the `ashell-validate` crate. Its
  parser module stays close to upstream `config.rs`, so the future upstream PR
  is a minimal diff. The GUI and the model crate never contain ashell-derived
  code.
- **DS-062** The hand-written `AshellValues` model is kept in sync with the
  validator by fixture tests: a full-field fixture must read, apply, and pass
  `ashell-validate`.
- **DS-063** Do not depend on the `niri-config` crate. The Niri managed subset
  is hand-written typed model code in the model crate, tested against `niri
  validate` fixtures, and reviewed against upstream `niri-config` source when
  the pin changes. `scripts/upstream-check.sh` verifies the pinned manifest
  checksum.
- **DS-064** A scheduled workflow runs `scripts/upstream-check.sh` weekly. It
  verifies the pinned ashell and Niri file checksums, reports newer upstream
  release tags, and opens or updates one issue when a pin check fails. It does
  not diff schema fields automatically and never pushes code.
- **DS-065** `scripts/upstream-update.sh ashell|niri <tag>` prints the manual
  update steps and exits non-zero. Maintainers update `UPSTREAM.toml` pins,
  review the derived parser or model against upstream source, and run the
  validator and model fixture tests.
- **DS-066** Track the future upstream ashell command `ashell config validate`.
  When it exists, `ashell-validate` may delegate to it; the GUI keeps using the
  standalone binary.

### 5.8 Default applications

- **DS-067** The Applications tab sets XDG default associations for common
  roles and individual MIME types. It edits only
  `${XDG_CONFIG_HOME}/mimeapps.list`.
- **DS-068** The tab is visible only when `niri` is detected. Terminal
  associations are out of scope; there is no portable XDG role for terminals.
- **DS-069** Only `[Default Applications]` is written. Comments, ordering,
  unknown declarations, and the `[Added Associations]` and
  `[Removed Associations]` sections are preserved byte-for-byte.
  See `docs/specs/default-applications.md`.

### 5.9 Uniform theming

- **DS-085** `desktop-settings-core::theming` reads the persisted Ashell
  `[appearance]` table read-only and builds a typed snapshot (normalized
  colors incl. derived secondary/surface/outline/muted, fonts, weight, scale,
  dark/light, corner radius, workspace colors). Invalid colors, labels,
  weights, scales, or radius tokens fail snapshot creation.
- **DS-086** Propagation writes target GTK3/4/2, Qt5/6 (including OBS Studio
  themes), KDE/Konsole, Flatpak, COSMIC (direct RON config), environment.d,
  Portal, Firefox/Thunderbird, VSCodium/Code, Alacritty, Kitty, Ghostty, Foot,
  Wezterm (safe generated config only when no user config exists), Cava,
  Electron (including Flatpak Logseq), and galculator with marker-protected
  atomic writes, backup rotation, `0600` new files, per-target reports, and a
  three-button minimize toggle. Existing LibreOffice
  `registrymodifications.xcu` is preserved untouched with a no-safe-merge note
  (deferred). The Ashell config and shell config are never modified.
- **DS-087** The GUI Theming section is visible only when the Ashell component
  is detected (`ashell` plus `ashell-validate`) and resolves the config path
  through `ConfigPaths` overrides. Missing configs show an inactive state;
  invalid/reload errors are shown and the theme falls back to `Theme::Dark`.
  The section shows palette swatches/values, fonts, dark/light, target
  availability, the Show minimize checkbox, Reload, and Apply. Apply requires
  the confirmation child window, runs as a worker operation with pending/stale
  handling, reports every target result, and reads the persisted config (never
  an unapplied draft). Loading, Reload, Ashell Reload, and successful Ashell
  Apply refresh the section from disk.
- **DS-088** The GUI converts snapshot colors into an iced custom `Palette`
  (`background`, `text=foreground`, `primary`, `success`, `warning`,
  `danger=error`) and `App::theme` applies it to every window and widget;
  extended palette colors derive from the base so existing sidebar/button
  styles stay readable. Unavailable or invalid snapshots use `Theme::Dark`.
- **DS-089** `dsctl theming` provides CLI parity: `status [--config PATH]
  [--json]`, `show [--config PATH] [--json]`, and `apply [--config PATH]
  [--json] [--show-minimize true|false] [--no-minimize]`. All commands require
  the Ashell component (`ashell` plus `ashell-validate`) like the GUI, resolve
  HOME and `ConfigPaths` with the optional Ashell override, print per-target
  availability/report rows, and serialize typed JSON. Invalid palette/parse/
  config/HOME/missing-component errors exit `2`; failed target results exit `1`;
  written/skipped results exit `0`.
- **DS-090** Theming writes stay strictly under the validated absolute
  non-root `HOME` (rejecting `/`, canonical `/`, and non-normal components),
  reject symlinks and `..` in parent components, validate/normalize snapshot
  colors and labels at the public apply boundary, escape target syntax
  (Wezterm Lua, RON) and reject newline/`=` in INI/env values, and require
  explicit confirmation in the GUI. Tests use temp homes and never write host
  `/tmp` or outside the workspace.
- **DS-091** Theming labels, target names, statuses, report outcomes, notices,
  and confirmation strings exist in both `en-US` and `it-IT` catalogs with
  key-parity tests.
- **DS-092** The theming backend and its palette/theme integration retain the
  Ursine ISC attribution in `NOTICE` and `UPSTREAM.toml`; the COSMIC writer is
  a local hand-written RON schema with no added git dependencies.

## 6. Safety Requirements

- **DS-070** No secrets, tokens, or credentials are read or stored.
- **DS-071** Config paths are canonicalized and must be regular files or
  symlinks to regular files. Refuse directories, devices, and sockets.
- **DS-072** Refuse files larger than 1 MiB.
- **DS-073** Write with the existing file mode; never widen permissions. New
  files use `0600`.
- **DS-074** Never run shell commands built from config values. Niri validation
  passes the config path as one argv element.
- **DS-075** Temporary files are created in the target directory with a unique
  name and removed on failure.
- **DS-076** The app never writes outside the component config paths, the
  preferences file, and the confirmed uniform-theming targets confined under
  the validated user home.
- **DS-077** Every GUI capability has a headless `dsctl` equivalent. List
  editors expose per-item add, update, delete, and move commands; a
  whole-document JSON replacement is not sufficient. A feature is not complete
  until both surfaces expose it.
- **DS-078** Every feature, option, and bugfix has at least one automated test.
  A change is not complete until its behavior is covered; tests are never
  skipped.
- **DS-083** `dsctl apply --data` deep-merges submitted JSON objects over the
  current values; an explicitly supplied empty object `{}` clears that
  map/object, and map-valued fields (Stasis `profiles`, ReGreet `env`, Ashell
  icon/label maps) are replaced wholesale so entries can be deleted.
  `dsctl item … update --data` keeps partial per-item merging; repeatable
  `--clear <KEY>` removes top-level item keys (used for Niri recent-window
  `hotkey_overlay_title` absent/null/string parity).
- **DS-084** Legacy `dsctl awww --image` is config-gated (`features.legacy_awww:
  true` in `/etc/desktop-settings/config.yaml`, default false; the previous
  `DESKTOP_SETTINGS_LEGACY_AWWW` environment variable is removed): it validates
  and persists the Niri startup entry before running `awww img`. Validation or
  external-change failures abort before the runtime update; runtime updates
  still run when the config already records the image, and runtime failures
  after persistence report the partial state clearly. Without the feature,
  legacy availability is false, the GUI section is hidden, and `dsctl awww`
  refuses with a clear message naming the config path while raw binary detection
  still reports the executable.
- **DS-094** Veila validation runs the standalone `veila-validate` binary
  (schema `0.6.0`) on a private temporary copy with the original config
  directory passed as the base for relative includes and user themes. Unknown
  keys are warnings; malformed TOML, types, colors, enums, idle bounds, invalid
  theme names, and invalid existing included files block Apply; missing include
  files are ignored like upstream load semantics. Theme/include targets are
  confined to canonical paths under the config root (including symlink and
  traversal rejection; absolute external includes rejected), capped at 64 entries and
  4 MiB cumulative bytes with deduplicated canonical paths, opened
  non-blocking (`O_NONBLOCK|O_CLOEXEC`, layers also `O_NOFOLLOW`) before
  regular/size checks, and included values are not echoed in errors.
  `dsctl show|validate|set|item|apply` and GUI Validate/Apply use the subprocess
  validator; missing validators/components fail closed.
- **DS-095** Stasis validation runs the standalone `stasis-validate` binary
  (FeralOS schema `1.6.3`, forward-compatible with reference `1.7.0` lid/game
  keys) on a private temporary copy. Malformed RUNE, unknown keys/action
  fields, wrong types, invalid regexes, bad indentation, duplicate or unclosed
  blocks, missing `default`, invalid modes, empty profiles/containers,
  fieldless action blocks, and excessive value/block/variable nesting (limit
  64) block Apply; duplicate detection uses linear sets, resolved `$env` values
  are not echoed in diagnostics, and the main path opens non-blocking with
  `O_NONBLOCK|O_CLOEXEC` plus `fstat` regular/size checks. `dsctl
  show|validate|set|item|apply` and GUI Validate/Apply use the subprocess
  validator; missing validators/components fail closed.
- **DS-093** FeralOS awww session is the default awww flow guarded by
  `features.awww_session` (default true): detection is
  `awww` on `PATH` without requiring Niri or legacy markers; the GUI section
  provides image input/picker (resetting directory/entries and stale errors on
  open), confirmation, pending/error/notice states, and a worker that runs only
  `awww img -- <canonical path>` without editing Niri config or startup entries.
  After success it ensures the parent (`0700`) and empty
  `~/.config/wayle/.wallpaper-seeded` seed-guard marker (`0600`, opened
  `O_NOFOLLOW|O_CREAT|O_APPEND`, checked regular via `fstat`) and surfaces
  marker errors; HOME must be absolute with only normal components and must not
  be/canonicalize to `/`. CLI parity is `dsctl awww-session --image PATH
  [--json]` with validation, runtime errors, marker creation/failure, and exit
  codes.
- **DS-079** Privileged helper uploads use a private `0700` directory with
  `0600` files, opened with `O_NOFOLLOW` and checked by `fstat` for regular
  file, owner, and 1 MiB cap. The helper requires a valid `PKEXEC_UID` and
  returns generic parse errors without config contents. New privileged greeter
  files use `0600`; the settings component (`--component settings`, fixed
  `/etc/desktop-settings/config.yaml`, allowed root `/etc/desktop-settings`)
  validates YAML with the system config parser, allows creation from an empty
  original with external-change checks, uses `0640` for new files, preserves
  existing modes, and rejects symlink/non-regular targets, backups, and
  atomically replaces with the shared helpers. The polkit policy text covers
  greeter and system feature configuration.
- **DS-080** Validators run in their own process group. A timeout terminates
  the group and returns without waiting for blocked output readers.
- **DS-081** Bounded regular-file reads apply to configs, preferences, desktop
  entries, and mimeapps files. Application discovery ignores relative XDG
  paths, directory symlinks, cycles, and entries over 1 MiB.
- **DS-082** `awww` image paths are canonicalized to regular absolute files and
  passed after `--`.
- **DS-096** System feature flags live in root-owned
  `/etc/desktop-settings/config.yaml` as YAML `features:` booleans for `ashell`,
  `niri`, `greetd`, `regreet`, `veila`, `stasis`, `raffi`, `awww_session`,
  `legacy_awww`, `theming`, and `applications` (all default true except
  `legacy_awww` false). Parsing uses `yaml-rust2`; unknown keys/nested custom
  configuration/comments/ordering are preserved by line-preserving updates.
  Missing files use defaults. Real-path loads reject symlinks, non-regular
  files, >1 MiB files, group/world-writable modes, and non-root ownership;
  explicit override paths keep the non-owner checks. Invalid YAML returns a
  clear error while detection falls back to defaults and the Settings page
  surfaces the error. Disabled features hide GUI sections, make components
  unavailable, and refuse CLI operations with clear messages; `detect` keeps
  raw binary paths and reports disabled availability. The always-visible
  Settings GUI page toggles features (labels/descriptions in en-US and it-IT)
  with path/load error display, Reload, confirmation, worker pending/error/
  notice states, and post-save refresh without restart; `dsctl settings
  show|set` and global `--settings-config PATH` provide CLI parity. Writes use
  the direct atomic/backup path for writable overrides and pkexec helper for
  root-owned `/etc`, with `assets/desktop-settings-config.yaml` as the default
  packaging asset. See `docs/system-settings.md`.

## 7. Architecture

### 7.1 Shape

Cargo workspace with eight crates and five shipped binaries. Split by
responsibility: `core` is framework-agnostic, GUI and CLI are thin adapters.
See [ADR 0004](adr/0004-validator-and-model-workspace.md).

| Crate | Kind | Ships | Contains |
|-------|------|-------|----------|
| `desktop-settings-gui` | lib + thin bin `desktop-settings` | GUI binary | iced UI, app state, Ashell-derived global theme |
| `desktop-settings-cli` | lib + thin bin `dsctl` | headless CLI | detect, show, validate, set, apply, reset, preferences, about, per-item item, awww-session, config-gated awww, settings show/set, theming status/show/apply |
| `desktop-settings-core` | library only | nothing | detection, paths, prefs, system feature config, validation orchestration, backup/atomic/apply pipeline, uniform theming snapshot/targets/writers |
| `desktop-settings-model` | library only | nothing | hand-written typed models + lossless readers/appliers |
| `desktop-settings-i18n` | library only | nothing | Fluent catalogs + loader |
| `ashell-validate` | lib + thin bin `ashell-validate` | validator CLI | ashell-derived schema + validation (PR candidate) |
| `veila-validate` | lib + thin bin `veila-validate` | validator CLI | Veila-derived schema, layering, color/enum/idle validation |
| `stasis-validate` | lib + thin bin `stasis-validate` | validator CLI | Stasis-derived RUNE schema/parser (GPL-3.0-only crate) |

Dependency direction (one-way, no cycles):

```text
gui -> core -> model
cli -> core -> model
gui, cli -> i18n
ashell-validate, veila-validate, stasis-validate: standalone, depend on nothing of ours
```

Crate roots live under `src/<crate>/`: each crate holds `Cargo.toml` and its
compiled source files directly, with no nested `src/` directory. Tests and
fixtures live in the workspace `tests/` tree. Shared versions come from
`[workspace.dependencies]`; shared metadata from `[workspace.package]`.

```text
src/
├── desktop-settings-gui/        # GUI crate (bin: desktop-settings)
│   ├── Cargo.toml
│   ├── lib.rs                   # run(), app, view wiring
│   ├── main.rs                  # thin: parse CLI, init logging, run
│   ├── app.rs                   # App state, update, view, subscriptions
│   ├── cli.rs                   # GUI argument surface
│   └── ui/                      # shell, dialogs, lists, typed sections
├── desktop-settings-cli/        # headless CLI crate (bin: dsctl)
│   ├── Cargo.toml
│   ├── lib.rs                   # run(): command dispatch
│   └── main.rs                  # thin: parse args, init logging, run
├── desktop-settings-core/       # framework-agnostic logic
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── detect.rs                # binary/validator detection
│   ├── paths.rs                 # config path resolution + overrides
│   ├── prefs.rs                 # app preferences file
│   ├── validate.rs              # subprocess wrappers: validator binaries, niri validate
│   ├── theming/                 # Ashell palette snapshot + target writers (Ursine-derived)
│   └── fs/                      # atomic write, backup rotation, conflict guards
├── desktop-settings-model/      # typed models + lossless readers/appliers
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── error.rs
│   ├── ashell/{values,read,apply}.rs
│   └── niri/{values,read,apply}.rs
├── desktop-settings-i18n/       # Fluent catalogs + loader
│   ├── Cargo.toml
│   ├── lib.rs
│   └── locales/                 # en-US, it-IT (include_str!, compiled in)
├── ashell-validate/             # validator crate (ashell-derived code lives here only)
│   ├── Cargo.toml
│   ├── lib.rs                   # exposes parse_and_validate + report types
│   ├── main.rs                  # thin CLI: <path> [--json], exit codes
│   ├── config.rs                # pinned ashell tag schema + validation, no GUI deps
│   └── report.rs                # ValidationReport, JSON types
├── veila-validate/              # Veila-derived validator crate
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── main.rs                  # <path> [--json] [--base-dir DIR]
│   ├── schema.rs                # typed schema + unknown-key warnings
│   ├── validate.rs              # theme/include layering + semantic checks
│   ├── color.rs                 # upstream color syntax
│   └── report.rs
└── stasis-validate/             # Stasis-derived validator crate (GPL-3.0-only)
    ├── Cargo.toml
    ├── lib.rs
    ├── main.rs                  # <path> [--json]
    ├── rune.rs                  # strict RUNE subset parser + schema
    └── report.rs
```

Tests never live under `src/<crate>/`. Crate roots contain compiled code and
their manifest only. All tests and fixtures live in the workspace `tests/`
tree and are wired to their crate with explicit `[[test]]` entries, following
the Ursine layout:

```text
tests/
├── ashell-validate/
│   ├── parser.rs           # parser + report tests (crate: ashell-validate)
│   ├── cli.rs              # exit codes, JSON report (crate: ashell-validate)
│   └── fixtures/
│       ├── ashell-full.toml
│       ├── invalid-syntax.toml
│       ├── invalid-enum.toml
│       ├── invalid-type.toml
│       └── unknown-field.toml
├── desktop-settings-model/
│   ├── niri.rs             # KDL read/apply tests (crate: desktop-settings-model)
│   ├── ashell.rs           # TOML read/apply tests (crate: desktop-settings-model)
│   ├── sync.rs             # model <-> ashell-validate sync tests
│   └── fixtures/
│       └── niri/*.kdl
├── veila-validate/
│   ├── parser.rs           # schema/semantic tests (crate: veila-validate)
│   ├── fixtures.rs         # fixture checks
│   ├── cli.rs              # exit codes, JSON report, bounds
│   └── fixtures/           # valid/invalid Veila TOML + layers
├── stasis-validate/
│   ├── parser.rs           # RUNE/schema tests (crate: stasis-validate)
│   ├── fixtures.rs         # FeralOS/upstream/lid-grace fixtures
│   ├── cli.rs              # exit codes, JSON report, bounds
│   └── fixtures/           # valid/invalid RUNE
├── desktop-settings-core/
│   ├── detect.rs           # detection matrix (crate: desktop-settings-core)
│   ├── pipeline.rs         # backup/atomic/conflict tests
│   ├── validate.rs         # subprocess orchestration with fake binaries
│   └── fixtures/fake-bin/  # fake validator / niri executables
├── desktop-settings-cli/
│   └── cli.rs              # dsctl commands (crate: desktop-settings-cli)
└── desktop-settings-gui/
    └── app.rs              # selection/refresh state (crate: desktop-settings-gui)
```

Each crate declares its tests with `[[test]] name = "..." path =
"../../tests/<crate>/<file>.rs"`. `cargo test --workspace --all-targets
--locked` compiles and runs them.

### 7.2 Runtime

- iced 0.14 with the Elm architecture: `App`, `Message`, `update`, `view`,
  `subscription`.
- Multi-window through `iced::window::{open, close, Id}` and a per-window state
  map.
- Renderer: wgpu with the tiny-skia fallback.
- No daemon, no background service, no network, no auto-start, no file watcher.
- The GUI never links ashell upstream code.

### 7.3 Ashell integration

- `src/ashell-validate` owns the ashell schema and validation derived from
  the pinned ashell tag `0.12.1` (upstream manifest version `0.12.1`)
  `config.rs`.
- The validator runs as a subprocess on any proposed file; exit `1` blocks
  Apply.
- `desktop-settings-model` holds hand-written `AshellValues` and a lossless
  `toml_edit` reader/applier. It is kept in sync with the validator through
  fixture tests.
- There is no in-process ashell validation in the GUI.

### 7.3.1 Veila and Stasis integration

- `src/veila-validate` owns the Veila `0.6.0` schema/validation extraction;
  `src/stasis-validate` owns the Stasis `1.6.3`-aligned strict RUNE parser and
  schema (GPL-3.0-only crate). Both run as subprocesses on proposed files;
  exit `1` blocks Apply and a missing validator fails closed.
- `desktop-settings-model` keeps the hand-written typed values and lossless
  readers/appliers; the validators remain mandatory for validation.
- Draft Veila validation passes the original config directory as `--base-dir`
  so relative includes and user themes resolve as on disk.
- Source pins, licenses, and not-extracted validator decisions are recorded in
  `UPSTREAM.toml`, `NOTICE`, and `docs/validators.md`.

### 7.4 Niri integration

- `desktop-settings-model` holds the hand-written Ursine subset
  (`NiriValues`), with lossless `kdl`-span readers and appliers.
- Validation shells out to the installed `niri validate -c <temp>`.
- The app never links `niri-config`, smithay, libinput, or udev.
- The pinned `niri-config` manifest checksum is verified by
  `scripts/upstream-check.sh`; managed declarations are reviewed manually when
  the pin changes.

### 7.5 Dependencies

- GUI: `iced` 0.14, `clap`, `toml_edit` via the model, `fluent-bundle`,
  `unic-langid`, `log`, `anyhow`, `thiserror`.
- Model: `serde`, `toml`, `toml_edit`, `kdl`, `thiserror`.
- Validators: `serde`, `toml`, `serde_ignored`, `regex`, `hex_color`,
  `serde_json`; Veila adds `toml`, Stasis adds `regex`. No `rune-cfg` crate
  dependency.
- Exact versions are pinned in each crate and in `Cargo.lock`.
- No dependency may add a daemon, network listener, or background service.

## 8. Quality Gates

The gate is the same blocking sequence used by Ursine, run in the Alpine
container:

1. `cargo fmt --all -- --check`
2. clippy and tests in one pass:
   `RUSTC_WORKSPACE_WRAPPER=clippy-driver CLIPPY_ARGS=-Dwarnings cargo test --workspace --all-targets --locked`
3. `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
4. `typos`
5. `pii-scan` self-test and tracked-file/staged-blob scan (email and phone,
   including `.agents/`/`.opencode/`, binary/NUL-safe, token-hash allowlist)
6. `editorconfig-checker`
7. `shellcheck -x` and `shfmt -d` on scripts and hooks
8. `taplo fmt --check`
9. `actionlint`
10. `zizmor .github/workflows`
11. `gitleaks detect --source . --log-opts=--all --redact --no-banner`
12. `scripts/advisory-review-check.sh` (blocking: fails once deny.toml
    Review-by has passed)
13. `cargo deny check advisories` (report only: iced/wgpu/winit stack)
14. `cargo audit --deny warnings` (report only: iced/wgpu/winit stack)
15. `cargo deny check licenses bans sources` (blocking; license/bans/sources
    graph covers x86_64 and aarch64 musl)
16. `cargo machete` (blocking)
17. `cargo geiger` (blocking)
18. `jscpd` with the 50-token, threshold-0 config (blocking)
19. duplicate crate version rows outside
    `scripts/duplicate-crate-allowlist.txt` on the shipped musl target
    (blocking; version drift, unknown crates, and stale rows fail; see
    `docs/coverage/dependency-duplicates.md`)
20. `cargo cyclonedx` SBOM (normalized refs/timestamp/serial for determinism)
21. `markdownlint-cli2`
22. release build
23. Nix flake checks and package build (tag-only `nix.yml`, outside this gate
    and not a dependency of release publish)

A missing blocking tool is a failure. The vulnerability reports are
intentionally report-only; the advisory Review-by date gate is blocking. The
ignored advisories were reviewed on 2026-12-16 with review by 2027-06-15:
lru panic-safety is mitigated by release `panic = "abort"`, ttf-parser is
unmaintained with no patch, and paste via metal is Apple/target-only.

Additional application tests:

- Ashell: full example config parses; every field has a UI mapping; unknown
  fields warn and survive; invalid syntax and enum values block; whitespace and
  comments survive a round trip.
- Niri: every managed section reads and writes; comments and includes survive;
  invalid KDL blocks; `niri validate` rejects a semantic error; no managed node
  is duplicated by an edit.
- Apply: backup rotation, atomic replace, symlink target, mode preservation,
  external-change conflict, failed validation leaves the file byte-identical.
- Detection: binary present/absent combinations; config-only does not enable.
- UI state: dirty transitions, child-window open/close, confirmation gating.
- i18n: en-US and it-IT key parity.

## 9. Build and Release

- Alpine 3.24 container, pinned Rust 1.89. The `@edge` repositories are used
  only for tools absent from the base release and for the musl/musl-dev/
  musl-utils `1.2.6-r7` overlay fixing CVE-2026-107891; edge packages are not
  version-pinned. The image copies the system musl `libc.a`/CRT objects into
  rustup's self-contained musl sysroot so the static-pie release binary links
  system musl 1.2.6-r7; `scripts/verify.sh` asserts the binary strings and
  rejects the older bundled musl 1.2.3.
- `ci/Containerfile` is the single build, test, static-analysis, and packaging
  image. It installs the Rust toolchain under `/opt/rustup` and `/opt/cargo`
  and runs as non-root `builder` (UID/GID 1000); Makefile and GitHub CI,
  release, and upstream workflows also pass the host non-root UID/GID so
  mounted `artifacts/` files stay host-owned.
- Nix flake exposes `packages.<system>.default` and `checks` for
  `x86_64-linux` and `aarch64-linux`.
- Tagged releases publish a binary tarball containing `desktop-settings`,
  `dsctl`, `ashell-validate`, `veila-validate`, `stasis-validate`, the
  `libexec/desktop-settings-privileged` helper copy, the polkit action policy,
  `/etc/desktop-settings/config.yaml` (default feature YAML), the desktop entry,
  the icon, README, LICENSE, NOTICE, UPSTREAM.toml,
  THIRD-PARTY-NOTICES.md, and a sha256 file. Tarball members use numeric root
  ownership (UID/GID 0), fixed `0755`/`0644` modes plus `0640` for the system
  feature config, sorted order, and fixed mtime/gzip metadata so repeated
  packaging is byte-identical. The separate third-party notice asset carries
  the full deterministic license bundle: crate metadata, SHA-256-deduplicated
  license/copyright texts from locked sources, and SPDX fallback texts without
  invented copyright (licenses are enforced by cargo-deny and recorded in the
  SBOMs). The Nix package installs the generated `THIRD-PARTY-NOTICES.md` in
  `share/doc/desktop-settings` and the default feature YAML under `etc` and applies the release archive plus
  gitignore/secret/temp filters to its source; installing the helper at
  `/usr/libexec` and policy at `/usr/share/polkit-1/actions` remains an
  administrator/package-manager step. They also publish a source tarball
  `desktop-settings-<version>-source.tar.gz` with fixed modes and sha256,
  excluding local agent/skill tooling (`.agents/`, `.agent-memory/`,
  `.opencode/`, `.opencode-agents-version`, `skills-lock.json`, `opencode.json`)
  and `references/` via `.gitattributes`, plus deterministic CycloneDX SBOM
  files (normalized work paths/refs, commit timestamp, and serial number).
  Release artifacts receive GitHub build provenance attestations; detached
  GPG/cosign signing of tags/checksums remains deferred. The helper and policy
  must be installed root-owned by the package manager or an administrator;
  privileged greeter writes fail closed without them.
- `ci.yml` runs the blocking gate on pushes to `main` and pull requests.
  `nix.yml` runs independently on `v*` tags and is not a dependency of
  `release.yml` publish; a Nix check failure does not block GitHub release
  publication. `release.yml` validates the tag against `Cargo.toml` and
  `CHANGELOG.md`, checks the tag is clean, scopes contents write to its publish
  job, and publishes on `v*` tags.
- The Nix flake source filter uses the same exclusions as the release source
  archive for local agent/skill tooling, `opencode.json`, and `references/`.

## 10. Acceptance Criteria

- [x] App starts on Niri 25.11-r2 and shows both sections.
- [x] Ashell section is absent when `ashell` or `ashell-validate` is not on
      `PATH`; Veila and Stasis sections are absent when their validator is
      missing; Niri section is absent when `niri` is not on `PATH`.
- [x] Every pinned ashell tag field is reachable in the UI and round-trips.
- [x] Every Ursine Niri managed field is reachable and round-trips.
- [x] Comments, includes, ordering, and unknown nodes survive both editors.
- [x] Invalid TOML, invalid enum values, and invalid KDL never reach disk.
- [x] `niri validate` failure blocks Niri Apply; Veila and Stasis validator
      failures block their Apply paths.
- [x] Apply writes a backup and atomically replaces the target.
- [x] Child windows open for confirmations and long lists.
- [x] English and Italian catalogs are complete.
- [x] Uniform theming from the Ashell palette is available in GUI and CLI,
      uses a confirm-gated global GUI theme with `Theme::Dark` fallback, writes
      COSMIC RON and safe Wezterm config, and preserves LibreOffice registry
      with a no-safe-merge note.
- [x] Full blocking gate and Nix package pass.
- [x] Tagged release contains the musl binary tarball and checksum.
- [x] Repository is public at `skea999/desktop-settings`.

## 11. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| `AshellValues` model drifts from `ashell-validate` parser | Invalid writes or false rejections | Full-field fixture, round-trip tests, every Apply validated by the binary, upstream pin check and manual schema review |
| Full ashell hand-written model is large | Long implementation | Typed structs per section, fixture-driven tests, sections split in UI |
| Lossless KDL editing is hard | Comments or includes damaged | Span-based text replacement, golden fixtures, property tests |
| Niri output format changes | Validation mismatch | Target 25.11-r2, use official binary, record version in About |
| wgpu fails in VM | App cannot render | tiny-skia fallback enabled in iced |
| Build time grows | Slow CI | No niri-config/smithay; single container; Cargo cache |
| External edits race with Apply | User loses changes | Conflict detection, Reload/Overwrite confirmation |
| `ashell-validate` missing on user systems | Ashell section unusable | Section hidden without the binary; packaging ships both binaries |
| `veila-validate`/`stasis-validate` missing on user systems | Veila/Stasis sections unusable | Sections hidden without their validators; packaging and Nix install all three validator binaries |
| Stasis validator schema misses FeralOS pin | False acceptance or rejection | Pin `1.6.3` in UPSTREAM.toml, test FeralOS fixture + upstream examples, document 1.7 forward keys |
