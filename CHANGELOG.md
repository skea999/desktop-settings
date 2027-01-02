# Changelog

All notable changes to this project are documented in this file (Keep a Changelog format, newest first). Policy: `.opencode/rules/workflow.md`.

## [0.81.0] — 2027-01-02

### Fixed

- KDE/Qt apps now show the same headerbar icons as everyone else: the
  generated `desktop-settings-cosmic` icon theme publishes every window
  control glyph under the plain names (`close`, `minimize`, `maximize`,
  `restore`, `unmaximize`, plus `-symbolic`) and the Breeze decoration names
  (`draw-close`, `draw-minimize`, `draw-maximize`, `draw-restore`,
  `draw-unmaximize`, plus `-symbolic`) with byte-identical content to the
  canonical `window-*` icons, so any Qt/KDE decoration lookup resolves the
  identical COSMIC controls.

### Added

- Visual palette pickers for every editable color: Ashell theme colors
  (background, primary, success, warning, danger, text, bar border), Ashell
  workspace/special workspace color list entries (per-swatch pick, add,
  delete), Niri main colors and gradient From/To endpoints (border, focus
  ring, shadow, tab indicator, insert hint, background, recent windows,
  overview), Niri output background/backdrop, output/workspace layout colors
  and gradient endpoints, window-rule colors and gradient endpoints,
  layer-rule shadow colors, Raffi theme/preview colors, and Veila color
  paths and row colors. Each control shows the current color as a swatch and
  opens an inline 8×5 palette grid; no numeric or hex entry remains for
  colors. Clearing is offered only where safe (gradient endpoints always keep
  the other endpoint; clear replaces the picked endpoint on the existing
  gradient, creating a template gradient when absent).
- Niri resolution section at the top of the Niri view: one dropdown per
  output with a localized "Preferred (automatic)" sentinel that clears the
  mode, resolution presets, and the current custom value when present; Mode
  now renders before Name in the outputs window and the Mode field itself is
  a dropdown.

### Changed

- Ashell view order: theme colors (including per-entry workspace color
  swatches with add/delete) render at the top, before the general and
  appearance sections; gradient text inputs across Niri views are replaced by
  From/To palette triggers that preserve angle/relative-to/in on pick.

## [0.80.0] — 2027-01-02

### Added

- Configurable COSMIC-style window controls in the Theming section and CLI:
  minimize, maximize, and close are individually toggleable (fixed right-side
  order minimize, maximize, close; not reorderable). The toggles drive GTK3/GTK4
  `gtk-decoration-layout`, KDE `kdeglobals [WM] ButtonsOnRight`, and the GUI
  header bar readback.
- `theming apply` now generates
  `${XDG_DATA_HOME:-$HOME/.local/share}/icons/desktop-settings-cosmic/` with
  COSMIC-style minimize/maximize/restore/close SVGs (plain and symbolic), an
  `index.theme` inheriting the detected active icon theme, and selects that
  theme in GTK3/GTK4, qt5ct/qt6ct, KDE, environment.d, and Flatpak (new
  `xdg-data/icons:ro` mount). Stacks and apps resolving standard `window-*`
  icon names use the same controls.
- CLI/man parity: `dsctl theming apply [--show-minimize|--show-maximize|--show-close BOOL]`
  with matching `--no-*` aliases; `theming status/show` report all three toggles.
- GUI Theming section shows Show minimize, Show maximize, and Show close
  checkboxes with localized English/Italian labels and hint.

### Fixed

- KDE color scheme now matches the shared palette foreground tokens:
  `ForegroundNormal` and `ForegroundActive` use the foreground color,
  `ForegroundInactive` uses the shared muted token, and `[Colors:Header]` uses
  the same background as GTK `headerbar_bg_color`.
- `theming apply` now sets the standard
  `org.gnome.desktop.interface color-scheme` GSetting (`prefer-dark` or
  `default`) instead of the nonexistent `org.freedesktop.appearance` schema;
  libadwaita, xdg-desktop-portal, Electron, and Gecko now receive the mode.
- Generated GTK3 `gtk.css` now carries explicit palette rules for windows,
  header bars, buttons, entries, menus, and tooltips so GTK3 apps inside
  Flatpak runtimes without `adw-gtk3-dark` (LocalSend) stay themed.
- LocalSend Flatpak `shared_preferences.json` (`ls_theme`/`ls_color`/
  `ls_custom_color`) is now also created when the Flatpak app is installed but
  its data directory does not exist yet.
- Firefox-family and Thunderbird `userChrome.css` now marks every palette
  token `!important`, adds Thunderbird 115+/151 layout/sidebar/tree variables
  and chrome surfaces, and writes `browser.theme.toolbar-theme`; Thunderbird
  and Waterfox profiles now pick up the shared palette instead of default
  colors.
- LibreOffice XCU now enables `Office.Common/Appearance/LibreOfficeTheme` and
  sets `ApplicationAppearance` from the snapshot, so the selected ColorScheme
  is applied instead of staying on the disabled default.
- Logseq global config (`~/.logseq/config/config.edn`) now receives a
  marker-owned inline palette/font stylesheet through `:custom-css-url` via a
  comment-preserving EDN merge; a foreign custom CSS value or non-map config is
  preserved. Electron `--gtk-version=4` flags remain.
- Alacritty's generated theme now pins `[window] decorations_theme_variant` to
  `Dark` or `Light` from the snapshot so its Wayland Adwaita CSD header bar
  follows the mode.

## [0.79.1] — 2027-01-02

### Fixed

- The iced main and child windows now set the Linux Wayland application id
  (and X11 WM_CLASS) to `desktop-settings`, matching the desktop entry, icon
  file, and `StartupWMClass`. Previously the default empty application id made
  the ashell Dock unable to match the running window to `desktop-settings` and
  resolve its icon, leaving a generic fallback instead.
- `desktop-settings.desktop` now declares `StartupWMClass=desktop-settings`, and
  the SVG icon declares its intrinsic `64×64` size for icon-theme consumers.
- FeralOS packaging declares the runtime `hicolor-icon-theme` dependency used
  by the desktop entry/icon lookup (matching Ursine).

## [0.79.0] — 2027-01-01

### Added

- awww resize-mode dropdown in both the FeralOS awww session and legacy
  awww/Niri sections with upstream modes `crop` (default), `fit`, `stretch`,
  and `no`; the choice is persisted as `awww_resize` in
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/preferences.toml` and
  reused by later GUI and CLI runs. Changing one preference preserves the
  stored language (and vice versa).
- Legacy awww writes `--resize <mode>` into every matching Niri
  `awww img`/`swww img` startup entry while preserving other flags and
  normalizing duplicate resize options; runtime updates run
  `awww img --resize <mode> -- <image>`.
- CLI/man parity: `dsctl awww --image PATH --resize MODE`,
  `dsctl awww-session --image PATH --resize MODE` (JSON includes `resize`), and
  `dsctl preferences --awww-resize MODE`; man page and `docs/cli/` updated.
- Coverage, validators, and tests updated for resize preference persistence,
  legacy startup rewriting, both GUI flows, and all four modes.

## [0.78.0] — 2027-01-01

### Added

- log-notify integration: a new `log-notify` section edits only the userspace
  config `${XDG_CONFIG_HOME:-$HOME/.config}/log-notify/log-notify.toml` with
  lossless TOML writes, source add/delete/move controls, general and source
  fields, and localized English/Italian strings. When no user config exists,
  the **Copy system config** button copies `/etc/log-notify/log-notify.toml`
  after validation; the system file is never modified.
- `dsctl` parity: `show`, `validate`, `set`, `apply`, `reset`,
  `item log-notify sources` (add/update/delete/move), and
  `copy-system-config log-notify [--system-config PATH] [--overwrite]`, plus
  the `log_notify` feature flag and `log-notify` nav icon.
- Validation runs upstream `log-notify --config PATH --validate` (log-notify
  `v0.3.0`, added in the owner project) plus the local lossless model synced to
  the current schema (`dropped_log_max_bytes`, `dropped_log_backups`,
  duplicate-path/regex/template/range checks).
- Coverage, CLI, man page (`man/dsctl.1`), and docs updated for log-notify;
  `docs/coverage/log-notify.md` records userspace-only scope and validation.

## [0.77.1] — 2026-12-31

### Fixed

- KDE `.colors` values now use KConfig's decimal `r,g,b` triplet format instead
  of decimal ARGB integers; invalid ARGB values caused KDE apps to render a
  black background. Added the complete KDE color sections (`Button`,
  `Complementary`, `Header`, `Header][Inactive`, `Selection`, `Tooltip`,
  `View`, `Window`), disabled/inactive color effects, and triplet `[WM]` colors.

## [0.77.0] — 2026-12-31

### Fixed

- Flatpak theming now mounts `xdg-config/kdeglobals:ro` and
  `xdg-data/color-schemes:ro` and sets `[Environment] QT_QPA_PLATFORMTHEME=kde`,
  fixing KDE Flatpak colors on non-KDE sessions.
- KDE `.colors` files now write modern KDE5/6 keys (`BackgroundNormal`,
  `BackgroundAlternate`, `ForegroundNormal/Inactive/Active/Link/Visited/
  Negative/Neutral/Positive`, `DecorationFocus/Hover`) alongside legacy
  aliases, plus `[WM]` titlebar colors.
- LibreOffice Flatpak profile path corrected to
  `~/.var/app/org.libreoffice.LibreOffice/config/libreoffice/4/user` (legacy
  `.config` remains supported).
- Thunderbird Flatpak recognizes both `org.mozilla.Thunderbird` and current
  `org.mozilla.thunderbird`; Mozilla profile discovery falls back to scanning
  immediate profile dirs containing `prefs.js` (fixes profiles without
  `profiles.ini`); Waterfox Flatpak adds `config/waterfox`.
- Flatpak per-app keys: LocalSend writes `flutter.ls_theme`,
  `flutter.ls_color`, and `flutter.ls_custom_color` in
  `data/org.localsend.localsend_app/shared_preferences.json`; Organic Maps
  writes `NightMode` in `config/OrganicMaps/settings.ini`; Rclone Manager
  writes `runtime.theme` in `data/com.rclone.manager/settings.json`.
- Firefox/Thunderbird `userChrome.css` now emits the full browser/toolbar/panel
  theme variables (`--lwt-*`, `--toolbar-*`, `--tab-*`, `--panel-*`,
  `--button-*`, `--in-content-*`).

## [0.76.4] — 2026-12-31

### Changed

- Sidebar menu restyled to match Ursine: flat scrollable navigation list,
  compact footer with version and icon buttons, and a matching icon rail in
  compact/narrow layouts. Removed the Components/System group labels;
  `phase-label` now reads "FeralOS desktop settings".

## [0.76.3] — 2026-12-30

### Fixed

- GTK3/GTK4 theming now generates a complete self-contained `gtk.css` palette
  from the normalized snapshot: every libadwaita named color (including
  `accent_color`, success/warning/destructive bg/fg/color sets,
  headerbar/sidebar/secondary sidebar/card/dialog/popover/thumbnail/overview
  surfaces, borders, backdrops, shades and scrollbar outline) plus GTK3 legacy
  aliases (`theme_*`, `insensitive_*`, `content_view_bg`, `panel_*`, `link_*`,
  `wm_*`). Applications no longer fall back to missing default tokens when a
  palette leaves them out.

## [0.76.2] — 2026-12-30

### Fixed

- GTK4 reader derives missing `success` and `warning` tokens for DMS/Matugen
  palettes that omit them: `success` falls back to `primary` and `warning`
  to `mix(error, primary, 0.5)`, matching the shell snapshot derivation.
  Imported DMS palettes now produce the custom tinted theme (no default iced
  blue selection) instead of falling back to the stock Dark theme.
- Pinned `iced-headerbar` 0.4.3 and `iced-gtk-theme` 0.1.2 (`v0.4.3`).

## [0.76.1] — 2026-12-30

### Fixed

- App appearance now follows a foreign/custom GTK4 `gtk.css` wrapper that
  imports its palette (for example the Ursine wrapper importing
  `dank-colors.css`): `iced-headerbar` 0.4.2 / `iced-gtk-theme` 0.1.1 resolve
  bounded local same-directory CSS `@import` files and infer dark mode from the
  palette background luminance when `color-scheme` is absent. A partial dark
  palette with `gtk-application-prefer-dark-theme=false` now selects the dark
  fallback; light partial palettes keep the Light fallback; complete imported
  palettes still build the custom GTK4-tinted theme.
- Pinned external crates updated to `iced-headerbar` 0.4.2 and
  `iced-gtk-theme` 0.1.1 (`v0.4.2`), replacing tag `v0.4.1`.
- CI/dev image pins `musl`/`musl-dev`/`musl-utils` `1.2.6-r9` from
  `edge/main` (`1.2.6-r7` was removed upstream).

## [0.76.0] — 2026-12-29

### Changed

- Navigation now uses embedded monochrome symbolic SVG icons from
  `assets/icons/nav/` via iced's `svg` feature (`resvg` dependency),
  replacing Unicode glyphs in both the full sidebar and compact icon rail.
- Icons are tinted from the shared palette: muted text at idle, primary accent
  for active/selected navigation, and primary for the rail brand; rail tooltips
  remain localized.
- ADR 0008 updated with the SVG icon decision and remaining icon-set
  refinement TODO.

## [0.75.0] — 2026-12-29

### Added

- Responsive main-window layout with explicit minimum threshold and
  breakpoints (ADR 0008): `640×480` minimum, wide `>= 900 px`, compact
  `760–899 px`, narrow `< 760 px`.
- Compact sidebar becomes a `64 px` monochrome icon rail with localized
  tooltips, active-primary icons, scrollable navigation, and fixed footer.
- Narrow mode stacks form rows (label above control), removes the fixed MIME
  column, and tightens content padding; wide content is capped at `1040 px`
  and centered. Main-window width tracks iced `Opened`/`Resized` events.
- ADR 0008 documents responsive policy, breakpoints, and the current icon
  decision plus TODO for symbolic SVG or icon-font upgrade.

### Changed

- Apps MIME/list rows and common form/field helpers use responsive fields
  and fluid widths instead of fixed layout assumptions.

## [0.74.0] — 2026-12-29

### Changed

- Extracted all shared theme code into the independent `iced-gtk-theme`
  `v0.1.0` crate in the `iced-headerbar` `v0.4.0` workspace: pure GTK4
  appearance reader/layout parser, extended tinted palette, design tokens, and
  generic styles for window background, sidebar, cards, navigation, buttons,
  inputs, pick lists, banners, and status bar.
- `desktop-settings-gui` now imports `iced-gtk-theme` directly and no longer
  owns a local `theme.rs`; `iced-headerbar` depends on the theme crate and
  re-exports its reader/theme API.
- `iced-gtk-theme` is independently importable by other iced applications;
  its default `theme` feature enables iced, while `--no-default-features`
  keeps the pure reader dependency-free.

## [0.73.0] — 2026-12-29

### Added

- The app theme now uses the full six-color GTK4 palette extracted by
  `iced-headerbar` (background, foreground, primary, success, warning, error)
  through a custom iced extended palette: surfaces carry a subtle primary
  tint, secondary controls use a tinted neutral, and semantic roles keep
  their GTK4 colors.
- Error and notice messages render as tinted banners using the GTK4 error
  and success colors.

### Changed

- Selected sidebar hover/pressed states use softer accent mixes instead of
  full-primary fills, keeping navigation sober and close to COSMIC/GNOME.
- Header/theme fallback still uses the existing Light/Dark rule when no
  complete GTK4 palette is available.

## [0.72.0] — 2026-12-29

### Added

- Grouped sidebar navigation rail with localized section labels
  (`nav-components`, `nav-system`), selected accent state, scrollable
  navigation for short windows, and a fixed utility footer.
- Elevated content/dialog card surfaces, muted subtitles and captions, a
  consistent semibold heading hierarchy, and a distinct bottom status bar.

### Changed

- Secondary, primary, and danger buttons share 8 px rounded corners with
  clearer hover/pressed/disabled states; disabled actions fade with alpha.
- Text inputs and pick lists use 6 px rounded surfaces and a primary accent
  border on focus/open through shared `styled_input` and `styled_pick_list`
  helpers.
- The active section is highlighted in the sidebar for Overview, component
  editors, Theming, Apps, and Settings; child windows sit on the same card
  surface as the main page.

## [0.71.0] — 2026-12-29

### Added

- Window controls show localized tooltips with keyboard shortcuts (Alt+F9
  minimize, Alt+F10 maximize/restore, Alt+F4 close). `iced-headerbar` v0.3.0
  supports optional per-control tooltips.
- The maximize control switches to a restore glyph while maximized, and
  double-clicking the header bar toggles maximize/restore. Maximize state is
  tracked per window and synced on focus/resize events.

### Changed

- Window focus refresh now compares a metadata fingerprint of
  `gtk-4.0/settings.ini` and `gtk-4.0/gtk.css` before spawning a worker or
  bumping the appearance generation; unchanged focus events skip the re-read
  entirely.

### Fixed

- `iced-headerbar` `shade(color, factor)` now follows GTK4's HSL lightness
  scaling semantics instead of multiplying RGB channels, preserving alpha;
  dependency bumped to `v0.3.0`.

## [0.70.0] — 2026-12-28

### Changed

- The GUI's client-side iced header bar now comes from `iced-headerbar`
  `v0.2.0` (no local duplicate widget): a transparent 47 px surface with only
  the top corners rounded (12 px), bottom edge flush with the window body,
  centered bold 14 px non-wrapping title, full-bar drag area, and centered
  32 px pill window controls with text-colour hover/pressed overlays. Windows
  are transparent and paint a matching rounded top-only window background from
  `theme.rs`; the resolved theme is cached in app state instead of re-parsed
  on every theme query.
- Theming apply's `gsettings` color-scheme step now runs through the bounded
  subprocess helper (timeout and capped output) instead of an unbounded
  `Command::output`.

### Fixed

- OS/compositor close requests now reach the GUI's dirty/pending close guard
  (`exit_on_close_request=false` on main and child windows), matching the
  header close button and Alt+F4/`niri msg action close-window`.
- The GUI's child windows have a minimum size that keeps the full header
  control slots reachable, and confirmation windows are taller to fit the
  header plus long localized messages.
- `iced-headerbar` now preserves explicit empty `gtk-decoration-layout`
  layouts (`:` / `:menu`) instead of falling back to default controls, and
  `alpha(color, ratio)` multiplies the existing alpha channel (GTK4
  semantics).

## [0.69.1] — 2026-12-25

### Fixed

- **Theming: the GTK4 dark switch = the color-scheme GSetting.** The
  uniform theming wrote `gtk-application-prefer-dark-theme` into BOTH
  settings.ini files; in a gtk-4.0 settings.ini that key is the deprecated
  channel libadwaita rejects — every libadwaita app start logged "Using
  GtkSettings:gtk-application-prefer-dark-theme with libadwaita is
  unsupported" (key-rack, flatseal). GTK3 keeps the key (valid there,
  adw-gtk3 honors it); the gtk-4.0 ini drops the key (previous applies +
  hand-written copies stripped) and the dark switch = the NON-deprecated
  channel: the `org.freedesktop.appearance color-scheme` GSetting applied
  after the targets (libadwaita reads it natively), best-effort with a loud
  note in the apply report.

## [0.69.0] — 2026-12-24

### Added

- Firefox theming now recognizes Firefox-family profiles beyond Firefox:
  Waterfox (native `~/.waterfox`, `$XDG_CONFIG_HOME/waterfox`, and Flatpak
  `net.waterfox.waterfox` roots), LibreWolf, Floorp, and Zen in native/XDG/
  Flatpak layouts; availability and `userChrome.css`/`user.js` generation use
  the same shared profile roots.
- Wayle theming target: lossless TOML merge in `~/.config/wayle/config.toml`
  writing `theme-provider = "wayle"` and the full `[styling.palette]` from the
  Ashell palette while preserving bar/modules/comments.
- DankMaterialShell theming target: writes a custom Material 3 theme JSON
  (dark/light variants) and points `settings.json` at it with lossless JSONC
  merge, covering the FeralOS niri desktop shell.
- Documented FeralOS `internal_rules.yaml` desktop application coverage in
  `docs/coverage/theming.md`.
- Standalone `greetd-validate` crate/binary extracted from greetd `0.10.3`
  (`greetd/src/config/mod.rs` + `inish/src/lib.rs`, GPL-3.0-only): parses
  upstream greetd config format via extracted `parse_config`/`inish`, with a
  thin adapter for the `vt` 1..=63 range, required terminal/default_session,
  session fields, control/format characters, and unknown-key warnings; quoted
  strings use upstream `enquote` 1.1; mandatory alongside `greetd` for
  detection, CLI/GUI validation, packaging, and Nix; tests, fixtures,
  `UPSTREAM.toml`, `NOTICE`, and docs updated.
- Standalone `raffi-validate` crate/binary extracted from Raffi `v0.27.0`
  (embedded `examples/raffi-schema.json`, Apache-2.0, local schema validator
  without `jsonschema`): validates types, enums, required fields, bounds,
  versionless v0 flat migration, and clipboard regex/timeout semantics; unknown
  keys are warnings. Mandatory alongside `raffi` for detection, CLI/GUI
  validation, packaging, and Nix; tests, fixtures, `UPSTREAM.toml`, `NOTICE`,
  and docs updated.

### Changed

- Documented the pinned upstream refresh workflow and component extraction
  map in `docs/validators.md`.

### Fixed

- Raffi global theming now applies the Ashell palette text colors consistently
  to the launcher UI and preview pane, derives a readable accent-tinted
  selection background instead of using the raw accent, blends the preview
  backdrop over the base color, and scales preview fonts to 80% of the UI point
  size; tests assert every Raffi theme color and font field.
- Removed the invalid top-level `color-scheme: dark|light;` declaration from
  generated GTK `gtk.css`; GTK parsed it as a pseudo-class selector and
  reported `invalid name of pseudo class`. GTK dark preference remains in
  `settings.ini` (`gtk-application-prefer-dark-theme`), which the appearance
  reader already uses.
- Niri global theming now maps every modeled color surface: root layout
  background/border/focus-ring/tab-indicator/insert-hint/shadow colors and
  gradients, translucent insert-hint/shadow alpha, derived darker overview
  backdrop and workspace shadow, recent-windows highlight, existing output
  background/backdrop colors, output/workspace layout color overrides,
  window-rule color/gradient overrides, and layer-rule shadow color. Existing
  gradients keep their angle/relative-to/interpolation while endpoints are
  recolored; non-color fields and missing optional overrides stay untouched.
- Feature configuration moved from root-owned
  `/etc/desktop-settings/config.yaml` to user-owned
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`; normal
  users can now load and save Settings and `dsctl settings` without root.
  Direct validated backup/atomic writes replace the pkexec settings helper
  path; the release tarball and Nix package no longer install under
  `/etc/desktop-settings`, and GUI/CLI/man/docs reflect the user path. Existing
  `/etc` files are not read.

## [0.68.0] — 2026-12-23

### Added

- Font propagation from Ashell `[appearance]` (`font_name`, `font_weight`,
  `scale_factor`) to every theming target with a font setting: GTK2/3/4
  `gtk-font-name`, Qt5/6 `[Fonts] general/fixed` QFont entries, KDE
  `Font`/`MenuFont`/`ToolBarFont`/`SmallestReadableFont`/`FixedFont` and
  Konsole profile `Font`, COSMIC `font`/`mono_font` RON fields,
  Firefox/Thunderbird `user.js` font name/size prefs, VSCodium/Code editor and
  terminal font family/size/weight, Alacritty/Kitty/Ghostty/Foot/Wezterm font
  family/size, Galculator display/button fonts, LibreOffice Writer
  `DefaultFont` family/height XCU items, Raffi general/preview fonts, and Veila
  widget `font_family`/`font_weight`/`font_size` including layer rows.
  Absent `font_name` leaves existing target fonts unchanged; Niri, Cava,
  Flatpak, environment.d, Portal, and Electron have no direct font key and
  inherit/derive fonts through their existing configs/flags/terminal.
- Veila theming destination (`veila` target): lossless TOML merge in
  `~/.config/veila/config.toml` setting background color, `[visuals.palette]`,
  widget colors, and UI font family/weight/size from Ashell when present, preserving
  comments, includes, unknown keys, theme selection, backdrop/layer rows, and
  unrelated settings; presence-gated on `veila` in `PATH` or
  `~/.config/veila` existing. GUI Veila theme section and CLI Veila commands
  show the global-theming overwrite notice.
- Raffi theming destination (`raffi` target): lossless YAML merge in
  `~/.config/raffi/raffi.yaml` setting `general.theme`, `general.theme_colors`,
  `general.preview.colors`, and general/preview font fields from Ashell when
  present, preserving comments,
  addons, unknown keys, lists, and unrelated general settings; presence-gated
  on `raffi` in `PATH` or `~/.config/raffi` existing. GUI Raffi theme section
  and CLI Niri/Raffi commands display an informational notice that manual theme
  edits can be overwritten by theming apply.

## [0.67.2] — 2026-12-23

### Fixed

- GUI theming confirmation test no longer assumes `niri` is on `PATH`, keeping
  Nix sandbox test checks independent of host-installed tools.

## [0.67.1] — 2026-12-23

### Added

- `dsctl` man page `man/dsctl.1` covering every command, option, argument
  value, item kind/alias, environment variable, exit status, and the Niri
  theming notice; installed under `share/man/man1` in the release tarball and
  Nix package, with man coverage tests and `mandoc` linting in the container
  gate.
- Niri theming destination: lossless KDL color merge in `~/.config/niri/config.kdl`
  using the managed Niri model, setting layout/overview/recent-windows colors
  and optional cursor fields while preserving comments, includes, unknown
  nodes, gradients, and per-output overrides. The GUI Niri editor and CLI Niri
  commands display an informational notice that manual Niri color edits can be
  overwritten by theming apply. The target is generated only while `niri` is
  present on `PATH`; otherwise it is unavailable/skipped.
- External `iced-headerbar` crate (`v0.1.2` git tag in
  `https://github.com/skea999/iced-headerbar`): client-side iced header bar
  widget behind the default `widget` feature (optional iced dependency) and a
  pure GTK4 appearance reader/layout parser usable without iced when default
  features are disabled, with no GTK/C bindings or unsafe code.
- GUI app appearance and header bar now read GTK4 only from
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` `[Settings]`
  (`gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, `gtk-font-name`) and `gtk-4.0/gtk.css` `@define-color`
  palette variables (`headerbar_*`, `window_*`, `theme_*`, `accent_bg_color`,
  `theme_selected_bg_color`, `success_color`, `warning_color`,
  `destructive_bg_color`, `error_bg_color`). The app uses the custom palette
  when complete, else Light when GTK4 appearance is present and not dark, and
  Dark when dark or missing, and always draws its client-side header bar
  (`decorations=false`).
- System appearance parsing is pure text: recognized GTK4 decoration-layout
  button tokens are deduplicated and bounded to minimize/maximize/close, and
  malformed multi-colon values fall back to the default right-side layout.
- CLI exposure of the GTK4-only system appearance inputs shared with the GUI
  header bar: `dsctl theming status|show` report them in text and JSON,
  documented in `docs/cli/`.
- Complete `dsctl` documentation package under `docs/cli/`: overview and gate
  matrix (`README.md`), every command and option (`commands.md`), all per-item
  kinds/actions/aliases (`items.md`), and worked workflow/JSON examples
  (`workflows.md`).

### Fixed

- Nix flake `cargoLock.outputHashes` now pins the external `iced-headerbar`
  0.1.2 git dependency so `nix flake check` and Nix builds resolve it.
- `dsctl apps` and GUI application discovery now follow final-component
  `.desktop` symlinks (including Flatpak export entries) while still skipping
  directory symlinks, cycles, dangling links, and non-regular targets; the CLI
  now lists and accepts Flatpak desktop IDs consistently with the GUI
  (issue #2).

### Changed

- Clarified GUI/CLI/man triple parity in ADR 0007, `AGENTS.md`,
  `CONTRIBUTING.md`, and DS-077: every GUI option requires a CLI equivalent and
  every CLI option, value, alias, environment variable, gate, and exit status
  requires a `man/dsctl.1` entry; `docs/cli/` remains the detailed reference.
- Uniform theming now always generates defaults for toolkit/ecosystem targets
  (GTK2/3/4, Qt5/6 including qt5ct/qt6ct configs, KDE/Konsole, Flatpak,
  COSMIC, environment.d, Portal) even when the consuming application is absent;
  single-application targets (Firefox/Thunderbird, VSCodium/Code, terminals,
  Cava, Electron/Logseq, Galculator, LibreOffice, and OBS Studio) remain
  presence-gated.
- App appearance is GTK4-only through `iced-headerbar`: there is no
  Ashell-snapshot app theme fallback and no COSMIC/KDE config reading for app
  appearance or decoration. KDE and GTK3 are no longer read back, COSMIC
  remains a theming writer destination only, and `baseline_show_minimize` is
  GTK4-only.
- Documented the mandatory development rule that GUI, `dsctl`, and `docs/cli/`
  must always move together (AGENTS.md, CONTRIBUTING.md, PROJECT.md DS-077,
  CLI reference).
- Theming writes are confined to validated user-owned roots: `HOME` plus
  absolute non-empty `XDG_CONFIG_HOME`/`XDG_DATA_HOME` overrides (defaults
  `~/.config` and `~/.local/share`), checked per owning root.
- Validator reports cap each `errors`/`warnings` list at 200 issues plus the
  `additional issues omitted; report truncated` marker, and capped subprocess
  output surfaces a truncation flag. Every `dsctl` component command (`show`,
  `validate`, `set`, `item`, `apply`, `reset`) requires both its feature flag
  and component/validator availability.
- System config parsing treats empty/null YAML roots and `features: null`/`~`
  as defaults; invalid or unreadable config fails closed with all gated features
  disabled (`SystemConfig::disabled()`).
- System feature configuration `/etc/desktop-settings/config.yaml` now uses
  mode `0644` `root:root` for packaged installs and newly created system files
  instead of `0640`, so normal users can read it while only root can write it;
  existing file modes are preserved.
- VSCodium/Code JSONC merges preserve comments, formatting, trailing commas,
  key order, and unrelated or duplicate members.
- Header button layout and minimize readback now read GTK4
  `[Settings] gtk-decoration-layout` from `gtk-4.0/settings.ini` only,
  rejecting malformed multi-colon values, deduplicating recognized tokens, and
  falling back to the built-in right-side layout; the same GTK4 reader feeds
  the GUI header bar and `show_minimize` state. COSMIC `theming apply` writes
  only `CosmicTheme.{Dark,Light}/v2/*` and `CosmicTheme.Mode/v1/*` and never
  writes `decoration_preference`, which the app ignores.
- CI, release, and upstream workflows now create writable `home`,
  `cargo-home`, and release `dist` directories in a fresh
  `${RUNNER_TEMP}/desktop-settings-artifacts` directory (rejecting symlinked
  roots), mount it at `/work/artifacts`, and point Cargo caches, SBOM/dist
  copies, attestations, uploads, and reports there instead of any
  PR-controlled checkout `artifacts/` path.
- Documentation fixes: README install commands create
  `/etc/desktop-settings` (`0755 root:root`) before installing the `0644`
  config; getting-started requires Docker; global-setup permission example uses
  live `policies` deny entries instead of dead `permissions` denies; theming
  docs cover GTK4-only app appearance/header bar and the COSMIC writer; TODO
  closes stale LibreOffice, asset packaging, and v0.67.0 release items while
  keeping Niri, Raffi launchers, FeralOS APKBUILD, upstream proposal, and
  advisory backlog.

## [0.67.0] — 2026-12-17

### Added

- Full third-party license-text bundle in `THIRD-PARTY-NOTICES.md`:
  328 crate license files plus 59 standard SPDX fallback texts, 190 unique
  texts (~682 KiB), deterministic, included in binary tarball, release asset,
  and Nix package; release smoke verifies representative texts and fallback
  attribution.
- LibreOffice theming target (`libreoffice`, 21st destination): marker-owned
  XML block in native and Flatpak `registrymodifications.xcu` defining and
  selecting the `desktop-settings-ashell` ColorScheme with real XCU items,
  foreign XML/comments preserved, idempotent/atomic/backup-safe tests.
- System feature configuration in root-owned
  `/etc/desktop-settings/config.yaml` (`features:` booleans for ashell, niri,
  greetd, regreet, veila, stasis, raffi, awww_session, legacy_awww, theming,
  applications; all default true except `legacy_awww` false). Missing files use
  safe defaults; real-path loads enforce regular/non-symlink/1 MiB/no-group-
  world-writable/root-owned semantics, explicit overrides keep the non-owner
  checks, invalid YAML returns a clear error and fails closed with all gated
  features disabled (surfaced in Settings), and line-preserving updates keep
  comments, ordering, unknown features, and nested/top-level customizations.
  Direct atomic/backup apply is used for writable paths and the pkexec helper
  for `/etc`; the privileged
  helper accepts `--component settings` targeting
  `/etc/desktop-settings/config.yaml`, validates YAML, allows missing-original
  creation, writes new files `0640`, preserves existing modes, and rejects
  symlink/non-regular targets. The polkit policy text covers system feature
  configuration; `assets/desktop-settings-config.yaml` is the commented default
  packaging asset wired into tarball, Nix, and FeralOS APKBUILD. See
  `docs/system-settings.md`.
- Always-visible GUI Settings section listing all known features with
  labels/descriptions (en-US/it-IT), system config path, load error display,
  Reload, Save behind the confirmation window with worker pending/error/notice
  states, and post-save detection/sidebar/theming refresh without restart
  (switching to Overview if the active section becomes disabled; accessible
  even when all features are disabled).
- CLI parity: `dsctl settings show [--json]` and
  `dsctl settings set <feature> <true|false>`, plus global `--settings-config
  PATH` overrides (also on the GUI and `PathOverrides`/`ConfigPaths`, never an
  environment variable) with unknown-feature/bool validation.

### Changed

- Removed the `DESKTOP_SETTINGS_LEGACY_AWWW` environment variable and
  `legacy_awww_enabled`; legacy awww/Niri is enabled only by
  `features.legacy_awww: true`. All component and section features are gated
  by the YAML flags: disabled features hide GUI sections, make components
  unavailable, and make CLI commands (`show`, `validate`, `set`, `item`,
  `apply`, `reset`, `theming`, `apps`, `awww`, `awww-session`) refuse with
  clear messages while raw detection still reports binaries and `detect` shows
  disabled availability. Existing legacy tests use settings-config fixtures.
  Coverage docs, README, PROJECT, TASKS, and TODO updated.

### Fixed

- Stasis validator now bounds value/block/variable nesting (depth 64), detects
  duplicate keys in linear time with ordered sets, and never echoes resolved
  `$env` values in diagnostics. Its CLI opens the main path non-blocking with
  `O_NONBLOCK|O_CLOEXEC` and checks regular-file/size via `fstat` so FIFOs fail
  fast.
- Veila validator caps includes at 64 entries and 4 MiB cumulative layer bytes,
  deduplicates canonical paths, confines theme/include targets under the
  canonical config root (rejecting absolute external includes, traversal, and
  symlink escapes while keeping relative/absolute in-root includes valid),
  opens main/layer files non-blocking (`O_NONBLOCK|O_CLOEXEC`, layers add
  `O_NOFOLLOW`) before `fstat` regular/size checks, and stops echoing included
  values in diagnostics.
- Theming/wallpaper HOME validation rejects `/`, canonical `/`, and non-normal
  components such as `/./` or `..`; the awww-session marker uses `0700` parent
  dirs, a `0600` `O_NOFOLLOW|O_CREAT|O_APPEND` marker checked regular via
  `fstat`, and marker/HOME errors are surfaced consistently by CLI and GUI.
- CLI fail-closed parity: `dsctl show` for Ashell/Niri/Veila/Stasis checks
  component/validator availability and `dsctl theming status|show|apply`
  requires the Ashell component plus `ashell-validate` like the GUI.
- Theming apply validates and normalizes snapshot colors/labels/cursor/icon/
  radius/weight/scale at the public boundary, escapes Wezterm Lua and RON
  strings, rejects newline/`=` in INI/env values, preserves `WEZTERM_CONFIG_FILE`
  configs, preserves `user.js` comments/inline suffixes, and covers Konsole
  determinism.
- awww-session picker resets directory/entries and stale errors from the
  current path or home, renders errors with `awww-session-error`, and surfaces
  marker failures.
- Nix flake source filtering mirrors `.gitignore` secret/temp patterns,
  installs generated `THIRD-PARTY-NOTICES.md` in `share/doc/desktop-settings`,
  and metadata records both GPL-3.0-or-later and GPL-3.0-only components; the
  generated notice bundle now embeds full license/copyright texts with
  SHA-256 deduplication and SPDX fallbacks, verified by release smoke tests.

## [0.66.0] — 2026-12-17

### Changed

- Legacy awww/Niri startup-entry integration is disabled by default as if
  `awww` were absent: legacy detection, the legacy GUI wallpaper section, and
  `dsctl awww` require `DESKTOP_SETTINGS_LEGACY_AWWW=1`; without it
  `dsctl awww` refuses with a clear opt-in message. All legacy code and Niri
  entry rewriting remain intact behind the opt-in.
- Theming completeness: COSMIC now writes the user RON theme/mode tree
  directly under `~/.config/cosmic` without git dependencies; Wezterm creates
  its marked `wezterm.lua` only when no user config exists; Thunderbird
  profiles join Firefox; KDE also writes Konsole scheme/profile and
  `konsolerc`; Qt6 writes OBS Studio themes; GTK writes prefer-dark; Electron
  covers Flatpak Logseq; existing LibreOffice `registrymodifications.xcu` stays
  preserved with no safe merge (deferred). Coverage docs and CLI tests expect
  COSMIC and Wezterm written.
- Pinned Ashell upstream metadata to tag `0.12.1` (commit
  `b5302b1fa813e83036728fdfa782498041a8d545`, `src/config.rs` sha256
  `2409b7935b55858f1f3eea009ee229ef365080c36ca567c64575e8e1d125d773`) in
  `UPSTREAM.toml`, NOTICE, README, docs, coverage, state, handoff, and
  milestones; schema/About version is `0.12.1`.
- Re-synced `ashell-validate`, the hand-written `AshellValues` model, GUI/CLI
  forms, fixtures, and negative tests to tag `0.12.1`: post-tag-only
  `keyboard_locks`, `settings.wifi_password_agent`, media `Cover`/
  `CoverAndText`, and builtin `Minimap`/`KeyboardLocks` modules are removed;
  `notifications.history_limit` stays clamped but is not raised to
  `toast_limit`.
- Corrected the FeralOS shipped `ashell-config/config.toml` for tag syntax:
  `appearance.bar.surface = "solid"` replaces the invalid surface table and
  `appearance.bar.radius = "lg"` (16 px upstream default) replaces
  `radius = 16`; APKBUILD sha512 and pkgrel 8 are refreshed. No other invalid
  fields were found.

### Added

- Standalone mandatory validators `src/veila-validate` (`veila-validate`,
  Veila `0.6.0` schema) and `src/stasis-validate` (`stasis-validate`, FeralOS
  Stasis `1.6.3` schema plus forward-compatible reference `1.7.0` lid/game
  keys). Both share the `ashell-validate` CLI contract (`<path> [--json]`,
  `--version`, bounded 1 MiB UTF-8 reads, exit `0/1/2`, JSON
  `{valid,errors,warnings}`), with Veila theme/include layering and color/
  enum/idle checks, Stasis strict RUNE parsing/schema validation, upstream
  fixtures, FeralOS/upstream examples, real-validator integration tests, and
  attribution plus `docs/validators.md`.
- Veila and Stasis detection now records `veila-validate`/`stasis-validate`;
  their sections require the component binary and validator (missing validator
  hides the section and fails validate/apply closed). Core, CLI
  `validate|set|item|apply`, and GUI Validate/Apply run the validators through
  bounded subprocesses with private temp files, timeout/process-group cleanup,
  and config-relative `--base-dir` for Veila drafts. Release tarballs, smoke
  checks, `verify.sh`, the Nix flake install check, and the FeralOS
  `desktop-settings` APKBUILD install the new binaries. `stasis-validate` is
  GPL-3.0-only (Stasis derivative, separate binary aggregate); `deny.toml`
  allows that license.
- FeralOS awww-session wallpaper flow (default when `awww` is on `PATH`,
  independent of Niri and the legacy opt-in): `FeralOS awww` GUI sidebar
  section with image path/picker, confirmation, pending/error/notice states,
  worker execution of only `awww img -- <canonical path>`, and best-effort
  creation of the empty `~/.config/wayle/.wallpaper-seeded` guard marker; it
  never edits Niri config or startup entries. CLI parity:
  `dsctl awww-session --image PATH [--json]` with path validation, runtime
  errors, marker creation, and exit codes. Core detection, marker helper,
  fake-awww GUI/CLI/core tests, and en-US/it-IT keys added.
- FeralOS shipped Ashell `config.toml` regression fixture with validator and
  typed-model tests, plus negative fixtures for post-tag-only fields and media
  formats.

### Fixed

- Niri draft validation now resolves relative top-level `include` paths
  against the original config file's directory inside the private `0700/0600`
  temporary validation copy, leaving the original config and included files
  untouched and preserving timeout, process-group, and output limits. Nested
  and absolute includes (including FeralOS `/usr/share/niri/base.kdl`),
  paths with spaces/quotes, and invalid included content are covered by core,
  CLI, and GUI tests; `dsctl validate niri --config`, `--data` with `--config`,
  and CLI/GUI apply pass the config path as the include base.

## [0.65.0] — 2026-12-17

### Added

- Core uniform theming backend (`desktop-settings-core::theming`) adapted from
  Ursine: reads the Ashell `[appearance]` colors, fonts, weights, scale, and
  radius tokens (with Ashell defaults, dark/light detection, derived
  secondary/surface/outline/muted colors, and invalid-value rejection) into
  typed snapshot/status/report types. Propagates to GTK3/4/2, Qt5/6, KDE,
  Flatpak, environment.d, Firefox, VSCodium, Alacritty, Kitty, Ghostty, Foot,
  Cava, Electron, and galculator with marker-protected atomic writes, backup
  rotation, home containment and symlink rejection, per-target results, and
  the three-button minimize toggle. Wezterm stays report-only (no safe merge
  point); COSMIC reports unavailable/skipped because cosmic-config and
  cosmic-theme are git-only dependencies disallowed by `deny.toml`. Ashell
  config remains read-only; GUI and CLI parity are added below.
- CLI theming parity: `dsctl theming status|show|apply` with optional
  `--config` Ashell override, `--json` output, `--show-minimize true|false`
  and `--no-minimize` alias, per-target reports, exit `2` for palette/parse/
  config/HOME errors, exit `1` when target results fail, and validated
  non-root HOME confinement. The Ashell config stays read-only.
- GUI Theming section visible with the Ashell component: inactive/missing
  config state, palette swatches and values, fonts, dark/light mode, target
  availability rows, Show minimize toggle, Reload, confirmation-gated worker
  Apply with pending/stale handling and per-target reports, and en-US/it-IT
  catalog keys/tests. Loading, Reload, Ashell Reload, and successful Ashell
  Apply refresh from the persisted file (drafts are ignored until applied).
- Global GUI theme from Ashell colors: core snapshot colors convert to an iced
  custom `Palette` (`background`, `text`, `primary`, `success`, `warning`,
  `danger`) applied through `App::theme` to every window and widget, with
  derived extended colors keeping sidebar/button styles readable and
  `Theme::Dark` fallback when unavailable/invalid. Docs, NOTICE, and
  UPSTREAM.toml record the Ursine attribution plus intentional COSMIC
  unavailable and Wezterm report-only limits.

## [0.64.2] — 2026-12-17

### Fixed

- Format `flake.nix` according to Alejandra (`toolingDirs` inline list
  spacing), fixing the Nix lint workflow stage.

## [0.64.1] — 2026-12-17

### Fixed

- Bounded subprocess execution retries `ETXTBSY` briefly after just-written
  helper scripts, fixing Nix-sandbox wallpaper test flakiness while keeping
  timeouts/process-group cleanup unchanged.

## [0.64.0] — 2026-12-16

### Added

- Advisory review-by date gate (`scripts/advisory-review-check.sh` with
  self-test): Reviewed 2026-12-16, review by 2027-06-15. Rationale recorded
  for ignored advisories: lru panic-safety mitigated by release
  `panic = "abort"`; ttf-parser unmaintained with no patch; paste via metal is
  Apple/target-only. Advisory scans stay report-only.
- Release compliance: deterministic binary tarballs (sorted members, fixed
  mtime, numeric root ownership/modes, `gzip -n`), normalized deterministic
  CycloneDX SBOM refs/timestamps/serials, generated compact
  `THIRD-PARTY-NOTICES.md` tarball member plus separate release asset, and
  GitHub build provenance attestations via pinned
  `actions/attest-build-provenance` v4.2.2. Package smoke verifies
  determinism and the notices asset.
- `.dockerignore` excludes VCS data, artifacts, references, env files, keys,
  credentials, and local agent tooling. `.gitignore` covers profiling,
  session, credential, and OpenCode package outputs while keeping
  `.env.example` and tracked `docs/coverage/`. Nix source filtering excludes
  `.agents/`, `.agent-memory/`, `.opencode/`, `.opencode-agents-version`,
  `skills-lock.json`, `references/`, and `opencode.json`; NOTICE states the
  public repo tracks local tooling while release/Nix sources exclude it.
- Pre-commit/PII scanner self-tests cover NUL/binary blobs, staged files
  deleted from the worktree, newline filenames, multi-token allowlisting,
  `.opencode`/`.agents`, and deleted-worktree index fallback.

### Changed

- Pre-commit secret scanning reads staged index blobs with `grep -a -nEi`
  (binary/NUL-safe), keeps NUL-safe loops, no longer skips staged files
  missing from the worktree, and fails closed if a staged blob is unreadable.
- PII scanner scans binary/NUL content with `grep -a`, includes
  `.agents/`/`.opencode/`, evaluates allowlist entries per token via
  `category:sha256`, skips only the repository git email token, reports only
  `file:line:category` without raw PII, and fails closed on scan errors.
- `opencode.json` pins `opencode-rules@2.0.0` and removes the wildcard allow
  permission so the base `.env` ask policy applies, and adds an
  `external_directory` ask rule. Update/global setup docs reference the pinned
  plugin and note release/Nix tooling exclusions; repo setup docs no longer
  point to excluded session-memory paths.
- CHANGELOG removed old pre-0.1.0 `Unreleased — date` harness history;
  docs-check now enforces a single leading `## [Unreleased]`, strict release
  heading format, strictly descending versions, and newest-first dates.
- State, handoff, README, and PROJECT align on daemon-free wording, released
  v0.63.0 versus pending round-3 work, partial Niri/Raffi coverage, the
  system-musl overlay/sysroot copy, and Nix workflow gating behavior. Detached
  GPG/cosign signing of tags/checksums and vendored full license texts remain
  documented deferrals; compact third-party notices are generated.

### Fixed

- Review round 3 blockers: synchronize the Niri form and draft around awww
  apply/remove so newer edits during async validation or apply keep wallpaper
  entries and other edits; always run awww runtime after a persisted apply,
  re-check and validate even when the image is already recorded, clear/reconcile
  pending awww state on non-awww applies, aborts, and detection refreshes, and
  surface stale-abort errors. Require `TomlRenderCache` baseline identity
  matching and validate values before unchanged fast paths so invalid unchanged
  greetd/ReGreet/Veila values and stale caches fail. Harden private upload
  checks (group/world-writable files, hard links, parent owner/mode), replace
  privileged apply writes with `write_if_unchanged`, and use random validation
  temp directory suffixes.
- Review round 3 GUI state fixes: validation cache keys include validator file
  identity and keep one bounded entry per component, stale validation cannot
  display a valid result over a form error, and replacing a validator at the
  same path invalidates validation/apply cache entries. Close/quit/DiscardAndQuit
  refuse to exit while background workers are pending. Raffi addon failure
  rollback restores the old draft only when the toggled draft is still current,
  and custom-module delete confirmations are pinned to a list generation.

## [0.63.0] — 2026-12-16

### Changed

- GUI performance and responsiveness pass: validation subprocesses, in-process
  validation parses, component apply file I/O/fsync, privileged pkexec applies,
  awww runtime updates, and Applications writes now run as worker operations
  delivered through iced Tasks instead of blocking `update()`. Per-component
  pending state disables duplicate Validate/Apply/Reload/Reset/Awww actions,
  associates results with their component and draft, aborts stale validation
  snapshots if the draft changes, keeps newer edits dirty after an in-flight
  apply, and preserves validation-report caching, mandatory validation,
  external-change guards, and overwrite confirmation. Draft rendering is
  coalesced/debounced and flushed deterministically before Validate/Apply and
  accessors so rapid edits avoid per-keystroke full config re-renders while
  invalid-input errors remain retained; covered by slow-validator,
  deferred/threaded executor, stale-draft, overwrite-confirmation,
  Apps-write, and debounce/flush tests. Ashell, Veila, greetd, and ReGreet
  forms now cache the serialized baseline `DocumentMut` via
  `TomlRenderCache`/`apply_cached`, avoiding old-value serialization and
  parsing on every draft render while rebuilding the cache on reload,
  draft replacement, and apply; covered by model parity tests and GUI
  edit/reload/external-apply/language/component-switch cache tests.
- Fluent catalogs now parse and install once per locale into shared concurrent
  bundles, so repeated translator creation and language switches reuse safe
  cached state without changing output or fallback; PATH detection splits
  `PATH` once and resolves all binaries in one pass with unchanged precedence
  and missing-binary behavior. Covered by thread-sharing and PATH-parity tests.
- The CI workflow restores bounded Cargo registry index/cache directories
  under `artifacts/cargo-home` using pinned `actions/cache` commit
  `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` (v6.1.0), keyed by `Cargo.lock`,
  `ci/Containerfile`, and `rust-toolchain.toml`, and makes the image build
  explicitly non-pushing; the release workflow stays cache-free to avoid cache
  poisoning of published artifacts. Dev/test profiles disable dependency
  debuginfo while keeping workspace debug and release settings unchanged;
  `cargo-geiger` stays per-crate because 0.13.0 rejects virtual workspace
  manifests, and release LTO/linker settings remain unchanged pending
  benchmarks.

## [0.62.0] — 2026-12-16

### Changed

- Low-risk performance pass: shared TOML readers parse typed values without cloning the lossless document; unchanged TOML and Veila applies return source before serialization or validation round-trips; validation polling backs off from 1 ms and ephemeral validation drafts skip fsync while privileged uploads and atomic writes stay durable; empty-argument Fluent formatting skips argument allocation; GUI startup resolves paths and preferences once and the test constructor skips the Niri version probe; CLI localizes only `detect`; dev/test profiles use `debug = 1` with release settings unchanged.
- GUI performance pass: Apps view caches discovered entries, effective mimeapps defaults, role options, MIME-to-app indexes, lowercased search rows, and filtered page indices, reloading on open/refresh/reload/write; Veila caches its JSON tree and static path tokens with direct row lookups; Niri, Ashell, and Raffi list views borrow cached rows instead of cloning full vectors; GUI validation reports are cached by component, exact draft bytes, and detection identity and reused across repeated validation and overwrite confirmation while edits, reloads, and detection changes invalidate the cache and external-change checks remain intact.

## [0.61.1] — 2026-12-16

### Fixed

- Privileged-helper setuid/setgid tests tolerate Nix sandbox `EPERM` when
  setting special mode bits, so Nix flake checks pass while the rejection
  logic remains covered where mode changes are permitted and via helper
  validation.

## [0.61.0] — 2026-12-16

### Added

- `dsctl item … update` accepts repeatable `--clear <KEY>` to remove top-level
  item keys; Niri recent-windows binds now round-trip all three
  `hotkey-overlay-title` states (`absent`, explicit `null`, and string) across
  model, CLI, and GUI. The GUI exposes a `default`/`null`/`custom` title mode
  control alongside the title input.

### Changed

- Release binary tarballs now use numeric root ownership (UID/GID 0) and fixed
  `0755`/`0644` modes, with per-member ownership/mode assertions; source
  tarballs use fixed modes and exclude `.agents/`, `.agent-memory/`,
  `.opencode/`, `.opencode-agents-version`, `skills-lock.json`, and
  `references/` via `.gitattributes`; README installs root:root files and
  verifies helper/policy ownership; a package smoke test runs in the gate.
- Upstream metadata now records the pinned ashell release schema across
  `UPSTREAM.toml`, schema constants, README, NOTICE, docs, coverage, and
  state. The upstream drift workflow builds and runs the hardened non-root CI
  image; artifact directories use owner-only `0700` modes; `nix.yml` no longer
  accepts flake config; `docs-check.sh` validates state status,
  handoff/MILESTONES release versions, and CHANGELOG headings.
- CI image overlays musl, musl-dev, and musl-utils `1.2.6-r7` from
  edge/main for CVE-2026-107891 (Alpine 3.24 base still shipped `1.2.6-r3`);
  `Cargo.lock` updates `owned_ttf_parser` `0.25.1` to `0.25.3` and
  `ab_glyph` `0.2.32` to `0.2.33` (the compatible release requiring 0.25.3).
- `dsctl apply --data` keeps object deep-merge for partial documents, but an
  explicit empty object `{}` clears that map/object and map-valued fields
  (Stasis `profiles`, ReGreet `env`, Ashell icon/label maps) replace wholesale;
  per-item `update --data` keeps partial merging.
- Documentation covers the new CLI/apply semantics, Raffi YAML flow-map
  handling, TOML inline-table set behavior, awww persistence order, and Niri
  title states.

### Fixed

- `scripts/upstream-check.sh` downloads pinned files to files under
  `artifacts/` and hashes the preserved bytes instead of stripping trailing
  newlines with command substitution; `--self-test` proves the
  newline-preserving file hash differs from the stripped hash.
- State/handoff/MILESTONES/CHANGELOG cleanup: removed the duplicate `0.53.0`
  changelog date, updated stale Unreleased milestones with `v0.60.0`, fixed
  PROJECT acceptance checkboxes/status, replaced stale CONTRIBUTING patch-series
  text and pinned-edge claims, and refreshed docs/state after the non-root
  builder change.
- Raffi YAML section headers with trailing comments (`general: # General
  settings`) are located by key and colon, preserving comments. Empty inline
  mappings (`addons: {}`, `theme_colors: {}`, `preview: {}`) and null headers
  normalize to block mappings with comments intact when children are inserted;
  non-empty flow mappings are rejected clearly at parse and edit instead of
  writing invalid YAML.
- Raw CLI `set` for Ashell, greetd, and ReGreet preserves item decorations and
  trailing comments and edits nested TOML inline tables keywise through
  `as_table_like_mut`, keeping unknown keys intact.
- `dsctl awww --image` validates and persists the Niri startup entry first,
  aborts before `awww img` on validation or external-change failures, always
  runs the runtime update when the config already records the image, and
  reports runtime failures after persistence as partial state.
- Niri wallpaper startup repair appends the image path to malformed entries
  such as `awww img` (and option-only commands) instead of replacing `img`
  and corrupting the command.

### Security

- Container artifact precreation uses owner-only `0700` modes instead of
  world-writable permissions; the upstream drift workflow runs the built CI
  image as the host UID/GID with a read-only rootfs, dropped capabilities,
  no-new-privileges, and tmpfs `/tmp` instead of root plus runtime `apk add`.
  Source release archives omit undeclared third-party agent/skill tooling and
  local reference checkouts.
- Privileged helper copies (`desktop-settings-privileged` or the fixed
  `/usr/libexec/desktop-settings-privileged` path) now detect helper mode
  from the running executable path before normal clap dispatch and allow only
  the exact hidden `privileged-apply` command shape. Every other subcommand
  and flag (`set`, `apply`, `reset`, `validate`, `awww`, `--help`, `--version`)
  is rejected before any file operation.
- Privileged helper validation now rejects setuid/setgid mode bits and file
  capabilities (`security.capability`), and the production helper requires
  both real and effective uid 0 before trusting `PKEXEC_UID`.
- Atomic writes set the temporary file mode through the open descriptor
  (`fchmod`) before writing and use unpredictable temp names from
  `rustix::rand`; non-overwrite applies recheck the target content immediately
  before rename.
- Backup creation now uses a bounded, no-follow regular-file read, rejecting
  FIFO, symlink, socket, and oversized backup inputs without blocking.
- greetd and ReGreet parsing now enforces strict semantic validation in CLI,
  GUI, apply, and privileged helper paths: empty/default-only files,
  missing required greetd `terminal`/`default_session` sections or fields,
  invalid `terminal.vt` types/ranges/keywords, invalid ReGreet enums,
  durations, alignments, ranges, command arrays, and unsafe control or
  line/format separator strings are rejected. Unknown keys remain preserved
  for lossless edits.
- Stasis validation rejects reserved `ac`/`battery`/`end` action and profile
  names, newlines/colons, duplicates, fieldless custom action blocks, and
  profiles that would disappear on parse; every action name is checked before
  rendering default, profile, `ac`, and `battery` containers. Empty CLI
  profile adds default to `mode "overlay"`, and apply reparses and verifies
  managed value round-trips.
- Niri KDL rendering escapes U+2028/U+2029 and Unicode bidi/format controls,
  reparses rendered output, and normalizes raw unsafe separators in untouched
  strings. Stasis regexes reject trailing backslashes before rendering.

## [0.60.0] — 2026-12-16

### Changed

- `ci/Containerfile` no longer runs as root: the Rust toolchain installs
  under `/opt/rustup` and `/opt/cargo`, a non-root `builder` user
  (UID/GID 1000) owns the runtime, and the image defaults to `USER builder`.
- Makefile and GitHub CI/release containers pass the host non-root UID/GID
  and set `RUSTUP_HOME=/opt/rustup`; mounted `artifacts/` stay host-owned and
  existing read-only-rootfs, tmpfs, capability-drop, and no-new-privileges
  hardening is unchanged.

## [0.59.1] — 2026-12-16

### Fixed

- CI and release workflows pre-create world-writable `artifacts/home`,
  `artifacts/cargo-home`, and `artifacts/dist` before starting the
  capability-dropped container, fixing `mkdir: Permission denied` on
  GitHub-hosted runners where the checkout is owned by a non-root user.
- `make build/check/fmt/upstream-check` pre-create writable artifact
  directories with the same rationale.

## [0.59.0] — 2026-12-16

### Added

- Veila color fields now support lossless string (`#RRGGBB`, `#RRGGBBAA`,
  `rgb()`, `rgba()`) and integer `[r,g,b]`/`[r,g,b,a]` array representations
  with syntax, bounds, finite-alpha, and control-character validation. The
  original representation is preserved across reads and applies, and CLI
  `set veila` accepts TOML arrays.
- Closed-enum validation for all Veila enum fields in the model, read, apply,
  CLI, and GUI dropdowns, with clear rejection of unsupported values.
- Model, CLI, and GUI tests for RGB array/string round-trips, representation
  preservation, comments/unknown keys, accepted enum values, and invalid
  color/enum rejection.

## [0.58.0] — 2026-12-15

### Added

- Niri 25.11 `recent-windows binds {}` support with typed
  `NiriRecentWindowBind` model, lossless KDL read/apply, per-bind comment and
  property preservation, explicit empty-block distinction from an absent binds
  block, and validation for modifier/keyboard keys, duplicates, scope, filter,
  and actions. Unsupported standard bind properties (`repeat`, `cooldown-ms`,
  `allow-when-locked`) and unknown bind forms remain untouched.
- CLI parity for recent-windows binds: per-item
  `item niri recent-windows-binds add|update|delete|move` keyed by key, with
  item JSON for key/action/scope/filter/allow-inhibiting/hotkey-overlay-title
  and rejection of invalid/duplicate keys and unsupported properties.
- GUI recent-windows binds list editor with add/update/delete/move controls
  for key/action/scope/filter/allow-inhibiting/title, English and Italian
  labels, and invalid-input retention tests.

## [0.57.0] — 2026-12-15

### Added
- Niri 25.11 per-output and per-workspace `layout {}` override blocks with the
  shared `NiriLayoutPart` model, parser, validation and lossless KDL applier.
  Workspace overrides reject `insert-hint` and
  `empty-workspace-above-first`; untouched overrides, unknown nodes and
  comments stay preserved.
- CLI parity for layout overrides: per-item JSON through
  `item niri outputs|workspaces add|update`, nested scalar paths
  `outputs.<name>.layout.<field>` and `workspaces.<name>.layout.<field>` for
  every layout-part field including gradient subfields, and negative
  validation for workspace-forbidden fields. `set` also accepts negative
  scalar values such as `-5`.
- GUI controls and English/Italian catalogs for output and workspace layout
  override fields, with clear-override actions and invalid-input retention.
- Model, CLI, GUI, i18n and real `niri validate -c` tests for parsed values,
  preservation and workspace rejection.

## [0.56.0] — 2026-12-15

### Added

- Release binary tarballs now include `NOTICE` and `UPSTREAM.toml`, release
  workflows publish a `git archive` source tarball with sha256 and CycloneDX
  SBOMs, and the release body links the source archive. Nix installs
  `README.md`, `LICENSE`, `NOTICE`, and `UPSTREAM.toml` under
  `share/doc/desktop-settings/`.
- Release workflow validates the tag against `Cargo.toml` and `CHANGELOG.md`,
  rejects a dirty tag, scopes `contents: write` to the publish job, and
  `upstream.yml` scopes `issues: write` to its check job.
- `scripts/release-package.sh` asserts staged files, tarball contents, and
  binary `--version` output; `scripts/duplicates-gate.sh` gains a self-test.
- `scripts/pii-scan.sh` supports `--staged`, uses a NUL-safe tracked-file
  loop, and keeps temp files under `artifacts/`; the pre-commit hook scans
  staged blobs NUL-safely.

### Changed

- Container runs in the Makefile and CI/release/upstream workflows now use
  read-only source mounts, read-only rootfs with tmpfs `/tmp` where feasible,
  `--cap-drop=ALL`, and `--security-opt=no-new-privileges`; `make fmt` formats
  through a container copy under `artifacts/`. The privileged-helper ownership
  test covers the direct owner rule when capabilities prevent `chown`.
- Duplicate-crate gate now pins exact `crate version` rows and fails on version
  drift, unknown crates, and stale entries; deny license config prunes unused
  licenses, denies unused allowances, and covers both musl release targets.
- Upstream maintenance docs now describe the checksum/manual-review check
  instead of unimplemented field diffing; README, ROADMAP, TASKS, coverage,
  ADR note, and handoff/state reflect v0.55.0 status.
- Derived `src/ashell-validate/config.rs` and ported
  `tests/ashell-validate/upstream.rs` now carry SPDX and upstream attribution
  headers; `NOTICE` describes the derived parser and tests.
- `.gitignore` covers common key and credential files; `.info-scan-allow`
  records benign documentation false positives with reasons; PII scanner scope
  is documented as email and phone only.

### Fixed

- README status double comma; stale v0.3.0 status, Veila partial status, and
  obsolete upstream field-diff claims in docs.

## [0.55.0] — 2026-12-15

### Fixed

- GUI form inputs now keep the previous valid value when parsing fails, show a
  visible form error, block Apply, and clear the error after valid recovery.
  This covers Ashell raw-TOML and numeric fields, Raffi and Stasis numeric
  fields (including Stasis action numbers), ReGreet `widget.clock.label_width`,
  and error propagation for every form component.
- Ashell keyboard layout labels now use one comma-separated `name=label`
  format for display and parsing, with validation and duplicate checks so
  multiple labels round-trip through the GUI.
- awww apply and remove validate and persist Niri before changing the runtime
  wallpaper; invalid drafts show an error without running `awww`, external
  changes open the overwrite confirmation and defer runtime updates until
  confirmation, and failures after persistence report the partial state.
- Raffi addon toggles propagate the Apply task, report validation failures
  visibly, and restore the previous draft and form state instead of leaving an
  inconsistent toggle.
- Removed the dead Niri text-handler branch for animation off boolean fields.

## [0.54.0] — 2026-12-15

### Fixed

- Raffi YAML parsing now uses `yaml-rust2` to validate the full document and
  reject malformed YAML, multiple documents, non-mapping roots, and invalid
  managed field types. Every applied draft is reparsed and checked to preserve
  the managed values before it is returned.
- `dsctl set raffi` routes all managed general, nested, list, and addon paths
  through the typed Raffi model. Unknown paths and control characters
  (including U+2028/U+2029) fail, and block-list updates replace stale items
  instead of leaving old lines behind.
- Raffi YAML edits infer the document indentation step instead of assuming two
  spaces, preserving four-space documents for general scalars, nested
  `theme_colors`/`preview` tables, `fallbacks`, `main_view`, web searches, and
  addon toggles without duplicate keys.

## [0.53.0] — 2026-12-15

### Security

- RUNE and YAML string renderers escape backslash, quotes, newline, tab, and
  carriage return for round-trip parsing, and reject NUL, ESC, other C0/C1
  controls, DEL, and Unicode line/paragraph separators (U+2028/U+2029).
  Stasis regex tokens keep backslash patterns intact and reject embedded
  double quotes with a clear error; YAML scalars that are ambiguous
  (`true`, `null`, numbers, leading indicators, `#`, whitespace, `foo: bar`)
  are quoted, including flow-list items.
- `dsctl apply --data` and `dsctl item … update/add` now reject unknown JSON
  keys with exit code 2 and the ignored key path instead of silently dropping
  typos; flattened Stasis profiles and Veila visuals are validated against
  their full typed schemas while on-disk reads remain permissive.

### Fixed

- Stasis RUNE, Raffi YAML, addon, web-search, and mimeapps edits preserve
  CRLF line endings and reject mixed or bare-CR files instead of silently
  rewriting them to LF.
- Stasis profile delete plus add no longer treats unrelated profiles as a
  rename when bodies differ; only identical-body renames preserve comments and
  unknown blocks, while replacement inserts a clean profile.
- Editing a managed key inside a TOML inline table now merges keywise and
  keeps unknown entries and decorations/comments for Ashell, ReGreet, and
  Veila instead of replacing the whole table.

## [0.52.0] — 2026-12-15

### Fixed

- Niri GUI scalar clearing now uses a full-state apply contract: clearing text,
  number, curve, shader, colour or gradient controls changes the draft and
  removes the reparsed key, while the partial model contract remains available
  for patch-style callers.
- Niri keybind action arguments preserve typed KDL values (integers, floats,
  booleans, null and strings) through reads, matching, rewrites, JSON, CLI and
  GUI editing instead of stringifying and truncating positional arguments.
- Niri spawn-at-startup, switch-events, ignored DRM devices and preset sizes
  reconcile existing KDL nodes node-by-node; untouched entries keep comments
  and named properties byte-for-byte.
- `dsctl item niri outputs|environment|workspaces move` now reorders the
  written KDL nodes from the desired list order while preserving unmanaged
  nodes relative positions.
- Niri gesture GUI and CLI expose all four edge trigger fields (view and
  workspace `trigger-width`/`trigger-height`); parsed model tests cover the
  model fields and upstream validator limits remain documented.

## [0.51.0] — 2026-12-15

### Security

- Privileged greeter writes stage uploads in a private `0700` directory with
  `0600` files and RAII cleanup. The helper requires a valid `PKEXEC_UID`,
  opens uploads with `O_NOFOLLOW`, verifies regular file, owner, and 1 MiB cap
  on the opened descriptor, and redacts TOML parse errors. New privileged
  greetd files use `0600`; existing modes stay unchanged.
- Validator subprocesses run in their own process group. Timeouts terminate
  descendants and return without joining blocked output readers; wait errors
  kill and reap the child.
- Config, preferences, desktop-entry, and mimeapps reads are bounded to 1 MiB
  regular files. Application discovery ignores relative XDG environment paths,
  directory symlinks, loops, and oversized entries. awww calls canonicalize
  image paths to regular absolute files and pass `--` before the path.

### Fixed

- Backup pruning only matches regular files named
  `<file>.desktop-settings-backup-YYYYMMDDTHHMMSS[-N]`; prefix-colliding files,
  directories, and symlinks are preserved.
- Locale resolution now honors `LC_ALL` before `LC_MESSAGES` and `LANG` in the
  library, CLI, and GUI startup paths.

## [0.50.0] — 2026-12-15

### Security

- Privileged greeter writes now use the fixed root-owned helper
  `/usr/libexec/desktop-settings-privileged` with the
  `org.desktop-settings.privileged-apply` polkit action. The GUI and CLI no
  longer resolve `dsctl` next to the current executable. The release tarball
  and Nix package install the helper copy and policy; a missing, symlinked,
  non-root-owned, non-executable, or group/world-writable helper fails closed
  with an installation hint.

## [0.49.0] — 2026-12-15

### Fixed

- Niri GUI spring text edits parse before mutating so invalid or empty input
  leaves existing spring/easing values unchanged.
- Niri spring timing can be cleared explicitly from CLI
  (`animations.<group>.spring` with empty/`none`/`null`) and GUI clear-spring
  buttons, allowing a switch back to easing while mixed spring+easing states
  remain rejected.
- Niri typed JSON uses canonical `in` and `mode_custom` keys only, fixing
  duplicate-field failures when updating existing gradient or output items;
  redundant output custom fields and the dead GUI field variant are removed.
- Editing an unmodeled Niri gradient slot with children/stops is rejected
  instead of overwriting the existing node, and unmodeled gradients stay
  untouched on unrelated edits.
- Niri cubic-bezier y1/y2 enforce the upstream `i32` range as `f64`.
- Window-rule gradient-to-color conversion defers empty-group cleanup so border
  and focus-ring comments are preserved.
- Niri CLI modeline string adds parse shell-style quoting and keep the
  fixed 11-token requirement, so quoted polarity tokens such as `"-hsync"` work.
- Niri coverage notes document that gradient color syntax validation depends on
  the external `niri validate -c` validator.

## [0.48.0] — 2026-12-15

### Added

- Stasis profile CLI parity: `dsctl item stasis profiles rename` rewrites the
  profile header in place while preserving body comments, unknown fields, and
  unknown blocks; `--profile <name>` scopes per-item CRUD for all six list
  knobs and desktop/`ac`/`battery` action blocks; `profiles add` without
  `--data` defaults to `mode "overlay"`.
- Stasis GUI profile name editing uses a local buffer committed on Enter or
  the Rename button, with visible invalid/duplicate errors; action name edits
  validate identifiers and duplicates.

### Fixed

- Stasis RUNE parser retains mode-only profiles; adding or renaming a profile
  to an existing unknown top-level block name is rejected without duplicating
  blocks.
- Stasis GUI render/apply errors surface in the form, invalid initial source
  bytes are preserved and block Apply, and `form_error` covers all component
  forms so parse errors block writes.
- The fake `niri` test validator uses POSIX shell builtins only, fixing Nix
  sandbox `flake check` runs that lack `/usr/bin/awk` and `/bin/grep`; Nix
  check inputs include `gawk` and `gnugrep`.

## [0.47.0] — 2026-12-15

### Added

- Niri 25.11 layout gradients on border, focus-ring, tab-indicator and
  insert-hint slots plus window-rule border/focus-ring/tab-indicator gradient
  overrides: typed inline-property model, lossless read/apply, validation of
  angle/relative-to/interpolation (including oklch hue forms), GUI fields, CLI
  scalar paths and per-item rule updates. Unmodeled gradients (children/stops
  or unknown forms) stay untouched; layer rules remain gradient-free.
- Niri animation spring timing (`damping-ratio`, `stiffness`, `epsilon`) for
  every animation group including window-open/close/resize, cubic-bezier
  curve arguments (`x1 y1 x2 y2`) with range/finite validation, window
  open/close/resize `custom-shader`, and top-level animations `on` clearing
  `off`. Existing spring groups parse and edit instead of being unmanaged;
  mixed spring/easing states are rejected.
- Niri output mode `custom=true` with refresh-required validation and
  `mode custom=true "WxH@R"` emission; output GUI/CLI updates preserve plain
  modes.
- Niri per-item modeline add now accepts full 11-argument payloads and delete
  is rejected clearly instead of writing invalid fixed-length modelines;
  update/move keep working.

## [0.46.0] — 2026-12-15

### Added

- Stasis profile GUI table/editor in the Stasis section: add, select, rename,
  and delete profiles; edit `mode` (`overlay`/`fresh`), scalar fields, list
  knobs, and action blocks with `ac`/`battery` overrides. GUI write tests cover
  parsed profile values, unknown-field/profile-comment preservation, and i18n
  key parity in both locales.

## [0.45.0] — 2026-12-15

### Added

- Per-item `dsctl item ashell` parity for every Ashell list/array editor:
  module lists (`modules-left`, `modules-center`, `modules-right`),
  notifications and tray blocklists, system-info disk mounts and indicators,
  settings indicators, workspace names, tempo formats/timezones, media-player
  indicator fields, and workspace/special workspace colors. Commands support
  add, update, delete, and move with duplicate, missing-identity, and bounds
  validation, typed `AshellValues` mapping, and lossless TOML apply.

## [0.44.1] — 2026-12-15

### Fixed

- TOML array-of-tables merge preserves comments and unknown keys across
  add/delete/move and when clearing managed fields.
- GUI parse failures keep the last valid value and block stale writes; rule
  sizes and calibration matrices reject malformed/non-finite input.
- Niri validation aligns with upstream ranges and modeline ordering; overview
  zoom checked; six-value calibration shared across model, CLI, GUI, and items.
- Niri rule match edits preserve unmodeled children; exclude diffs keep
  unchanged nodes/comments; KDL identifiers, hot-corner conflicts, and keybind
  properties validated/preserved.
- Veila `set` uses typed values and rejects unknown nested paths, control
  characters, non-finite and out-of-range values; named list adds require
  identity.
- Real-Niri validation fails when missing under `CI=true`; fake validator
  checks KDL balance.

## [0.44.0] — 2026-12-15

### Added

- Stasis RUNE list knobs (`game_blacklist`, `extra_games`, `media_blacklist`,
  `inhibit_apps`, `suspend_inhibit_apps`, `suspend_inhibit_media`), action
  blocks (`startup`, `early_dpms`, `lock_screen`, `dpms`, `suspend`,
  `brightness`, and custom blocks), `ac`/`battery` chassis plans, and top-level
  profiles with `mode` in the typed model, GUI rows/editors, and per-item CLI
  (`dsctl item stasis ...`) plus `set` paths.
- Stasis local RUNE validation rejects malformed managed types, indentation,
  arrays, duplicates, and invalid profile modes while preserving unknown blocks,
  keys, comments, and metadata verbatim.
- Stasis scalar `prepare_sleep_command` and `notification_icon`; GUI list rows
  and action-block add/delete/edit; i18n keys in both locales.

### Fixed

- Stasis line-preserving apply updates list arrays and action blocks in place,
  including chassis and profile blocks, preserving comments and unknown
  declarations where possible.

## [0.43.0] — 2026-12-15

### Added

- Veila background GUI and typed layered background (`base` plus blobs), with
  per-item CLI for background outputs, slideshow files, and layered blobs.
- Veila now-playing include/exclude GUI rows and per-item CLI commands.
- Complete Veila `[visuals]` typed model, GUI for every group (including
  flattened position fields, dropdowns, and backdrop/layer row CRUD), and
  per-item CLI for backdrop and layer arrays.
- Veila CLI scalar `set` validation through the expanded typed model; i18n
  catalogs for both locales.

### Fixed

- Lossless TOML apply merges same-length arrays of tables per entry, keeping
  unknown keys and comments inside affected entries.
- Niri review fixes: lossless per-field rule edits preserve comments, unmodeled
  border/focus-ring children, four-argument geometry-corner-radius and untouched
  exclude nodes; rule border/focus-ring colours use active/inactive/urgent
  colours; touchscreen uses only off/map-to-output/calibration-matrix;
  draw-behind-window and touchpad drag write explicit booleans; scalar argument
  replacement clears surplus arguments and preserves multi-argument colour and
  cubic-bezier forms; validation rejects non-finite ranges, off/on conflicts,
  spring/easing conflicts, bad modelines, hot corners, duplicate names, control
  characters and invalid rule matches; rule identity includes excludes without
  blocking existing duplicates; CLI exclude operations disambiguate with
  `--rule-index`; per-item CLI covers presets, switch-event commands, output
  hot corners/modeline and calibration matrices; duplicate GUI checkbox group
  removed.

## [0.42.0] — 2026-12-15

### Added

- Niri layout styles: border/focus-ring flags and colours, shadow, tab-indicator,
  insert-hint, preset/default sizes, centering/display flags and background
  colour.
- Niri animation groups with off/duration/curve, full touchpad/mouse fields,
  focus-follows-mouse, warp-mouse-to-focus, XKB rules/model/variant/options/file,
  cursor hiding, hotkey hide-not-bound, xwayland on, output off/
  focus-at-startup/colours/hot-corners/modeline, overview shadow on/offset,
  switch-events and recent-windows scalars.
- GUI controls, CLI `set` paths and per-item JSON coverage for all new fields,
  with parsed-value model, CLI and GUI tests.

### Fixed

- Niri rule identity includes every match predicate; duplicate identical match
  identities are rejected, `--index` addresses same-name flag variants, and
  `item niri window-rules|layer-rules move` reorders KDL nodes while keeping
  unmanaged rules untouched.

## [0.41.1] — 2026-12-10

### Fixed

- Privilege helper: fixed `/etc/greetd` root (no environment override), absolute
  `/usr/bin/pkexec`, regular-file/owner/1 MiB checks on temp inputs, 0600 default
  for new ReGreet configs.
- MIME/desktop validation rejects list separators, control characters, and
  unsafe desktop IDs; `apps show/reset` validate MIME types.
- Raffi CLI validates addon names, path segments, list syntax, and control
  characters for raw YAML values.
- Niri rules: reject empty/wrong-kind excludes and partial floating positions;
  preserve four-argument corner radius untouched; escape KDL control characters;
  keep explicit false matches; prefer canonical rule identity in exclude CLI.
- Info scan: stronger pre-commit secret patterns, key-file ignores, sanitized
  manifest root, phone pattern and self-test.

### Review backlog

- Duplicate Niri rule identity and rule move ordering remain open.
- Raffi raw YAML set still lacks full YAML parse validation.
- Other integrations CLI parity gaps remain (ashell lists, Veila visuals,
  Stasis blocks).

## [0.41.0] — 2026-12-10

### Added

- Niri window-rule excludes and remaining fields: shadow offset, tab-indicator
  colours, draw-border-with-background, geometry radius, clip-to-geometry,
  baba-is-float, block-out-from, variable-refresh-rate, default-column-display,
  default-floating-position, scroll-factor, tiled-state.
- Per-item CLI for window/layer rule excludes (`--rule` + `--index`).
- Expanded Niri CLI matrix and model/GUI tests.

### Fixed

- MIME type and desktop-ID validation rejects control characters and injection.
- Raffi CLI covers every GUI general setting with escaped values.

## [0.40.0] — 2026-12-10

### Added

- Niri CLI completeness: overview backdrop/workspace shadow paths, window-rule
  identity by app-id or title, and full scalar/item CLI test matrices.

### Fixed

- Workspace node quoting and spacing when created by the applier.
- Window/layer rule identity matching when boolean match properties are
  present, preventing duplicate rules on update.

## [0.39.0] — 2026-12-10

### Added

- Veila background model: mode/path/video, per-output entries, slideshow,
  colour/scaling, gradient, radial, blur/dim/tint; now-playing player filters.
  Model and CLI paths; GUI is next.

## [0.38.0] — 2026-12-10

### Added

- Niri residual fields: boolean rule match properties, debug preview-render,
  render/ignored DRM device paths, tablet calibration matrix, and touch
  click/acceleration/scroll/drag options.

## [0.37.0] — 2026-12-10

### Added

- Niri hot-corner per-corner toggles, overview backdrop colour and workspace
  shadow, and 17 debug flags with GUI, CLI, and tests.

## [0.36.0] — 2026-12-10

### Added

- Niri layer rules: namespace match, opacity, block-out, corner radius,
  backdrop placement, float flag, and shadow, with per-item CLI and GUI.

## [0.35.0] — 2026-12-10

### Added

- Niri window-rule shadow: off, softness, spread, colour, with GUI fields and
  model tests.

## [0.34.0] — 2026-12-10

### Added

- Niri window-rule `default-column-width`, `default-window-height` (fixed or
  proportion), and `opacity`, with GUI fields and model tests.

## [0.33.0] — 2026-12-10

### Added

- Niri window-rule border and focus-ring width/color with GUI fields and
  tests.

## [0.32.0] — 2026-12-10

### Added

- Niri window-rule size limits: min/max width and height, GUI + model tests;
  per-item CLI accepts them through rule JSON.

## [0.31.0] — 2026-12-10

### Added

- Niri window-rule GUI: add/delete rules with app-id/title, open output and
  workspace, maximized, fullscreen, floating, focused; GUI write test.

## [0.30.0] — 2026-12-10

### Added

- Niri window-rule model and per-item CLI for app-id/title matches plus open
  output/workspace/maximized/fullscreen/floating/focused. Unsupported match
  expressions are preserved byte-for-byte; tests cover this.

## [0.29.0] — 2026-12-10

### Added

- Niri named-workspace GUI rows with add/delete and name/output fields, plus
  a GUI write test.

## [0.28.0] — 2026-12-10

### Added

- Niri named workspaces: name and `open-on-output` model, KDL read/apply,
  per-item CLI add/update/delete/move, and tests.

## [0.27.0] — 2026-12-10

### Added

- Niri tablet and touch GUI controls, completing the device groups.

## [0.26.0] — 2026-12-10

### Added

- Niri tablet and touch models with KDL read/apply and CLI paths, plus tests.

## [0.25.0] — 2026-12-10

### Added

- Niri trackball GUI controls, completing the trackpoint/trackball device
  group.

## [0.24.0] — 2026-12-10

### Added

- Niri trackball model and CLI paths, reusing the trackpoint pointer device
  model, with model/CLI tests.

## [0.23.0] — 2026-12-10

### Added

- Niri trackpoint settings: off, natural scroll, acceleration, scroll method
  and button, left-handed, middle emulation, with GUI, CLI, and tests.

## [0.22.0] — 2026-12-10

### Added

- Niri input extras: `disable-power-key-handling`,
  `workspace-auto-back-and-forth`, `mod-key`, and `mod-key-nested`, with GUI
  controls, CLI paths, and tests.

## [0.21.0] — 2026-12-10

### Added

- Niri `clipboard.disable-primary`, `overview.zoom`, and
  `xwayland-satellite.off`/`path`, with guided GUI controls, CLI paths, and
  model/CLI tests.

## [0.20.0] — 2026-12-10

### Added

- Raffi web searches: add/update/delete/move entries with per-item CLI,
  guided GUI rows, and lossless block replacement around the list.
- Model, CLI, and GUI tests for web-search edits.

## [0.19.0] — 2026-12-10

### Added

- Raffi lists: `main_view.entries`, `main_view.exclude`, `fallbacks`, and
  `terminal_classes`, with flow/block YAML read-write, GUI text fields, CLI
  paths, and tests.

## [0.18.0] — 2026-12-10

### Added

- Raffi GUI controls for `general.theme_colors` (8 colours) and
  `general.preview` (font size/family, mono font, width, 6 colours), with a
  GUI write test.

## [0.17.0] — 2026-12-10

### Added

- Raffi nested general tables: `theme_colors` (8 colours) and `preview`
  (font size/family, mono font family, width, 6 colours) with a lossless
  indentation-aware YAML scalar editor.
- CLI `dsctl set raffi --path general.theme_colors.<key>` and
  `general.preview.<key>`.
- Model tests for nested read, apply, and comment preservation.

### Notes

- GUI controls for these nested tables are not wired yet.
- `main_view`, `fallbacks`, and `terminal_classes` remain.

## [0.16.0] — 2026-12-10

### Added

- Raffi general scalars: `ui_type`, `default_script_shell`, `no_icons`,
  `blur`, `renderer`, `main_view_chips`, `clipboard_history`, `show_tips`,
  `vim_mode`, with guided GUI controls and lossless writes.

## [0.15.0] — 2026-12-10

### Added

- Raffi addon section: one checkbox per known addon, writing only
  `addons.<name>.enabled` and preserving per-addon settings. Per-addon
  customization is deferred by ADR 0006.
- CLI parity through `dsctl set raffi --path addons.<name>.enabled`.
- Model and GUI tests for addon toggles.

## [0.14.4] — 2026-12-10

### Fixed

- `pii-scan` self-test failed in CI when no git email was configured: an empty
  `GIT_EMAIL` made the allowlist pattern match every address. The git email
  check now runs only when the value is non-empty.

## [0.14.3] — 2026-12-10

### Added

- `pii-scan` blocking gate: email addresses and phone-like numbers in tracked
  files, with a self-test, exact path:line allowlist, and the same scan in the
  pre-commit hook.
- Removed the tracked personal email from `CHANGELOG.md`.

### Notes

- PII scope is email and phone only. Names, postal addresses, and cities are
  not detected.

## [0.14.2] — 2026-12-10

### Fixed

- Corrected the duplicate audit. `toml` and `toml_edit` were upgraded together
  to 1.x/0.25.x instead of downgrading `toml`, unifying `toml_datetime`,
  `toml_edit`, and removing the extra `winnow` 0.7 branch.
- Gate scope is explicit: `x86_64-unknown-linux-musl`. Cross-platform-only
  duplicates are documented as out of scope.
- Duplicate gate now fails on unparsable output and on stale allowlist
  entries, and reports version rows versus duplicated crate names.
- Corrected duplicate causes: `thiserror` survives KDL v1 removal, `foldhash`
  comes from wgpu, `unicode-width` also comes from miette 7, and ashell
  contributes no crate.

## [0.14.1] — 2026-12-10

### Changed

- Audited every duplicate crate. `toml` downgraded to 0.9 and
  `fluent-bundle` upgraded to 0.16, removing the duplicate `toml_datetime` and
  `self_cell` versions.
- Added `docs/coverage/dependency-duplicates.md` with the source and reason
  for every remaining duplicate. `kdl` stays duplicated because Niri needs the
  KDL v1 fallback; all others are transitively pinned by the iced/ashell
  stack.

## [0.14.0] — 2026-12-10

### Added

- Privileged writes for root-owned greetd and ReGreet configs through
  `pkexec`. The GUI and CLI write the validated draft to a 0600 temp file and
  invoke a hidden `dsctl privileged-apply` helper. The helper accepts only
  `/etc/greetd/config.toml` and `/etc/greetd/regreet.toml`, checks the original
  bytes unless `--overwrite` was confirmed, re-validates the draft, creates a
  timestamped backup, and atomically replaces the file.
- Core privilege test for the allowed root, external-change refusal,
  out-of-root refusal, invalid draft, and backup creation.

## [0.13.0] — 2026-12-10

### Added

- Configuration coverage inventory in `docs/coverage/` for every integration,
  with implemented and missing upstream groups.
- Applications advanced table pagination: 50 rows per page, Previous/Next,
  page indicator, and search resetting to the first page. The 200-row cap is
  gone.

### Changed

- Static gate: dependency vulnerability reports (`cargo deny advisories`,
  `cargo audit`) stay non-blocking for the iced/ashell stack; licenses, bans,
  sources, unused dependencies, code clones, duplicate crates outside the
  stack allowlist, secrets/PII, SAST, and lint are blocking.
- kdl keeps the v1 fallback needed by Niri fixtures; the kdl 4/6 duplicate is
  allowlisted as part of the parser stack.

### Tests

- Pagination bounds.
- CLI `apps show` fallback to system and legacy mimeapps files.

## [0.12.3] — 2026-12-10

### Fixed

- The awww picker now rewrites every matching `awww img` or legacy
  `swww img` startup entry, not only the first, so no stale wallpaper command
  survives. The displayed wallpaper comes from the last entry, which is the
  one that wins at login.

## [0.12.2] — 2026-12-10

### Fixed

- Reset to defaults is available only for Ashell. The GUI hides the action and
  the CLI rejects it for every other component, because emptying Niri, greetd,
  ReGreet, Veila, Stasis, or Raffi configs can break the session or greeter.
- Documented the open runtime-validation gap for greetd, ReGreet, and Veila.
- Removed unrelated host and MCP security notes from project state.

## [0.12.1] — 2026-12-10

### Fixed

- Applications tab now shows effective defaults from user, `XDG_CONFIG_DIRS`,
  legacy user, and system mimeapps files, not only the user file.
- Role dropdowns fall back to all installed apps when none declare the role
  keys.
- Setting a MIME type an app does not declare shows a non-blocking notice.
- Desktop IDs are explicitly checked for `.desktop` suffix and path
  traversal.
- Added a GUI test for role write, type write, and role reset.

## [0.12.0] — 2026-12-10

### Added

- Applications tab, visible with `niri`, for XDG default associations:
  guided role dropdowns, role reset, searchable advanced MIME table, and
  unset, editing only `~/.config/mimeapps.list`.
- XDG desktop-entry discovery with `NoDisplay`/`Hidden` filtering and
  first-directory precedence.
- `dsctl apps list|show|set|reset` for roles and individual MIME types, with
  the same validate → backup → atomic pipeline.

## [0.11.1] — 2026-12-10

### Changed

- Documentation and release-metadata refresh. No code changes; the tag now
  includes the final state and handoff files.

## [0.11.0] — 2026-12-10

### Changed

- The wallpaper picker is visible only when both `awww` and `niri` are
  detected.
- Added removal of the `awww-daemon` and `awww img` startup entries, also
  available as `dsctl awww --remove`.

## [0.10.0] — 2026-12-09

### Added

- `awww` wallpaper picker: guided image browser, `awww img` execution, and
  pattern-based rewrite of the matching `awww img` or legacy `swww img`
  `spawn-at-startup` entry, adding the entry and daemon when missing.
- `dsctl awww --image PATH` with the same behavior.
- Model, CLI, GUI, detection, and path tests.

## [0.9.0] — 2026-12-09

### Added

- `raffi` support: binary detection, typed managed scalar subset of the
  `general:` YAML mapping, comment-preserving line editor, guided GUI fields,
  CLI `show`/`set`/`apply`/`validate`, and tests.

## [0.8.0] — 2026-12-09

### Added

- `stasis` support: binary detection, typed managed scalar subset of the
  `default:` RUNE block, comment-preserving line editor, guided GUI fields,
  CLI `show`/`set`/`apply`/`validate`, and tests.

## [0.7.0] — 2026-12-09

### Added

- `veila` support: binary detection, typed theme/lock/idle/battery/
  fingerprint/weather TOML managed subset, guided GUI fields, CLI
  `show`/`set`/`apply`/`validate`, and tests.

### Notes

- `awww` has no upstream configuration file, so its backlog item stays
  blocked until upstream adds one.

## [0.6.0] — 2026-12-09

### Added

- `greetd-regreet` support: binary detection, typed background/GTK/clock/
  commands/environment TOML, guided GUI rows for session variables, CLI
  `show`/`set`/`apply`/`validate`, per-item `env` commands, and tests.

## [0.5.0] — 2026-12-09

### Added

- `greetd` support: binary detection, typed terminal/general/default-session/
  initial-session configuration, guided GUI fields, CLI `show`/`set`/`apply`/
  `validate`, and model tests.

## [0.3.0] — 2026-12-09

### Fixed

- `dsctl` parity: `validate --data`, `show --json`, partial JSON merge for
  `apply`, stored-preference and `DESKTOP_SETTINGS_LANG` locale handling,
  backup path reporting, and Niri version output.
- Backup rotation orders same-second counters numerically; missing nested
  config parents are created.
- Niri output clearing, flag `false` normalization, quoted spawn/bind arguments,
  and Ashell nested array-of-tables merging.
- Restored agent least-privilege rules while removing permission prompts; Nix
  runs only on `v*` tags.

### Added

- Guided GUI forms: dropdowns for language, position, layer, formats, profiles,
  transforms, VRR, and other enumerated values; inline examples on numeric and
  free-form inputs.
- Per-item `dsctl item` commands for Niri outputs, environment, spawn entries,
  and bindings, plus Ashell custom modules and buttons: add, update, delete,
  move. Whole-document JSON is no longer required for list edits.
- Tests for guard and backup boundaries, partial JSON, quoted Niri arguments,
  GUI list edits/deletes, boolean fields, catalog key coverage, and CLI
  environment/preferences paths.

## [0.2.0] — 2026-12-09

### Added

- `dsctl validate --data` for unsaved drafts; `show --json` for a JSON export
  that round-trips through `apply --data`.
- Partial `dsctl apply` JSON now merges over the current values instead of
  clearing omitted sections; CLI locale honors the stored preference and
  `DESKTOP_SETTINGS_LANG`; `about` reports the detected Niri version.
- Backup rotation sorts same-second counters numerically; missing nested
  config parents are created atomically.
- Tests for guard boundaries, backup rotation, partial JSON, quoted Niri args,
  module layout, custom-module move, Niri list deletes, boolean fields, and
  catalog key coverage.
- Standalone `ashell-validate` crate and CLI: parser derived from ashell
  0.12.1, JSON report, exit codes `0/1/2`, 1 MiB cap, and full-field fixtures.
- Core config path resolution from XDG directories or explicit overrides.
- Atomic preferences file with `0700` directories and `0600` new files.
- Niri typed model for the managed subset, with a format-preserving KDL
  reader and applier.
- Ashell typed model for the full 0.12.1 surface, with a TOML reader that
  preserves comments and unknown keys on apply.
- Core validator orchestration with private `0600` temp files, a 10 s timeout,
  a 64 KiB output cap, and shell-free argv execution.
- Core apply pipeline with external-change guards, timestamped five-deep
  backups, symlink resolution, and atomic mode-preserving replacement.
- Fluent i18n loader with `en-US`/`it-IT` catalogs, locale resolution, and
  key-parity tests.
- Model/validator sync test: the full ashell fixture round-trips through the
  typed model and is accepted by `ashell-validate`.
- Headless `dsctl` with `detect`, `show`, and `validate` commands, `--config`
  overrides, `--lang`, and `0/1/2` exit codes.
- GUI wired to Fluent strings, stored preferences, config paths, and core
  validation with localized results.
- Upstream bookkeeping moved to the validator-owned parser; `UPSTREAM.toml`,
  check/update scripts, task plan, handoff, and session state now reflect the
  six-crate layout and Phase 2 completion.
- `ashell-validate` hardened for PR review: upstream `config.rs` tests ported,
  local upstream-type shims isolated, bounded file reads, and symlink/UTF-8
  coverage.
- Application shell: About and Preferences child windows, themed sidebar
  primitives, per-component dirty state, Apply/Reload actions, external-change
  overwrite confirmation, and a dirty-close guard.
- Ashell editor starts with typed General, Logging, Animations, OSD, Updates,
  Workspaces, Window Title, Keyboard, System Info, Notifications, Tray, Tempo,
  Media Player, Settings, and Appearance fields, rendered through the lossless
  TOML model. Module layout and custom modules are child windows;
  reset-to-defaults requires confirmation.
- CLI parity rule and commands: `dsctl set`, `apply`, `reset`, `preferences`,
  and `about` now mirror the GUI editor/application surface. `apply` accepts a
  full JSON values document, covering list editors.
- Niri editor covers layout, animations, input, gestures, screenshot, hotkey
  overlay, outputs, environment, startup commands, and key bindings, with
  `dsctl set niri` and JSON `dsctl apply niri` parity. Niri version warnings and
  a validation-error child window are included.
- Security: bumped `serde_json` to 1.0.157 and `serde` to 1.0.230 for the
  RawValue advisories and yanked-crate warnings.
- Apply success now shows the backup path and hot-reload note; atomic/rotation
  property-style tests cover repeated replacement, mode preservation, and
  failed-rename cleanup.
- Test completion: full ashell section fixture, all Niri scalar round-trips,
  dirty-close guard, and KDL string quoting fixes for generated values.
- Packaging: Nix flake/checks, release workflow, desktop entry, icon, release
  tarball script, weekly upstream issue automation. `v0.1.0` is tagged with
  `desktop-settings-0.1.0-x86_64-linux.tar.gz` and sha256 asset.
- Ashell custom-module icon regexes and `[[settings.CustomButton]]` entries are
  editable in GUI and via `dsctl apply`. Testing policy recorded: every feature
  and option needs automated coverage.

### Changed
- Architecture respec via ADR 0004: six-crate workspace split by
  responsibility (`gui`, `cli`, `core`, `model`, `i18n`, `ashell-validate`),
  three shipped binaries (`desktop-settings`, `dsctl`, `ashell-validate`).
  GUI and CLI are thin adapters over `core`; `core` is framework-agnostic.
- Crate roles fixed: GUI and validator are lib + thin bin and ship binaries;
  model, core, and i18n crates are library-only. Dependency direction is
  `gui -> core -> model`; `cli -> core -> model`; `gui,cli -> i18n`.
- Test layout policy: crate roots keep compiled code only; every test and
  fixture moves to the workspace `tests/` tree with per-crate `[[test]]`
  entries.
- Ashell validation moves to the standalone `ashell-validate` binary; the GUI
  no longer plans a vendored ashell parser.
- Config models become hand-written typed structs (`AshellValues`,
  `NiriValues`), following the Ursine pattern instead of a JSON field map.
- Ashell section detection now requires both `ashell` and `ashell-validate`.
- Spec, plan, intent, and upstream policy updated for the validator-first
  architecture.

## [0.1.0] — 2026-12-09

### Added
- Public repository at <https://github.com/skea999/desktop-settings>.
- Phase 1 scaffold: Cargo package, iced 0.14 multi-window daemon, CLI surface,
  binary detection, and the first application shell.
- Alpine 3.24 CI image with pinned Rust 1.89, Niri 25.11-r2, and the full tool
  set.
- Blocking gate scripts (`test-gate`, `static-check`, `duplicates-gate`,
  `docs-check`, `verify`) and GitHub Actions `ci.yml` plus `upstream.yml`.
- `UPSTREAM.toml` pins for ashell 0.12.1 and Niri 25.11.
- Static-pie musl release binary and eight unit tests.
- Confirmed product intent in `docs/intent/desktop-settings.md`.
- Product specification in `docs/PROJECT.md` and implementation plan in `docs/TASKS.md`.
- Architecture decision records for upstream config integration, lossless writes, and multi-window iced.
- Project domain vocabulary, roadmap, README, contribution terms, and upstream attribution notice.
- GPL-3.0-or-later license.

### Changed
- Repository repurposed from the generic template to `desktop-settings`.
- `AGENTS.md` now documents the Rust/iced stack, parser policy, and project rules.
- Issue and pull request templates target the desktop application instead of a Node project.
- `.gitignore` ignores `references/` and Rust/Nix build output.
- `.editorconfig` uses four-space indentation for Rust and KDL.

### Removed
- Template `package.json`.
