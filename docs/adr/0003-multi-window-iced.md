# ADR 0003 — Multi-window iced application

**Status:** accepted
**Date:** 2026-12-03
**Decision owners:** skea999

## Context

The first intent said "one window". The corrected requirement is to behave like
Ursine: confirmations can open in separate windows, and long lists can open in
child windows from the main window. The app must still be a single process with
no daemon.

Iced 0.14 supports multiple windows through `iced::window::{open, close, Id}`.
Ashell's custom `iced_layershell` fork is not needed because this app uses
ordinary desktop windows, not layer-shell surfaces.

## Decision

- Use upstream iced 0.14, not the ashell `iced_layershell` fork.
- One `App` owns all state, including a map of open windows and their state.
- The main window contains the sidebar, the active section, and the status bar.
- Child windows are used for:
  - destructive confirmations;
  - long lists: custom modules, module layout, workspace names, notification
    blocklist, color lists, Niri outputs, environment, spawn commands, key
    bindings, and gestures;
  - validation errors when the message is too long for the status bar.
- Closing a child window discards its unapplied edits unless the user confirms.
- No separate process, daemon, or IPC channel is used.
- The renderer is wgpu with a tiny-skia fallback selected at startup.

## Alternatives considered

| Alternative | Why rejected |
|-------------|--------------|
| One window with modal overlays | User explicitly asked for separate windows |
| Ashell's `iced_layershell` fork | It targets layer-shell surfaces; this app uses normal windows |
| One process per window | Adds IPC, lifecycle, and daemon-like complexity |
| A web UI | Not Rust/iced and not a native desktop app |

## Consequences

- Window lifecycle and per-window state are explicit in `App`.
- Tests must cover window open/close and dirty state per child.
- The app stays a single binary with no background service.
