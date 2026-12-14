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
| window rules | **done (GUI + CLI):** app-id/title + open output/workspace/maximized/fullscreen/floating/focused. **Missing:** default sizes, shadow, opacity (border/focus-ring done) |
| layer rules | layer-shell rules |
| named workspaces | **done:** name + open-on-output (GUI + CLI) |
| overview | **zoom done**; backdrop colour and workspace shadow missing |
| xwayland | **off/path done**; remaining satellite settings missing |
| input extras | **done:** power-key flag, back-and-forth, mod keys, trackpoint, trackball (GUI + CLI), tablet/touch (GUI + CLI). **Missing:** device groups complete |
| hot corners | per-corner actions, beyond the managed boolean |
| debug | render-drm-device and debug switches |

Each group needs a typed model, guided fields, CLI parity, and tests.
