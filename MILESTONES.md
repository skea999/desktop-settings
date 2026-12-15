# Milestones

## 2026-12-15 — Niri layout overrides (Unreleased)

- Added per-output and per-workspace `layout {}` overrides across model,
  lossless KDL apply, validation, CLI item JSON and nested scalar paths, GUI
  controls, both locales, coverage docs, changelog, and tests.
- Workspace overrides reject `insert-hint` and `empty-workspace-above-first`;
  unknown nodes, untouched overrides, and comments remain preserved.
- Hardened gate passed: fmt, check, workspace tests, clippy, typos, PII scan,
  duplicates gate, docs check, editorconfig, shellcheck, and shfmt.
