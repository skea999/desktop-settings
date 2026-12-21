# Getting Started

This repository is alpha; v0.67.0 is released. The application, CLI,
applications editor, theming, validation/apply pipeline, packaging, and
release automation are implemented; Niri/Raffi deferred coverage is documented
in `docs/coverage/`.

## Prerequisites

- Docker (the Makefile and workflows invoke `docker` directly)
- Git
- Niri `25.11-r2` and ashell `0.12.1` for a manual smoke test

The host is not used for builds, tests, lint, or scans. All of those run in the
Alpine container defined in `ci/Containerfile`.

## Setup

```bash
git clone https://github.com/skea999/desktop-settings.git
cd desktop-settings
git config core.hooksPath .githooks
chmod +x .githooks/pre-commit
```

## Build and gate

```bash
make container
make build
make check
```

The eight-crate workspace, section editors, validation/apply pipeline, CLI,
and i18n are implemented; extracted validators are documented in
`docs/validators.md`, the complete CLI reference starts at `docs/cli/README.md`,
and remaining Niri/Raffi items are tracked in `docs/coverage/`.

Read `docs/PROJECT.md` and `docs/TASKS.md` before changing code.

## Session memory

Session memory scripts are optional local agent tooling and are excluded from
release sources; they are not required to build or use the application. The
tracked session state is in `state/session-state.json`.
