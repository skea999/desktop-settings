# ADR 0004 — Validator binary and hand-written model workspace

**Status:** accepted (amended 2026-12-17)
**Date:** 2026-12-04
**Supersedes:** [ADR 0001](0001-upstream-config-integration.md)
**Decision owners:** skea999

> **Amendment 2026-12-23:** The workspace now has ten crates and seven shipped
> binaries. `raffi-validate` follows the same standalone validator pattern for
> Raffi `0.27.0` (embedded upstream Apache-2.0 JSON schema + local schema
> interpreter; mandatory alongside `raffi`), and `greetd-validate` extracts the
> greetd `0.10.3` `config`/`inish` parser with strict VT/text adapter checks as
> a GPL-3.0-only standalone binary mandatory alongside `greetd`. See
> `docs/validators.md` and `UPSTREAM.toml`.
>
> **Amendment 2026-12-17:** The workspace then had eight crates and five shipped
> binaries. `veila-validate` and `stasis-validate` follow the same standalone
> validator pattern for Veila `0.6.0` and FeralOS Stasis `1.6.3` (the Stasis
> crate/binary is GPL-3.0-only as a separate derivative aggregate). The
> external `iced-headerbar` crate (`v0.4.0` git tag in
> `https://github.com/skea999/iced-headerbar`) provides the reusable COSMIC-style
> client-side header bar widget (default `widget` feature) and pure GTK4
> appearance reader for app chrome; `gui` uses the widget feature (including
> the header bar widget and `iced_theme`), while `core` and `cli` depend on it
> with default features off for the pure reader. See
> `docs/validators.md`, `docs/coverage/theming.md`, and `UPSTREAM.toml` for
> pins, coverage, and licensing.
>
> **Historical body note:** The decision text below records the original
> 2026-12-04 six-crate, three-binary split and the then-current
> `detect`/`show`/`validate` CLI scope. The amendment above supersedes those
> counts and the CLI list: the workspace now has ten crates and seven shipped
> binaries (`desktop-settings`, `dsctl`, `ashell-validate`, `greetd-validate`,
> `veila-validate`, `stasis-validate`, `raffi-validate`), and `dsctl` exposes the full command surface documented
> in `docs/PROJECT.md`. Upstream pin checks verify recorded hashes and report
> latest tags; managed-field review remains manual.

## Context

Ashell has no configuration CLI and no configuration library. Its schema and
validation live inside the `ashell` binary crate. Ursine solves the equivalent
Niri problem without importing Niri code:

- `ursine-api/src/niri.rs` contains hand-written typed structs for the managed
  subset (`NiriValues`, `NiriOutput`, `NiriKeybind`, …).
- `ursine-core/src/modules/niri/kdl.rs` reads and applies only those managed
  sections against `KdlDocument`.
- `ursine/src/niri.rs` renders typed state per field.
- Validation runs the installed `niri validate` binary as a subprocess.

The earlier plan vendored the whole ashell parser into `desktop-settings`. That
coupled the GUI to upstream ashell code, made the PR diff awkward, and put
parser drift inside the app.

## Decision

Use a six-crate workspace split by responsibility:

```text
src/
  ashell-validate/          standalone validator; the only crate with ashell-derived code
  desktop-settings-model/   hand-written typed models plus lossless readers/appliers
  desktop-settings-core/    detection, paths, prefs, validation orchestration, apply pipeline
  desktop-settings-i18n/    Fluent catalogs plus loader
  desktop-settings-gui/     iced GUI; imports core and model, never ashell upstream code
  desktop-settings-cli/     headless dsctl; imports core and model
```

Each crate root holds `Cargo.toml` and its source files directly. There is no
nested per-crate `src/` directory.

Dependency direction is one-way with no cycles:

```text
gui -> core -> model
cli -> core -> model
gui, cli -> i18n
ashell-validate: standalone, depends on nothing of ours
```

Three binaries ship: `desktop-settings` (GUI), `dsctl` (headless), and
`ashell-validate`. The GUI and CLI crates are lib plus thin bin; `core`,
`model`, and `i18n` are library-only.

### `ashell-validate`

- Standalone CLI: `ashell-validate <path> [--json]`.
- Exit codes: `0` valid, `1` invalid, `2` usage or I/O error.
- Contains the ashell schema and validation derived from pinned tag `0.12.1`
  (upstream manifest version `0.12.1`) `src/config.rs`, stripped of iced,
  watcher, fonts, and UI coupling.
- No GUI dependency. Minimal dependencies: `serde`, `toml`, `serde_ignored`,
  `regex`, `hex_color`, and small local shim types.
- Internal layout stays close to upstream `config.rs` so the future upstream PR
  is a minimal diff.
- Target upstream change: `ashell config validate <path> [--json]` inside the
  ashell binary, reusing its existing private parser.
- After upstream merges it, `ashell-validate` may become a wrapper or be
  removed.

### `desktop-settings-model`

- Hand-written typed structs for the fields the app manages, written from
  documentation and fixtures — the Ursine `NiriValues` approach.
- `AshellValues` covers the full ashell `config.toml` surface.
- `NiriValues` covers the Ursine-managed Niri subset.
- Lossless readers and appliers:
  - `toml_edit` for ashell
  - `kdl` spans for niri
- No dependency on `ashell-validate`, no upstream ashell code, no iced.

### `desktop-settings-core`

- Framework-agnostic: detection, config paths, preferences, validation
  orchestration, backup/atomic/apply.
- Runs validators as subprocesses; never links `ashell-validate`.
- Depends on `desktop-settings-model`; never on iced, clap, or Fluent.

### `desktop-settings-i18n`

- Fluent catalogs compiled in with `include_str!`; no catalogs on disk.
- Locale resolution from `$LC_ALL`/`$LC_MESSAGES`/`$LANG` with `en-US`
  fallback.
- Shared by GUI and CLI; depends on nothing of ours.

### `desktop-settings-gui`

- Renders typed model state per field, like Ursine's `NiriState`.
- Validates any proposed file through core, which runs `ashell-validate` as a
  subprocess. Niri validation keeps running `niri validate -c`.
- Never links the validator crate or upstream ashell code.

### `desktop-settings-cli`

- Headless `dsctl` with `detect`, `show`, and `validate`.
- Thin adapter over core and model; no iced dependency.

## Component visibility

- Niri section: visible only if `niri` is on `PATH`.
- Ashell section: visible only if `ashell` **and** `ashell-validate` are on
  `PATH`.
- Config-file existence never enables a section.

## Alternatives considered

| Alternative | Why rejected |
|-------------|--------------|
| Vendored parser inside the GUI crate | Couples app to upstream ashell code; awkward PR; drift lives in the app |
| JSON field map | Ursine does not work this way; loses compile-time typing |
| `schemars` or generated schema | JSON Schema cannot express ashell semantic validation or niri include semantics |
| Linking `niri-config` | Rejected in ADR 0001; pulls smithay and gives no ashell help |
| Calling a future upstream validator only | Blocks progress until ashell ships the command |

## Consequences

- Ashell-derived code lives only in `ashell-validate`.
- Correctness comes from typed model code plus the validator oracle, not from a
  shared schema import.
- Model and parser can drift; every Apply is validated by
  `ashell-validate`, so drift surfaces as a visible rejection.
- Coverage tests need an ashell fixture that touches every documented field.
- Upstream pin verification must be checked before touching either side;
  managed fields are reviewed manually.
- The upstream PR is smaller: `ashell-validate` internals stay close to
  upstream `config.rs`.
