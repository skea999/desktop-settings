# Changelog

All notable changes to this project are documented in this file (Keep a Changelog format, newest first). Policy: `.opencode/rules/workflow.md`.

## [0.63.0] — 2026-12-16

### Changed

- GUI performance and responsiveness pass: validation subprocesses, in-process
  validation parses, component apply file I/O/fsync, privileged pkexec applies,
  awww runtime updates, and Applications writes now run as worker operations
  delivered through iced Tasks instead of blocking `update()`. Per-component
  pending state disables duplicate Validate/Apply/Reload/Reset/Awww actions,
  associates results with their component and draft, aborts stale validation
  snapshots if the draft changes, keeps newer edits dirty after an in-flight
  apply, and preserves validation-report caching, mandatory validation,
  external-change guards, and overwrite confirmation. Draft rendering is
  coalesced/debounced and flushed deterministically before Validate/Apply and
  accessors so rapid edits avoid per-keystroke full config re-renders while
  invalid-input errors remain retained; covered by slow-validator,
  deferred/threaded executor, stale-draft, overwrite-confirmation,
  Apps-write, and debounce/flush tests. Ashell, Veila, greetd, and ReGreet
  forms now cache the serialized baseline `DocumentMut` via
  `TomlRenderCache`/`apply_cached`, avoiding old-value serialization and
  parsing on every draft render while rebuilding the cache on reload,
  draft replacement, and apply; covered by model parity tests and GUI
  edit/reload/external-apply/language/component-switch cache tests.
- Fluent catalogs now parse and install once per locale into shared concurrent
  bundles, so repeated translator creation and language switches reuse safe
  cached state without changing output or fallback; PATH detection splits
  `PATH` once and resolves all binaries in one pass with unchanged precedence
  and missing-binary behavior. Covered by thread-sharing and PATH-parity tests.
- The CI workflow restores bounded Cargo registry index/cache directories
  under `artifacts/cargo-home` using pinned `actions/cache` commit
  `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` (v6.1.0), keyed by `Cargo.lock`,
  `ci/Containerfile`, and `rust-toolchain.toml`, and makes the image build
  explicitly non-pushing; the release workflow stays cache-free to avoid cache
  poisoning of published artifacts. Dev/test profiles disable dependency
  debuginfo while keeping workspace debug and release settings unchanged;
  `cargo-geiger` stays per-crate because 0.13.0 rejects virtual workspace
  manifests, and release LTO/linker settings remain unchanged pending
  benchmarks.

## [0.62.0] — 2026-12-16

### Changed

- Low-risk performance pass: shared TOML readers parse typed values without cloning the lossless document; unchanged TOML and Veila applies return source before serialization or validation round-trips; validation polling backs off from 1 ms and ephemeral validation drafts skip fsync while privileged uploads and atomic writes stay durable; empty-argument Fluent formatting skips argument allocation; GUI startup resolves paths and preferences once and the test constructor skips the Niri version probe; CLI localizes only `detect`; dev/test profiles use `debug = 1` with release settings unchanged.
- GUI performance pass: Apps view caches discovered entries, effective mimeapps defaults, role options, MIME-to-app indexes, lowercased search rows, and filtered page indices, reloading on open/refresh/reload/write; Veila caches its JSON tree and static path tokens with direct row lookups; Niri, Ashell, and Raffi list views borrow cached rows instead of cloning full vectors; GUI validation reports are cached by component, exact draft bytes, and detection identity and reused across repeated validation and overwrite confirmation while edits, reloads, and detection changes invalidate the cache and external-change checks remain intact.

## [0.61.1] — 2026-12-16

### Fixed

- Privileged-helper setuid/setgid tests tolerate Nix sandbox `EPERM` when
  setting special mode bits, so Nix flake checks pass while the rejection
  logic remains covered where mode changes are permitted and via helper
  validation.

## [0.61.0] — 2026-12-16

### Added

- `dsctl item … update` accepts repeatable `--clear <KEY>` to remove top-level
  item keys; Niri recent-windows binds now round-trip all three
  `hotkey-overlay-title` states (`absent`, explicit `null`, and string) across
  model, CLI, and GUI. The GUI exposes a `default`/`null`/`custom` title mode
  control alongside the title input.

### Changed

- Release binary tarballs now use numeric root ownership (UID/GID 0) and fixed
  `0755`/`0644` modes, with per-member ownership/mode assertions; source
  tarballs use fixed modes and exclude `.agents/`, `.agent-memory/`,
  `.opencode/`, `.opencode-agents-version`, `skills-lock.json`, and
  `references/` via `.gitattributes`; README installs root:root files and
  verifies helper/policy ownership; a package smoke test runs in the gate.
- Upstream metadata now records the post-tag ashell snapshot
  `0.12.1-171-g650887e` (base tag `0.12.1`; upstream manifest version
  `0.12.1`) across `UPSTREAM.toml`, schema constants, README, NOTICE, docs,
  coverage, and state. The upstream drift workflow builds and runs the
  hardened non-root CI image; artifact directories use owner-only `0700`
  modes; `nix.yml` no longer accepts flake config; `docs-check.sh` validates
  state status, handoff/MILESTONES release versions, and CHANGELOG headings.
- CI image overlays musl, musl-dev, and musl-utils `1.2.6-r7` from
  edge/main for CVE-2026-107891 (Alpine 3.24 base still shipped `1.2.6-r3`);
  `Cargo.lock` updates `owned_ttf_parser` `0.25.1` to `0.25.3` and
  `ab_glyph` `0.2.32` to `0.2.33` (the compatible release requiring 0.25.3).
- `dsctl apply --data` keeps object deep-merge for partial documents, but an
  explicit empty object `{}` clears that map/object and map-valued fields
  (Stasis `profiles`, ReGreet `env`, Ashell icon/label maps) replace wholesale;
  per-item `update --data` keeps partial merging.
- Documentation covers the new CLI/apply semantics, Raffi YAML flow-map
  handling, TOML inline-table set behavior, awww persistence order, and Niri
  title states.

### Fixed

- `scripts/upstream-check.sh` downloads pinned files to files under
  `artifacts/` and hashes the preserved bytes instead of stripping trailing
  newlines with command substitution; `--self-test` proves the
  newline-preserving file hash differs from the stripped hash.
- State/handoff/MILESTONES/CHANGELOG cleanup: removed the duplicate `0.53.0`
  changelog date, updated stale Unreleased milestones with `v0.60.0`, fixed
  PROJECT acceptance checkboxes/status, replaced stale CONTRIBUTING patch-series
  text and pinned-edge claims, and refreshed docs/state after the non-root
  builder change.
- Raffi YAML section headers with trailing comments (`general: # General
  settings`) are located by key and colon, preserving comments. Empty inline
  mappings (`addons: {}`, `theme_colors: {}`, `preview: {}`) and null headers
  normalize to block mappings with comments intact when children are inserted;
  non-empty flow mappings are rejected clearly at parse and edit instead of
  writing invalid YAML.
- Raw CLI `set` for Ashell, greetd, and ReGreet preserves item decorations and
  trailing comments and edits nested TOML inline tables keywise through
  `as_table_like_mut`, keeping unknown keys intact.
- `dsctl awww --image` validates and persists the Niri startup entry first,
  aborts before `awww img` on validation or external-change failures, always
  runs the runtime update when the config already records the image, and
  reports runtime failures after persistence as partial state.
- Niri wallpaper startup repair appends the image path to malformed entries
  such as `awww img` (and option-only commands) instead of replacing `img`
  and corrupting the command.

### Security

- Container artifact precreation uses owner-only `0700` modes instead of
  world-writable permissions; the upstream drift workflow runs the built CI
  image as the host UID/GID with a read-only rootfs, dropped capabilities,
  no-new-privileges, and tmpfs `/tmp` instead of root plus runtime `apk add`.
  Source release archives omit undeclared third-party agent/skill tooling and
  local reference checkouts.
- Privileged helper copies (`desktop-settings-privileged` or the fixed
  `/usr/libexec/desktop-settings-privileged` path) now detect helper mode
  from the running executable path before normal clap dispatch and allow only
  the exact hidden `privileged-apply` command shape. Every other subcommand
  and flag (`set`, `apply`, `reset`, `validate`, `awww`, `--help`, `--version`)
  is rejected before any file operation.
- Privileged helper validation now rejects setuid/setgid mode bits and file
  capabilities (`security.capability`), and the production helper requires
  both real and effective uid 0 before trusting `PKEXEC_UID`.
- Atomic writes set the temporary file mode through the open descriptor
  (`fchmod`) before writing and use unpredictable temp names from
  `rustix::rand`; non-overwrite applies recheck the target content immediately
  before rename.
- Backup creation now uses a bounded, no-follow regular-file read, rejecting
  FIFO, symlink, socket, and oversized backup inputs without blocking.
- greetd and ReGreet parsing now enforces strict semantic validation in CLI,
  GUI, apply, and privileged helper paths: empty/default-only files,
  missing required greetd `terminal`/`default_session` sections or fields,
  invalid `terminal.vt` types/ranges/keywords, invalid ReGreet enums,
  durations, alignments, ranges, command arrays, and unsafe control or
  line/format separator strings are rejected. Unknown keys remain preserved
  for lossless edits.
- Stasis validation rejects reserved `ac`/`battery`/`end` action and profile
  names, newlines/colons, duplicates, fieldless custom action blocks, and
  profiles that would disappear on parse; every action name is checked before
  rendering default, profile, `ac`, and `battery` containers. Empty CLI
  profile adds default to `mode "overlay"`, and apply reparses and verifies
  managed value round-trips.
- Niri KDL rendering escapes U+2028/U+2029 and Unicode bidi/format controls,
  reparses rendered output, and normalizes raw unsafe separators in untouched
  strings. Stasis regexes reject trailing backslashes before rendering.

## [0.60.0] — 2026-12-16

### Changed

- `ci/Containerfile` no longer runs as root: the Rust toolchain installs
  under `/opt/rustup` and `/opt/cargo`, a non-root `builder` user
  (UID/GID 1000) owns the runtime, and the image defaults to `USER builder`.
- Makefile and GitHub CI/release containers pass the host non-root UID/GID
  and set `RUSTUP_HOME=/opt/rustup`; mounted `artifacts/` stay host-owned and
  existing read-only-rootfs, tmpfs, capability-drop, and no-new-privileges
  hardening is unchanged.

## [0.59.1] — 2026-12-16

### Fixed

- CI and release workflows pre-create world-writable `artifacts/home`,
  `artifacts/cargo-home`, and `artifacts/dist` before starting the
  capability-dropped container, fixing `mkdir: Permission denied` on
  GitHub-hosted runners where the checkout is owned by a non-root user.
- `make build/check/fmt/upstream-check` pre-create writable artifact
  directories with the same rationale.

## [0.59.0] — 2026-12-16

### Added

- Veila color fields now support lossless string (`#RRGGBB`, `#RRGGBBAA`,
  `rgb()`, `rgba()`) and integer `[r,g,b]`/`[r,g,b,a]` array representations
  with syntax, bounds, finite-alpha, and control-character validation. The
  original representation is preserved across reads and applies, and CLI
  `set veila` accepts TOML arrays.
- Closed-enum validation for all Veila enum fields in the model, read, apply,
  CLI, and GUI dropdowns, with clear rejection of unsupported values.
- Model, CLI, and GUI tests for RGB array/string round-trips, representation
  preservation, comments/unknown keys, accepted enum values, and invalid
  color/enum rejection.

## [0.58.0] — 2026-12-15

### Added

- Niri 25.11 `recent-windows binds {}` support with typed
  `NiriRecentWindowBind` model, lossless KDL read/apply, per-bind comment and
  property preservation, explicit empty-block distinction from an absent binds
  block, and validation for modifier/keyboard keys, duplicates, scope, filter,
  and actions. Unsupported standard bind properties (`repeat`, `cooldown-ms`,
  `allow-when-locked`) and unknown bind forms remain untouched.
- CLI parity for recent-windows binds: per-item
  `item niri recent-windows-binds add|update|delete|move` keyed by key, with
  item JSON for key/action/scope/filter/allow-inhibiting/hotkey-overlay-title
  and rejection of invalid/duplicate keys and unsupported properties.
- GUI recent-windows binds list editor with add/update/delete/move controls
  for key/action/scope/filter/allow-inhibiting/title, English and Italian
  labels, and invalid-input retention tests.

## [0.57.0] — 2026-12-15

### Added
- Niri 25.11 per-output and per-workspace `layout {}` override blocks with the
  shared `NiriLayoutPart` model, parser, validation and lossless KDL applier.
  Workspace overrides reject `insert-hint` and
  `empty-workspace-above-first`; untouched overrides, unknown nodes and
  comments stay preserved.
- CLI parity for layout overrides: per-item JSON through
  `item niri outputs|workspaces add|update`, nested scalar paths
  `outputs.<name>.layout.<field>` and `workspaces.<name>.layout.<field>` for
  every layout-part field including gradient subfields, and negative
  validation for workspace-forbidden fields. `set` also accepts negative
  scalar values such as `-5`.
- GUI controls and English/Italian catalogs for output and workspace layout
  override fields, with clear-override actions and invalid-input retention.
- Model, CLI, GUI, i18n and real `niri validate -c` tests for parsed values,
  preservation and workspace rejection.

## [0.56.0] — 2026-12-15

### Added

- Release binary tarballs now include `NOTICE` and `UPSTREAM.toml`, release
  workflows publish a `git archive` source tarball with sha256 and CycloneDX
  SBOMs, and the release body links the source archive. Nix installs
  `README.md`, `LICENSE`, `NOTICE`, and `UPSTREAM.toml` under
  `share/doc/desktop-settings/`.
- Release workflow validates the tag against `Cargo.toml` and `CHANGELOG.md`,
  rejects a dirty tag, scopes `contents: write` to the publish job, and
  `upstream.yml` scopes `issues: write` to its check job.
- `scripts/release-package.sh` asserts staged files, tarball contents, and
  binary `--version` output; `scripts/duplicates-gate.sh` gains a self-test.
- `scripts/pii-scan.sh` supports `--staged`, uses a NUL-safe tracked-file
  loop, and keeps temp files under `artifacts/`; the pre-commit hook scans
  staged blobs NUL-safely.

### Changed

- Container runs in the Makefile and CI/release/upstream workflows now use
  read-only source mounts, read-only rootfs with tmpfs `/tmp` where feasible,
  `--cap-drop=ALL`, and `--security-opt=no-new-privileges`; `make fmt` formats
  through a container copy under `artifacts/`. The privileged-helper ownership
  test covers the direct owner rule when capabilities prevent `chown`.
- Duplicate-crate gate now pins exact `crate version` rows and fails on version
  drift, unknown crates, and stale entries; deny license config prunes unused
  licenses, denies unused allowances, and covers both musl release targets.
- Upstream maintenance docs now describe the checksum/manual-review check
  instead of unimplemented field diffing; README, ROADMAP, TASKS, coverage,
  ADR note, and handoff/state reflect v0.55.0 status.
- Derived `src/ashell-validate/config.rs` and ported
  `tests/ashell-validate/upstream.rs` now carry SPDX and upstream attribution
  headers; `NOTICE` describes the derived parser and tests.
- `.gitignore` covers common key and credential files; `.info-scan-allow`
  records benign documentation false positives with reasons; PII scanner scope
  is documented as email and phone only.

### Fixed

- README status double comma; stale v0.3.0 status, Veila partial status, and
  obsolete upstream field-diff claims in docs.

## [0.55.0] — 2026-12-15

### Fixed

- GUI form inputs now keep the previous valid value when parsing fails, show a
  visible form error, block Apply, and clear the error after valid recovery.
  This covers Ashell raw-TOML and numeric fields, Raffi and Stasis numeric
  fields (including Stasis action numbers), ReGreet `widget.clock.label_width`,
  and error propagation for every form component.
- Ashell keyboard layout labels now use one comma-separated `name=label`
  format for display and parsing, with validation and duplicate checks so
  multiple labels round-trip through the GUI.
- awww apply and remove validate and persist Niri before changing the runtime
  wallpaper; invalid drafts show an error without running `awww`, external
  changes open the overwrite confirmation and defer runtime updates until
  confirmation, and failures after persistence report the partial state.
- Raffi addon toggles propagate the Apply task, report validation failures
  visibly, and restore the previous draft and form state instead of leaving an
  inconsistent toggle.
- Removed the dead Niri text-handler branch for animation off boolean fields.

## [0.54.0] — 2026-12-15

### Fixed

- Raffi YAML parsing now uses `yaml-rust2` to validate the full document and
  reject malformed YAML, multiple documents, non-mapping roots, and invalid
  managed field types. Every applied draft is reparsed and checked to preserve
  the managed values before it is returned.
- `dsctl set raffi` routes all managed general, nested, list, and addon paths
  through the typed Raffi model. Unknown paths and control characters
  (including U+2028/U+2029) fail, and block-list updates replace stale items
  instead of leaving old lines behind.
- Raffi YAML edits infer the document indentation step instead of assuming two
  spaces, preserving four-space documents for general scalars, nested
  `theme_colors`/`preview` tables, `fallbacks`, `main_view`, web searches, and
  addon toggles without duplicate keys.

## [0.53.0] — 2026-12-15

### Security

- RUNE and YAML string renderers escape backslash, quotes, newline, tab, and
  carriage return for round-trip parsing, and reject NUL, ESC, other C0/C1
  controls, DEL, and Unicode line/paragraph separators (U+2028/U+2029).
  Stasis regex tokens keep backslash patterns intact and reject embedded
  double quotes with a clear error; YAML scalars that are ambiguous
  (`true`, `null`, numbers, leading indicators, `#`, whitespace, `foo: bar`)
  are quoted, including flow-list items.
- `dsctl apply --data` and `dsctl item … update/add` now reject unknown JSON
  keys with exit code 2 and the ignored key path instead of silently dropping
  typos; flattened Stasis profiles and Veila visuals are validated against
  their full typed schemas while on-disk reads remain permissive.

### Fixed

- Stasis RUNE, Raffi YAML, addon, web-search, and mimeapps edits preserve
  CRLF line endings and reject mixed or bare-CR files instead of silently
  rewriting them to LF.
- Stasis profile delete plus add no longer treats unrelated profiles as a
  rename when bodies differ; only identical-body renames preserve comments and
  unknown blocks, while replacement inserts a clean profile.
- Editing a managed key inside a TOML inline table now merges keywise and
  keeps unknown entries and decorations/comments for Ashell, ReGreet, and
  Veila instead of replacing the whole table.

## [0.52.0] — 2026-12-15

### Fixed

- Niri GUI scalar clearing now uses a full-state apply contract: clearing text,
  number, curve, shader, colour or gradient controls changes the draft and
  removes the reparsed key, while the partial model contract remains available
  for patch-style callers.
- Niri keybind action arguments preserve typed KDL values (integers, floats,
  booleans, null and strings) through reads, matching, rewrites, JSON, CLI and
  GUI editing instead of stringifying and truncating positional arguments.
- Niri spawn-at-startup, switch-events, ignored DRM devices and preset sizes
  reconcile existing KDL nodes node-by-node; untouched entries keep comments
  and named properties byte-for-byte.
- `dsctl item niri outputs|environment|workspaces move` now reorders the
  written KDL nodes from the desired list order while preserving unmanaged
  nodes relative positions.
- Niri gesture GUI and CLI expose all four edge trigger fields (view and
  workspace `trigger-width`/`trigger-height`); parsed model tests cover the
  model fields and upstream validator limits remain documented.

## [0.51.0] — 2026-12-15

### Security

- Privileged greeter writes stage uploads in a private `0700` directory with
  `0600` files and RAII cleanup. The helper requires a valid `PKEXEC_UID`,
  opens uploads with `O_NOFOLLOW`, verifies regular file, owner, and 1 MiB cap
  on the opened descriptor, and redacts TOML parse errors. New privileged
  greetd files use `0600`; existing modes stay unchanged.
- Validator subprocesses run in their own process group. Timeouts terminate
  descendants and return without joining blocked output readers; wait errors
  kill and reap the child.
- Config, preferences, desktop-entry, and mimeapps reads are bounded to 1 MiB
  regular files. Application discovery ignores relative XDG environment paths,
  directory symlinks, loops, and oversized entries. awww calls canonicalize
  image paths to regular absolute files and pass `--` before the path.

### Fixed

- Backup pruning only matches regular files named
  `<file>.desktop-settings-backup-YYYYMMDDTHHMMSS[-N]`; prefix-colliding files,
  directories, and symlinks are preserved.
- Locale resolution now honors `LC_ALL` before `LC_MESSAGES` and `LANG` in the
  library, CLI, and GUI startup paths.

## [0.50.0] — 2026-12-15

### Security

- Privileged greeter writes now use the fixed root-owned helper
  `/usr/libexec/desktop-settings-privileged` with the
  `org.desktop-settings.privileged-apply` polkit action. The GUI and CLI no
  longer resolve `dsctl` next to the current executable. The release tarball
  and Nix package install the helper copy and policy; a missing, symlinked,
  non-root-owned, non-executable, or group/world-writable helper fails closed
  with an installation hint.

## [0.49.0] — 2026-12-15

### Fixed

- Niri GUI spring text edits parse before mutating so invalid or empty input
  leaves existing spring/easing values unchanged.
- Niri spring timing can be cleared explicitly from CLI
  (`animations.<group>.spring` with empty/`none`/`null`) and GUI clear-spring
  buttons, allowing a switch back to easing while mixed spring+easing states
  remain rejected.
- Niri typed JSON uses canonical `in` and `mode_custom` keys only, fixing
  duplicate-field failures when updating existing gradient or output items;
  redundant output custom fields and the dead GUI field variant are removed.
- Editing an unmodeled Niri gradient slot with children/stops is rejected
  instead of overwriting the existing node, and unmodeled gradients stay
  untouched on unrelated edits.
- Niri cubic-bezier y1/y2 enforce the upstream `i32` range as `f64`.
- Window-rule gradient-to-color conversion defers empty-group cleanup so border
  and focus-ring comments are preserved.
- Niri CLI modeline string adds parse shell-style quoting and keep the
  fixed 11-token requirement, so quoted polarity tokens such as `"-hsync"` work.
- Niri coverage notes document that gradient color syntax validation depends on
  the external `niri validate -c` validator.

## [0.48.0] — 2026-12-15

### Added

- Stasis profile CLI parity: `dsctl item stasis profiles rename` rewrites the
  profile header in place while preserving body comments, unknown fields, and
  unknown blocks; `--profile <name>` scopes per-item CRUD for all six list
  knobs and desktop/`ac`/`battery` action blocks; `profiles add` without
  `--data` defaults to `mode "overlay"`.
- Stasis GUI profile name editing uses a local buffer committed on Enter or
  the Rename button, with visible invalid/duplicate errors; action name edits
  validate identifiers and duplicates.

### Fixed

- Stasis RUNE parser retains mode-only profiles; adding or renaming a profile
  to an existing unknown top-level block name is rejected without duplicating
  blocks.
- Stasis GUI render/apply errors surface in the form, invalid initial source
  bytes are preserved and block Apply, and `form_error` covers all component
  forms so parse errors block writes.
- The fake `niri` test validator uses POSIX shell builtins only, fixing Nix
  sandbox `flake check` runs that lack `/usr/bin/awk` and `/bin/grep`; Nix
  check inputs include `gawk` and `gnugrep`.

## [0.47.0] — 2026-12-15

### Added

- Niri 25.11 layout gradients on border, focus-ring, tab-indicator and
  insert-hint slots plus window-rule border/focus-ring/tab-indicator gradient
  overrides: typed inline-property model, lossless read/apply, validation of
  angle/relative-to/interpolation (including oklch hue forms), GUI fields, CLI
  scalar paths and per-item rule updates. Unmodeled gradients (children/stops
  or unknown forms) stay untouched; layer rules remain gradient-free.
- Niri animation spring timing (`damping-ratio`, `stiffness`, `epsilon`) for
  every animation group including window-open/close/resize, cubic-bezier
  curve arguments (`x1 y1 x2 y2`) with range/finite validation, window
  open/close/resize `custom-shader`, and top-level animations `on` clearing
  `off`. Existing spring groups parse and edit instead of being unmanaged;
  mixed spring/easing states are rejected.
- Niri output mode `custom=true` with refresh-required validation and
  `mode custom=true "WxH@R"` emission; output GUI/CLI updates preserve plain
  modes.
- Niri per-item modeline add now accepts full 11-argument payloads and delete
  is rejected clearly instead of writing invalid fixed-length modelines;
  update/move keep working.

## [0.46.0] — 2026-12-15

### Added

- Stasis profile GUI table/editor in the Stasis section: add, select, rename,
  and delete profiles; edit `mode` (`overlay`/`fresh`), scalar fields, list
  knobs, and action blocks with `ac`/`battery` overrides. GUI write tests cover
  parsed profile values, unknown-field/profile-comment preservation, and i18n
  key parity in both locales.

## [0.45.0] — 2026-12-15

### Added

- Per-item `dsctl item ashell` parity for every Ashell list/array editor:
  module lists (`modules-left`, `modules-center`, `modules-right`),
  notifications and tray blocklists, system-info disk mounts and indicators,
  settings indicators, workspace names, tempo formats/timezones, media-player
  indicator fields, and workspace/special workspace colors. Commands support
  add, update, delete, and move with duplicate, missing-identity, and bounds
  validation, typed `AshellValues` mapping, and lossless TOML apply.

## [0.44.1] — 2026-12-15

### Fixed

- TOML array-of-tables merge preserves comments and unknown keys across
  add/delete/move and when clearing managed fields.
- GUI parse failures keep the last valid value and block stale writes; rule
  sizes and calibration matrices reject malformed/non-finite input.
- Niri validation aligns with upstream ranges and modeline ordering; overview
  zoom checked; six-value calibration shared across model, CLI, GUI, and items.
- Niri rule match edits preserve unmodeled children; exclude diffs keep
  unchanged nodes/comments; KDL identifiers, hot-corner conflicts, and keybind
  properties validated/preserved.
- Veila `set` uses typed values and rejects unknown nested paths, control
  characters, non-finite and out-of-range values; named list adds require
  identity.
- Real-Niri validation fails when missing under `CI=true`; fake validator
  checks KDL balance.

## [0.44.0] — 2026-12-15

### Added

- Stasis RUNE list knobs (`game_blacklist`, `extra_games`, `media_blacklist`,
  `inhibit_apps`, `suspend_inhibit_apps`, `suspend_inhibit_media`), action
  blocks (`startup`, `early_dpms`, `lock_screen`, `dpms`, `suspend`,
  `brightness`, and custom blocks), `ac`/`battery` chassis plans, and top-level
  profiles with `mode` in the typed model, GUI rows/editors, and per-item CLI
  (`dsctl item stasis ...`) plus `set` paths.
- Stasis local RUNE validation rejects malformed managed types, indentation,
  arrays, duplicates, and invalid profile modes while preserving unknown blocks,
  keys, comments, and metadata verbatim.
- Stasis scalar `prepare_sleep_command` and `notification_icon`; GUI list rows
  and action-block add/delete/edit; i18n keys in both locales.

### Fixed

- Stasis line-preserving apply updates list arrays and action blocks in place,
  including chassis and profile blocks, preserving comments and unknown
  declarations where possible.

## [0.43.0] — 2026-12-15

### Added

- Veila background GUI and typed layered background (`base` plus blobs), with
  per-item CLI for background outputs, slideshow files, and layered blobs.
- Veila now-playing include/exclude GUI rows and per-item CLI commands.
- Complete Veila `[visuals]` typed model, GUI for every group (including
  flattened position fields, dropdowns, and backdrop/layer row CRUD), and
  per-item CLI for backdrop and layer arrays.
- Veila CLI scalar `set` validation through the expanded typed model; i18n
  catalogs for both locales.

### Fixed

- Lossless TOML apply merges same-length arrays of tables per entry, keeping
  unknown keys and comments inside affected entries.
- Niri review fixes: lossless per-field rule edits preserve comments, unmodeled
  border/focus-ring children, four-argument geometry-corner-radius and untouched
  exclude nodes; rule border/focus-ring colours use active/inactive/urgent
  colours; touchscreen uses only off/map-to-output/calibration-matrix;
  draw-behind-window and touchpad drag write explicit booleans; scalar argument
  replacement clears surplus arguments and preserves multi-argument colour and
  cubic-bezier forms; validation rejects non-finite ranges, off/on conflicts,
  spring/easing conflicts, bad modelines, hot corners, duplicate names, control
  characters and invalid rule matches; rule identity includes excludes without
  blocking existing duplicates; CLI exclude operations disambiguate with
  `--rule-index`; per-item CLI covers presets, switch-event commands, output
  hot corners/modeline and calibration matrices; duplicate GUI checkbox group
  removed.

## [0.42.0] — 2026-12-15

### Added

- Niri layout styles: border/focus-ring flags and colours, shadow, tab-indicator,
  insert-hint, preset/default sizes, centering/display flags and background
  colour.
- Niri animation groups with off/duration/curve, full touchpad/mouse fields,
  focus-follows-mouse, warp-mouse-to-focus, XKB rules/model/variant/options/file,
  cursor hiding, hotkey hide-not-bound, xwayland on, output off/
  focus-at-startup/colours/hot-corners/modeline, overview shadow on/offset,
  switch-events and recent-windows scalars.
- GUI controls, CLI `set` paths and per-item JSON coverage for all new fields,
  with parsed-value model, CLI and GUI tests.

### Fixed

- Niri rule identity includes every match predicate; duplicate identical match
  identities are rejected, `--index` addresses same-name flag variants, and
  `item niri window-rules|layer-rules move` reorders KDL nodes while keeping
  unmanaged rules untouched.

## [0.41.1] — 2026-12-10

### Fixed

- Privilege helper: fixed `/etc/greetd` root (no environment override), absolute
  `/usr/bin/pkexec`, regular-file/owner/1 MiB checks on temp inputs, 0600 default
  for new ReGreet configs.
- MIME/desktop validation rejects list separators, control characters, and
  unsafe desktop IDs; `apps show/reset` validate MIME types.
- Raffi CLI validates addon names, path segments, list syntax, and control
  characters for raw YAML values.
- Niri rules: reject empty/wrong-kind excludes and partial floating positions;
  preserve four-argument corner radius untouched; escape KDL control characters;
  keep explicit false matches; prefer canonical rule identity in exclude CLI.
- Info scan: stronger pre-commit secret patterns, key-file ignores, sanitized
  manifest root, phone pattern and self-test.

### Review backlog

- Duplicate Niri rule identity and rule move ordering remain open.
- Raffi raw YAML set still lacks full YAML parse validation.
- Other integrations CLI parity gaps remain (ashell lists, Veila visuals,
  Stasis blocks).

## [0.41.0] — 2026-12-10

### Added

- Niri window-rule excludes and remaining fields: shadow offset, tab-indicator
  colours, draw-border-with-background, geometry radius, clip-to-geometry,
  baba-is-float, block-out-from, variable-refresh-rate, default-column-display,
  default-floating-position, scroll-factor, tiled-state.
- Per-item CLI for window/layer rule excludes (`--rule` + `--index`).
- Expanded Niri CLI matrix and model/GUI tests.

### Fixed

- MIME type and desktop-ID validation rejects control characters and injection.
- Raffi CLI covers every GUI general setting with escaped values.

## [0.40.0] — 2026-12-10

### Added

- Niri CLI completeness: overview backdrop/workspace shadow paths, window-rule
  identity by app-id or title, and full scalar/item CLI test matrices.

### Fixed

- Workspace node quoting and spacing when created by the applier.
- Window/layer rule identity matching when boolean match properties are
  present, preventing duplicate rules on update.

## [0.39.0] — 2026-12-10

### Added

- Veila background model: mode/path/video, per-output entries, slideshow,
  colour/scaling, gradient, radial, blur/dim/tint; now-playing player filters.
  Model and CLI paths; GUI is next.

## [0.38.0] — 2026-12-10

### Added

- Niri residual fields: boolean rule match properties, debug preview-render,
  render/ignored DRM device paths, tablet calibration matrix, and touch
  click/acceleration/scroll/drag options.

## [0.37.0] — 2026-12-10

### Added

- Niri hot-corner per-corner toggles, overview backdrop colour and workspace
  shadow, and 17 debug flags with GUI, CLI, and tests.

## [0.36.0] — 2026-12-10

### Added

- Niri layer rules: namespace match, opacity, block-out, corner radius,
  backdrop placement, float flag, and shadow, with per-item CLI and GUI.

## [0.35.0] — 2026-12-10

### Added

- Niri window-rule shadow: off, softness, spread, colour, with GUI fields and
  model tests.

## [0.34.0] — 2026-12-10

### Added

- Niri window-rule `default-column-width`, `default-window-height` (fixed or
  proportion), and `opacity`, with GUI fields and model tests.

## [0.33.0] — 2026-12-10

### Added

- Niri window-rule border and focus-ring width/color with GUI fields and
  tests.

## [0.32.0] — 2026-12-10

### Added

- Niri window-rule size limits: min/max width and height, GUI + model tests;
  per-item CLI accepts them through rule JSON.

## [0.31.0] — 2026-12-10

### Added

- Niri window-rule GUI: add/delete rules with app-id/title, open output and
  workspace, maximized, fullscreen, floating, focused; GUI write test.

## [0.30.0] — 2026-12-10

### Added

- Niri window-rule model and per-item CLI for app-id/title matches plus open
  output/workspace/maximized/fullscreen/floating/focused. Unsupported match
  expressions are preserved byte-for-byte; tests cover this.

## [0.29.0] — 2026-12-10

### Added

- Niri named-workspace GUI rows with add/delete and name/output fields, plus
  a GUI write test.

## [0.28.0] — 2026-12-10

### Added

- Niri named workspaces: name and `open-on-output` model, KDL read/apply,
  per-item CLI add/update/delete/move, and tests.

## [0.27.0] — 2026-12-10

### Added

- Niri tablet and touch GUI controls, completing the device groups.

## [0.26.0] — 2026-12-10

### Added

- Niri tablet and touch models with KDL read/apply and CLI paths, plus tests.

## [0.25.0] — 2026-12-10

### Added

- Niri trackball GUI controls, completing the trackpoint/trackball device
  group.

## [0.24.0] — 2026-12-10

### Added

- Niri trackball model and CLI paths, reusing the trackpoint pointer device
  model, with model/CLI tests.

## [0.23.0] — 2026-12-10

### Added

- Niri trackpoint settings: off, natural scroll, acceleration, scroll method
  and button, left-handed, middle emulation, with GUI, CLI, and tests.

## [0.22.0] — 2026-12-10

### Added

- Niri input extras: `disable-power-key-handling`,
  `workspace-auto-back-and-forth`, `mod-key`, and `mod-key-nested`, with GUI
  controls, CLI paths, and tests.

## [0.21.0] — 2026-12-10

### Added

- Niri `clipboard.disable-primary`, `overview.zoom`, and
  `xwayland-satellite.off`/`path`, with guided GUI controls, CLI paths, and
  model/CLI tests.

## [0.20.0] — 2026-12-10

### Added

- Raffi web searches: add/update/delete/move entries with per-item CLI,
  guided GUI rows, and lossless block replacement around the list.
- Model, CLI, and GUI tests for web-search edits.

## [0.19.0] — 2026-12-10

### Added

- Raffi lists: `main_view.entries`, `main_view.exclude`, `fallbacks`, and
  `terminal_classes`, with flow/block YAML read-write, GUI text fields, CLI
  paths, and tests.

## [0.18.0] — 2026-12-10

### Added

- Raffi GUI controls for `general.theme_colors` (8 colours) and
  `general.preview` (font size/family, mono font, width, 6 colours), with a
  GUI write test.

## [0.17.0] — 2026-12-10

### Added

- Raffi nested general tables: `theme_colors` (8 colours) and `preview`
  (font size/family, mono font family, width, 6 colours) with a lossless
  indentation-aware YAML scalar editor.
- CLI `dsctl set raffi --path general.theme_colors.<key>` and
  `general.preview.<key>`.
- Model tests for nested read, apply, and comment preservation.

### Notes

- GUI controls for these nested tables are not wired yet.
- `main_view`, `fallbacks`, and `terminal_classes` remain.

## [0.16.0] — 2026-12-10

### Added

- Raffi general scalars: `ui_type`, `default_script_shell`, `no_icons`,
  `blur`, `renderer`, `main_view_chips`, `clipboard_history`, `show_tips`,
  `vim_mode`, with guided GUI controls and lossless writes.

## [0.15.0] — 2026-12-10

### Added

- Raffi addon section: one checkbox per known addon, writing only
  `addons.<name>.enabled` and preserving per-addon settings. Per-addon
  customization is deferred by ADR 0006.
- CLI parity through `dsctl set raffi --path addons.<name>.enabled`.
- Model and GUI tests for addon toggles.

## [0.14.4] — 2026-12-10

### Fixed

- `pii-scan` self-test failed in CI when no git email was configured: an empty
  `GIT_EMAIL` made the allowlist pattern match every address. The git email
  check now runs only when the value is non-empty.

## [0.14.3] — 2026-12-10

### Added

- `pii-scan` blocking gate: email addresses and phone-like numbers in tracked
  files, with a self-test, exact path:line allowlist, and the same scan in the
  pre-commit hook.
- Removed the tracked personal email from `CHANGELOG.md`.

### Notes

- PII scope is email and phone only. Names, postal addresses, and cities are
  not detected.

## [0.14.2] — 2026-12-10

### Fixed

- Corrected the duplicate audit. `toml` and `toml_edit` were upgraded together
  to 1.x/0.25.x instead of downgrading `toml`, unifying `toml_datetime`,
  `toml_edit`, and removing the extra `winnow` 0.7 branch.
- Gate scope is explicit: `x86_64-unknown-linux-musl`. Cross-platform-only
  duplicates are documented as out of scope.
- Duplicate gate now fails on unparsable output and on stale allowlist
  entries, and reports version rows versus duplicated crate names.
- Corrected duplicate causes: `thiserror` survives KDL v1 removal, `foldhash`
  comes from wgpu, `unicode-width` also comes from miette 7, and ashell
  contributes no crate.

## [0.14.1] — 2026-12-10

### Changed

- Audited every duplicate crate. `toml` downgraded to 0.9 and
  `fluent-bundle` upgraded to 0.16, removing the duplicate `toml_datetime` and
  `self_cell` versions.
- Added `docs/coverage/dependency-duplicates.md` with the source and reason
  for every remaining duplicate. `kdl` stays duplicated because Niri needs the
  KDL v1 fallback; all others are transitively pinned by the iced/ashell
  stack.

## [0.14.0] — 2026-12-10

### Added

- Privileged writes for root-owned greetd and ReGreet configs through
  `pkexec`. The GUI and CLI write the validated draft to a 0600 temp file and
  invoke a hidden `dsctl privileged-apply` helper. The helper accepts only
  `/etc/greetd/config.toml` and `/etc/greetd/regreet.toml`, checks the original
  bytes unless `--overwrite` was confirmed, re-validates the draft, creates a
  timestamped backup, and atomically replaces the file.
- Core privilege test for the allowed root, external-change refusal,
  out-of-root refusal, invalid draft, and backup creation.

## [0.13.0] — 2026-12-10

### Added

- Configuration coverage inventory in `docs/coverage/` for every integration,
  with implemented and missing upstream groups.
- Applications advanced table pagination: 50 rows per page, Previous/Next,
  page indicator, and search resetting to the first page. The 200-row cap is
  gone.

### Changed

- Static gate: dependency vulnerability reports (`cargo deny advisories`,
  `cargo audit`) stay non-blocking for the iced/ashell stack; licenses, bans,
  sources, unused dependencies, code clones, duplicate crates outside the
  stack allowlist, secrets/PII, SAST, and lint are blocking.
- kdl keeps the v1 fallback needed by Niri fixtures; the kdl 4/6 duplicate is
  allowlisted as part of the parser stack.

### Tests

- Pagination bounds.
- CLI `apps show` fallback to system and legacy mimeapps files.

## [0.12.3] — 2026-12-10

### Fixed

- The awww picker now rewrites every matching `awww img` or legacy
  `swww img` startup entry, not only the first, so no stale wallpaper command
  survives. The displayed wallpaper comes from the last entry, which is the
  one that wins at login.

## [0.12.2] — 2026-12-10

### Fixed

- Reset to defaults is available only for Ashell. The GUI hides the action and
  the CLI rejects it for every other component, because emptying Niri, greetd,
  ReGreet, Veila, Stasis, or Raffi configs can break the session or greeter.
- Documented the open runtime-validation gap for greetd, ReGreet, and Veila.
- Removed unrelated host and MCP security notes from project state.

## [0.12.1] — 2026-12-10

### Fixed

- Applications tab now shows effective defaults from user, `XDG_CONFIG_DIRS`,
  legacy user, and system mimeapps files, not only the user file.
- Role dropdowns fall back to all installed apps when none declare the role
  keys.
- Setting a MIME type an app does not declare shows a non-blocking notice.
- Desktop IDs are explicitly checked for `.desktop` suffix and path
  traversal.
- Added a GUI test for role write, type write, and role reset.

## [0.12.0] — 2026-12-10

### Added

- Applications tab, visible with `niri`, for XDG default associations:
  guided role dropdowns, role reset, searchable advanced MIME table, and
  unset, editing only `~/.config/mimeapps.list`.
- XDG desktop-entry discovery with `NoDisplay`/`Hidden` filtering and
  first-directory precedence.
- `dsctl apps list|show|set|reset` for roles and individual MIME types, with
  the same validate → backup → atomic pipeline.

## [0.11.1] — 2026-12-10

### Changed

- Documentation and release-metadata refresh. No code changes; the tag now
  includes the final state and handoff files.

## [0.11.0] — 2026-12-10

### Changed

- The wallpaper picker is visible only when both `awww` and `niri` are
  detected.
- Added removal of the `awww-daemon` and `awww img` startup entries, also
  available as `dsctl awww --remove`.

## [0.10.0] — 2026-12-09

### Added

- `awww` wallpaper picker: guided image browser, `awww img` execution, and
  pattern-based rewrite of the matching `awww img` or legacy `swww img`
  `spawn-at-startup` entry, adding the entry and daemon when missing.
- `dsctl awww --image PATH` with the same behavior.
- Model, CLI, GUI, detection, and path tests.

## [0.9.0] — 2026-12-09

### Added

- `raffi` support: binary detection, typed managed scalar subset of the
  `general:` YAML mapping, comment-preserving line editor, guided GUI fields,
  CLI `show`/`set`/`apply`/`validate`, and tests.

## [0.8.0] — 2026-12-09

### Added

- `stasis` support: binary detection, typed managed scalar subset of the
  `default:` RUNE block, comment-preserving line editor, guided GUI fields,
  CLI `show`/`set`/`apply`/`validate`, and tests.

## [0.7.0] — 2026-12-09

### Added

- `veila` support: binary detection, typed theme/lock/idle/battery/
  fingerprint/weather TOML managed subset, guided GUI fields, CLI
  `show`/`set`/`apply`/`validate`, and tests.

### Notes

- `awww` has no upstream configuration file, so its backlog item stays
  blocked until upstream adds one.

## [0.6.0] — 2026-12-09

### Added

- `greetd-regreet` support: binary detection, typed background/GTK/clock/
  commands/environment TOML, guided GUI rows for session variables, CLI
  `show`/`set`/`apply`/`validate`, per-item `env` commands, and tests.

## [0.5.0] — 2026-12-09

### Added

- `greetd` support: binary detection, typed terminal/general/default-session/
  initial-session configuration, guided GUI fields, CLI `show`/`set`/`apply`/
  `validate`, and model tests.

## [0.3.0] — 2026-12-09

### Fixed

- `dsctl` parity: `validate --data`, `show --json`, partial JSON merge for
  `apply`, stored-preference and `DESKTOP_SETTINGS_LANG` locale handling,
  backup path reporting, and Niri version output.
- Backup rotation orders same-second counters numerically; missing nested
  config parents are created.
- Niri output clearing, flag `false` normalization, quoted spawn/bind arguments,
  and Ashell nested array-of-tables merging.
- Restored agent least-privilege rules while removing permission prompts; Nix
  runs only on `v*` tags.

### Added

- Guided GUI forms: dropdowns for language, position, layer, formats, profiles,
  transforms, VRR, and other enumerated values; inline examples on numeric and
  free-form inputs.
- Per-item `dsctl item` commands for Niri outputs, environment, spawn entries,
  and bindings, plus Ashell custom modules and buttons: add, update, delete,
  move. Whole-document JSON is no longer required for list edits.
- Tests for guard and backup boundaries, partial JSON, quoted Niri arguments,
  GUI list edits/deletes, boolean fields, catalog key coverage, and CLI
  environment/preferences paths.

## [0.2.0] — 2026-12-09

### Added

- `dsctl validate --data` for unsaved drafts; `show --json` for a JSON export
  that round-trips through `apply --data`.
- Partial `dsctl apply` JSON now merges over the current values instead of
  clearing omitted sections; CLI locale honors the stored preference and
  `DESKTOP_SETTINGS_LANG`; `about` reports the detected Niri version.
- Backup rotation sorts same-second counters numerically; missing nested
  config parents are created atomically.
- Tests for guard boundaries, backup rotation, partial JSON, quoted Niri args,
  module layout, custom-module move, Niri list deletes, boolean fields, and
  catalog key coverage.
- Standalone `ashell-validate` crate and CLI: parser derived from ashell
  0.12.1, JSON report, exit codes `0/1/2`, 1 MiB cap, and full-field fixtures.
- Core config path resolution from XDG directories or explicit overrides.
- Atomic preferences file with `0700` directories and `0600` new files.
- Niri typed model for the managed subset, with a format-preserving KDL
  reader and applier.
- Ashell typed model for the full 0.12.1 surface, with a TOML reader that
  preserves comments and unknown keys on apply.
- Core validator orchestration with private `0600` temp files, a 10 s timeout,
  a 64 KiB output cap, and shell-free argv execution.
- Core apply pipeline with external-change guards, timestamped five-deep
  backups, symlink resolution, and atomic mode-preserving replacement.
- Fluent i18n loader with `en-US`/`it-IT` catalogs, locale resolution, and
  key-parity tests.
- Model/validator sync test: the full ashell fixture round-trips through the
  typed model and is accepted by `ashell-validate`.
- Headless `dsctl` with `detect`, `show`, and `validate` commands, `--config`
  overrides, `--lang`, and `0/1/2` exit codes.
- GUI wired to Fluent strings, stored preferences, config paths, and core
  validation with localized results.
- Upstream bookkeeping moved to the validator-owned parser; `UPSTREAM.toml`,
  check/update scripts, task plan, handoff, and session state now reflect the
  six-crate layout and Phase 2 completion.
- `ashell-validate` hardened for PR review: upstream `config.rs` tests ported,
  local upstream-type shims isolated, bounded file reads, and symlink/UTF-8
  coverage.
- Application shell: About and Preferences child windows, themed sidebar
  primitives, per-component dirty state, Apply/Reload actions, external-change
  overwrite confirmation, and a dirty-close guard.
- Ashell editor starts with typed General, Logging, Animations, OSD, Updates,
  Workspaces, Window Title, Keyboard, System Info, Notifications, Tray, Tempo,
  Media Player, Settings, and Appearance fields, rendered through the lossless
  TOML model. Module layout and custom modules are child windows;
  reset-to-defaults requires confirmation.
- CLI parity rule and commands: `dsctl set`, `apply`, `reset`, `preferences`,
  and `about` now mirror the GUI editor/application surface. `apply` accepts a
  full JSON values document, covering list editors.
- Niri editor covers layout, animations, input, gestures, screenshot, hotkey
  overlay, outputs, environment, startup commands, and key bindings, with
  `dsctl set niri` and JSON `dsctl apply niri` parity. Niri version warnings and
  a validation-error child window are included.
- Security: bumped `serde_json` to 1.0.157 and `serde` to 1.0.230 for the
  RawValue advisories and yanked-crate warnings.
- Apply success now shows the backup path and hot-reload note; atomic/rotation
  property-style tests cover repeated replacement, mode preservation, and
  failed-rename cleanup.
- Test completion: full ashell section fixture, all Niri scalar round-trips,
  dirty-close guard, and KDL string quoting fixes for generated values.
- Packaging: Nix flake/checks, release workflow, desktop entry, icon, release
  tarball script, weekly upstream issue automation. `v0.1.0` is tagged with
  `desktop-settings-0.1.0-x86_64-linux.tar.gz` and sha256 asset.
- Ashell custom-module icon regexes and `[[settings.CustomButton]]` entries are
  editable in GUI and via `dsctl apply`. Testing policy recorded: every feature
  and option needs automated coverage.

### Changed
- Architecture respec via ADR 0004: six-crate workspace split by
  responsibility (`gui`, `cli`, `core`, `model`, `i18n`, `ashell-validate`),
  three shipped binaries (`desktop-settings`, `dsctl`, `ashell-validate`).
  GUI and CLI are thin adapters over `core`; `core` is framework-agnostic.
- Crate roles fixed: GUI and validator are lib + thin bin and ship binaries;
  model, core, and i18n crates are library-only. Dependency direction is
  `gui -> core -> model`; `cli -> core -> model`; `gui,cli -> i18n`.
- Test layout policy: crate roots keep compiled code only; every test and
  fixture moves to the workspace `tests/` tree with per-crate `[[test]]`
  entries.
- Ashell validation moves to the standalone `ashell-validate` binary; the GUI
  no longer plans a vendored ashell parser.
- Config models become hand-written typed structs (`AshellValues`,
  `NiriValues`), following the Ursine pattern instead of a JSON field map.
- Ashell section detection now requires both `ashell` and `ashell-validate`.
- Spec, plan, intent, and upstream policy updated for the validator-first
  architecture.

## [0.1.0] — 2026-12-09

### Added
- Public repository at <https://github.com/skea999/desktop-settings>.
- Phase 1 scaffold: Cargo package, iced 0.14 multi-window daemon, CLI surface,
  binary detection, and the first application shell.
- Alpine 3.24 CI image with pinned Rust 1.89, Niri 25.11-r2, and the full tool
  set.
- Blocking gate scripts (`test-gate`, `static-check`, `duplicates-gate`,
  `docs-check`, `verify`) and GitHub Actions `ci.yml` plus `upstream.yml`.
- `UPSTREAM.toml` pins for ashell 0.12.1 and Niri 25.11.
- Static-pie musl release binary and eight unit tests.
- Confirmed product intent in `docs/intent/desktop-settings.md`.
- Product specification in `docs/PROJECT.md` and implementation plan in `docs/TASKS.md`.
- Architecture decision records for upstream config integration, lossless writes, and multi-window iced.
- Project domain vocabulary, roadmap, README, contribution terms, and upstream attribution notice.
- GPL-3.0-or-later license.

### Changed
- Repository repurposed from the generic template to `desktop-settings`.
- `AGENTS.md` now documents the Rust/iced stack, parser policy, and project rules.
- Issue and pull request templates target the desktop application instead of a Node project.
- `.gitignore` ignores `references/` and Rust/Nix build output.
- `.editorconfig` uses four-space indentation for Rust and KDL.

### Removed
- Template `package.json`.

## [Unreleased] — 2026-11-25

### Added
- `start-project` primary agent: new-project documentation bootstrap chain (`interview-me` → `spec-driven-development` → `planning-and-task-breakdown` → `project-bootstrap` → `adr` → `api-documentation` → `grill-with-docs`); registered in `docs/agents-guide.md` and `.opencode/rules/start-project.md`.

### Changed
- Trimmed always-loaded `AGENTS.md` to artifacts, docs pointers, and deferred decisions; moved workflow/direct/changelog into `.opencode/rules/workflow.md`, agent/skill provenance into `docs/agents-guide.md` and `docs/update.md`, and git-hook setup into `docs/repo-setup.md`.
- Moved session-memory commands out of always-loaded `AGENTS.md` into conditionally injected `.opencode/rules/session.md` (keywords include `commit`, `push`, `tag`).
- Moved the new-project start workflow out of always-loaded `AGENTS.md` into conditionally injected `.opencode/rules/start-project.md`.
- Moved container execution policy and docker/compose/helm hardening out of always-loaded `AGENTS.md` and `coding-standards` into `.opencode/rules/containers.md`, injected only on container/CI/test context.
- Removed the per-agent `steps` cap from every `.opencode/agents/*.md` frontmatter; agents now run without an explicit model-step limit.
- Local branch fast-forwarded `d72a090` → `57c8341` (`origin/opencode-template`); the remote already carried the researcher split, so the local custom/pack reseparation was dropped in favor of the pushed version.
- Harness refreshed per `docs/update.md`: caveman + cavecrew reinstalled globally, template packs `quality` + `security` reinstalled (10 agents) and promoted flat, universal skills updated (11 refreshed).
- context-mode `2.1.10` (plugin-only) → `2.2.3`: plugin supplies hooks, `mcp.context-mode` supplies the 9 tools. Global config renamed `opencode.jsonc` → `opencode.json` (doctor reads only that filename); `ctx_doctor` now reports every check PASS.

### Fixed
- Pre-commit hook passed patterns starting with `-` as grep options; added `--` so the private-key regex actually runs instead of silently erroring.
- Agent split confirmed: pack `researcher` stays installer-managed; the custom Context7 agent lives in `.opencode/agents/custom-researcher.md` and stays out of the manifest.
- `docs/global-setup.md` §3 corrected: OpenCode v2 needs plugin hooks **and** the MCP tools server, not the plugin only.

## [Unreleased] — 2026-11-13

### Changed
- `AGENTS.md` synced with current harness: Direct path `researcher` → `custom-researcher` (pack 4.3.5 researcher is `mode: subagent`, not Tab-selectable), user-created list updated, Session section switched to `memory.sh` (Linux host, .sh variants exist), stale `customize-opencode` external skill removed, docs descriptions refreshed.

### Changed
- Host configuration aligned with `docs/global-setup.md`: global permissions restored the privilege-escalation hard rule (sudo/doas denies before the wildcard allow — the previous global config had none), extra `external_directory` allow rule removed (V2 default, no-op). ast-grep 0.51.2 verified present (nix profile) + skills `ast-grep`/`ast-grep-outline` installed global + `<!-- ast-grep-begin -->` block added to global AGENTS.md. Guide §2 snippet fixed: deny-before-wildcard order (first-match-wins) + context-mode plugin entry.
- context-mode installed globally (2.1.10, `opencode plugin add`): plugin loads, `ctx_stats` live-verified. `ctx_doctor` plugin check false-negatives against the v2 `plugins` key name (upstream lags) — log load line + live call are authoritative. TS sandbox needs bun/tsx (JS/shell/python work). Routing block `<!-- context-mode-begin -->` added to global AGENTS.md.
- `docs/global-setup.md`: rewritten as imperative setup guide — no host-state annotations, every entry states what to install; context-mode §3 = full install section with hard rule + doctor caveat.

### Changed
- Harness updated for OpenCode v2 (clean redo from `d72a090`): agents-opencode pack → 4.3.5 (v2 target), `.opencode` dep `@opencode-ai/plugin` → 1.19.5, universal skills refreshed (22), 69 agent/command files converted V1→V2 frontmatter (permission maps → ordered `permissions` lists, `bash`→`shell`, `task`→`subagent`, temperature dropped), `opencode.json` → v2-native (`permissions` array, `agents`, `plugins`).
- `docs/update.md` rewritten: node24 wrapper required for every npx tool call (node18 silently resolves old V1-era pack), skills-update `.claude`/`.continue` cleanup, caveman global-only install, template-agent step removed, post-update v2 checklist (frontmatter reconversion, v1/v2 key invariant, global caveman shim + legacy plugin key), verify section.
- `.gitignore`: `.claude/` and `.continue/` ignored — `skills update` links every detected agent (no scoping option); repo is opencode-only.

### Fixed
- `agents-opencode` failed with `Duplicate plugin ID` on reload/TUI open: the pack installer had left a full copy at `$HOME/.opencode` (ancestor discovery + global copy + project copy = same ID three times). Removed the stray `$HOME/.opencode` (backup: `/tmp/opencode/home-opencode-backup-20261114T0022.tgz`), then removed the global `~/.config/opencode/plugins/agents-opencode.ts` copy — per `docs/global-setup.md` the plugin is project-only (`.opencode/plugins/agents-opencode.ts`). `/api/plugin` reports 0 failed plugins; live runs verified at `$HOME` and in the repo. Hazard documented in `docs/global-setup.md` §1 (post-install fixes).
- `researcher.md` re-added to `.agents-opencode-manifest.json` by pack 4.3.5 → entry removed again; next update would have clobbered the custom version.
- Global `~/.config/opencode/opencode.json`: legacy `permission`/`plugin` keys re-introduced by installers → removed, V2 keys only; caveman plugin `index.js` shim re-created after caveman reinstall (v2 discovery ignores `package.json` `main`).

### Removed
- Skill `improve-codebase-architecture` (upstream `anomalyco/opencode` dead, unmaintained): removed from `.agents/skills/` and `skills-lock.json`. Covered by pack skills `refactoring` (systematic refactor plans, code smells) + `code-simplification` + `adr`.

### Docs
- `docs/global-setup.md` §3: context-mode verified installable on OpenCode V2 (`context-mode@2.1.10`, native `opencode plugin add`, Node ≥ 24.15 required) — section rewritten from "parked/pending" to verified-not-installed with install/verify commands.
- `docs/global-setup.md` rewritten for OpenCode V2 (was V1 1.15.10/Alpine-era): v2 config shape (`opencode.json`, `plugins`/`permissions` arrays, `mcp.servers`), node24 wrapper for npx calls, caveman post-install fixes (index.js shim, legacy key cleanup), service-based verify section. Alpine install instructions kept; parallel `nix profile install` path added for OpenCode CLI and ast-grep (installable on any distro). context-mode marked parked/not-installed; memory-plugin notes updated for V2.
- `docs/update.md`: see Changed above.

## [Unreleased] — 2026-10-16

### Changed
- opencode: removed static `model` overrides from `code-reviewer`, `information-scan`, `vulnerability-scan` in `opencode.json` — all agents and subagents now use the model selected in opencode (no agent md file carried a model override). Verified in merged config: zero agents with model override.
- opencode permissions (global + project): everything allowed except privilege escalation — `sudo`/`sudo *`/`doas`/`doas *` bash patterns denied (doas included: it is Alpine's sudo-equivalent). Verified in merged config.
- ast-grep installed globally on the host (`apk`, Alpine pkg v0.28.1 — npm/GitHub ship gnu-only builds, no musl; project-local npm install impossible on this host). Agent skill installed globally (`~/.agents/skills/`: `ast-grep` + `ast-grep-outline` — opencode loads that dir natively). Preference rules in global `AGENTS.md` (`ast-grep-begin` block). Documented in `docs/global-setup.md` §4.
- `context-mode` v1.0.169 installed as a GLOBAL plugin (`~/.config/opencode/opencode.jsonc` plugin array; never `mcp.context-mode` — both together register zero `ctx_*` tools). Routing note added to global `AGENTS.md` (`context-mode-begin` block). Verified in merged config; live check = `ctx stats` in a session.
- `compaction: {auto: true}` restored in global config (accidentally dropped during the context-mode config rewrite).
- `docs/global-setup.md` rewritten: version snapshot (opencode 1.15.10, agents-opencode 2.6.0, skills split project/global, context-mode 1.0.169, ast-grep 0.28.1), context-mode + ast-grep sections, stale caveman patching caveats removed (upstream fixed), memory-plugin evaluation notes (agentmemory rejected — V2/Windows-only; mathew-cf rejected — global store; opencode-memory-pro parked as per-project candidate).
- Rules/workflows synced with v2.6.0 agents and updated skills: `rules/workflow.md` skill-chain now includes `decision-grounding` (planning), `code-change-impact` (pre-implementation blast radius), `security-audit` (security lens), `adr` (architecture docs); agent-chain notes `@review` lens dispatch (Pattern 8) and full review parallel set. `AGENTS.md` Direct path lists exactly the Tab-selectable agents and points to `decision-grounding`/`adr` skills.
- `opencode.json`: orchestrator can now delegate to `legacy-modernizer`, `compliance-auditor`, `smart-contract-auditor`.
- `docs/agents-guide.md`: restructured — "drive directly" (Tab: `plan`, `build`, `codebase`, `planner`, `legal-advisor`, `researcher`, `blogger`, `em-advisor`, `orchestrator`) vs "subagents" (dispatched via `task`, not user-callable). Old doc wrongly said all agents were `@name`-invocable.
- Harness updates (per `docs/update.md`): universal skills updated (41 checked via `npx skills update`), agents-opencode package updated to v2.6.0 (47 files), caveman + cavecrew global components reinstalled (22 skills, new `ultracave`/`megacave` commands), template agents reinstalled (quality + security packs).
- Upstream cavecrew agent files no longer need the `tools`-object or `hidden: true` fixes from `docs/global-setup.md` — frontmatter now uses `mode: subagent` and no `tools` array.
- `.opencode/.agents-opencode-manifest.json`: removed `researcher.md` entry — user-created agent, must not be overwritten by `npx agents-opencode --update`.
- Harness policy: container-only execution — CI pipelines, code tests, deduplication, security checks (secrets/PII/SAST/vuln), and dependency checks run inside containers only. The host is never touched.
- Harness policy: all artifacts and temp files (build output, test results, scan reports, logs) go under `artifacts/<tool-or-task>/`, which is fully gitignored. Host `/tmp` is never used.
- Harness policy: container/compose volumes must map into `artifacts/` only; never mount host `/tmp` or paths outside the workspace.
- Harness policy: keep only the last 3 artifact versions per subfolder; prune older runs to avoid filling the host disk.
- `AGENTS.md` no longer receives change logs — `CHANGELOG.md` is the single source for notable changes.

### Fixed
- `researcher` agent restored from git after v2.6.0 update overwrote the custom version (manifest had it listed as managed).
- Template agents pack installed into `.opencode/agents/devtools/` and `.opencode/agents/security/` subdirs, which opencode does not load — the 3 new agents (`legacy-modernizer`, `compliance-auditor`, `smart-contract-auditor`) were invisible. Promoted them to flat `.opencode/agents/`, removed the pack dirs (7 remaining files were byte-identical duplicates of manifest-managed agents).
- `.gitignore`: `!artifacts/.gitkeep` negation did not work (`artifacts/` excluded the whole dir); now `artifacts/*` + `!artifacts/.gitkeep` — verified with `git check-ignore`.
- `.gitignore`: env pattern now `.env*` + `!.env.example` (previously `.env.development`/`.env.production` were not ignored).
- `.githooks/pre-commit`: removed host-side `npx lint-staged` (violated container-only policy); hook keeps only the pure-bash secrets/PII scan.

### Removed
- Stale skill reference files replaced upstream (old checklists/`.gitkeep` files under `.agents/skills/`).

### Docs
- `docs/agents-guide.md`: added the 3 new agents, updated `@review` (lens briefs) and `@em-advisor` (meetings instructions) descriptions.
- `AGENTS.md`: added Changelog Policy, Container-Only Execution, Artifacts and Temp Files, Artifact Retention sections; caveman-style pass on the new policy sections (wording only, rules unchanged).
- `handoff/latest.md`: milestone log now points to `CHANGELOG.md` instead of `AGENTS.md`.

### Notes
- Upstream deleted skill `improve-codebase-architecture` (from `anomalyco/opencode`); local copy kept, deletion skipped in non-interactive mode.
- New untracked marker `.opencode-agents-version` at repo root (written by agents-opencode v2.6.0) — decide: track or gitignore.
- Local git identity for this repo is configured locally, not globally.
