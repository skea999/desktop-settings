# Handoff

**Active state:** `state/session-state.json`
**Release:** `v0.65.0`
**Changelog:** `CHANGELOG.md`

## Current position

Current tagged release is `v0.65.0`. It includes round-3 performance/helper
fixes plus compliance/CI/security fixes.

Declared integration coverage: Ashell, greetd, ReGreet, Veila (RGB arrays,
closed enums), Stasis, and XDG defaults are complete. Niri is a managed subset
with partial status and documented deferred items (`docs/coverage/niri.md`:
split scroll-factor forms, unknown rule predicates). Raffi is partial: YAML
config parsing, indentation, addons, and web searches are implemented, while
launchers are deferred backlog. awww is action-only.

- Review-2 and round-3 fixes were released across `v0.61.0`–`v0.64.1`: helper
  subcommand restriction, strict Greetd/ReGreet validation, atomic/backup
  hardening, Stasis action-name/roundtrip validation, Raffi/TOML/CLI awww
  correctness, and compliance/packaging/CI hardening (root-owned release
  archives with per-member mode assertions and smoke test, source archive
  tooling exclusions via `.gitattributes`, newline-safe upstream checksum
  verification with self-test, post-tag ashell snapshot
  `0.12.1-171-g650887e` metadata, hardened non-root upstream workflow,
  owner-only artifact dirs, `owned_ttf_parser` 0.25.3 with `ab_glyph` 0.2.33).
- `ci/Containerfile` runs as non-root `builder` (UID/GID 1000), with Rust under
  `/opt/rustup` and `/opt/cargo`; Makefile and CI/release/upstream containers
  pass host UID/GID and use read-only rootfs/mounts, dropped capabilities,
  tmpfs `/tmp`, and no-new-privileges. The image overlays musl 1.2.6-r7 from
  edge/main and copies system musl libc/crt into rustup's self-contained
  sysroot; `scripts/verify.sh` guards the release binary against old bundled
  musl strings.
- `v0.65.0` publishes binary/source tarballs, sha256, CycloneDX SBOMs,
  root-owned archive metadata, and updated docs/state. Round-3
  adds deterministic sorted/mtime-fixed binary tarballs, normalized
  deterministic SBOM refs/timestamps/serials, compact generated
  `THIRD-PARTY-NOTICES.md` asset, GitHub build provenance attestations,
  blocking advisory-review date gate, hardened pre-commit/PII scanners, Nix
  source exclusions, pinned `opencode-rules@2.0.0`, narrowed permissions, and
  `.dockerignore`/`.gitignore` updates.
- `docs/TASKS.md` records the performance review backlog and historical PII
  rewrite decision; `docs/coverage/` records upstream coverage/deferrals.
- Uncommitted theming phase 2: `desktop-settings-core::theming` (phase 1) is
  exposed through `dsctl theming status|show|apply` and the GUI Theming
  section, with global Ashell-derived iced theme (`Theme::Dark` fallback),
  confirmation-gated async apply, en-US/it-IT keys, tests, and docs updates.
  COSMIC remains unavailable/skipped (git-only deps denied) and Wezterm
  remains report-only by design; Ursine ISC attribution is in NOTICE/UPSTREAM.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code; its pin
  is post-tag snapshot `0.12.1-171-g650887e` (base tag `0.12.1`).
- Typed models hold hand-written values; TOML uses `toml_edit` diffing, while
  RUNE/YAML use the shared line-preserving editor in `model::lines`.
- Non-TOML integrations expose a documented managed subset; unknown keys,
  comments, ordering, and nested blocks survive edits.
- CLI parity is per item: `dsctl item` handles every GUI list or map editor.
- GUI edits are drafts in memory; Apply validates, backs up, and atomically
  replaces. External changes open an overwrite confirmation.
- Child windows share one `App`; no daemon or IPC.
- Nix source filter matches release-source exclusions (`.agents/`,
  `.agent-memory/`, `.opencode/`, `.opencode-agents-version`, `skills-lock.json`,
  `opencode.json`, `references/`). `nix.yml` is an independent tag workflow,
  not a `release.yml` publish dependency.
- Advisory scans stay report-only; Reviewed 2026-12-16, review by 2027-06-15
  (lru panic=abort mitigation, ttf-parser unmaintained no patch, paste
  target-only). The date gate is blocking.

## Next work

- Commit round-3 changes and update release/state after verification.
- Raffi launchers remain explicitly deferred backlog.
- Complete remaining Niri partial items in `docs/coverage/niri.md`
  (split scroll-factor forms, unknown rule predicates).
- PII scan covers email and phone only, now including `.agents/`/`.opencode/`
  with per-token hash allowlist entries.
- Duplicate audit: `docs/coverage/dependency-duplicates.md`; version-aware gate
  scoped to the shipped x86_64 musl target.
- `/etc/greetd` writes use the pkexec helper when the directory is not
  writable.
- Detached GPG/cosign signing of tags/checksums remains deferred; release
  artifacts have GitHub build provenance attestations.
- Upstream proposal `docs/upstream-proposal.md` is a draft; issue not opened.

## Read next

1. `docs/adr/0005-cli-per-item-parity.md`
2. `docs/TASKS.md` Phase 10
3. `docs/PROJECT.md`
4. `state/session-state.json`
