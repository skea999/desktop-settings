# ADR 0006 — Raffi addons are enable-only in the GUI

**Status:** accepted
**Date:** 2026-12-10
**Decision owners:** skea999

## Context

Raffi has about 30 addons. Each addon has its own configuration surface:
triggers, providers, tokens, caches, actions, secondary actions, file
browsers, browser profiles, and more. Building a guided editor for every field
would take several releases and would duplicate the upstream documentation.

The menu itself is the primary use case: launchers, web searches, and general
appearance. Users also need a way to turn addons on, because an addon that is
not enabled does not appear in Raffi.

## Decision

The Raffi tab gets an **Addons** section with one checkbox per known addon.

- Toggling writes only `addons.<name>.enabled = true|false`.
- Existing addon settings are preserved byte-for-byte.
- Unknown addon sections are preserved and shown as unknown.
- The GUI does not expose per-addon fields: triggers, tokens, providers,
  caches, commands, or actions.
- Per-addon customization is deferred. It may be implemented later, one addon
  at a time, with its own specification.
- `dsctl set raffi --path addons.<name>.<field>` remains the escape hatch for
  advanced users, because generic TOML path editing already exists.

## Consequences

- Enabling an addon that needs external configuration may be insufficient on
  its own. The UI reports this as an addon note, not a configuration form.
- Coverage for Raffi records addons as enable-only until a later spec changes
  it.
- Tests cover: enable, disable, preserving existing addon fields, unknown
  addon preservation, and one checkbox per known addon.
- CLI parity is explicit: addon toggles are available through the GUI and
  through per-addon set/reset commands; they are not represented as a
  whole-document JSON edit.

## Alternatives rejected

- **Full addon editors now.** Too large for one change and hard to review.
- **No addon controls.** Users could not enable addons from the app.
- **Raw TOML editor.** Not guided; conflicts with the product rule that users
  should not need documentation.
