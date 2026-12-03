# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Documentation and intent are complete. The next phase is the build skeleton:
Cargo package, Alpine 3.24 container, blocking gate scripts, and GitHub Actions.

## Key decisions

- ashell parser: pristine vendor plus parser-only patch.
- Niri validator: `niri validate -c`; no `niri-config` dependency.
- Lossless writes, explicit Apply, backup, atomic replace.
- Component sections are hidden without their binary on `PATH`.
- Main window plus child windows for confirmations and long lists.

## Read next

1. `docs/PROJECT.md`
2. `docs/TASKS.md`
3. `docs/adr/0001-upstream-config-integration.md`
4. `state/session-state.json`

Change logs never go here. Use `CHANGELOG.md`.
