# FeralOS desktop-settings delivery plan

Status: v0.67.0 released; post-release review hardening and remaining backlog
tracked below. Every item needs automated tests and a passing hardened
container gate.

## 1. Ashell pin to tag 0.12.1

- [x] Check out tag `0.12.1` in `references/ashell` (read-only upstream clone
  policy is waived for this tag checkout).
- [x] Record tag commit, source path, and sha256 in `UPSTREAM.toml`; remove
  stale post-tag snapshot wording from NOTICE, README, coverage, state, and
  handoff.
- [x] Re-sync `src/ashell-validate` parser/schema and the hand-written
  `AshellValues` model/forms/tests against tag `0.12.1`.
- [x] Update fixtures and negative tests for the tag schema.
- [x] Update `references/feralos-aports/src/ashell-config/config.toml` to valid
  Ashell 0.12.1 syntax and refresh its APKBUILD sha512/pkgrel.
- [x] Add FeralOS shipped configs as regression fixtures.

## 2. FeralOS APKBUILD updates (`references/feralos-aports`)

- [x] Clone `feralos-aports` into `references/feralos-aports` (local commits
  only; do not push unless requested).
- [x] `src/stasis`: install default config in
  `/etc/skel/.config/stasis/stasis.rune`; remove forced
  `-c /etc/stasis/stasis.rune` from `stasis-session` and stop shipping the
  system config as authoritative; update checksums/pkgrel.
- [ ] `src/desktop-settings/APKBUILD`: bump to the new release, update sha512,
  install GUI, `dsctl`, `ashell-validate`, `veila-validate`,
  `stasis-validate`, helper copy, polkit policy, NOTICE/UPSTREAM/docs, and
  required runtime dependencies.
- [ ] Keep existing-install migration behavior documented.

## 3. awww dual behavior

- [x] Keep legacy awww/Niri startup-entry integration in code and tests.
- [x] Disable legacy awww by default: hidden/unavailable as if `awww` is absent,
  gated by `features.legacy_awww: true` in the system YAML configuration
  (`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`).
- [x] Add new FeralOS awww section for `awww-session`:
  - [x] detect `awww` on `PATH` with no Niri requirement and independent of the
    legacy opt-in;
  - [x] picker/input and Set Wallpaper run only `awww img -- <canonical path>`;
  - [x] never edits Niri `spawn-at-startup` entries;
  - [x] create parent (`0700`) and empty `~/.config/wayle/.wallpaper-seeded`
    marker (`0600`, no-follow) after success and surface marker/HOME errors
    consistently in CLI/GUI;
  - [x] GUI and CLI parity (`dsctl awww-session --image PATH [--json]`),
    i18n, confirmation/pending/error paths, tests for both old opt-in and new
    default paths.
- [x] Document detection/visibility rules and update coverage docs.

## 4. Niri include validation fix

- [x] Validate drafts with relative `include` paths resolved against the real
  config directory, not the temporary validation file.
- [x] Cover relative, nested, absolute, and FeralOS base include cases in
  core/CLI/GUI tests; keep original files untouched during validation.

## 5. Theming completeness and COSMIC research

- [x] Source remains Ashell `[appearance]` colors.
- [x] Research how libcosmic apps (`cosmic-edit`, `cosmic-player`,
  `cosmic-files`) read COSMIC theme config and whether it can be written
  directly without adding disallowed git crates.
- [x] Implement COSMIC destination with a direct RON writer under
  `~/.config/cosmic`; no new git dependencies.
- [x] Audit every FeralOS-installed non-COSMIC app/toolkit and close destination
  gaps: Wezterm safe writer, Thunderbird, Konsole, OBS, GTK prefer-dark,
  Flatpak Electron/Logseq; LibreOffice color schemes use a marker-owned XCU
  block in section 7b (native + Flatpak `registrymodifications.xcu`).
- [x] Add parsed-value tests and destination coverage docs. Wayle remains out
  of scope. LibreOffice `registrymodifications.xcu` writes are implemented as
  a marker-owned XCU block that preserves foreign XML and comments.

## 6. Mandatory Veila and Stasis validators

- [x] Add standalone `src/veila-validate` and `src/stasis-validate` crates and
  binaries modeled on `ashell-validate`, with upstream attribution/licenses.
- [x] Align Stasis validator with FeralOS Stasis 1.6.3 (update model/fixtures
  if schema drifted); use upstream Veila validation/schema.
- [x] Make validators mandatory for Veila/Stasis component visibility and
  validation paths (subprocess exit codes, errors, missing-validator fail
  closed) like Ashell.
- [x] Install new binaries in release tarballs, Nix flake, and FeralOS
  `desktop-settings` APKBUILD.
- [x] Add fake validators, CLI/GUI validation tests, invalid-config rejection,
  and coverage docs.

## 7. Validator backlog document

- [x] Add `docs/validators.md` cataloguing future validators (greetd, ReGreet,
  Raffi, others) with source availability, licensing, dependency/effort,
  version drift, and deferral decision. No implementation now.

## 7b. Pre-release review/security hardening (completed)

- [x] Stasis validator nesting/variable depth limits, linear duplicate key
  detection, and no `$env` value echo; deep-input/env-leak/FIFO tests.
- [x] Veila validator include count/cumulative byte caps, canonical path
  dedupe/confinement (absolute external includes rejected), symlink/traversal
  rejection, non-blocking no-follow opens, and no included value echo.
- [x] Stasis validator main-path bounded non-blocking regular-file open with
  FIFO/directory tests.
- [x] Root HOME canonicalization (`/`, `/./`, `..` components rejected) and
  hardened wallpaper marker creation (0700 dirs, 0600 no-follow marker,
  `fstat` regular, surfaced errors) in theming/wallpaper/CLI/GUI.
- [x] CLI fail-closed parity for `dsctl show` (Ashell/Niri/Veila/Stasis) and
  `dsctl theming status|show|apply` (Ashell component + validator).
- [x] Public theming apply boundary snapshot validation/normalization plus
  Lua/INI-env/RON escaping and malicious-snapshot tests; Wezterm env/comment/
  Konsole deterministic coverage.
- [x] Nix flake source filters mirror gitignore/secret/temp patterns, install
  generated `THIRD-PARTY-NOTICES.md`, accurate license metadata, and admin
  helper path note; notices now include license/copyright metadata with full
  license-text gap documented honestly.
- [x] `dsctl awww-session`/GUI picker resets entries/dir/error, uses
  `awww-session-error`, and surfaces marker failures.
- [x] Final release gate/tag finalization for v0.67.0 (reference
  `references/feralos-aports/APKBUILD` intentionally untouched here; local
  FeralOS APKBUILD refresh remains in backlog).

## 7c. User feature configuration and Settings page (completed)

- [x] Add `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` core module with `features:`
  booleans (all true except `legacy_awww: false`), safe missing defaults,
  regular/no-symlink/mode checks, clear errors, comment/unknown-key-preserving
  edits, and direct atomic backup replace in the user config home.
- [x] Replace `DESKTOP_SETTINGS_LEGACY_AWWW` env opt-in and remove env
  references; add `--settings-config PATH` overrides; gate GUI sections and CLI
  commands (`show`, `validate`, `set`, `item`, `apply`, `reset`, `theming`,
  `apps`, `awww`, `awww-session`) by feature flags while keeping raw detection
  paths and disabled availability output.
- [x] Keep feature config writes user-direct with no privileged settings
  component or pkexec/polkit target; the helper remains greeter-only.
- [x] Add always-visible GUI Settings page with feature labels/descriptions,
  path/load error, Reload, Save confirmation/worker pending/error/notice,
  post-save refresh without restart, and safe fallback when active section is
  disabled; en-US/it-IT parity.
- [x] Add CLI parity `dsctl settings show [--json]` and `dsctl settings set
  <feature> <true|false>` plus validation and gating tests.
- [x] Add commented default asset `assets/desktop-settings-config.yaml`,
  `docs/system-settings.md`, and update README/PROJECT/TASKS/coverage docs.
- [x] Keep `assets/desktop-settings-config.yaml` as a reference sample; remove
  `/etc/desktop-settings/config.yaml` from release/Nix packaging (FeralOS local
  APKBUILD refresh remains in backlog).

## 8. Verification, release, and FeralOS package finalization

- [x] Run full hardened container gate, release build, docs-check, PII/secret,
  duplicate, advisory-expiry, package smoke, and workflow linters for v0.67.0.
- [x] Review diff for security/lossless/CLI-GUI parity/performance regressions
  for v0.67.0 (post-release review hardening continues in docs/TASKS.md).
- [x] Bump version, update CHANGELOG/MILESTONES/state/handoff, tag/push, verify
  CI/Release/Nix workflows for v0.67.0.
- [ ] Fetch release tarball sha512 and refresh the local
  `references/feralos-aports/src/desktop-settings/APKBUILD`; validate APKBUILD
  files/checksums in container where tooling permits.
- [ ] Report completed scope, residual deferred items, and any upstream-only
  blockers for the local FeralOS APKBUILD pass.

## Post-plan FeralOS follow-up

- [x] Replace `DESKTOP_SETTINGS_LEGACY_AWWW` with user-owned
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` feature flags,
  reference sample, Settings page, and CLI parity (direct user writes).
- [x] Implement LibreOffice theming destination (native + Flatpak XCU).
- [x] Bundle full third-party license/copyright texts with deterministic
  deduplication and SPDX fallbacks in release/Nix/smoke.
- [x] Release v0.67.0 and verify workflows.
- [ ] Refresh the local FeralOS APKBUILD sha512 and validate its checksums.

## Remaining backlog

- Niri partial coverage: deferred unmanaged/preserved-only items in
  `docs/coverage/niri.md` (split `scroll-factor` property forms, unknown rule
  match predicates, and related preserved nodes).
- Raffi launchers list editor (`launchers.yaml` entries, arguments, conditions)
  with GUI and per-item CLI parity; see `docs/coverage/raffi.md`.
- FeralOS `desktop-settings` APKBUILD refresh in local
  `references/feralos-aports` checkout (sha512/pkgrel, package contents, and
  existing-install migration notes).
- Upstream follow-up: propose `ashell config validate <path>` and delegate
  `ashell-validate` once accepted; see `docs/upstream-proposal.md`.
- Advisory review by 2027-06-15: revisit ignored `lru`, `ttf-parser`, and
  `paste` advisories when iced/wgpu bump dependencies;
  `scripts/advisory-review-check.sh` fails after review-by.
