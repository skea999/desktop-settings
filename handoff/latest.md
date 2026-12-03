# Handoff

**Active state:** `state/session-state.json`
**Changelog:** `CHANGELOG.md`

## Current position

Phase 1 is complete. The app builds as a static-pie musl binary, the full
blocking gate passes in a read-only mount, and CI is in place.

## Key decisions

- ashell parser: pristine vendor plus parser-only patch.
- Niri validator: `niri validate -c`; no `niri-config` dependency.
- Lossless writes, explicit Apply, backup, atomic replace.
- Component sections are hidden without their binary on `PATH`.
- Main window plus child windows for confirmations and long lists.
- iced 0.14 multi-window daemon; wgpu with tiny-skia fallback.

## Next phase

Phase 2: vendor ashell `config.rs`, write the parser-only patch, add the field
catalog and lossless `toml_edit` support, then implement the Niri managed subset
and its validator.

## Read next

1. `docs/TASKS.md`
2. `docs/adr/0001-upstream-config-integration.md`
3. `docs/adr/0002-lossless-config-writes.md`
4. `state/session-state.json`
