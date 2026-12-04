# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phase 3 and Phase 4 are complete and green. The GUI has the full Ashell editor
surface, module layout and custom module child windows, About/Preferences,
confirmation dialogs, dirty state, Apply/Reload, external-change overwrite, a
close guard, and reset-to-defaults.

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

Phase 5 is next: the Niri editor sections and child windows. Add the matching
`dsctl` commands in the same changes.

## Read next

1. `docs/adr/0004-validator-and-model-workspace.md`
2. `docs/PROJECT.md` §5
3. `docs/TASKS.md` Phase 4
4. `state/session-state.json`
