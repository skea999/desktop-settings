# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phases 3, 4, and 5 are complete. The Niri editor covers layout, animations,
input, gestures, screenshot, hotkey overlay, outputs, environment, startup
commands, key bindings, version warnings, and validation-error windows.

CLI parity is now a project rule (DS-077): `dsctl` has `detect`, `show`,
`validate`, `set`, `reset`, `preferences`, and `about`, mirroring the GUI.

`sh scripts/verify.sh` passes inside the Alpine CI image.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code. Its
  upstream parser tests are mirrored in `tests/ashell-validate/upstream.rs`.
- `desktop-settings-model` holds hand-written `AshellValues` and `NiriValues`
  plus lossless readers/appliers.
- `desktop-settings-core` owns detection, paths, preferences, validation,
  backups, guards, and atomic apply.
- GUI edits are drafts in memory. Apply validates, backs up, and atomically
  replaces; external changes open an overwrite confirmation.
- Child windows share one `App`; no daemon or IPC.

## Next work

`v0.2.0` is released. Nix runs only on tags; CI and release workflows are
green. The release tarball and sha256 are published. Upstream proposal is in
the backlog pending the ashell maintainer reply.

## Read next

1. `docs/adr/0004-validator-and-model-workspace.md`
2. `docs/PROJECT.md` §5
3. `docs/TASKS.md` Phase 4
4. `state/session-state.json`
