# Niri coverage

Upstream: `25.11`. Status: **partial**.

Implemented groups: layout gaps, border and focus-ring, struts, animations,
keyboard, touchpad and mouse basics, cursor, screenshot path, hotkey overlay,
gestures hot-corners and drag-and-drop, outputs, environment, spawn-at-startup,
key bindings, clipboard `disable-primary`, overview zoom, Xwayland satellite
`off`/`path`, input power-key/back-and-forth flags, mod keys, and version
warnings.

Missing groups (preserved untouched, not editable):

| Group | Notes |
|---|---|
| window rules | **done (GUI + CLI):** matches, open behavior, sizes, border, focus-ring, defaults, opacity, shadow |
| layer rules | **done:** namespace match, opacity, block-out, radius, backdrop, float, shadow |
| named workspaces | **done:** name + open-on-output (GUI + CLI) |
| overview | **done:** zoom, backdrop colour, workspace shadow |
| xwayland | **off/path done**; remaining satellite settings missing |
| input extras | **done:** power-key flag, back-and-forth, mod keys, trackpoint, trackball (GUI + CLI), tablet/touch (GUI + CLI). **Missing:** device groups complete |
| hot corners | **done:** per-corner toggles + off |
| debug | **done:** 17 debug flags. **Missing:** preview-render, DRM device paths |

Each group needs a typed model, guided fields, CLI parity, and tests.
