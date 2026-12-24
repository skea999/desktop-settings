# Niri coverage

Upstream: `25.11`. Status: **partial** (all scalar/boolean groups below are editable;
the explicit deferred list remains preserved untouched).

Implemented groups:

- **layout:** gaps, struts, border/focus-ring off/on, width and
  active/inactive/urgent colours and inline gradients, shadow off/on with
  offset/softness/spread/draw-behind-window/colour/inactive-colour,
  tab-indicator off/on, flags, gap, width, length, position, gaps-between-tabs,
  corner radius and colours plus active/inactive/urgent gradients, insert-hint
  off/on, colour and gradient, preset column widths, default column width,
  preset window heights, center-focused-column, always-center-single-column,
  empty-workspace-above-first, default-column-display and background-color.
  Global layout and per-output/per-workspace `layout {}` override blocks share
  the same layout-part fields; single-line flag syntax stays unchanged for the
  root layout, while nested overrides validate and apply through the shared
  model. Named workspace overrides reject `insert-hint` and
  `empty-workspace-above-first`, matching upstream Niri 25.11.
- **animations:** global off/on/slowdown, window-open/close off/easing/spring
  and custom-shader, and workspace-switch, horizontal-view-movement,
  window-movement, window-resize (with custom-shader),
  config-notification-open-close, exit-confirmation-open-close,
  screenshot-ui-open, overview-open-close and recent-windows-close with
  off/easing/spring. Curves include linear/ease-out-quad/ease-out-cubic/
  ease-out-expo and four-argument cubic-bezier; cubic-bezier x1/x2 are within
  0..=1 and y1/y2 match upstream `FloatOrInt<i32::MIN..=i32::MAX>` bounds.
  Springs include damping-ratio, stiffness and epsilon with upstream ranges.
  Spring/easing are mutually exclusive; clearing a spring (`animations.<group>.spring`
  with an empty value, `none`, or `null` in CLI, or the GUI clear-spring button)
  allows switching back to easing. Top-level `on` clears `off`.
- **input:** keyboard xkb layout/rules/model/variant/options/file, repeat-delay,
  repeat-rate, track-layout, numlock; full touchpad and mouse libinput fields
  (off, tap, natural-scroll, dwt/dwtp, drag/drag-lock, accel speed/profile,
  click-method, scroll-method/button/lock, tap-button-map, left-handed,
  disabled-on-external-mouse, middle-emulation, scroll-factor);
  focus-follows-mouse (presence + max-scroll-amount), warp-mouse-to-focus
  (presence + mode), trackpoint, trackball, tablet calibration/map/left-handed,
  touch extras, disable-power-key-handling, workspace-auto-back-and-forth and
  mod keys.
- **outputs:** name, off, mode and custom mode flag, scale, position, transform,
  variable-refresh-rate, focus-at-startup, background-color, backdrop-color,
  hot-corners, modeline and per-output `layout {}` overrides.
- **cursor:** xcursor-size/xcursor-theme, hide-when-typing and
  hide-after-inactive-ms.
- **misc:** screenshot-path, hotkey-overlay skip-at-startup/hide-not-bound,
  overview zoom/backdrop-colour and workspace-shadow off/on/offset/softness/
  spread/colour, xwayland-satellite off/on/path, clipboard disable-primary,
  environment, spawn-at-startup, key bindings, gestures, named workspaces
  (including per-workspace `layout {}` overrides), switch-events (lid-open/lid-close/tablet-mode-on/tablet-mode-off spawn
  commands), and recent-windows off/on, debounce-ms, open-delay-ms,
  highlight active/urgent colour, padding, corner-radius, previews max-height
  and max-scale, plus the explicit `recent-windows binds {}` list: key
  (at least one modifier, keyboard keysym only, duplicates rejected),
  next-window/previous-window, scope all/output/workspace, filter all/app-id,
  allow-inhibiting default true, and hotkey-overlay-title string/null. Binding
  absence and an explicit empty `binds {}` block are modeled distinctly
  (`recent_windows_binds: None` vs `Some(vec![])`): absence keeps upstream
  defaults untouched, while editing/creating the list materializes the desired
  block and deleting the final entry preserves an explicit empty block.
  Per-bind edits preserve comments, formatting and modeled properties; bind
  nodes using unsupported standard bind properties (`repeat`, `cooldown-ms`,
  `allow-when-locked`) or unknown forms stay untouched as unmanaged, and
  adding binds over an unmanaged block is rejected clearly. CLI per-item
  commands use `recent-windows-binds` (aliases `recent-windows-bind`,
  `recent-binds`, `mru-binds`) with keyed add/update/delete/move, and the GUI
  list editor exposes key/action/scope/filter/allow-inhibiting/title with
  move/delete/add controls. The three `hotkey-overlay-title` states
  (absent/null/string) round-trip across model, CLI, and GUI: CLI item update
  supports repeatable `--clear <KEY>` to remove a top-level key back to absent,
  `null` selects explicit null, and GUI uses a `default`/`null`/`custom` title
  mode control plus the title text input. Gestures expose all four edge trigger fields to GUI and CLI:
  view-scroll and workspace-switch `trigger-width`/`trigger-height` (model
  parsed tests cover all four; Niri 25.11's own validator only accepts
  `trigger-width` on `dnd-edge-view-scroll` and `trigger-height` on
  `dnd-edge-workspace-switch`, so Apply still depends on that upstream check).
  Keybind action arguments keep their KDL scalar type (string/integer/float/
  bool/null) through read, matching, rewriting, JSON, CLI and GUI edits.
- **window rules:** app-id/title and boolean match predicates, excludes, open
  behavior, sizes, border, focus-ring and tab-indicator colours and gradient
  overrides, draw-border-with-background, corner radius/clip,
  float/block-out/VRR, default column display/floating position, scroll factor,
  tiled state, defaults, opacity, shadow incl. offset. Rule identity includes
  every match predicate and excludes; only byte-identical duplicate identities
  are rejected, and existing duplicates do not block unrelated edits.
- **layer rules:** namespace + at-startup match, excludes, opacity, block-out,
  radius, backdrop, float, shadow incl. offset. Rule identity includes
  at-startup and excludes; only byte-identical duplicate identities are
  rejected.
- **touchscreen:** off, map-to-output and calibration-matrix (same schema as
  upstream `Touch`, never touchpad fields); map-to-output is available in
  model, CLI scalar set, and GUI, and matrices stay six finite values.
- **debug:** 17 flags, preview-render, DRM device paths and ignore list.

Deferred / preserved untouched explicitly:

| Group | Deferred items |
|---|---|
| animations | `vertical-view-movement` does not exist in upstream 25.11 |
| input | scroll-factor split horizontal=/vertical= property forms are preserved untouched (scalar base is editable) |
| rules | unknown match predicates keep the rule unmanaged and untouched |

Gradients are inline property nodes (`from`, `to`, `angle`, `relative-to`,
`in`) with no child stops; gradient nodes that use children or invalid property
forms are left untouched as unmanaged. Editing a slot whose existing node is
unmodeled is rejected with a validation error instead of overwriting it; remove
the unmodeled node manually first. Gradient `from`/`to` color syntax is
checked by the external `niri validate -c` validator (Apply always runs it),
not by the lightweight model parser. Layer rules have no gradient slots.
Window-rule gradient overrides are editable through typed JSON and GUI fields;
typed JSON uses canonical `in` and `mode_custom` keys only.

Semicolon clearing: `theming apply` writes the color fields listed above into
`niri/config.kdl` via `desktop_settings_model::niri` partial apply. Root
`layout` gets background, border/focus-ring/tab-indicator active/inactive/urgent
colors and any existing gradient endpoints recolored (angle, relative-to, and
interpolation preserved), translucent insert-hint and shadow colors with
inactive shadow color, derived darker overview backdrop and workspace-shadow
color, and recent-windows highlight colors. Existing output background/backdrop
colors, output/workspace `layout` color overrides, window-rule
border/focus-ring/tab-indicator/shadow color overrides, and layer-rule shadow
colors are recolored in place; missing optional overrides are not created.
Comments, includes, unknown nodes, non-color fields, and non-text rule
semantics stay untouched. The external `niri validate -c` check remains the
Niri component validator; theming applies only normalized custom colors. The
GUI Niri editor and CLI Niri commands display an informational notice that
manual Niri color edits can be overwritten when `theming apply` / Theming Apply
runs; the Theming status/report rows also carry the overwrite hint. The Niri
target is available and written only when the `niri` executable is present on
`PATH`; otherwise it is reported unavailable/skipped.

KDL rendering escapes U+2028/U+2029 and Unicode bidi/format controls
(`\u{...}`) and applies reparse rendered output; raw unsafe separators in
untouched string entries are normalized to escapes before writing.

Modelines keep their fixed 11-argument shape: per-item `output-modeline add`
accepts a full 11-token JSON array (or 11-token string parsed with shell-style
quoting) only when no modeline is set, `delete` is rejected with a fixed-length
error, and `update`/`move` edit individual tokens. Ordering validation
(`hdisplay < hsync-start < hsync-end < htotal` and vertical equivalents)
rejects malformed modelines before write.

Rule order is editable: per-item `item niri window-rules|layer-rules move` reorders
the matching KDL nodes while leaving unmanaged rules and unknown child nodes in
place. Outputs, environment entries and named workspaces follow the same KDL
node reorder on `item niri outputs|environment|workspaces move`, preserving
unmanaged top-level nodes in their relative positions. When two rules share
app-id/title (or namespace) but differ in match flags or excludes, `--index`
addresses a specific rule; plain `--key`/`--rule` reports ambiguity. Rule
exclude operations accept `--rule-index` to resolve that ambiguity.

Niri draft validation runs `niri validate -c` on a private `0700` temp
directory holding a `0600` config copy with the existing timeout, process-group,
and output limits. Top-level relative `include` paths are rewritten to absolute
paths under the original config file's directory in that temp copy only;
nested relative includes resolve from each included file's original directory,
and absolute includes (including FeralOS `include "/usr/share/niri/base.kdl"`)
stay unchanged. Comments, unknown nodes, and all original config/include files
stay untouched. `dsctl validate niri --config <path>` and `dsctl validate
niri --data <text> --config <path>` resolve against that path, and
`dsctl set|item|apply` plus GUI Validate/Apply use the edited config path.
Core tests cover relative, nested, absolute, space/quote paths, invalid
included content, timeout cleanup, and the real FeralOS skel/base fixtures;
CLI tests cover relative, nested, absolute, and quoted includes; GUI tests
cover relative/nested includes, rejection of invalid included content, and
apply preserving includes.

List writes reconcile existing KDL nodes instead of recreating whole groups:
spawn-at-startup nodes, switch-event blocks, ignored DRM devices and preset
sizes keep unchanged entries byte-for-byte (including comments and named
properties); only changed entries are updated in place and new entries are
inserted.

Scalar clearing contract: `niri::apply::apply` keeps the partial model contract
where `None` leaves an existing file value alone, while
`niri::apply::apply_full` treats `None` as removal for managed scalars. GUI
forms use the full-state applier so clearing a text/number/curve/shader/gradient
control removes the reparsed key; CLI Niri mutations also apply full-state from
the cloned baseline, while `dsctl apply niri --data` merges its JSON patch onto
the baseline first. The model tests cover both contracts.

All managed groups have CLI parity (`set` scalar paths and per-item `item`
commands for outputs, environment, spawn, binds, workspaces, window rules, layer
rules, rule excludes, preset column widths/heights, switch-event commands,
output hot corners/modeline, and tablet/touch calibration matrices). Output and
workspace layout overrides are available through per-item JSON on
`item niri outputs|workspaces add|update` and nested scalar paths
`outputs.<name>.layout.<field>` / `workspaces.<name>.layout.<field>` for every
layout-part field; workspace-forbidden fields fail validation and scalar
commands reject them directly. Item move preserves override blocks. Gradient
slots use nested scalar paths (`layout.border.active-gradient.from` and
siblings, or a full inline spec at the slot path), including under output and
workspace override paths; animation springs use
`animations.<group>.spring.{damping-ratio,stiffness,epsilon}`, and clearing
`animations.<group>.spring` switches back to easing; curve paths accept
cubic-bezier arguments; and output custom mode uses the per-output
`mode_custom` JSON field. GUI forms cover every new group (gradient property
fields, spring fields with clear buttons, cubic-bezier text, custom-shader,
custom output mode, and animations on), and model, CLI, GUI and i18n tests
assert parsed values.
