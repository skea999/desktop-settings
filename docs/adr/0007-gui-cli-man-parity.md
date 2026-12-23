# ADR 0007 — GUI, CLI, and man page parity

**Status:** accepted
**Date:** 2026-12-23
**Decision owners:** skea999
**Related:** [ADR 0005](0005-cli-per-item-parity.md)

## Context

`desktop-settings` exposes the same operations through an iced GUI and the
headless `dsctl` CLI. Earlier parity wording required GUI, CLI, and the
Markdown reference under `docs/cli/` to move together, but the intended CLI
manual is a traditional man page (`man/dsctl.1`) installed with the package.
`dsctl --help` alone is not a complete manual: hidden details, item kinds,
aliases, environment variables, exit codes, and behavior notes need a stable
document shipped alongside the binary.

## Decision

1. Every GUI feature, option, workflow, gate, error, and behavior change must
   add or update the matching `dsctl` command, option, or per-item operation in
   the same change. A GUI-only action is incomplete.
2. Every CLI command, subcommand, option, argument value, item kind and alias,
   environment variable, gate, error, and exit behavior must be documented in
   `man/dsctl.1` in the same change. A CLI change without a man page update is
   incomplete.
3. `docs/cli/` Markdown remains the detailed reference and worked-example
   set; it must stay consistent with the CLI and man page, but it does not
   replace the man page.
4. The man page is a tracked source file, installed as
   `share/man/man1/dsctl.1` in release and Nix packages and rendered/linted in
   the container gate. A CLI test traverses the clap command tree and fails if
   any command, option, possible value, or alias is missing from the man page,
   or if the man page version differs from the binary version.
5. Per-item list/map parity remains required by ADR 0005: add, update, delete,
   and move commands, not only whole-document JSON replacement.

## Consequences

- Adding a GUI control requires a CLI path; adding a CLI path requires a man
  page entry and test coverage.
- `man/dsctl.1` must be updated before a release tag; release packaging and
  smoke tests assert its presence and mode.
- `dsctl --help` stays concise; the man page carries the complete option,
  value, alias, environment, and exit-status reference.
