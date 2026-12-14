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
| window rules | **done (GUI + CLI):** app-id/title and boolean match props, exclude blocks, open behavior, sizes, border, focus-ring, tab-indicator colours (gradient overrides preserved untouched), draw-border-with-background, corner radius/clip, float/block-out/VRR, default column display/floating position, scroll factor, tiled state, defaults, opacity, shadow incl. offset |
| layer rules | **done:** namespace match, excludes, opacity, block-out, radius, backdrop, float, shadow incl. offset |
| named workspaces | **done:** name + open-on-output (GUI + CLI) |
| overview | **done:** zoom, backdrop colour, workspace shadow |
| xwayland | **off/path done**; remaining satellite settings missing |
| input extras | **done:** power-key, back-and-forth, mod keys, trackpoint, trackball, tablet calibration, touch extras |
| hot corners | **done:** per-corner toggles + off |
| debug | **done:** 17 flags, preview-render, DRM device paths and ignore list |

All managed groups have CLI parity (`set` scalar paths and per-item `item` commands for outputs, environment, spawn, binds, workspaces, window rules, layer rules) and automated tests.
