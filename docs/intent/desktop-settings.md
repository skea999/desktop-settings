# Intent — desktop-settings

**Status:** confirmed — revised 2026-12-04 by
[ADR 0004](../adr/0004-validator-and-model-workspace.md)
**Date:** 2026-12-03
**Owner:** skea999

> **Historical note:** This file records the confirmed initial intent. Scope
> expanded through the ADRs and current implementation; `docs/PROJECT.md`,
> `docs/adr/`, and `docs/coverage/` are authoritative where they differ from
> the original wording below.

## Outcome

A standalone desktop application that edits the configuration of ashell and Niri
without a daemon, without IPC, and without wrapping either project in a service.
The app is written in Rust with iced and follows the Elm architecture used by
ashell.

- Ashell: every field of pinned ashell tag `0.12.1` (upstream manifest
  version `0.12.1`) `config.toml` is editable through a hand-written typed
  model.
- Niri: the managed subset documented in `docs/coverage/niri.md` is editable
  through a hand-written typed model.
- Each component section is hidden unless that component's binary exists on
  `PATH` and its
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` feature flag is enabled.
  The Ashell, greetd, Veila, Stasis, and Raffi sections additionally require their standalone
  validator binaries. Config-file existence does not enable a section.
- Niri validation uses the official `niri validate -c` parser from the installed
  binary. Ashell validation uses the standalone `ashell-validate` binary, the
  future upstream PR candidate.
- All writes are lossless, validated, backed up, and atomic. Apply is explicit
  per component. There is no auto-save.
- The main window can open child windows for confirmations and long lists.

## User

The primary user is skea999 on a Niri desktop with ashell, using Alpine 3.24 and
Niri 25.11-r2. The repository is public and targets other users of the same
stack.

## Why now

Ashell ships a runtime settings panel, not a configuration editor. Ursine has a
Niri editor, but it depends on the Ursine daemon. There is no independent,
daemon-free GUI that edits both configurations while preserving the files.

## Success

- The app launches under Niri and shows enabled component sections only when
  their required binaries (and validators where applicable) are installed.
- Editing either configuration preserves comments, key order, includes, and
  unknown keys.
- A configuration that fails parsing or validation is never written.
- Apply creates a timestamped backup and replaces the file atomically.
- Long lists and confirmations open in separate windows.
- The full Ursine blocking gate and the Nix packaging job pass.
- `skea999/desktop-settings` is public and publishes a tagged x86_64 static-pie
  musl tarball.

## Constraints

- Rust 2024, MSRV 1.89.
- iced 0.14, wgpu renderer with tiny-skia fallback.
- Cargo workspace: ten crates and seven binaries — `desktop-settings-gui`
  (GUI), `desktop-settings-cli` (`dsctl`), `desktop-settings-core`,
  `desktop-settings-model` (hand-written typed models), `desktop-settings-i18n`,
  and standalone validators `ashell-validate`, `greetd-validate`,
  `veila-validate`, `stasis-validate`, and `raffi-validate`. The external GPL-3.0-or-later `iced-headerbar` crate
  (`skea999/iced-headerbar`, pinned tag `v0.2.0`) supplies the reusable COSMIC-style header
  bar widget and pure GTK4 appearance reader. All application code lives under
  `src/<crate>/`; initial intent was three crates, expanded by ADR 0004 and its
  amendment.
- Alpine 3.24 container build with pinned `niri=25.11-r2` from the base
  repositories and pinned `musl`/`musl-dev`/`musl-utils` `1.2.6-r7`
  CVE-2026-107891 overlay from `@edge-main`; remaining `@edge` tools are
  unversioned.
- English and Italian Fluent catalogs, ready for more translations.
- GPL-3.0-or-later (the separate `stasis-validate` and `greetd-validate` binaries are GPL-3.0-only).
  Ashell-, Veila-, and Stasis-derived validator code keeps upstream attribution.
- Full Ursine blocking gate plus a Nix flake and Nix package job.
- Niri target version: 25.11-r2 from Alpine 3.24.

## Out of scope

- Editing Niri includes, raw files, or unmanaged/unknown nodes and fields.
  Window rules, layer rules, and debug options are in the current managed
  subset (see `docs/coverage/niri.md`).
- Hyprland support.
- A daemon, IPC server, background watcher, or package manager.
- Auto-save.
- APK packaging.
- Screenshot or visual regression tests.

## Important decisions

| Decision | Choice |
|----------|--------|
| Workspace | Ten crates / seven binaries: GUI, CLI, core, model, i18n, five standalone validators (ADR 0004); external `iced-headerbar` crate pinned to tag `v0.2.0` |
| Component detection | Feature flag enabled plus component binaries; Ashell, greetd, Veila, Stasis, and Raffi also need their validators; Niri needs `niri` |
| Ashell schema | Hand-written typed `AshellValues` in the model crate; no ashell upstream code in the GUI |
| Ashell validation | Standalone `ashell-validate` binary, exit `1` blocks Apply |
| Niri schema | Hand-written typed `NiriValues`; managed set in `docs/coverage/niri.md` |
| Niri validation | Official `niri validate -c`, blocking |
| Niri updates | No `niri-config` crate; compare managed sections against upstream |
| Ashell updates | Validator parser follows the pinned upstream `config.rs`; model follows the validator through fixture tests |
| Future | Propose `ashell config validate` upstream; `ashell-validate` may delegate to it |
| Writes | Lossless, explicit Apply, timestamped backup, atomic replace |
| Windows | Main window plus child windows for confirmations and long lists |
| Build | Static-pie musl binaries (system musl 1.2.6-r7), no daemon |
