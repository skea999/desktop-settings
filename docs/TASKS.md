# desktop-settings — Implementation Plan

**Status:** ready for scaffold
**Updated:** 2026-12-03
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

- [ ] **T1.1** Create `Cargo.toml` for the `desktop-settings` binary, edition
  2024, MSRV 1.89, GPL-3.0-or-later metadata.
- [ ] **T1.2** Add `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`,
  `deny.toml`, `taplo.toml`, `.jscpd.json`, `typos.toml`, and
  `.editorconfig` rules for Rust and KDL.
- [ ] **T1.3** Create `src/main.rs` with a minimal iced window and the CLI
  surface (`--ashell-config`, `--niri-config`, `--lang`, `--version`).
- [ ] **T1.4** Create the `Makefile` targets: `check`, `build`, `run`, `fmt`,
  `vendor-ashell`, `upstream-check`.
- [ ] **T1.5** Create `ci/Containerfile` on Alpine 3.24 with the pinned Rust
  toolchain, build dependencies, and pinned `@edge` tools. Include `niri` for
  `niri validate` tests.
- [ ] **T1.6** Create the gate scripts:
  `scripts/run-dir.sh`, `scripts/test-gate.sh`, `scripts/static-check.sh`,
  `scripts/upstream-check.sh`, `scripts/upstream-update.sh`,
  `scripts/verify.sh`.
- [ ] **T1.7** Create GitHub Actions `ci.yml` (push/PR) and `upstream.yml`
  (schedule/manual).

**Verification:** container builds; `scripts/verify.sh` runs and fails only on
missing application code.

## Phase 2 — Configuration core

- [ ] **T2.1** Vendor ashell 0.12.1 `src/config.rs` into
  `vendor/ashell/config.rs`; record repo, tag, commit, path, and sha256 in
  `UPSTREAM.toml`.
- [ ] **T2.2** Write `patches/ashell/0001-parser-only.patch`:
  remove the inotify subscription, logging bootstrap, and UI coupling; expose
  `parse_and_validate`; keep every type, default, enum, and validation rule.
- [ ] **T2.3** Add `src/schema/ashell.rs` generation and a CI check that the
  patch applies cleanly to the pristine file.
- [ ] **T2.4** Define the ashell field catalog: every field path, label,
  widget, default, and validation rule.
- [ ] **T2.5** Implement validation: syntax, serde type, unknown fields,
  semantic normalization, and hard-error reporting.
- [ ] **T2.6** Implement `toml_edit` field patches with comment and unknown-key
  preservation.
- [ ] **T2.7** Define the Niri Ursine subset model and its KDL path catalog.
- [ ] **T2.8** Implement span-based KDL reads and edits preserving comments,
  includes, unknown nodes, and ordering.
- [ ] **T2.9** Implement `niri validate -c <temp>` invocation and error parsing.
- [ ] **T2.10** Add fixtures: ashell full example, ashell invalid cases, Niri
  managed sections, Niri invalid cases, comments and includes.

**Verification:** parser tests pass; a proposed invalid file is rejected; a
round trip is byte-identical apart from the touched value.

## Phase 3 — Application shell

- [ ] **T3.1** Implement binary detection and the hidden-section rule.
- [ ] **T3.2** Implement the main window shell: sidebar, active section,
  status bar, Refresh, About.
- [ ] **T3.3** Implement the child-window manager and confirmation dialogs.
- [ ] **T3.4** Implement the theme and widget primitives.
- [ ] **T3.5** Implement Fluent loading, English and Italian catalogs, locale
  detection, and the Preferences window.
- [ ] **T3.6** Implement dirty state, per-component Apply, and the global
  unsaved-changes guard on close.
- [ ] **T3.7** Implement the file guard: path, size, permissions, symlink,
  external-change detection.

**Verification:** app launches; sections appear and disappear with fake
binaries; child windows open and close; language changes reload strings.

## Phase 4 — Ashell editor

- [ ] **T4.1** General section: language, region, position, layer, outputs,
  `enable_esc_key`, animations, OSD.
- [ ] **T4.2** Logging section: level, target, directory.
- [ ] **T4.3** Module layout child window: left, center, right, groups, custom
  modules.
- [ ] **T4.4** Custom modules child window: list, add, edit, delete, reorder.
- [ ] **T4.5** Updates, workspaces, window title, keyboard layout, keyboard
  locks sections.
- [ ] **T4.6** System info section: indicators, interval, CPU, memory,
  temperature, disk, mounts, thresholds.
- [ ] **T4.7** Notifications section: format, timestamps, grouping, toasts,
  history, blocklist child window.
- [ ] **T4.8** Tray, Tempo, Settings, Media Player sections.
- [ ] **T4.9** Appearance section: font, weight, scale, opacity, blur, bar
  surface, radius, margin, padding, border, colors, menu, workspace colors.
- [ ] **T4.10** Reset-to-defaults action and canonical rewrite confirmation.

**Verification:** every field in the ashell 0.12.1 schema has a UI mapping or an
explicit reason to be read-only; full config round-trips.

## Phase 5 — Niri editor

- [ ] **T5.1** Layout section: gaps, border width, focus ring width, struts.
- [ ] **T5.2** Animations section.
- [ ] **T5.3** Input section: keyboard, touchpad, mouse, cursor.
- [ ] **T5.4** Outputs child window: add, edit, delete, reorder.
- [ ] **T5.5** Environment and spawn-at-startup child windows.
- [ ] **T5.6** Key bindings child window: list, add, edit, delete, action
  picker, custom action, arguments.
- [ ] **T5.7** Gestures section: hot corners, edge-scroll and workspace-switch
  tuning.
- [ ] **T5.8** Screenshot path and hotkey overlay.
- [ ] **T5.9** Niri version warning and validation error window.

**Verification:** every Ursine managed field is editable; `niri validate`
accepts saved output; comments and includes survive.

## Phase 6 — Apply and recovery

- [ ] **T6.1** Timestamped backup creation and five-copy rotation.
- [ ] **T6.2** Atomic write with temp file, fsync, mode preservation, and
  symlink resolution.
- [ ] **T6.3** External-change conflict detection with Reload and Overwrite.
- [ ] **T6.4** Failure handling: validation error, write error, backup error,
  and partial-write recovery.
- [ ] **T6.5** Apply success message with the backup path and hot-reload note.
- [ ] **T6.6** Property tests for backup rotation, atomic replace, and file
  mode.

**Verification:** simulated failures leave the original file byte-identical;
backups rotate correctly.

## Phase 7 — Test and gate completion

- [ ] **T7.1** Ashell schema coverage test and round-trip fixtures.
- [ ] **T7.2** Niri managed-section matrix and golden files.
- [ ] **T7.3** Detection matrix tests.
- [ ] **T7.4** Child-window and dirty-state tests.
- [ ] **T7.5** i18n key parity tests.
- [ ] **T7.6** Full Ursine gate green in the Alpine container.
- [ ] **T7.7** `cargo geiger`, SBOM, jscpd, gitleaks, cargo-deny and
  cargo-audit green.

**Verification:** `scripts/verify.sh` exits 0 from a clean checkout.

## Phase 8 — Nix and release

- [ ] **T8.1** Add `flake.nix` with `packages.x86_64-linux.default` and
  `checks`.
- [ ] **T8.2** Add Nix CI job with statix, deadnix, and alejandra.
- [ ] **T8.3** Add release workflow: musl tarball, desktop file, icon,
  checksums, GitHub release.
- [ ] **T8.4** Smoke-test the tarball in a clean Alpine container.
- [ ] **T8.5** Tag `v0.1.0` and verify the release assets.
- [ ] **T8.6** Add `scripts/upstream-check.sh` schedule and issue automation.

**Verification:** `nix build` succeeds; tagged release contains the binary,
desktop entry, icon, README, LICENSE, and sha256.

## Phase 9 — Upstream follow-up

- [ ] **T9.1** Propose `ashell config validate <path>` upstream.
- [ ] **T9.2** If accepted, replace the stripped parser with the binary command
  and delete the patch.
- [ ] **T9.3** Keep the upstream drift report for both projects.

**Verification:** the app no longer carries a vendored parser; validation still
blocks invalid files.

## Dependency graph

```
T1 → T2 → T3 → T4 → T6 → T7 → T8
              → T5 → T6
T2 → T9
```

T4 and T5 can run in parallel after T3. T0 is complete.
