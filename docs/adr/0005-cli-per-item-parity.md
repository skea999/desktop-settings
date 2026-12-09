# ADR 0005 — Per-item CLI parity for list editors

**Status:** accepted
**Date:** 2026-12-09
**Decision owners:** skea999

## Context

The GUI edits list values as individual items: Niri outputs, environment
variables, startup commands, and key bindings; Ashell custom modules and custom
buttons. A whole-document `dsctl apply --data` command can express the same
data, but replacing a whole array for one edit can silently delete other items
or clear fields omitted from a partial item.

## Decision

Every GUI list editor has per-item `dsctl` commands:

- add
- update
- delete
- move

`dsctl apply --data` remains a bulk/recovery path. It is not considered parity
for list editing.

## Consequences

- CLI operations key items by stable identity: output/environment/module/button
  name, binding key, or spawn index.
- Duplicate identities are rejected.
- Every item command runs the same validate → backup → atomic write pipeline.
- Tests cover add, update, delete, move, duplicate rejection, and component
  mismatch for each list kind.
