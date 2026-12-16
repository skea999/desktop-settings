# Getting Started

This repository is in pre-alpha. The application is not implemented yet.

## Prerequisites

- Docker or Podman
- Git
- Niri `25.11-r2` and ashell `0.12.1-171-g650887e` (base tag `0.12.1`) for a
  manual smoke test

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

Phase 2 is complete: six-crate workspace, standalone validator, typed models,
core services, i18n, and `dsctl`. Phase 3 starts the application shell and the
typed section editors.

Read `docs/PROJECT.md` and `docs/TASKS.md` before changing code.

## Session memory

```bash
.agents/skills/session-memory/scripts/memory.sh context
.agents/skills/session-memory/scripts/memory.sh recall "desktop-settings" --limit 10
```

Session state is in `state/session-state.json`.
