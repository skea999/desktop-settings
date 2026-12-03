# Project Context

`desktop-settings` is a native Rust + iced application that edits the
configuration of ashell and Niri. No daemon, no IPC, no background service.

## Stack

- Rust 2024, MSRV 1.89.
- iced 0.14, multi-window, wgpu renderer with tiny-skia fallback.
- Alpine 3.24 container build.
- Nix flake and GitHub release tarball.
- GPL-3.0-or-later.

## Architecture

- Single crate. All application code lives under `src/`.
- Elm architecture: `App`, `Message`, `update`, `view`, `subscription`.
- Main window plus child windows for confirmations and long lists.
- Ashell: full `0.12.1` config UI. Parser is a pristine upstream file plus a
  parser-only patch.
- Niri: Ursine-parity managed subset. Validation uses the installed
  `niri validate -c`. The app does not link `niri-config` or smithay.
- Lossless writes, explicit Apply per component, timestamped backup, atomic
  replace.
- A component section is hidden unless its binary is on `PATH`.

## Upstream policy

- Record repository, tag, commit, source path, and sha256 in `UPSTREAM.toml`.
- Keep `vendor/ashell/config.rs` byte-identical to upstream.
- Keep ashell changes in `patches/ashell/`.
- Never hand-edit generated `src/schema/ashell.rs` without updating the patch.
- Do not add the `niri-config` crate. Diff its managed declarations instead.
- Run `scripts/upstream-check.sh` before touching a parser pin.
- Follow-up: propose `ashell config validate <path>` upstream. If accepted,
  remove the stripped parser and the patch.

## Commands

```bash
git config core.hooksPath .githooks
make container      # build the Alpine 3.24 CI image
make check          # full blocking gate in the container
make build          # release build in the container
make run            # run the release binary from the host
make fmt            # cargo fmt in the container
make upstream-check # report upstream parser drift
```

The gate runs with the project root read-only and only `artifacts/` writable.
`scripts/verify.sh` is the exact CI sequence.

## Rules

- Container-only execution: builds, tests, lint, duplication, secrets/PII scans,
  SAST, vulnerability scans, and dependency checks run in containers or
  containerized CI. The host is never touched.
- All artifacts and temp files go under `artifacts/<tool-or-task>/`; `artifacts/`
  is gitignored except `.gitkeep`. Keep the last three runs per subfolder.
- Never write host `/tmp` or paths outside the workspace.
- Use the full Ursine blocking gate. A missing tool is a failure, never a skip.
- Update `CHANGELOG.md` for notable changes. Never put change logs in this file.
- Conventional commits: `type(scope): description`.
- Run the build, gate, and info scan before every commit.
- Session state lives in `state/session-state.json`.

## Docs

- `docs/intent/desktop-settings.md` — confirmed intent.
- `docs/PROJECT.md` — product specification.
- `docs/TASKS.md` — implementation plan.
- `docs/adr/` — architecture decisions.
- `CONTEXT.md` — domain vocabulary.
- `ROADMAP.md` — milestones.
- `docs/global-setup.md` — host and global environment setup.
- `docs/update.md` — update procedure for harness components.
- `docs/repo-setup.md` — template and repository setup.

## Deferred

- Pin the exact Fluent dependency versions when i18n lands.
- Revisit the `lru`, `ttf-parser`, and `paste` advisory ignores when iced or
  wgpu bump their pinned dependencies.
- Confirm whether `cargo geiger --forbid-only` stays sufficient once the ashell
  parser is vendored.
