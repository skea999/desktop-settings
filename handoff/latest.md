# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phase 3 is complete and green. The GUI has a main window, sidebar, status bar,
About/Preferences child windows, confirmation dialogs, dirty state, per-component
Apply/Reload, external-change overwrite confirmation, and a close guard.

Phase 4 has started. The Ashell editor currently exposes General, Logging,
Animations, OSD, Updates, Workspaces, Window Title, and Keyboard sections. Every
edit is rendered through the lossless TOML model.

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

Continue Phase 4: module layout and custom module child windows, then system
info, notifications, tray/tempo/settings/media player, appearance, and reset to
defaults. Phase 5 follows with the Niri editor.

## Read next

1. `docs/adr/0004-validator-and-model-workspace.md`
2. `docs/PROJECT.md` §5
3. `docs/TASKS.md` Phase 4
4. `state/session-state.json`
