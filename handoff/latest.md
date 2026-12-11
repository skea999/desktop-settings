# Handoff

**Active state:** `state/session-state.json`
**Release:** `v0.19.0`
**Changelog:** `CHANGELOG.md`

## Current position

All backlogged integrations are implemented and released:

- `v0.4.0` guided GUI forms for Ashell and Niri.
- `v0.5.0` greetd terminal/general/session TOML.
- `v0.6.0` ReGreet TOML with per-item `env` commands.
- `v0.7.0` Veila theme/lock/idle/battery/fingerprint/weather subset.
- `v0.8.0` Stasis managed scalar subset of the `default:` RUNE block.
- `v0.9.0` Raffi managed scalar subset of the `general:` YAML mapping.
- `v0.11.0` awww wallpaper picker: visible only with awww plus niri, rewrites
  or removes the matching `awww img`/`swww img` and daemon startup entries.
- `v0.12.1` Applications tab: XDG default associations via role dropdowns and
  a searchable MIME table, writing only `~/.config/mimeapps.list`; effective
  defaults include system and legacy files.

`sh scripts/verify.sh` passes in the Alpine CI image for every release tag.
Release tarball and sha256 are published per tag; Nix runs only on tags.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code.
- Typed models hold hand-written values; TOML uses `toml_edit` diffing, while
  RUNE/YAML use the shared line-preserving editor in `model::lines`.
- Non-TOML integrations expose a documented managed subset; unknown keys,
  comments, ordering, and nested blocks survive edits.
- CLI parity is per item: `dsctl item` handles every GUI list or map editor.
- GUI edits are drafts in memory; Apply validates, backs up, and atomically
  replaces. External changes open an overwrite confirmation.
- Child windows share one `App`; no daemon or IPC.

## Raffi launchers are explicitly deferred backlog.

## Next work

- `/etc/greetd` writes use the pkexec helper when the directory is not writable.
- Complete partial integrations using `docs/coverage/`.
- PII scan added (email + phone). Raffi addon toggles implemented (ADR 0006).
Duplicate audit: `docs/coverage/dependency-duplicates.md`; gate scoped to the shipped musl target.
- Runtime validation for greetd, ReGreet, and Veila stays open until upstream
  provides a validator. Reset to defaults is Ashell-only by policy.
- Upstream: propose `ashell config validate <path>`; pending maintainer reply.

## Read next

1. `docs/adr/0005-cli-per-item-parity.md`
2. `docs/TASKS.md` Phase 10
3. `docs/PROJECT.md`
4. `state/session-state.json`
