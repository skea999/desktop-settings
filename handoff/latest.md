# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phase 1 is complete and green. Phase 2 follows
[ADR 0004](../docs/adr/0004-validator-and-model-workspace.md): a six-crate
workspace with three shipped binaries (`desktop-settings`, `dsctl`,
`ashell-validate`) and hand-written typed models, following the Ursine pattern.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code. It is the
  upstream PR candidate.
- `desktop-settings-model` holds hand-written typed `AshellValues` and
  `NiriValues` plus lossless readers/appliers. No upstream ashell code.
- `desktop-settings-core` owns detection, paths, preferences, validation
  orchestration, backup, and atomic apply. It never links the validator crate.
- GUI and CLI are thin adapters over core and model.
- `desktop-settings-i18n` provides Fluent catalogs to GUI and CLI.
- Validation always runs as a subprocess: `ashell-validate` for ashell,
  `niri validate -c` for Niri.
- The Ashell section needs `ashell` **and** `ashell-validate` on `PATH`.

## Next phase

Phase 2: workspace split, validator crate and CLI, core services, Niri and
ashell models, i18n, `dsctl`, then GUI wiring and upstream bookkeeping.

## Read next

1. `docs/adr/0004-validator-and-model-workspace.md`
2. `docs/PROJECT.md` §5 and §7
3. `docs/TASKS.md` Phase 2
4. `state/session-state.json`
