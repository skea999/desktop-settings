# Repository Setup

Current repository: <https://github.com/skea999/desktop-settings>

## 1. Clone

```bash
git clone https://github.com/skea999/desktop-settings.git
cd desktop-settings
```

## 2. Git hooks

```bash
git config core.hooksPath .githooks
chmod +x .githooks/pre-commit
```

Pre-commit runs the pure-bash secrets and PII scan only. The PII scanner covers
email addresses and phone-like numbers in tracked files and staged blobs only;
it does not detect names, postal addresses, or cities. Lint, tests,
duplication, dependency, and security scans run in containerized CI.

## 3. Session memory

```bash
.agents/skills/session-memory/scripts/memory.sh context
.agents/skills/session-memory/scripts/memory.sh recall "desktop-settings" --limit 10
```

## 4. Project documents

- `docs/intent/desktop-settings.md` — confirmed intent.
- `docs/PROJECT.md` — specification.
- `docs/TASKS.md` — implementation plan.
- `AGENTS.md` — stable context and policies.

The stack is decided. There is no template stack decision left.
