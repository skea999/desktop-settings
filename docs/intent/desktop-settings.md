# Intent — desktop-settings

**Status:** confirmed
**Date:** 2026-12-03
**Owner:** skea999

## Outcome

A standalone desktop application that edits the configuration of ashell and Niri
without a daemon, without IPC, and without wrapping either project in a service.
The app is written in Rust with iced and follows the Elm architecture used by
ashell.

- Ashell: every field of ashell 0.12.1 `config.toml` is editable.
- Niri: the managed subset already exposed by Ursine is editable.
- Each component section is hidden unless that component's binary exists on
  `PATH`. Config-file existence does not enable a section.
- Niri validation uses the official `niri validate -c` parser from the installed
  binary. Ashell validation uses a stripped, vendored copy of ashell's typed
  config parser.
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

- The app launches under Niri and shows the Ashell and Niri sections only when
  their binaries are installed.
- Editing either configuration preserves comments, key order, includes, and
  unknown keys.
- A configuration that fails parsing or validation is never written.
- Apply creates a timestamped backup and replaces the file atomically.
- Long lists and confirmations open in separate windows.
- The full Ursine blocking gate and the Nix packaging job pass.
- `skea999/desktop-settings` is public and publishes a tagged x86_64 musl
  tarball.

## Constraints

- Rust 2024, MSRV 1.89.
- iced 0.14, wgpu renderer with tiny-skia fallback.
- Single crate. All application code lives under `src/`.
- Alpine 3.24 container build with pinned `@edge` packages where Alpine lacks a
  tool.
- English and Italian Fluent catalogs, ready for more translations.
- GPL-3.0-or-later. Vendored ashell parser and Niri references keep their
  upstream attribution.
- Full Ursine blocking gate plus a Nix flake and Nix package job.
- Niri target version: 25.11-r2 from Alpine 3.24.

## Out of scope

- Editing Niri window rules, layer rules, debug options, includes, or raw files.
- Hyprland support.
- A daemon, IPC server, background watcher, or package manager.
- Auto-save.
- APK packaging.
- Screenshot or visual regression tests.

## Important decisions

| Decision | Choice |
|----------|--------|
| Component detection | Hide section unless the component binary exists on `PATH` |
| Ashell schema | Vendor upstream `config.rs` byte-identical, apply a parser-only patch |
| Ashell validation | Typed TOML parse plus `Config::validate`, hard errors block Apply |
| Niri schema | Hand-maintained Ursine subset |
| Niri validation | Official `niri validate -c`, blocking |
| Niri updates | No `niri-config` crate; compare managed sections against upstream |
| Ashell updates | Patch series against pinned upstream file, automated drift report |
| Future | Propose an upstream `ashell config validate` command and then drop the parser patch |
| Writes | Lossless, explicit Apply, timestamped backup, atomic replace |
| Windows | Main window plus child windows for confirmations and long lists |
| Build | Normal dynamically linked musl binary, no daemon |
