## 2026-12-17 — v0.65.0 — Ashell-sourced uniform theming

- Ported Ursine theming backend into core using Ashell `[appearance]` as the
  color/font source: palette extraction, defaults, validation, dark/light,
  target detection, atomic marker-protected writers for GTK3/4/2, Qt5/6,
  KDE, Flatpak, environment.d, Firefox, VSCodium/Code, terminals, Cava,
  Electron, and galculator; Wezterm report-only; COSMIC unavailable/skipped
  due disallowed git-only crates.
- Added `dsctl theming status|show|apply` CLI parity and GUI Theming section
  with swatches, target status, show-minimize toggle, confirmation-gated
  apply/report and i18n. Desktop-settings GUI now builds a global custom iced
  theme from Ashell colors across all windows and updates on reload/apply.
- Tests for palette mapping/defaults/invalid values, writers, CLI, GUI,
  global theme, i18n; docs/coverage/theming.md and attribution updated.

## 2026-12-17 — v0.64.2

- Alejandra-formatted flake.nix inline tooling list; Nix lint clean.

## 2026-12-17 — v0.64.1

- Subprocess helper retries transient ETXTBSY after just-written executable
  scripts, fixing Nix-sandbox wallpaper test failure without weakening
  bounded timeout/process-group behavior.

## 2026-12-16 — v0.64.0 — round-3 review fixes

- Fixed async Awww form synchronization/pending state across edit-during-
  validate/apply/remove/confirm; TomlRenderCache baseline binding and
  validation-before-unchanged-fast-path; helper no-overwrite atomic recheck,
  upload mode/nlink/parent checks; validator identity cache keys and
  per-component map; stale Validate form errors; quit/close pending-worker
  guard; Raffi rollback newer-edit preservation; custom-module delete identity;
  deterministic random validation temp names.
- Closed remaining performance tails: blocking validation waiter/descendant
  bounds, async Apps discovery/MIME split and index reuse, async Niri version
  probe with timeout, in-place Veila JSON edits with static path tokens,
  trailing debounce timer, bounded awww/pkexec subprocesses, worker spawn
  fallback.
- Compliance/CI/docs: binary/NUL-safe pre-commit and PII scanning with
  per-token allowlist/redacted output, `.gitignore`/`.dockerignore` coverage,
  agent tooling excluded from Nix/release sources, pinned opencode rules,
  refreshed advisory review with blocking expiry check, deterministic tarballs
  and SBOMs, compact third-party notices, build provenance attestation,
  state/handoff/changelog policy cleanup. Containerfile copies system musl
  1.2.6-r7 static libc/crt objects into toolchain self-contained for release
  static-pie binaries; verify.sh asserts musl 1.2.6 and rejects 1.2.3.

# Milestones

## 2026-12-17 — Unreleased — theming phase 2

- Exposed uniform theming in `dsctl theming status|show|apply` (JSON,
  `--config` override, minimize toggle/no-minimize alias, per-target reports,
  exit 2 palette/config errors and exit 1 target failures) and the GUI Theming
  section (inactive/error state, palette swatches/fonts/dark/targets, reload,
  confirmation-gated worker Apply, reports, en-US/it-IT keys).
- Global GUI iced theme from Ashell snapshot colors with derived readable
  palette and `Theme::Dark` fallback; refreshes on load/reload/successful
  Ashell Apply while ignoring drafts until applied.
- Recorded intentional COSMIC unavailable/COSMIC+Wezterm limits, Ursine ISC
  attribution, and docs/coverage/CHANGELOG/state updates.

## 2026-12-16 — v0.63.0 — async GUI and remaining performance pass

- Cached Fluent bundles and single-pass PATH detection; CI cargo registry cache
  with pinned action; dev/test dependency debug=0; documented geiger per-crate
  requirement.
- GUI validation, file I/O/apply, pkexec, awww, and Apps read/write run off the
  UI thread via iced Tasks with per-component pending states, operation ids,
  stale-draft aborts, overwrite confirmation preservation, and deterministic
  inline/manual/threaded test executors; draft rendering coalesces with flush
  before Validate/Apply.
- Shared `TomlRenderCache` baseline `DocumentMut` per TOML form (Ashell, Veila,
  greetd, ReGreet) avoids re-serializing/parsing old values each edit while
  preserving lossless output and invalid-input retention.

## 2026-12-16 — v0.62.0 — performance optimization pass

- Removed TOML read DocumentMut clone and unchanged-apply serialization/parse
  roundtrips; validation polling uses bounded backoff and ephemeral drafts skip
  fsync; i18n avoids empty-argument allocations; GUI resolves startup paths
  once and skips Niri version probing in tests; dev/test debuginfo reduced.
- GUI Apps tab caches discovered apps, effective defaults, role options,
  MIME→app index, and search rows with reload/write invalidation; Veila caches
  its JSON tree and static path tokens; list child views borrow slices; GUI
  validation reuses cached reports keyed by component/draft/detection across
  Validate/Apply/overwrite while invalidating on edits/reloads/detection.

## 2026-12-16 — v0.61.1

- Privileged-helper setuid/setgid tests no longer panic when the sandbox
  rejects special mode bits; Nix flake check remains green.

## 2026-12-16 — v0.61.0 — review-2 security, correctness, and compliance fixes

- Privileged helper copy restricts execution to exact `privileged-apply`
  arguments, rejects other `dsctl` subcommands/flags before parsing, rejects
  setuid/setgid/file capabilities, and requires real/effective root in
  production; atomic temp writes use descriptor chmod, bounded no-follow
  backup reads, and pre-rename content checks; Greetd/ReGreet enforce strict
  semantic validation in CLI/GUI/helper/Apply.
- Stasis validates action names across all containers, rejects fieldless
  profiles/actions and reserved names, and reparses/verifies managed
  round-trips; Niri/Stasis/RUNE/TOML escapes and reparse checks cover unicode
  separators and trailing regex backslashes.
- Raffi handles commented/inline section headers and empty/flow maps; CLI
  TOML set preserves decor/inline tables; CLI awww persists before runtime
  and always updates runtime; `apply --data` clears/replaces maps; recent-bind
  titles support absent/null/string; malformed Niri wallpaper entries append
  paths safely.

- Release binary tarballs use numeric root ownership (UID/GID 0) and fixed
  modes with per-member assertions and a package smoke test; source archives
  use fixed modes and exclude `.agents/`, `.agent-memory/`, `.opencode/`,
  `.opencode-agents-version`, `skills-lock.json`, and `references/` via
  `.gitattributes`. README documents root:root install and verification.
- `scripts/upstream-check.sh` hashes downloaded files without stripping
  trailing newlines and includes a self-test; `UPSTREAM.toml`, schema
  constants, NOTICE, README, docs, coverage, and state record the post-tag
  ashell snapshot `0.12.1-171-g650887e` (base tag `0.12.1`).
- Upstream drift workflow builds and runs the hardened non-root CI image;
  artifact directories use owner-only `0700` modes; `nix.yml` no longer
  accepts flake config; CI image overlays musl 1.2.6-r7 for CVE-2026-107891;
  `Cargo.lock` updates `owned_ttf_parser` to 0.25.3 and `ab_glyph` to 0.2.33.
- Docs/state/CHANGELOG cleanup and expanded `scripts/docs-check.sh`.

## 2026-12-16 — v0.60.0

- CI/dev image runs as non-root `builder` (UID/GID 1000); Makefile and GitHub
  CI/release containers pass the host non-root UID/GID with toolchain under
  `/opt/rustup` and `/opt/cargo`, preserving read-only rootfs/mounts,
  capability drop, and no-new-privileges.

## 2026-12-16 — v0.59.1

- CI, release, and upstream workflows pre-create writable artifact
  directories for capability-dropped containers on GitHub-hosted runners.

## 2026-12-16 — v0.59.0

- Veila color fields support lossless string and RGB array representations
  with validation and closed-enum checks across model, CLI, and GUI.

## 2026-12-15 — v0.58.0 — Niri recent-windows binds

- Added Niri 25.11 `recent-windows { binds { ... } }` support across the typed
  model, lossless KDL reader/applier, validation, CLI per-item CRUD, GUI list
  editor and both locales, with explicit absent-block versus empty-block
  semantics, tests, coverage docs, and changelog entry.
- Duplicate/malformed keys, mouse/wheel/touchpad triggers, unsupported standard
  bind properties, and unknown forms are rejected or preserved untouched as
  documented.

## 2026-12-15 — v0.57.0 — Niri layout overrides

- Added per-output and per-workspace `layout {}` overrides across model,
  lossless KDL apply, validation, CLI item JSON and nested scalar paths, GUI
  controls, both locales, coverage docs, changelog, and tests.
- Workspace overrides reject `insert-hint` and `empty-workspace-above-first`;
  unknown nodes, untouched overrides, and comments remain preserved.
