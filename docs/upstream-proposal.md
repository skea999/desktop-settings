# Upstream proposal: `ashell config validate`

**Status:** draft for an ashell issue; not yet opened. Do not submit without
maintainer review.

## Problem

ashell has no supported way to validate a configuration file before installing
it. Users and external tools must start ashell and inspect its logs, or copy the
private parser out of `src/config.rs`. That parser also contains inotify,
logging, theme, and UI code, so it is not reusable as a library.

## Proposal

Add a headless subcommand:

```text
ashell config validate <path> [--json]
```

Exit codes:

- `0`: file parses and hard validation passes
- `1`: file is invalid
- `2`: usage or I/O error

Human output lists errors and warnings. `--json` emits a stable report with
`valid`, `errors`, and `warnings`.

## Implementation options

1. Move the parser and `Config::validate` into a small library shared by the
   binary and the subcommand.
2. Keep the parser in `src/config.rs`; add a thin `config validate` entry point
   that calls it without starting iced, the watcher, or the logger.
3. Expose the parser as `ashell-config` for other tools.

Option 2 is the smallest first step. The derived standalone validator in
`desktop-settings` (`src/ashell-validate/config.rs`) can serve as a reference
implementation and test corpus. It keeps the upstream type layout and passes
the upstream `config.rs` test suite.

## Compatibility

- Validation must use the same defaults and normalization warnings as startup.
- Unknown fields remain warnings, not hard errors.
- A hard error must never be written by `desktop-settings` and similar tools.
- Delegation from `ashell-validate` can happen after this lands; older ashell
  releases keep using the standalone binary.

## Questions for maintainers

- Is a `config validate` subcommand acceptable, or is a reusable parser crate
  preferred?
- Should `--json` be part of the first change?
- Is exit code `2` acceptable for usage/I/O errors?
