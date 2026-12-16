# ADR 0001 — Upstream configuration integration

**Status:** superseded by [ADR 0004](0004-validator-and-model-workspace.md)
**Date:** 2026-12-03
**Decision owners:** skea999

## Context

The app must edit the pinned ashell snapshot `0.12.1-171-g650887e` (base tag
`0.12.1`; upstream manifest version `0.12.1`) `config.toml` and the
Ursine-managed subset of
Niri `config.kdl`, with blocking validation.

- Ashell has no configuration CLI. Its validator is the private
  `parse_config()` in `src/config.rs`, which combines TOML deserialization,
  `serde_ignored`, and `Config::validate()`. The same file also contains the
  inotify subscription and a reference to the UI `Message` type.
- Niri has an official `niri validate -c <file>` command. The `niri-config`
  crate is not published, and its parser depends on smithay, libinput-oriented
  types, tracy, and a large build graph.
- The project targets Alpine 3.24 and Niri 25.11-r2. Build time and CI
  reliability are first-class constraints.

## Decision

### Ashell

Vendor the upstream `config.rs` byte-for-byte. Keep the parser-only changes in a
patch series:

```text
vendor/ashell/config.rs
patches/ashell/0001-parser-only.patch
src/schema/ashell.rs   # generated, compiled
UPSTREAM.toml          # repo, tag, commit, path, sha256
```

The patch removes the inotify subscription and logging bootstrap, replaces the
ashell UI coupling with a small compatibility layer, keeps every type, default,
enum, and validation rule, and exposes `parse_and_validate`. Validation runs
in-process because no external ashell validator exists.

### Niri

Do not depend on `niri-config`. Use the installed `niri validate -c` binary as
the authoritative parser. Maintain a small KDL model for the Ursine subset, with
span-based edits that preserve comments, includes, and unknown nodes.

Track upstream drift by diffing the managed declarations in `niri-config`
source at the pinned and latest tags (current implementation: checksum pin
verification plus manual review; see implementation note below). Do not compile
it.

### Future

Propose an upstream ashell command:

```text
ashell config validate <path>
```

If accepted, delete the vendored parser, the patch, and the in-process
validation path, and call the CLI.

## Alternatives considered

| Alternative | Why rejected |
|-------------|--------------|
| Depend on `niri-config` as-is | Pulls smithay, libinput-oriented types, tracy, and a large build/test graph |
| Strip `niri-config` | Fork of an 8.8k-line parser; every upstream update becomes a rebase |
| Rewrite the full Niri schema by hand | Duplicates parser behavior and drifts silently |
| Patch ashell `config.rs` in place | No upstream diff, no reproducible update path |
| Run ashell with a temporary config as a validator | Starts the GUI, needs a compositor, no exit-code validator |
| Ignore ashell validation | A bad file can reset the bar to defaults on hot reload |

## Consequences

- Ashell updates are mechanical but can conflict in the patch. Conflicts point
  directly at schema changes.
- Niri updates are tracked without a Rust dependency; the current check
  verifies the pinned manifest checksum and managed declarations are reviewed
  manually.
- The app has no smithay, libinput, or udev build dependency.
- Niri validation always reflects the installed binary version.
- The upstream ashell CLI proposal is a tracked follow-up, not a blocker.

## Implementation note

Current `scripts/upstream-check.sh` verifies pinned file checksums and reports
newer upstream release tags. Field-level diffing of the managed declarations is
not implemented; managed declarations are reviewed manually when pins change.
Decision text above keeps the original intent; implementation details are in
`docs/PROJECT.md` section 5.7.
