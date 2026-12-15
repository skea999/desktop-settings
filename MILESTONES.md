# Milestones

## 2026-12-15 — Niri recent-windows binds (Unreleased)

- Added Niri 25.11 `recent-windows { binds { ... } }` support across the typed
  model, lossless KDL reader/applier, validation, CLI per-item CRUD, GUI list
  editor and both locales, with explicit absent-block versus empty-block
  semantics, tests, coverage docs, and changelog entry.
- Duplicate/malformed keys, mouse/wheel/touchpad triggers, unsupported standard
  bind properties, and unknown forms are rejected or preserved untouched as
  documented.
- Hardened gate passed: fmt, check, workspace tests, clippy, typos, PII scan,
  duplicates gate, docs check, editorconfig, shellcheck, and shfmt.

## 2026-12-15 — Niri layout overrides (Unreleased)

- Added per-output and per-workspace `layout {}` overrides across model,
  lossless KDL apply, validation, CLI item JSON and nested scalar paths, GUI
  controls, both locales, coverage docs, changelog, and tests.
- Workspace overrides reject `insert-hint` and `empty-workspace-above-first`;
  unknown nodes, untouched overrides, and comments remain preserved.
- Hardened gate passed: fmt, check, workspace tests, clippy, typos, PII scan,
  duplicates gate, docs check, editorconfig, shellcheck, and shfmt.
