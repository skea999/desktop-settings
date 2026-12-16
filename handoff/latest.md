# Handoff

**Active state:** `state/session-state.json`
**Release:** `v0.60.0`
**Changelog:** `CHANGELOG.md`

## Current position

Current release is `v0.60.0`. All declared integration groups are implemented
and released for Ashell, Niri (managed subset plus gradients, springs, layout
overrides, recent-windows binds), greetd, ReGreet, Veila (RGB arrays, closed
enums), Stasis, Raffi (real YAML parser, 4-space indentation), awww, and XDG
defaults.

- All 8 independent review agents completed; blockers/high/medium findings
  fixed through `v0.59.1` (privilege helper hardening, validator process-group
  timeouts, bounded reads, symlink-loop protection, backup pruning, awww path
  safety, locale precedence, RUNE/YAML/CRLF safety, real YAML validation,
  Niri lossless/clear/move/keybind fixes, GUI error retention, compliance,
  packaging, PII scans, duplicate-version gate, docs consistency).
- `ci/Containerfile` runs as non-root `builder` (UID/GID 1000); Rust toolchain
  is under `/opt/rustup` and `/opt/cargo`. Makefile and CI/release containers
  pass the host non-root UID/GID and run with read-only rootfs/mounts, dropped
  capabilities, tmpfs `/tmp`, and no-new-privileges.
- `v0.59.1` Release, Nix, and CI workflows are green with binary tarball,
  source tarball + sha256, and CycloneDX SBOM assets.
- `docs/TASKS.md` records the performance review backlog and historical PII
  rewrite decision; `docs/coverage/` records upstream coverage/deferrals.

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

## Next work

- Raffi launchers are explicitly deferred backlog.
- Complete remaining Niri partial items in `docs/coverage/niri.md`
  (split scroll-factor forms, unknown rule predicates).
- PII scan covers email and phone only.
- Duplicate audit: `docs/coverage/dependency-duplicates.md`; version-aware gate
  scoped to the shipped x86_64 musl target.
- `/etc/greetd` writes use the pkexec helper when the directory is not
  writable.
- Upstream proposal `docs/upstream-proposal.md` is a draft; issue not opened.

## Read next

1. `docs/adr/0005-cli-per-item-parity.md`
2. `docs/TASKS.md` Phase 10
3. `docs/PROJECT.md`
4. `state/session-state.json`
