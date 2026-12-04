# ADR 0004 — Validator binary and hand-written model workspace

**Status:** accepted
**Date:** 2026-12-04
**Supersedes:** [ADR 0001](0001-upstream-config-integration.md)
**Decision owners:** skea999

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

Use a three-crate workspace that copies the Ursine model:

```text
crates/
  ashell-validate        standalone binary; the only crate with ashell-derived code
  desktop-settings-model hand-written typed models plus lossless readers/appliers
  desktop-settings       iced GUI; imports the model, never ashell upstream code
```

### `ashell-validate`

- Standalone CLI: `ashell-validate <path> [--json]`.
- Exit codes: `0` valid, `1` invalid, `2` usage or I/O error.
- Contains the ashell schema and validation derived from ashell `0.12.1`
  `src/config.rs`, stripped of iced, watcher, fonts, and UI coupling.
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

### `desktop-settings`

- Renders typed model state per field, like Ursine's `NiriState`.
- Validates any proposed file by running `ashell-validate` as a subprocess.
- Niri validation keeps running `niri validate -c` as a subprocess.
- Never links the validator crate.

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
- Upstream drift report must be checked before touching either side.
- The upstream PR is smaller: `ashell-validate` internals stay close to
  upstream `config.rs`.
