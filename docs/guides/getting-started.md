# Getting Started

This repository is in pre-alpha. The application is not implemented yet.

## Prerequisites

- Docker or Podman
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

## Workflow

Read `docs/PROJECT.md` and `docs/TASKS.md` before changing code. The first
implementation target is Phase 1: Cargo package, container image, and gate
scripts.

## Session memory

```bash
.agents/skills/session-memory/scripts/memory.sh context
.agents/skills/session-memory/scripts/memory.sh recall "desktop-settings" --limit 10
```

Session state is in `state/session-state.json`.
