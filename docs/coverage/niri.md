# Niri coverage

Upstream: `25.11`. Status: **partial**.

Implemented groups: layout gaps, border and focus-ring, struts, animations,
keyboard, touchpad and mouse basics, cursor, screenshot path, hotkey overlay,
gestures hot-corners and drag-and-drop, outputs, environment, spawn-at-startup,
key bindings, and version warnings.

Missing groups (preserved untouched, not editable):

| Group | Notes |
|---|---|
| window rules | match rules, open/close actions, opacity, size, position |
| layer rules | layer-shell rules |
| named workspaces | workspace declarations |
| overview | zoom, backdrop, shadow settings |
| xwayland | satellite and xwayland settings |
| clipboard | disable-primary and related switches |
| input extras | tablet, touch, trackpoint, scroll methods |
| hot corners | per-corner actions, beyond the managed boolean |
| debug | render-drm-device and debug switches |

Each group needs a typed model, guided fields, CLI parity, and tests.
