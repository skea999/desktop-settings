# Handoff

**Active state:** `state/session-state.json`
**Release:** `v0.58.0`
**Changelog:** `CHANGELOG.md`

## Current position

Unreleased Niri recent-windows binds, layout override, and
compliance/CI/release changes are staged for review:

- Niri 25.11 `recent-windows { binds { ... } }` is modelled with
  `Option<Vec<NiriRecentWindowBind>>` (absent vs explicit empty block),
  lossless per-bind apply preserving comments/properties, key/scope/filter/
  action validation, CLI `item niri recent-windows-binds` CRUD, GUI list
  editor with English/Italian catalogs, and model/CLI/GUI/real-validator tests.
  Unsupported standard bind properties and unknown forms stay unmanaged or are
  rejected clearly.
- Niri 25.11 per-output and per-workspace `layout {}` overrides are modelled by
  shared `NiriLayoutPart` read/apply/validation, exposed through per-item JSON
  and nested `outputs.<name>.layout.*` / `workspaces.<name>.layout.*` scalar
  paths, surfaced in GUI controls with English/Italian catalogs, and covered by
  model, CLI, GUI, i18n, and real `niri validate -c` tests. Workspace overrides
  reject `insert-hint` and `empty-workspace-above-first`; untouched overrides,
  unknown nodes, and comments stay preserved.
- Release binary tarballs include `NOTICE` and `UPSTREAM.toml`; release
  workflows publish a `git archive` source tarball with sha256 and CycloneDX
  SBOMs, and the release body links the source archive. Nix installs README,
  LICENSE, NOTICE, and UPSTREAM.toml under `share/doc/desktop-settings/`.
- Release workflow validates tag/version, CHANGELOG entry, clean tag, and
  scopes contents write to the publish job; `upstream.yml` scopes issues write
  to its check job. Release packaging runs in the hardened container and
  asserts staged files, tarball entries, and binary `--version` output.
- Makefile and CI/release/upstream containers use read-only source mounts,
  read-only rootfs with tmpfs `/tmp` where feasible, dropped capabilities, and
  no-new-privileges; `make fmt` formats through an artifacts copy.
- Duplicate-crate gate pins exact `crate version` rows and fails on drift,
  unknown crates, or stale rows, with a self-test. Deny config prunes unused
  licenses, denies unused allowances, covers both musl release targets, and
  records advisory review dates.
- PII scanner supports `--staged`, uses NUL-safe git file loops and staged blob
  scans, keeps temp files under `artifacts/`, and documents its email/phone
  only scope. Pre-commit loops are NUL-safe; `.gitignore` covers more key
  files; `.info-scan-allow` records benign documentation examples.
- Derived `ashell-validate` parser and ported upstream tests carry SPDX and
  upstream attribution; NOTICE describes derived parser code and tests.
- Docs reflect v0.58.0, accurate upstream pin/manual-review checks, Veila
  complete declared-group coverage, and the remaining root container user.

Earlier releases up to `v0.53.0` and the v0.58.0 fixes are recorded in
`CHANGELOG.md`; all backlogged integrations are implemented and released.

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

- Non-root user for `ci/Containerfile` (documented open gap; run-time
  hardening is in place).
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
