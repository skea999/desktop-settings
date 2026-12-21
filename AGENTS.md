# Project Context

`desktop-settings` is a native Rust + iced application that edits the
configuration of ashell, Niri, greetd, ReGreet, Veila, Stasis, Raffi, and the
FeralOS awww session. No daemon, no IPC, no background service.

## Stack

- Rust 2024, MSRV 1.89.
- Cargo workspace, eight crates, five binaries:
  `desktop-settings-gui` (bin `desktop-settings`), `desktop-settings-cli`
  (bin `dsctl`), `ashell-validate`, `veila-validate`, and `stasis-validate`
  (each shipping its own validator binary); libraries: `desktop-settings-core`,
  `desktop-settings-model`, `desktop-settings-i18n`. GUI and CLI are thin
  adapters over `core`; `core` is framework-agnostic.
- iced 0.14, multi-window, wgpu renderer with tiny-skia fallback.
- Alpine 3.24 container build.
- Nix flake and GitHub release tarball.
- GPL-3.0-or-later; the separate `stasis-validate` crate/binary is
  GPL-3.0-only (Stasis derivative, compatible aggregate).

## Architecture

- Elm architecture in the GUI: `App`, `Message`, `update`, `view`,
  `subscription`.
- Main window plus child windows for confirmations and long lists.
- Ashell: full pinned tag `0.12.1` config UI driven by the hand-written
  `AshellValues` model. Validation runs the standalone `ashell-validate`
  binary as a subprocess.
- Niri: managed subset driven by the hand-written `NiriValues` model (coverage
  and deferred items in `docs/coverage/niri.md`). Validation runs the installed
  `niri validate -c`.
- Veila: hand-written `VeilaValues` model; validation runs `veila-validate`
  (schema `0.6.0`, theme/include layers, colors, enums, idle bounds).
- Stasis: hand-written `StasisValues` model; validation runs
  `stasis-validate` (FeralOS schema `1.6.3`, forward-compatible lid/game keys).
- Lossless writes, explicit Apply per component, timestamped backup, atomic
  replace.
- Component availability requires its binaries and feature flag in
  `/etc/desktop-settings/config.yaml` (`features:` booleans; default true
  except `legacy_awww: false`; invalid/unreadable config fails closed with all
  gated features disabled). Ashell needs `ashell` plus `ashell-validate`;
  Veila needs `veila` plus `veila-validate`; Stasis needs `stasis` plus
  `stasis-validate`; Niri needs `niri`.
- `desktop-settings` and `dsctl` never contain ashell, Veila, or Stasis
  upstream code.
- Dependency direction: `gui -> core -> model`; `cli -> core -> model`;
  `gui, cli -> i18n`; `ashell-validate`, `veila-validate`, and
  `stasis-validate` stand alone. No cycles.
- Crate roots live under `src/<crate>/` and hold `Cargo.toml` plus compiled
  source files directly, with no nested `src/`. All tests and fixtures live in
  the workspace `tests/` tree, wired per crate with explicit `[[test]]`
  entries. No `#[cfg(test)]` modules inside crate roots.

## Upstream policy

- Record repository, tag, commit, source path, and sha256 in `UPSTREAM.toml`.
- Ashell-derived code lives only in `src/ashell-validate`. Keep its parser
  module close to upstream `config.rs` so the PR stays a minimal diff.
- Veila-derived code lives only in `src/veila-validate`; Stasis-derived code
  lives only in `src/stasis-validate` (GPL-3.0-only). Record pins and source
  file hashes in `UPSTREAM.toml`; see `docs/validators.md`.
- `desktop-settings-model` is hand-written typed code, not upstream code. Keep
  it in sync with the validator through fixture tests.
- Do not add the `niri-config` crate. Diff its managed declarations instead.
- Run `scripts/upstream-check.sh` before touching a pin or either model. It
  verifies the pinned ashell source and Niri manifest checksums and reports
  their latest release tags; it does not diff schema fields or fetch Veila and
  Stasis pins. Review managed fields manually and verify Veila/Stasis pins in
  `UPSTREAM.toml` manually when they change.
- Follow-up: propose `ashell config validate <path>` upstream. If accepted,
  `ashell-validate` may delegate to it.

## Commands

```bash
git config core.hooksPath .githooks
make container      # build the Alpine 3.24 CI image
make check          # full blocking gate in the container
make build          # release build in the container
make run            # run the release binary from the host
make fmt            # cargo fmt in the container
make upstream-check # verify ashell/Niri pins and report latest tags
```

The gate runs with the project root read-only and only `artifacts/` writable.
`scripts/verify.sh` is the exact CI sequence.

## Rules

- GUI/CLI/docs parity: GUI, `dsctl`, and the `docs/cli/` reference always move
  together. Every user-visible feature, option, workflow, or behavior change
  updates the GUI surface, the matching CLI command/option/item, and the CLI
  documentation in the same change. Never leave a GUI-only action, a CLI-only
  change, or stale CLI documentation.
- CLI parity: `dsctl` must expose every GUI capability. Add the CLI command in
  the same change as each new GUI feature; never leave a GUI-only action.
- CLI list parity is per item: add/update/delete/move commands, not only a
  whole-document JSON replacement.
- Testing: every feature, option, and bugfix has at least one automated test.
  A change is not complete until its behavior is covered; never skip tests.
- Container-only execution: builds, tests, lint, duplication, secrets/PII scans,
  SAST, vulnerability scans, and dependency checks run in containers or
  containerized CI. The host is never touched.
- All artifacts and temp files go under `artifacts/<tool-or-task>/`; `artifacts/`
  is gitignored except `.gitkeep`. Keep the last three runs per subfolder.
- GitHub CI, release, and upstream workflows keep host-side writable
  artifacts, caches, and uploads in a fresh
  `${RUNNER_TEMP}/desktop-settings-artifacts` directory (reject symlink roots)
  mounted at `/work/artifacts`; never mount or cache from a PR-controlled
  checkout `artifacts/` path.
- Never write host `/tmp` or paths outside the workspace.
- Use the full Ursine blocking gate. A missing tool is a failure, never a skip.
- Update `CHANGELOG.md` for notable changes. Never put change logs in this file.
- Before creating a release tag, commit every pending change first: code, tests,
  `CHANGELOG.md`, `docs/`, `state/session-state.json`, and `handoff/latest.md`.
  Tag only a clean tree and only that final commit. Never tag and then commit
  docs or state afterwards.
- Conventional commits: `type(scope): description`.
- Run the build, gate, and info scan before every commit.
- Session state lives in `state/session-state.json`.

## Docs

- `docs/intent/desktop-settings.md` — confirmed intent.
- `docs/PROJECT.md` — product specification.
- `docs/TASKS.md` — implementation plan.
- `docs/adr/` — architecture decisions.
- `docs/validators.md` — extracted and external validator decisions.
- `docs/system-settings.md` — system feature configuration and fail-closed
  gating.
- `docs/cli/` — complete `dsctl` command reference, item kinds, and workflows
  starting at `docs/cli/README.md`.
- `docs/coverage/` — per-integration coverage and deferred items start at
  `docs/coverage/README.md`.
- `CONTEXT.md` — domain vocabulary.
- `ROADMAP.md` — milestones.
- `docs/global-setup.md` — host and global environment setup.
- `docs/update.md` — update procedure for harness components.
- `docs/repo-setup.md` — template and repository setup.

## Deferred

- Revisit the `lru`, `ttf-parser`, and `paste` advisory ignores when iced or
  wgpu bump their pinned dependencies. Reviewed: 2026-12-16; review by
  2027-06-15. Rationale: lru panic-safety is mitigated by release
  `panic = "abort"`; ttf-parser is unmaintained with no patch; paste via metal
  is Apple/target-only. Advisory checks stay report-only per user policy;
  `scripts/advisory-review-check.sh` is blocking and fails once review-by has
  passed.
- Delegate `ashell-validate` once upstream ships `ashell config validate`.
