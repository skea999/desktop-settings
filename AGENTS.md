# Project Context

`desktop-settings` is a native Rust + iced application that edits the
configuration of ashell, Niri, greetd, ReGreet, Veila, Stasis, Raffi,
log-notify, and the FeralOS awww session. No daemon, no IPC, no background service.

## Stack

- Rust 2024, MSRV 1.89.
- Cargo workspace, ten crates, seven binaries:
  `desktop-settings-gui` (bin `desktop-settings`), `desktop-settings-cli`
  (bin `dsctl`), `ashell-validate`, `greetd-validate`, `veila-validate`, `stasis-validate`, and
  `raffi-validate` (each shipping its own validator binary); libraries:
  `desktop-settings-core`, `desktop-settings-model`, and
  `desktop-settings-i18n`. GUI and CLI are thin
  adapters over `core`; `core` is framework-agnostic.
- External git dependencies `iced-headerbar` (`v0.4.3`) and
  `iced-gtk-theme` (`v0.1.2`) from repository
  `https://github.com/skea999/iced-headerbar` (GPL-3.0-or-later) provide the
  pure GTK4 appearance reader/layout parser, shared tinted palette and generic
  widget styles (`iced-gtk-theme`), and the COSMIC-style reusable header bar
  widget (`iced-headerbar`). `iced-headerbar` depends on `iced-gtk-theme` and
  re-exports the reader; `iced-gtk-theme` builds without iced when its `theme`
  feature is disabled.
- iced 0.14, multi-window, wgpu renderer with tiny-skia fallback.
- Alpine 3.24 container build.
- Nix flake and GitHub release tarball.
- GPL-3.0-or-later; the separate `stasis-validate` and `greetd-validate` crate/binaries are
  GPL-3.0-only (Stasis derivative, compatible aggregate); `raffi-validate`
  embeds Raffi's Apache-2.0 JSON schema.

## Architecture

- Elm architecture in the GUI: `App`, `Message`, `update`, `view`,
  `subscription`.
- Main window plus child windows for confirmations and long lists.
- App appearance and decoration source is GTK4 only:
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` `[Settings]`
  (`gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, `gtk-font-name`) and
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/gtk.css` `@define-color` palette
  variables (`headerbar_*`, `window_*`, `theme_*`, `accent_bg_color`,
  `theme_selected_bg_color`, `success_color`, `warning_color`,
  `destructive_bg_color`, `error_bg_color`), resolving bounded local
  same-directory CSS `@import` files. The app theme is a custom palette from
  `gtk.css` when complete; when `color-scheme` is absent, a dark background
  color selects the dark fallback; otherwise Light when GTK4 appearance is
  present and not dark, and Dark when dark or missing. The GUI always draws the COSMIC-style
  client-side iced header bar from `iced-headerbar` (a 47 px transparent
  surface with only its top corners rounded, a centered bold title, and 32 px
  pill window controls) over a rounded window background painted by
  `iced-gtk-theme` (`window_background_style`), with `transparent=true` and
  `decorations=false`. COSMIC remains a theming writer destination; the app
  does not read COSMIC/KDE config for its own appearance, KDE/GTK3 are no
  longer read back, and `baseline_show_minimize` is GTK4-only. The external
  `iced-gtk-theme` / `iced-headerbar` crates use pure text readers with no
  GTK/C bindings or unsafe code: GTK4 is the single source; both crates are
  reusable and `iced-gtk-theme` is independent of the header bar.
- Ashell: full pinned tag `0.12.1` config UI driven by the hand-written
  `AshellValues` model. Validation runs the standalone `ashell-validate`
  binary as a subprocess.
- Niri: managed subset driven by the hand-written `NiriValues` model (coverage
  and deferred items in `docs/coverage/niri.md`). Validation runs the installed
  `niri validate -c`.
- Veila: hand-written `VeilaValues` model; validation runs `veila-validate`
  (schema `0.6.0`, theme/include layers, colors, enums, idle bounds).
- greetd: hand-written `GreetdValues` model; validation runs
  `greetd-validate` (extracted upstream `0.10.3` config parser, strict VT/text
  checks).
- Stasis: hand-written `StasisValues` model; validation runs
  `stasis-validate` (FeralOS schema `1.6.3`, forward-compatible lid/game keys).
- Raffi: hand-written `RaffiValues` model; validation runs `raffi-validate`
  (upstream `0.27.0` JSON schema, unknown keys as warnings).
- Lossless writes, explicit Apply per component, timestamped backup, atomic
  replace.
- Component availability requires its binaries and feature flag in
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` (`features:`
  booleans; default true except `legacy_awww: false`; invalid/unreadable config
  fails closed with all gated features disabled). Ashell needs `ashell` plus `ashell-validate`;
  greetd needs `greetd` plus `greetd-validate`; Veila needs `veila` plus
  `veila-validate`; Stasis needs `stasis` plus `stasis-validate`; Raffi needs
  `raffi` plus `raffi-validate`; Niri needs `niri`.
- log-notify: user config only at
  `${XDG_CONFIG_HOME:-$HOME/.config}/log-notify/log-notify.toml`; `/etc/log-notify/log-notify.toml`
  is never written and is copied into the user path via the GUI button or
  `dsctl copy-system-config log-notify`. Validation runs `log-notify --config
  PATH --validate` (log-notify v0.3.0) plus the local model checks.
- `desktop-settings` and `dsctl` never contain ashell, greetd, Veila, Stasis,
  or Raffi upstream code.
- Dependency direction: `gui -> core -> model`; `cli -> core -> model`;
  `gui, cli -> i18n`; `gui -> iced-headerbar` (`widget` feature for
  `HeaderBar` + `iced_theme`) and `gui -> iced-gtk-theme` (`theme` feature for
  palette/styles); `core, cli -> iced-headerbar` (default features off: pure
  GTK4 reader re-exported from `iced-gtk-theme`, no iced);
  `iced-headerbar -> iced-gtk-theme`; `iced-gtk-theme` depends on no consumer
  crate. `ashell-validate`, `greetd-validate`, `veila-validate`,
  `stasis-validate`, and `raffi-validate` stand alone. Both external crates
  are pinned to tag `v0.4.3` in the root manifest and `deny.toml`; iced is
  optional in both (`widget` / `theme` features). No cycles.
- Crate roots live under `src/<crate>/` and hold `Cargo.toml` plus compiled
  source files directly, with no nested `src/`. All tests and fixtures live in
  the workspace `tests/` tree, wired per crate with explicit `[[test]]`
  entries. No `#[cfg(test)]` modules inside crate roots.

## Upstream policy

- Record repository, tag, commit, source path, and sha256 in `UPSTREAM.toml`.
- Ashell-derived code lives only in `src/ashell-validate`. Keep its parser
  module close to upstream `config.rs` so the PR stays a minimal diff.
- greetd-derived code lives only in `src/greetd-validate` and Stasis-derived
  code only in `src/stasis-validate` (both GPL-3.0-only crates/binaries); Veila-derived code lives only in `src/veila-validate`; Raffi's embedded schema
  and validator live only in `src/raffi-validate` (Apache-2.0 schema).
  Record pins and source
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

- GUI/CLI/man parity: every GUI feature, option, workflow, gate, error, or
  behavior change updates the matching `dsctl` command/option/item in the same
  change. Every CLI command, subcommand, option, argument value, item
  kind/alias, environment variable, gate, error, and exit behavior updates
  `man/dsctl.1` in the same change. `docs/cli/` remains the detailed Markdown
  reference and must also stay accurate. Never leave a GUI-only action, a CLI
  option missing from the man page, or stale man/CLI documentation. See ADR
  0007.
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
- `docs/system-settings.md` — user feature configuration and fail-closed
  gating.
- `docs/cli/` — complete `dsctl` command reference, item kinds, and workflows
  starting at `docs/cli/README.md`; `man/dsctl.1` is the tracked CLI man page
  (see ADR 0007).
- `docs/coverage/` — per-integration coverage and deferred items start at
  `docs/coverage/README.md`.
- `CONTEXT.md` — domain vocabulary.
- `ROADMAP.md` — milestones.
- `docs/global-setup.md` — host and global environment setup.
- `docs/update.md` — update procedure for harness components.
- `docs/repo-setup.md` — template and repository setup.

## Deferred

- Revisit the `lru`, `ttf-parser`, `paste`, and `rustybuzz` advisory ignores
  when iced, resvg, or wgpu bump their pinned dependencies. Reviewed:
  2026-12-29; review by 2027-06-15. Rationale: lru panic-safety is mitigated
  by release `panic = "abort"`; ttf-parser and rustybuzz via resvg/usvg are
  unmaintained with no patch; paste via metal is Apple/target-only. Advisory
  checks stay report-only per user policy; `scripts/advisory-review-check.sh`
  is blocking and fails once review-by has passed.
- Delegate `ashell-validate` once upstream ships `ashell config validate`.
