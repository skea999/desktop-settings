# desktop-settings — Implementation Plan

**Status:** Phases 0–8 and 10–12 complete (Phase 12 includes GUI/CLI theming, GTK4-only app appearance/header bar, COSMIC direct RON writer, safe Wezterm config, and marker-owned LibreOffice XCU merge); Phase 9 backlogged
**Updated:** 2026-12-22
**Spec:** [`docs/PROJECT.md`](PROJECT.md)

## How to use this plan

Work top to bottom. Each task is independently verifiable. Do not start a task
until its dependencies are green. Update the status and the session state at the
end of every working session.

## Phase 0 — Documentation and repository

- [x] **T0.1** Confirm product intent and record it in
  `docs/intent/desktop-settings.md`.
- [x] **T0.2** Write the product specification in `docs/PROJECT.md`.
- [x] **T0.3** Write the implementation plan in `docs/TASKS.md`.
- [x] **T0.4** Record architecture decisions in `docs/adr/`.
- [x] **T0.5** Replace project context, roadmap, README, license, and
  contribution terms.
- [x] **T0.6** Initialize git and create the public GitHub repository
  `skea999/desktop-settings`.
- [x] **T0.7** Push the documentation and intent as the first commit.

**Verification:** repository is public; first commit contains docs, license, and
no secrets.

## Phase 1 — Build skeleton

- [x] **T1.1** Create `Cargo.toml` for the `desktop-settings` binary, edition
  2024, MSRV 1.89, GPL-3.0-or-later metadata.
- [x] **T1.2** Add `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`,
  `deny.toml`, `taplo.toml`, `.jscpd.json`, `typos.toml`, and
  `.editorconfig` rules for Rust and KDL.
- [x] **T1.3** Create `src/main.rs` with a minimal iced window and the CLI
  surface (`--ashell-config`, `--niri-config`, `--lang`, `--version`).
- [x] **T1.4** Create the `Makefile` targets: `check`, `build`, `run`, `fmt`,
  `upstream-check`.
- [x] **T1.5** Create `ci/Containerfile` on Alpine 3.24 with the pinned Rust
  toolchain, build dependencies, pinned `niri=25.11-r2` from the base
  repositories, pinned musl packages from `@edge-main`, and other `@edge`
  tools (remaining edge tools are unversioned). Include `niri` for
  `niri validate` tests.
- [x] **T1.6** Create the gate scripts:
  `scripts/run-dir.sh`, `scripts/test-gate.sh`, `scripts/static-check.sh`,
  `scripts/upstream-check.sh`, `scripts/upstream-update.sh`,
  `scripts/verify.sh`.
- [x] **T1.7** Create GitHub Actions `ci.yml` (push/PR) and `upstream.yml`
  (schedule/manual).

**Verification:** container builds; `scripts/verify.sh` passes in a read-only
mount with only `artifacts/` writable.

## Phase 2 — Validator, models, and configuration core

Architecture: [ADR 0004](adr/0004-validator-and-model-workspace.md). Ten
crates, seven binaries. Ashell-derived code lives only in `ashell-validate`,
Veila-derived code only in `veila-validate`, Stasis-derived code only in
`stasis-validate` and `greetd-validate` (GPL-3.0-only), and Raffi's embedded schema/validator only
in `raffi-validate` (Apache-2.0 schema).

- [x] **T2.0** Convert to a six-crate Cargo workspace:
  `src/ashell-validate`, `src/desktop-settings-model`,
  `src/desktop-settings-core`, `src/desktop-settings-i18n`,
  `src/desktop-settings-gui`, `src/desktop-settings-cli`. Each crate root
  holds `Cargo.toml` and its source files directly. GUI and CLI are lib +
  thin bin; core, model, and i18n are library-only. Move every existing test
  out of crate roots into the workspace `tests/` tree with explicit `[[test]]`
  entries; crate roots keep compiled code only. Keep every gate green
  after the move; no behavior change.
- [x] **T2.1** Create `ashell-validate`: derive the parser from the pinned
  ashell tag `0.12.1` (upstream manifest version `0.12.1`) `src/config.rs`,
  strip iced/watcher/UI coupling, keep the layout close to upstream for the
  future PR.
- [x] **T2.2** Add the `ashell-validate` CLI: `<path> [--json]`, exit
  `0/1/2`, error and warning report, `--version`.
- [x] **T2.3** Add validator fixtures and tests under
  `tests/ashell-validate/`: `fixtures/ashell-full.toml`, syntax errors, bad
  enums, unknown fields, missing file, normalization warnings, CLI exit codes,
  JSON report.
- [x] **T2.4** Create `desktop-settings-core` detection, config paths, and
  preferences: pure `PATH` lookup, XDG resolution with explicit overrides,
  atomic preferences file with `0700` directories.
- [x] **T2.5** Create `desktop-settings-model` with the Niri typed model
  (`NiriValues` subset), KDL reader, and KDL span applier, following the Ursine
  model.
- [x] **T2.6** Add Niri tests and fixtures under
  `tests/desktop-settings-model/`: managed sections, comments, includes,
  invalid KDL, round-trip cases.
- [x] **T2.7** Add the Ashell typed model (`AshellValues`) covering every field
  in pinned tag `0.12.1`, with the TOML lossless reader and applier.
- [x] **T2.8** Add core subprocess validation orchestration: private temp
  files, 10s timeout, 64 KiB output cap, exit mapping, fake-binary tests.
- [x] **T2.9** Add core apply pipeline: timestamped backup rotation, atomic
  replace, symlink resolution, external-change guard; failed validation or
  write leaves the original byte-identical.
- [x] **T2.10** Create `desktop-settings-i18n`: Fluent loader over
  `include_str!` catalogs, locale resolution with `en-US` fallback, key parity
  tests.
- [x] **T2.11** Add the ashell full-field fixture and sync tests under
  `tests/desktop-settings-model/`: read → values → apply → `ashell-validate`
  accepts; untouched bytes preserved.
- [x] **T2.12** Implement `dsctl`: `detect`, `show ashell|niri`, and
  `validate ashell|niri` with `--config` and `--lang`, exit `0/1/2`.
- [x] **T2.13** Wire the GUI to core detection and validation, i18n strings, and
  preferences; Ashell requires `ashell` and `ashell-validate`, Niri requires
  `niri`.
- [x] **T2.14** Update `upstream-check.sh`, `upstream-update.sh`,
  `UPSTREAM.toml`, handoff, session state, and ADR/spec/plan for the
  validator-owned reference (docs follow code).
- [x] **T2.15** Add standalone `veila-validate` (Veila `0.6.0` schema,
  theme/include layering, colors, enums, idle bounds, bounded path reads) with
  CLI `--json`/`--base-dir`, tests, fixtures, attribution, and update pins.
- [x] **T2.16** Add standalone `stasis-validate` (FeralOS `1.6.3` schema,
  forward-compatible `1.7.0` lid/game keys, strict RUNE parser without adding
  `rune-cfg` dependency graph) with CLI `--json`, FeralOS/upstream/lid-grace
  fixtures, attribution, and GPL-3.0-only license handling.
- [x] **T2.17** Make greetd, Veila, and Stasis validators mandatory in detection,
  core subprocess validation, CLI `validate|set|item|apply`, GUI
  Validate/Apply/section visibility, packaging, Nix flake, and tests; document
  extracted vs not-extracted validators in `docs/validators.md`.
- [x] **T2.18** Add standalone `raffi-validate` (embedded Raffi `0.27.0` JSON
  schema, local schema validator, v0 migration, clipboard pattern checks) and
  make it mandatory for the Raffi component across detection, CLI/GUI
  validation, packaging, and Nix; add fixtures/CLI tests and upstream/schema
  pins.
- [x] **T2.19** Add standalone `greetd-validate` (greetd `0.10.3` extracted
  `config`/`inish` parser with strict VT/text adapter checks, unknown-key
  warnings) and make it mandatory alongside `greetd` in detection, CLI/GUI
  validation, packaging, Nix, and docs; add upstream parser tests, fixtures,
  and core/CLI/GUI tests.

**Verification:** `sh scripts/verify.sh` passes with ten crates; validators
accept their full/FeralOS/upstream fixtures and reject every invalid fixture;
lossless round-trips are byte-identical outside touched values; `dsctl detect`,
`dsctl show`, and `dsctl validate` work headless with mandatory validators.

## Phase 3 — Application shell

- [x] **T3.1** Implement binary detection and the hidden-section rule.
- [x] **T3.2** Implement the main window shell: sidebar, active section,
  status bar, Refresh, About.
- [x] **T3.3** Implement the child-window manager and confirmation dialogs.
- [x] **T3.4** Implement the theme and widget primitives.
- [x] **T3.5** Implement Fluent loading, English and Italian catalogs, locale
  detection, and the Preferences window.
- [x] **T3.6** Implement dirty state, per-component Apply, and the global
  unsaved-changes guard on close.
- [x] **T3.7** Implement the file guard: path, size, permissions, symlink,
  external-change detection.
- [x] **T3.8** Guided form UX: dropdowns for enumerated values and inline
  examples for numeric/free-form fields.

**Verification:** app launches; sections appear and disappear with fake
binaries; child windows open and close; language changes reload strings.

## Phase 4 — Ashell editor

- [x] **T4.1** General section: language, region, position, layer, outputs,
  `enable_esc_key`, animations, OSD.
- [x] **T4.2** Logging section: level, target, directory.
- [x] **T4.3** Module layout child window: left, center, right, groups, custom
  modules.
- [x] **T4.4** Custom modules child window: list, add, edit, delete, reorder.
- [x] **T4.5** Updates, workspaces, window title, keyboard layout, keyboard
  locks sections.
- [x] **T4.6** System info section: indicators, interval, CPU, memory,
  temperature, disk, mounts, thresholds.
- [x] **T4.7** Notifications section: format, timestamps, grouping, toasts,
  history, blocklist child window.
- [x] **T4.8** Tray, Tempo, Settings, Media Player sections.
- [x] **T4.9** Appearance section: font, weight, scale, opacity, blur, bar
  surface, radius, margin, padding, border, colors, menu, workspace colors.
- [x] **T4.10** Reset-to-defaults action and canonical rewrite confirmation.
- [x] **T4.12** Cover custom-module icon regexes and settings custom buttons in
  both GUI and CLI tests.
- [x] **T4.13** Add per-item `dsctl item` commands for custom modules and
  buttons: add, update, delete, move.
- [x] **T4.14** Add per-item `dsctl item ashell` commands for every Ashell
  list/array editor: module lists, notifications/tray blocklists, disk mounts,
  settings indicators, and the remaining array fields, with add, update,
  delete, move, identity/duplicate/bounds validation, lossless apply, and tests.
- [x] **T4.11** Keep `dsctl` aligned with the Ashell editor: `set`, `apply`,
  `reset`, `preferences`, and `about` commands, plus tests. Do not ship GUI-only
  actions.

**Verification:** every field in the pinned ashell tag schema has a UI
mapping or an explicit reason to be read-only; full config round-trips.

## Phase 5 — Niri editor

- [x] **T5.1** Layout section: gaps, border width, focus ring width, struts.
- [x] **T5.2** Animations section.
- [x] **T5.3** Input section: keyboard, touchpad, mouse, cursor.
- [x] **T5.4** Outputs child window: add, edit, delete, reorder.
- [x] **T5.5** Environment and spawn-at-startup child windows.
- [x] **T5.6** Key bindings child window: list, add, edit, delete, action
  picker, custom action, arguments.
- [x] **T5.7** Gestures section: hot corners, edge-scroll and workspace-switch
  tuning.
- [x] **T5.8** Screenshot path and hotkey overlay.
- [x] **T5.9** Niri version warning and validation error window.
- [x] **T5.10** Add per-item `dsctl item` commands for Niri outputs,
  environment, spawn entries, and bindings.
- [x] **T5.11** Validate Niri drafts against the original config directory:
  private `0700/0600` temp copy with top-level relative `include` paths
  absolutized, absolute/nested includes resolved by Niri, original and included
  files untouched, CLI/GUI validation and apply paths wired, and core/CLI/GUI
  plus FeralOS skel/base fixture tests.

**Verification:** every Ursine managed field is editable; `niri validate`
accepts saved output; comments and includes survive; drafts with relative,
nested, absolute, quoted, and FeralOS includes validate or reject invalid
included content without touching original files.

## Phase 6 — Apply and recovery

- [x] **T6.1** Timestamped backup creation and five-copy rotation.
- [x] **T6.2** Atomic write with temp file, fsync, mode preservation, and
  symlink resolution.
- [x] **T6.3** External-change conflict detection with Reload and Overwrite.
- [x] **T6.4** Failure handling: validation error, write error, backup error,
  and partial-write recovery.
- [x] **T6.5** Apply success message with the backup path and hot-reload note.
- [x] **T6.6** Property tests for backup rotation, atomic replace, and file
  mode.

**Verification:** simulated failures leave the original file byte-identical;
backups rotate correctly.

## Phase 7 — Test and gate completion

- [x] **T7.1** Ashell schema coverage test and round-trip fixtures.
- [x] **T7.2** Niri managed-section matrix and golden files.
- [x] **T7.3** Detection matrix tests.
- [x] **T7.4** Child-window and dirty-state tests.
- [x] **T7.5** i18n key parity tests.
- [x] **T7.6** Full Ursine gate green in the Alpine container.
- [x] **T7.7** `cargo geiger`, SBOM, jscpd, gitleaks, cargo-deny and
  cargo-audit green.
- [x] **T7.8** Enforce the one-test-per-feature rule: every option and bugfix
  has automated coverage before release.

**Verification:** `scripts/verify.sh` exits 0 from a clean checkout.

## Phase 8 — Nix and release

- [x] **T8.1** Add `flake.nix` with `packages.x86_64-linux.default` and
  `checks`.
- [x] **T8.2** Add Nix CI job with statix, deadnix, and alejandra.
- [x] **T8.3** Add release workflow: musl tarball, desktop file, icon,
  checksums, GitHub release.
- [x] **T8.4** Smoke-test the tarball in a clean Alpine container.
- [x] **T8.5** Tag `v0.1.0` and `v0.2.0`, and verify the release assets.
- [x] **T8.6** Add `scripts/upstream-check.sh` schedule and issue automation.

**Verification:** `nix build` succeeds; tagged release contains the binary,
desktop entry, icon, README, LICENSE, and sha256.

## Phase 9 — Upstream follow-up

- [ ] **T9.1** Propose `ashell config validate <path>` upstream, using the
  `ashell-validate` parser as the reference implementation.
- [ ] **T9.2** If accepted, make `ashell-validate` delegate to the upstream
  command when the installed ashell supports it, and keep the standalone
  validator for older ashell releases.
- [ ] **T9.3** Keep upstream pin verification current: `scripts/upstream-check.sh`
  verifies ashell and Niri hashes and reports latest tags; review managed fields
  manually. greetd, Veila, Stasis, and Raffi pins in `UPSTREAM.toml` are not fetched by the
  script and are verified manually.

**Verification:** validation still blocks invalid files; delegation is covered
by tests for supported and unsupported ashell versions.

## Phase 10 — Additional integrations (backlog)

Each item is implemented one at a time: confirm the upstream config/API, add
binary detection, typed values, validation, lossless apply, guided GUI fields,
per-item `dsctl` commands, and tests.

- [x] **T10.1** Support `greetd`: detection, typed terminal/general/session TOML, guided GUI, CLI show/set/apply/validate, tests.
- [x] **T10.2** Support `greetd-regreet`: detection, typed TOML, guided GUI, CLI show/set/apply/validate, per-item env commands, tests.
- [x] **T10.3** Support `awww` as a wallpaper picker: detection, `awww img`, pattern-based Niri startup entry update, guided file picker, CLI `awww --image` and `awww --remove`, visible only with awww plus niri, tests.
- [x] **T10.4** Support `veila`: detection, typed theme/lock/idle/battery/fingerprint/weather TOML, guided GUI, CLI show/set/apply/validate, tests.
- [x] **T10.5** Support `stasis`: detection, managed scalar RUNE subset, line-preserving writer, guided GUI, CLI show/set/apply/validate, tests.
- [x] **T10.6** Support `raffi`: detection, managed scalar YAML subset, line-preserving writer, guided GUI, CLI show/set/apply/validate, tests.

**Verification:** each integration is hidden unless its binary is present;
configuration round-trips; invalid files are rejected; GUI and per-item CLI
cover the same operations; tests pass in the container gate.

## Phase 11 — Default applications

- [x] Spec in `docs/specs/default-applications.md`; product requirements
  DS-067 to DS-069.
- [x] Typed mimeapps model with lossless `[Default Applications]` edits.
- [x] XDG desktop-entry discovery with visibility filtering and precedence.
- [x] Applications tab: role dropdowns, role reset, searchable advanced MIME
  table, unset; visible with `niri` plus the `features.applications` flag.
- [x] CLI `apps list|show|set|reset` for roles and MIME types.
- [x] Model, discovery, CLI, GUI, i18n tests.
- [x] Advanced table pagination (50 rows per page, search resets page).
- [x] Full configuration coverage inventory in `docs/coverage/`.

### Privileged greeter writes

- [x] `pkexec` helper for root-owned greetd and ReGreet configs, with fixed
  targets, original-byte check, re-validation, backup, and atomic replace.
  Helper mode allows only the exact `privileged-apply` command shape, rejects
  setuid/setgid bits and file capabilities, and requires real and effective
  uid 0 before trusting `PKEXEC_UID`.
- [x] Fixed root-owned helper path `/usr/libexec/desktop-settings-privileged`
  with a polkit action policy; unsafe or missing installs fail closed.

## Phase 12 — Theming

- [x] **T12.1** Add `desktop-settings-core::theming` with public typed
  snapshot/status/colors/fonts/target availability/apply report types and the
  Ashell `[appearance]` palette source (Simple/Complete colors, Ashell
  defaults, fonts/weights/scale, radius tokens, dark detection, derived
  secondary/surface/outline/muted colors, invalid hex and control-label
  rejection).
- [x] **T12.2** Port Ursine propagation writers for GTK3/GTK4/GTK2, Qt5/Qt6,
  KDE, Flatpak, environment.d, Portal, Firefox, VSCodium, Alacritty, Kitty,
  Ghostty, Foot, Wezterm (safe generated config only when no user config
  exists), Cava, Electron, and galculator with marker protection, atomic writes,
  backup rotation, home containment and symlink rejection, three-button minimize
  toggle, and per-target reports.
- [x] **T12.3** Add theming fixtures/tests under
  `tests/desktop-settings-core/`, attribution in NOTICE/UPSTREAM.toml, and the
  initial `docs/coverage/theming.md`.
- [x] **T12.4** GUI and CLI parity (phase 2): `dsctl theming status|show|apply`
  with JSON, config override, minimize toggle, exit-code/report semantics; GUI
  Theming section with inactive/error state, palette/fonts/targets rendering,
  confirmation-gated worker Apply, per-target reports, reload, en-US/it-IT
  keys, and GTK4-only app appearance/header bar via `iced-headerbar` (custom
  palette when complete, else Light when present and not dark, Dark when dark
  or missing; no Ashell-snapshot theme fallback and no COSMIC/KDE app config
  readback).
- [x] **T12.5** COSMIC direct RON writer implemented: writes hand-written
  libcosmic RON theme and mode config under `~/.config/cosmic` without adding
  git-only `cosmic-config`/`cosmic-theme` dependencies; supersedes the earlier
  deferral report that marked the target unavailable/skipped.
- [x] **T12.6** Wezterm safe generated config implemented: marker-owned
  `~/.config/wezterm/wezterm.lua` is created/updated only when no user config
  exists; existing `WEZTERM_CONFIG_FILE`, XDG, host, or `~/.wezterm.lua` config
  is preserved. Core/CLI/GUI tests and docs record the attribution and limits;
  supersedes the earlier report-only note.

**Verification:** core, CLI, GUI, and i18n theming tests pass in the container
gate; the Ashell config stays read-only; failed targets leave files untouched;
the GUI app theme and header bar read GTK4 only via `iced-headerbar` (custom
palette when complete, else Light when present and not dark, Dark when dark or
missing); CLI and GUI expose the same status/show/apply/minimize capabilities.

## Raffi decisions

- ADR 0006: addons are enable-only in the GUI; per-addon customization is
  deferred to a future change.

## Coverage backlog

`docs/coverage/README.md` lists every integration and the upstream groups that
remain unmanaged. Move one partial integration to complete per release.

## GUI review backlog

Unreleased review blockers addressed:

- [x] Invalid-input retention and visible form errors across Ashell raw-TOML
  and numeric fields, Raffi/Stasis numeric fields (including Stasis action
  numbers), ReGreet `widget.clock.label_width`, and all form components;
  parse failures keep previous values, block Apply, and clear on recovery.
- [x] Ashell keyboard layout labels use one comma-separated `name=label`
  parse/render format with validation and duplicate checks.
- [x] awww apply/remove validate and persist Niri before runtime changes,
  propagate overwrite-confirmation tasks, and run wallpaper changes after
  confirmation; Raffi addon toggles propagate apply tasks and keep state
  consistent on validation failure.
- [x] Removed the dead Niri text-handler no-op arm for animation off boolean
  fields.
- [x] GUI negative tests and recovery tests cover Ashell TOML/labels, Raffi
  numbers/addons, Stasis numbers, ReGreet label width, and awww invalid-draft
  and external-change confirmation paths.
- [x] Review 2.0 security/validation blockers: installed helper command
  allowlist before clap dispatch, setuid/setgid and file-capability rejection,
  real/effective root check before `PKEXEC_UID`, descriptor-based atomic temp
  modes with random names and pre-rename content recheck, bounded no-follow
  backup reads, strict greetd/ReGreet semantic validation, Stasis reserved
  action/profile names and render round-trip checks, Niri KDL separator
  escaping, and Stasis regex trailing-backslash rejection, with model, CLI,
  GUI, and helper tests plus coverage docs updated.
- [x] Review 2.0 compliance/packaging/CI hardening: root-owned release
  archives with member ownership/mode assertions and package smoke test,
  source archive tooling exclusions via `.gitattributes` and NOTICE/README,
  newline-preserving upstream checksum verification with self-test, ashell
  tag `0.12.1` metadata, hardened non-root upstream workflow, owner-only
  artifact directories, musl 1.2.6-r7 and `owned_ttf_parser` 0.25.3 with
  `ab_glyph` 0.2.33 updates, and docs/state/CHANGELOG consistency with
  expanded `docs-check`.
- [x] Review 2.0 low-risk performance pass: TOML readers parse typed values
  without cloning the lossless document; unchanged TOML/Veila applies return
  source before serialization or validation round-trips; validation polling
  backs off from 1 ms and validation drafts skip fsync while privileged and
  atomic writes stay durable; empty-argument Fluent formatting skips argument
  allocation; GUI startup resolves paths/preferences once and its test
  constructor skips the Niri probe; CLI localizes only `detect`; dev/test
  profiles use `debug = 1`. Covered by model, core, i18n, GUI, and CLI tests.
- [x] Review 2.0 GUI performance pass: Apps view caches discovered entries,
  effective mimeapps defaults, role options, MIME-to-app indexes, lowercased
  MIME rows, and filtered page indices, reloading on open/refresh/reload/write;
  Veila caches its JSON tree and static path tokens with direct row lookups;
  Niri binds/lists/outputs, Ashell custom buttons/modules, and Raffi web rows
  borrow cached slices instead of cloning full vectors; GUI validation reports
  are cached by component, exact draft bytes, and detection identity and reused
  for repeated validation and overwrite confirmation while edits, reloads, and
  detection changes invalidate the cache and core external-change checks stay
  intact. Covered by GUI cache and validation tests.
- [x] Review 2.0 core/CI performance pass: Fluent catalogs parse and install
  once per locale into shared concurrent bundles reused by every translator
  and thread; path detection splits `PATH` once and resolves all binaries in
  one pass with unchanged precedence and missing-binary semantics; the CI
  workflow restores bounded Cargo registry index/cache paths under the
  runner-temp `desktop-settings-artifacts/cargo-home` directory (mounted at
  `/work/artifacts/cargo-home`, never a PR-controlled checkout path) with pinned
  `actions/cache` v6.1.0 and an explicit
  `push: false` image build (target excluded because the debug target is tens
  of GiB); the release workflow stays cache-free to avoid cache poisoning of
  published artifacts; dev/test dependency debuginfo is disabled while
  workspace debug remains and release settings are unchanged. `cargo-geiger`
  0.13.0 rejects virtual workspace manifests, so per-crate forbid-only checks
  stay; release LTO/linker settings were evaluated but left unchanged pending
  benchmarks. Covered by i18n thread-cache and detection PATH-parity tests.
- [x] Review 2.0 GUI async/performance pass: validation subprocesses, in-process
  validation parses, component apply file I/O/fsync, privileged pkexec apply,
  awww runtime updates, and Apps writes run as worker operations delivered via
  iced Tasks with injected inline/deferred/threaded test executors; pending
  operations are tracked per component, duplicate Validate/Apply/Reload/Reset/
  Awww actions are disabled while pending, stale validation or apply snapshots
  abort without writing when drafts change, newer edits stay dirty after an
  in-flight apply, and validation cache and overwrite-confirmation semantics
  are preserved. Draft rendering is coalesced/debounced with a deterministic
  flush message, timer subscription, and synchronous flush before
  Validate/Apply/accessors so invalid input errors survive pending flushes.
  Ashell, Veila, greetd, and ReGreet forms cache their serialized baseline
  `DocumentMut` through `TomlRenderCache`/`apply_cached`, reusing the baseline
  across edits and rebuilding it on reload/rebuild/apply while preserving
  byte-identical comments, unknown keys, and invalid-draft retention. Covered
  by slow-validator non-blocking tests, async overwrite-confirmation and
  component-error association tests, stale-draft tests, Apps deferred-write
  tests, debounce/flush/invalid-input-retention tests, model cached-render
  parity tests, and GUI cache edit/reload/apply/language/component-switch
  invalidation tests.

- [x] Review 3 blockers/high/required fixes: awww async/form synchronization
  and pending-state reconciliation with deferred/threaded regression tests;
  `TomlRenderCache` baseline pairing plus validate-before-unchanged checks;
  privileged helper upload metadata/parent checks, atomic unchanged writes, and
  random validation temp names; GUI validator-identity cache keys with
  per-component bounded entries and form-error-safe validation; pending-worker
  close/quit guards; Raffi addon rollback preserving newer edits; and
  generation-pinned custom-module deletion. Covered by model, core, and GUI
  tests.

- [x] Round-4 security/review hardening: Stasis depth/duplicate/env-leak and
  non-blocking main open; Veila include caps/confinement/dedupe/no-follow/
  no-value-echo; root HOME and `0700`/`0600` no-follow wallpaper marker;
  fail-closed CLI `show`/`theming` availability gates; theming snapshot
  boundary validation plus Lua/INI/RON escaping; Wezterm env/comment/Konsole
  coverage; awww-session picker reset/error key; Nix source filters and
  third-party notice metadata with full license-text gap documented. Covered
  by core/CLI/GUI/validator tests.

Deferred: no new review deferrals; existing open gaps remain listed below.

## FeralOS delivery package 3 (completed)

- [x] Keep legacy awww/Niri startup-entry integration intact but disabled by
  default; detection, legacy GUI visibility, and `dsctl awww` are gated behind
  `features.legacy_awww: true` in `/etc/desktop-settings/config.yaml`
  (default false; the previous `DESKTOP_SETTINGS_LEGACY_AWWW` environment
  variable was removed), with clear refusal when disabled.
- [x] Add the default FeralOS awww-session component/section detected from
  `awww` on `PATH` without requiring Niri or legacy markers. GUI image
  path/picker, confirmation, pending/error/notice state, and worker execution
  of only `awww img -- <canonical image>`; successful set ensures the parent
  and empty `~/.config/wayle/.wallpaper-seeded` seed guard marker with hardened
  permissions and surfaced marker/HOME errors; Niri config/spawn entries are
  never edited.
- [x] Add CLI parity `dsctl awww-session --image PATH [--json]` with path
  validation, `awww img` execution, marker creation, and exit codes; legacy
  `dsctl awww` remains opt-in.
- [x] Cover default/opt-in detection, fake-awww GUI/CLI/core flows, invalid
  path and runtime errors, confirmation/pending/cancel, marker creation,
  untouched Niri config, and en-US/it-IT i18n parity; update `docs/coverage/awww.md`.
- [x] Refresh theming coverage for COSMIC direct RON writer, Wezterm safe
  writer, Thunderbird, Konsole, OBS, GTK prefer-dark, Flatpak Electron, and
  marker-owned LibreOffice XCU merge preserving foreign XML; update CLI
  theming tests to expect COSMIC and Wezterm written.

## System feature configuration (completed)

- [x] Add `desktop-settings-core::system_config` for fixed root-owned
  `/etc/desktop-settings/config.yaml`: YAML `features:` booleans for ashell,
  niri, greetd, regreet, veila, stasis, raffi, awww_session, legacy_awww,
  theming, and applications (all true by default except legacy_awww false),
  safe missing defaults, strict real-path regular/no-symlink/size/mode/owner
  checks, clear parse errors, comment/unknown-key/ordering-preserving
  line edits, canonical rendering, and direct atomic/backup apply with pkexec
  fallback when the parent is not writable.
- [x] Remove `DESKTOP_SETTINGS_LEGACY_AWWW` and env gating; Detection loads
  feature flags and fails closed to all gated features disabled
  (`SystemConfig::disabled()`) with a surfaced error; disabled features make
  components unavailable, hide GUI sections, and make CLI commands refuse with
  clear messages while raw detection keeps binary paths.
  Add optional `--settings-config PATH` overrides (GUI Args, CLI global,
  `PathOverrides`/`ConfigPaths`) without an environment variable.
- [x] Extend `PrivilegedComponent` with `settings` targeting fixed
  `/etc/desktop-settings/config.yaml` under allowed root
  `/etc/desktop-settings`: helper allowlist, YAML validation, missing-original
  creation, external-change checks, `0644` new files (readable by normal users,
  writable only by root), preserved existing modes, backups/atomic replace,
  symlink/non-regular refusal, and updated polkit policy text.
- [x] Add always-visible GUI Settings section listing all known features with
  labels/descriptions (en-US/it-IT), config path, load error, Reload, Save
  confirmation, worker pending/error/notice states, and post-save detection/
  sidebar/theming refresh without restart (falling back to Overview when the
  active section becomes disabled; accessible with every feature disabled).
- [x] Add CLI parity `dsctl settings show [--json]`, `dsctl settings set
  <feature> <true|false>`, global `--settings-config PATH`, unknown-feature/bool
  validation, per-feature gating across component/theming/apps/awww commands,
  and updated legacy awww fixtures/config tests.
- [x] Add `assets/desktop-settings-config.yaml` commented default asset,
  `docs/system-settings.md`, and update README/PROJECT/TODO/CHANGELOG/coverage
  docs. The asset is installed by the release tarball, Nix package, and FeralOS
  APKBUILD.

## FeralOS validator extraction (completed)

- [x] Add standalone `src/veila-validate` and `src/stasis-validate` crates and
  binaries modeled on `ashell-validate`; record Veila `0.6.0`, Stasis
  `1.6.3` (FeralOS pin) plus reference `1.7.0` forward keys, source paths,
  commits, sha256 hashes, licenses, and notices in `UPSTREAM.toml` and
  `NOTICE`.
- [x] Detect `veila-validate` and `stasis-validate`; require them for Veila and
  Stasis section visibility; route core/CLI/GUI validation through bounded
  subprocesses with private temp files, timeouts, and process-group cleanup.
- [x] Add fake-bin validators, missing-validator failures, real-validator
  integration tests, Veila/Stasis fixture coverage, hidden-section GUI tests,
  and update coverage docs.
- [x] Install the new validator binaries in release tarballs, smoke tests,
  `verify.sh`, and the Nix flake; add `docs/validators.md` with
  not-extracted validator decisions.
- [x] System feature YAML `/etc/desktop-settings/config.yaml` with Settings
  page/CLI/privileged writes, default asset packaged in tarball/Nix/APKBUILD,
  and `DESKTOP_SETTINGS_LEGACY_AWWW` removed.
- [x] LibreOffice theming destination implemented via marker-owned
  `registrymodifications.xcu` ColorScheme XML (native + Flatpak profiles).
- [x] Full third-party license-text bundle generated with SHA-256 dedup,
  crate-source license files, and SPDX fallbacks; packaged in release/Nix/smoke.
- [x] FeralOS `desktop-settings` APKBUILD updated for the new release and
  installed artifacts including the system feature YAML.

## GTK4-only app appearance and iced-headerbar crate (completed)

- [x] Split reusable `iced-headerbar` crate (published as external GPL-3.0-or-later
  repository `skea999/iced-headerbar`, pinned at tag `v0.1.2`): `widget`
  feature (default) with optional iced dependency for the client-side header
  bar, plus pure GTK4 appearance reader/layout parser usable without iced and
  without GTK/C bindings or unsafe code.
- [x] Make GTK4 the single app appearance source: read
  `gtk-4.0/settings.ini` `[Settings]` (`gtk-decoration-layout`,
  `gtk-application-prefer-dark-theme`, `gtk-theme-name`, `gtk-font-name`) and
  `gtk-4.0/gtk.css` `@define-color` palette variables; custom palette when
  complete, else Light when present and not dark, Dark when dark or missing.
- [x] Always draw the client-side header bar (`decorations=false`); remove old
  decoration-preference/client-server switch docs and COSMIC/KDE app readback,
  remove the Ashell-snapshot app theme fallback, keep COSMIC as a writer
  destination, make `baseline_show_minimize` GTK4-only, and update CLI/coverage
  docs and tests.

## Known gaps (open)

- Niri deferred items: scroll-factor split property forms and unknown rule
  match predicates remain preserved-only (see `docs/coverage/niri.md`).
- Veila's declared config groups have GUI and per-item CLI coverage including
  RGB array colors and closed enum validation (`docs/coverage/veila.md`), and
  `veila-validate` is mandatory; theme/include files remain read-only. Stasis
  profile blocks have GUI and CLI parity and `stasis-validate` is mandatory;
  authoritative schema pin remains FeralOS `1.6.3` while reference `1.7.0`
  lid/game keys are accepted forward-compatibly. Raffi launchers remain
  explicitly deferred.
- **Runtime validation for ReGreet.** Upstream exposes no
  validation commands. Ashell, greetd, Veila, Stasis, and Raffi use their
  extracted standalone validators (with the strict local model parse retained
  as defense in depth); ReGreet enforces strict local semantic validation
  (enums/durations/ranges) while preserving unknown keys; Niri uses the external
  `niri validate -c`. Missing validator/component availability fails closed
  across CLI and GUI. Do not add more runtime validators until upstream provides
  a safe contract; see `docs/validators.md`. Reset to defaults stays disabled
  for every component except Ashell.
- **Performance review backlog (remaining).** Draft rendering is
  coalesced/debounced with per-form TOML baseline document caching, and
  validation/apply work runs off the UI thread (completed above). Remaining:
  evaluate further output polling removal; evaluate a bounded CI target cache
  and release linker/LTO cost with benchmarks before changing release
  guarantees. Fluent bundle caching, single-pass path detection, and bounded
  CI Cargo download caching are complete above. Track with benchmarks before
  changing behavior.
- **Historical PII rewrite.** Old git blobs still contain a personal email and
  local path; current tree is clean. Rewriting all refs/tags and force-pushing
  requires explicit maintainer confirmation.

## Dependency graph

```text
T1 → T2 → T3 → T4 → T6 → T7 → T8
              → T5 → T6
T2 → T9
```

Inside T2: T2.0 → T2.1 → T2.3 → T2.4 → T2.5 → T2.6 → T2.7 → T2.8 → T2.9 →
T2.10. T4 and T5 can run in parallel after T3. T0 is complete.
