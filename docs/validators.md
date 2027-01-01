# Validators

`desktop-settings` validates proposed files before every write. Five validators
are extracted as standalone binaries (`ashell-validate`, `greetd-validate`,
`veila-validate`, `stasis-validate`, `raffi-validate`), one is the upstream
binary (`niri validate -c`), and the remaining component keeps local model
validation unless an upstream validator is provided.

## Extracted and external validators

| Component | Upstream source / version | License | Dependencies | Effort | Decision |
|---|---|---|---|---|---|
| ashell | `src/config.rs`, tag `0.12.1` (`b5302b1f`) | GPL-3.0-or-later | `serde`, `toml`, `serde_ignored`, `regex`, `hex_color`, `serde_json` | Complete | Extracted as `ashell-validate`; PR candidate for `ashell config validate` |
| greetd | `greetd/src/config/mod.rs`, `greetd/src/error.rs`, `inish/src/lib.rs`, `config.toml`, `man/greetd-5.scd`, tag `0.10.3` (`08efe60f`) | GPL-3.0-only (validator crate and binary) | `enquote`, `libc`, `serde`, `serde_json`, `thiserror` | Complete | Extracted as `greetd-validate`; upstream `parse_config` + `inish` parser with thin adapter for VT 1..=63 range, text safety, unknown-key warnings, bounded non-blocking file reads; no daemon/PAM/getopts dependencies |
| Veila | `crates/common/src/config/validation/{mod.rs,schema.rs,schema/visuals.rs}`, `config/{mod.rs,color.rs,idle.rs,include.rs,background.rs,lock.rs,fingerprint.rs,battery.rs,now_playing.rs,weather.rs}`, reference `0.6.0` (`bce390b5`) | GPL-3.0-or-later | `libc`, `toml`, `serde`, `serde_json` | Complete | Extracted as `veila-validate`; schema, confined theme/include layering, colors, enums, idle range, bounded non-blocking file opens |
| Stasis | `src/config/mod.rs` and `src/core/config.rs`, FeralOS pin `1.6.3` (`v1.6.3`, `aa1dde4d`), plus `1.7.0` (`859cad74`) lid/game keys | GPL-3.0-only (validator crate and binary) | `libc`, `regex`, `serde`, `serde_json` | Complete | Extracted as `stasis-validate`; strict RUNE subset, nesting/variable depth limits, bounded non-blocking opens; no `rune-cfg` dependency |
| Raffi | `examples/raffi-schema.json`, tag `v0.27.0` (`4664c521`) | Apache-2.0 schema; GPL-3.0-or-later validator crate | `libc`, `regex`, `serde`, `serde_json`, `yaml-rust2` | Complete | Extracted as `raffi-validate`; embedded upstream JSON schema, local schema interpreter, v0 flat migration in memory, unknown keys as warnings, clipboard regex/timeout checks; no `jsonschema` crate dependency |
| Niri | `niri-config/src`, target `25.11-r2` | GPL-3.0-or-later | Upstream `niri` binary | Complete | External `niri validate -c`; avoids smithay/libinput/udev and `niri-config` drift |
| log-notify | owner project `log-notify`, tag `v0.3.0` | ISC | Upstream `log-notify` binary | Complete | Added upstream `--validate`; desktop-settings invokes `log-notify --config PATH --validate` plus model checks |

### Version pins and compatibility notes

- **Pin verification:** `scripts/upstream-check.sh` verifies the ashell source
  and Niri manifest checksums from `UPSTREAM.toml` and reports their latest
  release tags. It does not fetch or hash-check Veila or Stasis pins; verify
  those recorded hashes manually when reviewing or updating their sources.
- **Veila** follows the reference checkout at `0.6.0` (`bce390b5`). The
  FeralOS `veila` APKBUILD in the reference checkout still pins `0.4.4`; the
  validator tracks the upstream source tree used for schema review. Unknown
  keys are reported as warnings (matching ashell's lossless policy); malformed
  TOML, types, colors, enums, idle ranges, theme names, missing themes, and
  invalid includes are hard errors. Include/theme targets are canonicalized and
  confined under the config root (or the trusted asset theme directory);
  relative and absolute in-root includes stay valid, while absolute external
  includes, traversal, and symlink escapes outside the root are rejected.
  Include count is capped at 64, cumulative layer bytes at 4 MiB (each file is
  still capped at 1 MiB), canonical paths are deduplicated, and main/layer
  files open non-blocking (`O_NONBLOCK|O_CLOEXEC`, layer reads add
  `O_NOFOLLOW`) before `fstat` regular/size checks. Included values are not
  echoed in diagnostics.
- **greetd** follows tag `0.10.3`
  (`08efe60feceea8c81f9571c666880ff1e1c2e3ff`). The standalone validator
  extracts `parse_config` from `greetd/src/config/mod.rs` and the `inish`
  parser from `inish/src/lib.rs` into `src/greetd-validate/{config,inish}.rs`;
  only daemon CLI/environment/filesystem glue is omitted, so future greetd
  updates can be ported directly. A thin adapter preserves the project
  contract: `[terminal]` with `vt` (`"next"`, `"current"`, `"none"`, or
  integer `1..=63`) and boolean `switch`, `[default_session]` with non-empty
  `command` (optional non-empty `user` and `service`), optional `[general]`
  (`source_profile` boolean, non-empty `runfile`/`service`), optional
  `[initial_session]` (required non-empty `command` and `user`),
  control/format/line-separator rejection, unknown-key warnings, dotted error
  paths, and bounded non-blocking file reads. Quoted strings use upstream
  `enquote` 1.1 (`Unlicense`). The crate/binary stay GPL-3.0-only as a
  separate derivative aggregate; no daemon, PAM, or getopts code is linked.
- **Raffi** follows upstream tag `v0.27.0`
  (`4664c521fe1b165c6a23f52916f76e2231970972`). The embedded
  `examples/raffi-schema.json` is unchanged (sha256
  `67c337883653785aa896d7416b0afb44d4ca19609309e786316893993f2b42ab`,
  Apache-2.0; `LICENSE-APACHE` included in `src/raffi-validate/`). The
  standalone validator validates the YAML value against the schema with a
  local interpreter for the schema keywords used (`$ref`, `type`, `properties`,
  `additionalProperties`, `required`, `anyOf`, `oneOf`, `enum`, `const`,
  `items`, bounds, and formats) instead of adding the `jsonschema` crate.
  Unknown keys are warnings per the lossless policy; versionless flat configs
  are migrated in memory like upstream `--check-config` without rewriting the
  file; clipboard pattern regexes and `temporary_timeout` follow upstream
  `clipboard_problems`.
- **Stasis** follows the FeralOS package pin `1.6.3` (`v1.6.3`, `aa1dde4d`).
  The reference checkout HEAD is `1.6.3`'s immediate successor `1.7.0`
  (`859cad74`); its only schema additions are the lid-pause and game-detection
  keys and the `use_loginctl`/legacy alias warnings. The validator accepts that
  forward-compatible superset so the reference `lid-grace-period.rune` example
  validates too, while rejecting any unknown key. Stasis 1.6.3 depends on
  `rune-cfg` `0.5.0`; reference 1.7.0 uses `0.8.0`. Rather than add the
  `rune-cfg` crate graph (`tower-lsp`, `sysinfo`, extra Tokio stack), the
  validator implements the required RUNE parser subset locally and compiles
  regex atoms with the workspace `regex` crate. Parsing, block nesting, value
  nesting, and variable resolution enforce an explicit depth limit (64) so
  hostile inputs return validation errors instead of overflowing the stack.
  Duplicate key/block detection uses ordered sets instead of quadratic scans,
  and resolved `$env` values are never echoed in diagnostics. The CLI opens
  the main path with `O_NONBLOCK|O_CLOEXEC` and checks regular file/size via
  `fstat` before reading.
- **License compatibility:** Veila and `rune-cfg` are GPL-3.0-or-later and
  fit the workspace directly. Stasis is GPL-3.0-only; the adapted
  Bins ship as separate validators: ashell, greetd, Veila, and Stasis retain
  upstream attribution (`stasis-validate` and `greetd-validate` stay
  GPL-3.0-only; `raffi-validate` embeds Raffi's Apache-2.0 schema). `deny.toml` allows `GPL-3.0-only` for this reason.
- **Stasis third-party notice:** Stasis's optional game detection links
  `lib_game_detector` (AGPL-3.0-only). The validator extracts only the config
  parser/schema and does not copy or link `lib_game_detector` or any AGPL-only
  code.

## Updating a validator from upstream

Validators are pinned extractions, not floating dependencies. Update one
component at a time and never change a pin silently.

### Update workflow

1. **Select and fetch the exact upstream revision.** Read the component entry
   in `UPSTREAM.toml` (`repository`, `tag`, `commit`, `source_files`). Fetch
   that tag or commit into `artifacts/upstream-update/<component>/`, never
   into tracked paths. Record annotated tag objects as `tag_object` and the
   peeled commit as `commit`. `scripts/upstream-check.sh` verifies only the
   recorded ashell and Niri remote hashes and reports their latest release
   tags; for greetd, Veila, Stasis, and Raffi verify every `source_files`
   hash with `sha256sum` manually. `scripts/upstream-update.sh ashell|niri
   <tag>` only prints the required manual steps and exits `2`; it does not
   edit pins.
2. **Review upstream changes before porting.** Diff old and new upstream
   files, including the config parser or schema, defaults, semantic rules,
   example configs, and man pages. Check the upstream license and decide
   whether each change belongs in the extracted upstream code, the thin
   validator adapter, or the hand-written `desktop-settings-model`
   reader/applier.
3. **Port code and tests close to upstream.** Update adapted files under
   `src/<validator>/`; keep upstream names, structure, comments, and
   attribution/SPDX headers. Remove UI, watcher, daemon, PAM, environment, or
   filesystem glue instead of copying unrelated code. Port upstream unit
   tests to `tests/<validator>/upstream.rs` where that file exists (ashell and
   greetd), or adapt the parser/fixture tests (Veila, Stasis, Raffi). Wire any
   new test target in the crate `Cargo.toml` with `[[test]]`.
4. **Preserve the project validation contract.** Keep the standalone binary
   contract in [Validator CLI contract](#validator-cli-contract): JSON
   reports, 200-issue caps with the truncation marker, exit codes, 1 MiB size
   cap, UTF-8 handling, and bounded non-blocking regular-file opens. Preserve
   component policy such as unknown-key warnings, greetd VT `1..=63` and
   text-safety checks, Veila confined includes/themes, and Stasis nesting
   limits. Update rules only when upstream semantics require it and cover the
   change with tests. Add or update valid and invalid fixtures, including
   malformed input, bounds, unknown keys, control characters, non-UTF-8/FIFO
   inputs, and report-cap cases.
5. **Sync typed model, GUI, CLI, and docs.** If upstream adds, removes, or
   changes a config field or range, update `src/desktop-settings-model/`
   lossless readers/appliers and the GUI/CLI field coverage in the same
   change. Any new user-visible behavior also updates `dsctl`,
   `man/dsctl.1`, and `docs/cli/` (ADR 0007).
6. **Update pins, metadata, and attribution.** In `UPSTREAM.toml` update
   `version`, `tag`, `tag_object` when present, `commit`, source paths,
   `source_files` sha256 values, and `policy`. Update `NOTICE`, crate
   license/SPDX headers if the upstream license changes,
   `docs/validators.md`, `docs/coverage/<component>.md`, `docs/PROJECT.md`,
   and `CHANGELOG.md`. Dependency changes also update root `Cargo.toml`,
   `src/<validator>/Cargo.toml`, `Cargo.lock`, `deny.toml`, and Nix/package
   dependency lists.
7. **Verify in the container.** Run targeted crate tests, clippy, and
   formatting inside the Alpine CI container, then `make check` for the full
   blocking gate: static checks, docs, workspace tests, release build,
   package smoke, and PII scan. `make upstream-check` verifies the ashell and
   Niri pins. Commit only a clean tree with the gate result for that tree.

### Component extraction map

| Validator | Upstream files to extract or adapt | Local target | Extraction notes |
|---|---|---|---|
| ashell | `src/config.rs` | `src/ashell-validate/config.rs`; local `shim.rs` and `report.rs`; ported `tests/ashell-validate/upstream.rs` | Keep the parser close to upstream for the upstream `ashell config validate` PR candidate. `scripts/upstream-check.sh` verifies the source hash. |
| greetd | `greetd/src/config/mod.rs`, `greetd/src/error.rs`, `inish/src/lib.rs`; use `config.toml` and `man/greetd-5.scd` as references | `src/greetd-validate/{config,error,inish}.rs`; `validator.rs` adapter; `files.rs` bounded reads; ported `tests/greetd-validate/upstream.rs` | Keep upstream `enquote` 1.1 for quoted values. Keep only parser error variants in `error.rs`. Do not copy daemon, PAM, `getopts`, or environment/filesystem setup code. The adapter owns required `[terminal]`/`[default_session]`, VT `1..=63`, session fields, control/format rejection, dotted paths, and unknown-key warnings. |
| Veila | `crates/common/src/config/validation/{mod.rs,schema.rs,schema/visuals.rs}` and `crates/common/src/config/{mod.rs,color.rs,idle.rs,include.rs,background.rs,lock.rs,fingerprint.rs,battery.rs,now_playing.rs,weather.rs}` | `src/veila-validate/{schema,validate,color,io,report}.rs`; `tests/veila-validate/parser.rs` and fixtures | Preserve confined include/theme resolution, color/enum/idle rules, unknown-key warnings, bounded layer reads, and private cap handling. Verify all recorded source hashes manually. |
| Stasis | `src/config/mod.rs`, `src/core/config.rs`, `examples/stasis.rune`, reference `examples/lid-grace-period.rune` | `src/stasis-validate/{rune,io,report}.rs`; `tests/stasis-validate/parser.rs` and fixtures | Track FeralOS pin `1.6.3` plus the forward-compatible `1.7.0` lid/game keys; update `rune_cfg_version_*` pins in `UPSTREAM.toml` when they change. Keep the local RUNE subset and depth/value budgets; do not add `rune-cfg` or `lib_game_detector`. |
| Raffi | `examples/raffi-schema.json` and `LICENSE` | Embedded `src/raffi-validate/raffi-schema.json` (unchanged) and `LICENSE-APACHE`; local `validate.rs`; `tests/raffi-validate/parser.rs` and fixtures | Copy the schema byte-for-byte and verify its sha256; no upstream Rust source is extracted. Update the local schema interpreter only for new keywords/formats, and keep v0 flat migration in memory, clipboard regex/timeout checks, and unknown-key warnings aligned with upstream `--check-config`. |
| Niri | `niri-config/src` (reference only; no code copied) | `UPSTREAM.toml`, `ci/Containerfile` package pin, `src/desktop-settings-model` Niri KDL reader/applier, `docs/coverage/niri.md` | Update the Alpine package (`25.11-r2` currently), tag, commit, and manifest sha256 together; diff managed declarations in `niri-config/src` and update `NiriValues`/KDL handling. Validation stays the installed `niri validate -c`; never add the `niri-config` crate. |

## Not-extracted validators

| Component | Upstream source / license | Dependencies | Effort | Decision |
|---|---|---|---|---|
| ReGreet `0.5.0` | ReGreet config loader (GPL-3.0-or-later) | `toml`/`serde`; GTK/iced GUI tied config types | Medium | Not extracted. Model keeps strict typed TOML validation; upstream has no validator command. |
| Wayle | Out of scope (no reference checkout; Wayle integration not implemented) | None | Not applicable | Out of scope; no validator, no section, no config writer. |
| awww | awww `0.12.1` (GPL-3.0) | No config file; action-only (`awww img --resize MODE -- <path>`) | Not applicable | No config validator needed. FeralOS `awww-session` validates image path and resize mode (user preference) and runs the binary after `--`; legacy Niri entries use Niri validation. |
| Niri | `niri` `25.11-r2` (GPL-3.0-or-later) | `niri-config` pulls Smithay/libinput/udev graph | High | External `niri validate -c`; never vendor the crate. |

## Validator CLI contract

All five standalone validators share the same contract:

- `<path> [--json]`; `veila-validate` also accepts `--base-dir DIR` so draft
  validation can resolve config-relative themes/includes from the original
  config directory. Stasis does not resolve includes.
- `<path>` must be a regular file of at most 1 MiB; invalid UTF-8 is reported
  without panicking.
- Exit `0` valid, `1` validation/config error, `2` CLI usage or I/O error.
- `--version` prints the crate version plus the pinned upstream schema version
  (`ashell 0.12.1`, `greetd 0.10.3`, `veila 0.6.0`, `stasis 1.6.3`,
  `raffi 0.27.0`).
- JSON reports are `{"valid":bool,"errors":[{"message":...}],"warnings":[...]}`;
  issues may include an optional dotted `path`. Each `errors` and `warnings`
  list keeps at most 200 findings and appends the
  `additional issues omitted; report truncated` marker when findings are
  omitted.
- Subprocess orchestration in `desktop-settings-core` uses a private `0700`
  temp directory with a `0600` draft file, a fixed timeout, process-group
  termination, and capped stdout/stderr per stream (64 KiB default). The
  `truncated` flag is surfaced; the CLI prints
  `dsctl: validator output was truncated`.
- CLI gates fail closed: every component command (`show`, `validate`, `set`,
  `item`, `apply`, `reset`) requires the component's feature flag in
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` plus
  component availability (and the mandatory validator for Ashell, greetd,
  Veila, Stasis, and Raffi). This applies to all components, including ReGreet.
  Disabled or unavailable components exit `2` without touching the target
  file; invalid or unreadable feature config fails closed with all gated
  features disabled. Missing
  validators fail closed: the Ashell/greetd/Veila/Stasis/Raffi sections stay
  hidden and validation/apply refuses. `dsctl theming status|show|apply` also
  requires `features.theming` plus the Ashell component (`ashell` plus
  `ashell-validate`). See `docs/system-settings.md`.
