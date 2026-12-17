# Handoff

**Active state:** `state/session-state.json`
**Release:** `v0.67.0`
**Changelog:** `CHANGELOG.md`

## Current position

Current tagged release is `v0.67.0`. It includes round-3 performance/helper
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
  verification with self-test, ashell tag `0.12.1` metadata, hardened non-root
  upstream workflow, owner-only artifact dirs, `owned_ttf_parser` 0.25.3 with
  `ab_glyph` 0.2.33).
- `ci/Containerfile` runs as non-root `builder` (UID/GID 1000), with Rust under
  `/opt/rustup` and `/opt/cargo`; Makefile and CI/release/upstream containers
  pass host UID/GID and use read-only rootfs/mounts, dropped capabilities,
  tmpfs `/tmp`, and no-new-privileges. The image overlays musl 1.2.6-r7 from
  edge/main and copies system musl libc/crt into rustup's self-contained
  sysroot; `scripts/verify.sh` guards the release binary against old bundled
  musl strings.
- `v0.67.0` publishes binary/source tarballs, sha256, CycloneDX SBOMs,
  root-owned archive metadata, and updated docs/state. Round-3
  adds deterministic sorted/mtime-fixed binary tarballs, normalized
  deterministic SBOM refs/timestamps/serials, compact generated
  `THIRD-PARTY-NOTICES.md` asset, GitHub build provenance attestations,
  blocking advisory-review date gate, hardened pre-commit/PII scanners, Nix
  source exclusions, pinned `opencode-rules@2.0.0`, narrowed permissions, and
  `.dockerignore`/`.gitignore` updates.
- `docs/TASKS.md` records the performance review backlog and historical PII
  rewrite decision; `docs/coverage/` records upstream coverage/deferrals.
- Ashell pin synced to tag `0.12.1` (commit
  `b5302b1fa813e83036728fdfa782498041a8d545`): `UPSTREAM.toml`, NOTICE,
  README/docs/state, `ashell-validate`, `AshellValues`, GUI/CLI, fixtures, and
  negative tests record the tag schema. FeralOS shipped `ashell-config`
  `config.toml` was fixed to tag syntax (`appearance.bar.surface = "solid"`,
  `radius = "lg"`), its APKBUILD sha512/pkgrel 8 refreshed, and the config is a
  regression fixture; no other invalid fields were found.
- Uncommitted theming phase 2: `desktop-settings-core::theming` (phase 1) is
  exposed through `dsctl theming status|show|apply` and the GUI Theming
  section, with global Ashell-derived iced theme (`Theme::Dark` fallback),
  confirmation-gated async apply, en-US/it-IT keys, tests, and docs updates.
  COSMIC writes direct RON under `~/.config/cosmic` without git crates;
  Wezterm writes a marked safe config only when no user config exists;
  Thunderbird, Konsole, OBS, GTK prefer-dark, and Flatpak Electron/Logseq are
  covered; existing LibreOffice registry is preserved with deferred safe
  merge. Ursine ISC attribution is in NOTICE/UPSTREAM.
- Uncommitted awww dual behavior: legacy awww/Niri detection, GUI section,
  tests, and `dsctl awww` stay intact but default-off behind
  `DESKTOP_SETTINGS_LEGACY_AWWW=1` (clear refusal when disabled). Default
  `FeralOS awww` section/component detects `awww` on `PATH` with no Niri or
  legacy-marker requirement; GUI image input/picker, confirm, pending/error,
  worker-only `awww img -- <canonical>`, never edits Niri config, best-effort
  empty `~/.config/wayle/.wallpaper-seeded` marker; CLI parity
  `dsctl awww-session --image PATH [--json]`. Fake-awww core/GUI/CLI tests,
  i18n keys, coverage docs, TODO/TASKS/CHANGELOG updated; full Rust tests and
  static checks passed.

- Uncommitted mandatory Veila/Stasis validator work: added standalone
  `src/veila-validate` (Veila `0.6.0`, theme/include layering, colors, enums,
  idle bounds, `--base-dir` draft support) and `src/stasis-validate` (FeralOS
  Stasis `1.6.3` schema plus reference `1.7.0` lid/game keys, strict RUNE
  parser without `rune-cfg` dependency, GPL-3.0-only crate/binary). Detection
  records both validators; Veila/Stasis visibility requires component plus
  validator; core/CLI/GUI validation runs bounded subprocesses with private
  temp files and config-relative base dir; release tarballs, smoke scripts,
  `verify.sh`, Nix flake, and FeralOS `desktop-settings` APKBUILD install the
  new binaries. UPSTREAM/NOTICE/deny, coverage docs, README/AGENTS/PROJECT,
  TODO/TASKS, CHANGELOG Unreleased, and `docs/validators.md` are updated.
  Full hardened static gate (`static-check all` plus `docs-check`) passed in
  the container, including fmt, all workspace tests, clippy -D warnings,
  rustdoc -D warnings, typos, PII/gitleaks, editorconfig, shellcheck/shfmt,
  taplo, actionlint/zizmor, cargo deny/machete, duplicate source/dependency
  gates, and CycloneDX SBOM. Release build and package smoke remain deferred
  until the orchestrator commits the new source crates (source archive uses
  `git HEAD`); `release-package-smoke.sh` now asserts the new binaries and
  valid/invalid fixtures.

- Uncommitted round-4 review/security hardening: Stasis validator explicit
  depth limits, linear duplicate-key sets, no `$env` diagnostic echo, and
  non-blocking main-path opens; Veila include count/cumulative caps, canonical
  path dedupe/confinement (absolute external includes rejected), symlink/
  traversal rejection, no-follow non-blocking layer opens, no included value
  echo; root HOME canonicalization and hardened `0700`/`0600` no-follow
  wallpaper marker with surfaced errors; CLI fail-closed `show`/`theming`
  availability gates; theming snapshot boundary validation/normalization plus
  Lua/INI/RON escaping and Wezterm env/comment/Konsole tests; awww-session
  picker reset/error key; Nix gitignore/secret source filters and generated
  `THIRD-PARTY-NOTICES.md` install; notices include license/copyright metadata
  with full license-text gap documented honestly. Hardened fmt/check/tests/
  clippy/typos/PII/duplicates/docs/editorconfig/shellcheck/shfmt/taplo checks
  passed; Nix eval could not run in this environment (host nix runtime
  broken, CI image has no nix), and release build/package smoke remain deferred.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code; its pin
  is tag `0.12.1` (upstream manifest version `0.12.1`).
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

- Continue FeralOS APKBUILD updates in `references/feralos-aports`:
  `src/stasis` and `src/desktop-settings` (local commits only; ashell-config
  tag `0.12.1` fix is done, no push).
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
