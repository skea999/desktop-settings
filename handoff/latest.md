# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phase 2 is complete and green. The workspace has six crates and three shipped
binaries (`desktop-settings`, `dsctl`, `ashell-validate`), hand-written typed
models, core validation/apply services, Fluent i18n, and a headless CLI.

`sh scripts/verify.sh` passes inside the Alpine CI image. Phase 3 starts the
application shell: typed Ashell/Niri sections, child windows, and the Apply UI.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code. The
  parser is derived in `src/ashell-validate/config.rs`; there is no vendored
  copy or patch series.
- `desktop-settings-model` holds hand-written `AshellValues` and `NiriValues`
  plus lossless readers/appliers. No upstream ashell code.
- Ashell writes diff typed values into the original TOML, preserving comments,
  order, and unknown keys. Niri writes through the `kdl` AST and format fields.
- `desktop-settings-core` owns detection, paths, preferences, validation
  orchestration, backups, guards, and atomic apply. It never links the
  validator crate.
- GUI and CLI are thin adapters over core and model.
- `desktop-settings-i18n` provides `en-US`/`it-IT` Fluent catalogs to GUI and
  CLI, with key-parity tests.
- Validation always runs as a subprocess: `ashell-validate` for ashell,
  `niri validate -c` for Niri. Temp files are private, output is capped, and
  runs time out after 10 s.
- The Ashell section needs `ashell` **and** `ashell-validate` on `PATH`.

## Next phase

Phase 3: application shell. Build the Overview and child-window flow, then the
Ashell/Niri section editors and Apply pipeline on top of the Phase 2 services.

## Read next

1. `docs/adr/0004-validator-and-model-workspace.md`
2. `docs/PROJECT.md` §5 and §7
3. `docs/TASKS.md` Phase 3
4. `state/session-state.json`
