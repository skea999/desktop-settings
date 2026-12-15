# Niri coverage

Upstream: `25.11`. Status: **partial** (all scalar/boolean groups below are editable;
the explicit deferred list remains preserved untouched).

Implemented groups:

- **layout:** gaps, struts, border/focus-ring off/on, width and
  active/inactive/urgent colours, shadow off/on with offset/softness/spread/
  draw-behind-window/colour/inactive-colour, tab-indicator off/on, flags, gap,
  width, length, position, gaps-between-tabs, corner radius and colours,
  insert-hint off/on and colour, preset column widths, default column width,
  preset window heights, center-focused-column, always-center-single-column,
  empty-workspace-above-first, default-column-display and background-color.
- **animations:** global off/slowdown, window-open/close duration/curve, and
  workspace-switch, horizontal-view-movement, window-movement, window-resize,
  config-notification-open-close, exit-confirmation-open-close,
  screenshot-ui-open, overview-open-close and recent-windows-close with off,
  duration-ms and curve.
- **input:** keyboard xkb layout/rules/model/variant/options/file, repeat-delay,
  repeat-rate, track-layout, numlock; full touchpad and mouse libinput fields
  (off, tap, natural-scroll, dwt/dwtp, drag/drag-lock, accel speed/profile,
  click-method, scroll-method/button/lock, tap-button-map, left-handed,
  disabled-on-external-mouse, middle-emulation, scroll-factor);
  focus-follows-mouse (presence + max-scroll-amount), warp-mouse-to-focus
  (presence + mode), trackpoint, trackball, tablet calibration/map/left-handed,
  touch extras, disable-power-key-handling, workspace-auto-back-and-forth and
  mod keys.
- **outputs:** name, off, mode, scale, position, transform, variable-refresh-rate,
  focus-at-startup, background-color, backdrop-color, hot-corners and modeline.
- **cursor:** xcursor-size/xcursor-theme, hide-when-typing and
  hide-after-inactive-ms.
- **misc:** screenshot-path, hotkey-overlay skip-at-startup/hide-not-bound,
  overview zoom/backdrop-colour and workspace-shadow off/on/offset/softness/
  spread/colour, xwayland-satellite off/on/path, clipboard disable-primary,
  environment, spawn-at-startup, key bindings, gestures, named workspaces,
  switch-events (lid-open/lid-close/tablet-mode-on/tablet-mode-off spawn
  commands), and recent-windows off/on, debounce-ms, open-delay-ms,
  highlight active/urgent colour, padding, corner-radius, previews max-height
  and max-scale.
- **window rules:** app-id/title and boolean match predicates, excludes, open
  behavior, sizes, border, focus-ring, tab-indicator colours (gradient
  overrides preserved), draw-border-with-background, corner radius/clip,
  float/block-out/VRR, default column display/floating position, scroll factor,
  tiled state, defaults, opacity, shadow incl. offset. Rule identity includes
  every match predicate and excludes; only byte-identical duplicate identities
  are rejected, and existing duplicates do not block unrelated edits.
- **layer rules:** namespace + at-startup match, excludes, opacity, block-out,
  radius, backdrop, float, shadow incl. offset. Rule identity includes
  at-startup and excludes; only byte-identical duplicate identities are
  rejected.
- **touchscreen:** off, map-to-output and calibration-matrix (same schema as
  upstream `Touch`, never touchpad fields).
- **debug:** 17 flags, preview-render, DRM device paths and ignore list.

Deferred / preserved untouched explicitly:

| Group | Deferred items |
|---|---|
| layout | border/focus-ring/tab-indicator/insert-hint gradients; per-output `layout {}` and per-workspace `layout {}` override blocks |
| animations | spring parameters (`spring damping-ratio= stiffness= epsilon=`) are preserved untouched, but combining spring with curve/duration-ms edits is rejected; `custom-shader`, extra cubic-bezier control-point arguments (multi-argument curve forms stay unmanaged); `vertical-view-movement` does not exist in upstream 25.11 |
| input | scroll-factor split horizontal=/vertical= property forms are preserved untouched (scalar base is editable) |
| recent-windows | `binds {}` and bind filter/scope properties |
| output | output `layout {}` override blocks |
| rules | gradient colour overrides (solid colours editable); unknown match predicates keep the rule unmanaged and untouched |

Rule order is editable: per-item `item niri window-rules|layer-rules move` reorders
the matching KDL nodes while leaving unmanaged rules and unknown child nodes in
place. When two rules share app-id/title (or namespace) but differ in match
flags or excludes, `--index` addresses a specific rule; plain `--key`/`--rule`
reports ambiguity. Rule exclude operations accept `--rule-index` to resolve that
ambiguity.

All managed groups have CLI parity (`set` scalar paths and per-item `item`
commands for outputs, environment, spawn, binds, workspaces, window rules, layer
rules, rule excludes, preset column widths/heights, switch-event commands,
output hot corners/modeline, and tablet/touch calibration matrices). GUI forms
cover every new scalar group, and model, CLI, GUI and i18n tests assert parsed
values.
