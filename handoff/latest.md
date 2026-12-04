# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phase 1 is complete and green. Phase 2 is respecified by
[ADR 0004](../docs/adr/0004-validator-and-model-workspace.md): a three-crate
workspace with an independent `ashell-validate` binary and hand-written typed
models, following the Ursine pattern.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code. It is the
  upstream PR candidate.
- `desktop-settings-model` holds hand-written typed `AshellValues` and
  `NiriValues` plus lossless readers/appliers. No upstream ashell code.
- `desktop-settings` never links ashell upstream code or the validator crate.
- Validation always runs as a subprocess: `ashell-validate` for ashell,
  `niri validate -c` for Niri.
- The Ashell section needs `ashell` **and** `ashell-validate` on `PATH`.

## Next phase

Phase 2.0 workspace split, then the validator crate, then the models, then
fixture-driven sync tests.

## Read next

1. `docs/adr/0004-validator-and-model-workspace.md`
2. `docs/PROJECT.md` §5 and §7
3. `docs/TASKS.md` Phase 2
4. `state/session-state.json`
