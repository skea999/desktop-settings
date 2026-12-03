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
- Do not commit secrets, tokens, private keys, personal data, or machine-specific
  paths.

## Commit format

```text
type(scope): description
```

Allowed types: `feat`, `fix`, `docs`, `chore`, `style`, `refactor`, `perf`,
`test`, `ci`.

## Architecture changes

Record significant architectural decisions in `docs/adr/` before implementing
them. Do not rewrite the upstream parser directly; update the patch series and
the upstream pin.
