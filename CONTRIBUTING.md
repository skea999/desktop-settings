# Contributing

Contributions are welcome.

## License

By submitting a contribution, you agree that it is licensed under
**GPL-3.0-or-later**, the same license as this project.

You confirm that you have the right to submit the contribution and that it does
not knowingly infringe third-party rights. There is no contributor license
agreement and no relicensing to a proprietary license.

## Before opening a pull request

- Read `AGENTS.md`, `docs/PROJECT.md`, and `docs/TASKS.md`.
- Keep changes small and focused.
- Run the containerized gate and the information scan.
- Update `CHANGELOG.md` for notable changes.
- Keep GUI, CLI, man page, and CLI documentation in lockstep (see below).
- Do not commit secrets, tokens, private keys, personal data, or machine-specific
  paths.

## CLI, GUI, man page, and documentation parity

This is a mandatory development rule: the GUI, `dsctl`, `man/dsctl.1`, and the
CLI reference in `docs/cli/` always move together in the same change (see
[ADR 0007](docs/adr/0007-gui-cli-man-parity.md)).

- Every new or changed GUI feature, option, workflow, gate, error, or output
  shape must add or update the matching `dsctl` command, option, or per-item
  operation.
- Every new or changed CLI command, subcommand, option, argument value, item
  kind/alias, environment variable, selector, gate, error, or exit behavior
  must update `man/dsctl.1` and expose the equivalent GUI capability where
  applicable.
- Update the matching `docs/cli/` page (`README.md`, `commands.md`, `items.md`,
  or `workflows.md`) as detailed reference; it does not replace the man page.
- Per-item list/map editors need add/update/delete/move item commands, not only
  a whole-document `apply --data` path.
- A change is incomplete while the GUI, CLI, man page, and `docs/cli/` differ.
  Never ship a GUI-only action, a CLI option missing from the man page, or
  undocumented CLI behavior.

## Commit format

```text
type(scope): description
```

Allowed types: `feat`, `fix`, `docs`, `chore`, `style`, `refactor`, `perf`,
`test`, `ci`.

## Architecture changes

Record significant architectural decisions in `docs/adr/` before implementing
them. Do not vendor or patch upstream ashell source; keep the derived parser
in `src/ashell-validate/config.rs` close to the pinned upstream
`src/config.rs`, update the pin fields in `UPSTREAM.toml`, and use
`scripts/upstream-update.sh` for manual pin changes.
