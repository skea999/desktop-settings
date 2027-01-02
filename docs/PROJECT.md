# desktop-settings — Product Specification

**Status:** implemented; v0.81.0 released
**Version:** 0.81.0
**Date:** 2027-01-02
**Intent:** [`docs/intent/desktop-settings.md`](intent/desktop-settings.md)
**Plan:** [`docs/TASKS.md`](TASKS.md)

## 1. Vision

A small, reliable desktop application that edits the configuration of ashell,
Niri, and the additional FeralOS desktop integrations without a daemon. It
behaves like a native settings app: open a window, change values, review
validation, press Apply. Files remain human-editable TOML, KDL, RUNE, and YAML.

## 2. Users

- Primary: skea999 on Niri 25.11-r2 with ashell, Alpine 3.24.
- Secondary: ashell and Niri users who want a graphical config editor without
  a background service.
- Not for: Hyprland users, users who want live runtime control of ashell, or
  users who want raw Niri text editing or include editing.

## 3. Goals

1. Full configuration coverage for pinned ashell tag `0.12.1` (upstream
   manifest version `0.12.1`).
2. Ursine-parity plus extended Niri coverage for the managed subset; deferred
   items are listed in `docs/coverage/niri.md`.
3. Hide a component section when its required binaries are absent from `PATH`
   or its feature flag is disabled.
4. Lossless edits: comments, ordering, includes, and unknown keys survive.
5. Blocking validation before any write.
6. Explicit Apply per component, with backup and atomic replace.
7. Multi-window UI for confirmations and long lists.
8. No daemon, no IPC server, no auto-start, no network.
9. Upstream schema updates are visible and mechanical.
10. Full Ursine blocking gate plus Nix packaging.

## 4. Non-Goals

- Niri include editing, raw text editing, or unmanaged/unknown Niri nodes and
  fields (see `docs/coverage/niri.md`).
- Hyprland or other compositors.
- Ashell process control or IPC actions.
- Auto-save.
- APK packaging.
- Screenshot or visual regression tests.
- Live preview of the ashell bar or Niri layout.

## 5. Functional Requirements

### 5.1 Startup and detection

- **DS-001** The app opens one main window titled `Desktop Settings`.
- **DS-002** On startup, detect `ashell`, `ashell-validate`, `niri`,
  `greetd`, `greetd-validate`, `regreet`, `veila`, `veila-validate`, `stasis`,
  `stasis-validate`, `raffi`, `raffi-validate`, and `awww` by looking for
  executable files on `PATH`. The detection can be refreshed manually.
- **DS-003** The Ashell section is absent unless **both** `ashell` and
  `ashell-validate` are found. greetd requires `greetd` plus `greetd-validate`;
  Veila requires `veila` plus `veila-validate`; Stasis requires `stasis` plus
  `stasis-validate`; Raffi requires `raffi` plus `raffi-validate`. A missing
  validator hides
  the section exactly like a missing component and fails validation/apply
  closed.
- **DS-004** If `niri` is not found, the Niri section is absent from the
  navigation and no Niri editor is reachable.
- **DS-005** If neither binary is found, the main window shows a single empty
  state listing the searched commands and a Refresh action.
- **DS-006** Config-file existence never enables a section. A binary with no
  config file enables the section and offers to create the config.
- **DS-007** The About window shows the detected binary and validator paths,
  the pinned ashell, greetd, Veila, Stasis, and Raffi schema versions, and the
  supported Niri range.

### 5.2 Ashell editor

- **DS-010** Cover every field in the pinned ashell tag `0.12.1` (upstream
  manifest version `0.12.1`) `config.toml` through the hand-written typed model
  `AshellValues`: general options, logging, module layout, custom modules,
  updates, workspaces, window title, keyboard layout, system info,
  notifications, tray, tempo, settings, appearance, media player, animations,
  OSD, and `enable_esc_key`.
- **DS-011** Load `~/.config/ashell/config.toml` by default. A missing file
  loads defaults. The path can be overridden with `--ashell-config` for tests.
- **DS-012** Parse the file into `AshellValues` with the model crate's own
  lossless TOML reader. Unknown fields are warnings and are preserved on write.
- **DS-013** Validate the proposed file by running the standalone
  `ashell-validate` binary on a private temporary copy. Exit `1` blocks Apply.
  Unknown fields and semantic normalizations are shown as warnings; a
  normalization that changes a user value requires confirmation.
- **DS-014** Write with `toml_edit` through the model's applier. Only fields
  changed by the user are modified. Comments, ordering, blank lines, and
  unknown keys survive.
- **DS-015** Offer an explicit `Reset to defaults` action that rewrites the file
  canonically after confirmation.
- **DS-016** After Apply, ashell hot reloads the file. The app shows a short
  confirmation and never starts, stops, or signals ashell.

### 5.3 Niri editor

- **DS-020** Cover the managed Niri subset documented in
  [`docs/coverage/niri.md`](coverage/niri.md):

| Group | Fields |
|-------|--------|
| `layout` | gaps, struts, border/focus-ring/shadow/tab-indicator/insert-hint styles and gradients, flags, presets, default column display, background color; per-output and per-workspace `layout {}` overrides |
| `animations` | off/on/slowdown, window-open/close, workspace-switch, horizontal-view-movement, window-movement, window-resize, config-notification-open-close, exit-confirmation-open-close, screenshot-ui-open, overview-open-close, recent-windows-close (durations, curves, springs, custom shaders) |
| `input.keyboard` | xkb layout/rules/model/variant/options/file, repeat-delay, repeat-rate, track-layout, numlock |
| `input.touchpad` | off, tap, natural-scroll, dwt/dwtp, drag/drag-lock, accel-speed/profile, click-method, scroll-method/button/lock, tap-button-map, left-handed, disabled-on-external-mouse, middle-emulation, scroll-factor |
| `input.mouse` | off, accel-speed/profile, natural-scroll, scroll-method/button/lock, left-handed, middle-emulation, scroll-factor |
| other `input` | focus-follows-mouse and max-scroll-amount, warp-mouse-to-focus and mode, trackpoint, trackball, tablet calibration/map/left-handed, touch extras, disable-power-key-handling, workspace-auto-back-and-forth, mod keys |
| `cursor` | size/theme, hide-when-typing, hide-after-inactive-ms |
| `outputs` | name, off, mode/custom mode, scale, position, transform, variable-refresh-rate, focus-at-startup, background/backdrop color, hot corners, modeline, per-output `layout {}` override |
| misc | screenshot path, `hotkey-overlay` skip-at-startup/hide-not-bound, overview zoom/backdrop/workspace shadow, `xwayland-satellite` off/on/path, `clipboard` disable-primary, `environment`, `spawn-at-startup`, `binds`, `gestures`, named `workspaces` with layout overrides, `switch-events`, `recent-windows` settings and binds |
| `window-rules` | match predicates, excludes, open behavior, sizes, border/focus-ring/tab-indicator color/gradient overrides, draw-border-with-background, corner radius/clip, float/block-out/VRR, column display/floating position, scroll factor, tiled state, defaults, opacity, shadow |
| `layer-rules` | namespace and at-startup match, excludes, opacity, block-out, radius, backdrop, float, shadow |
| `touchscreen` | off, map-to-output, calibration-matrix |
| `debug` | 17 flags, preview-render, DRM device paths and ignore list |

Deferred and preserved-untouched Niri items (unmanaged nodes, unknown rule
predicates, split `scroll-factor` forms, invalid gradient forms) are listed in
`docs/coverage/niri.md`; Raffi launchers remain deferred in
`docs/coverage/raffi.md`.

- **DS-021** Load `~/.config/niri/config.kdl` by default. A missing file loads
  defaults. The path can be overridden with `--niri-config` for tests.
- **DS-022** Read and write the root file only. Included files are preserved
  untouched. Nodes inherited from an include are not edited.
- **DS-023** Preserve comments, includes, unknown nodes, and ordering by editing
  only the text ranges of touched nodes and values.
- **DS-024** Validate the complete proposed file with
  `niri validate -c <temporary file>`. A non-zero exit blocks Apply and shows the
  parsed error with line information when available.
- **DS-025** Support Niri 25.11.x, the version shipped by Alpine 3.24 as
  `25.11-r2`. Other versions show a warning; the installed binary remains the
  validator.
- **DS-026** After Apply, Niri hot reloads the file. The app shows a short
  confirmation and never controls the compositor.

### 5.4 Apply pipeline

- **DS-030** Edits stay in memory. Each component has its own dirty state and
  Apply button.
- **DS-031** Apply is disabled while validation is running, when the component is
  not dirty, or when a hard validation error exists.
- **DS-032** Before writing, create a timestamped sibling backup:
  `<file>.desktop-settings-backup-YYYYMMDDTHHMMSS`. Keep the last five backups
  per file and delete older ones. Rotation matches only regular files with the
  exact backup suffix (`[-N]` allowed for same-second collisions).
- **DS-033** Write to a temporary file in the same directory, flush it, preserve
  the existing mode, then rename it over the target. Resolve symlinks and write
  the target, so dotfile symlinks stay intact.
- **DS-034** If the file changed on disk since it was loaded, block Apply and
  offer `Reload` or `Overwrite`. Overwrite requires confirmation.
- **DS-035** Failed validation or failed writes leave the original file
  untouched.
- **DS-036** Destructive actions require a confirmation child window: reset the
  Ashell config to defaults, overwrite an externally modified file, delete a
  custom module, and delete a key binding. Reset to defaults exists only for
  Ashell: emptying Niri or integration configs can make the session or the
  greeter unusable.

### 5.5 Multi-window behavior

- **DS-040** The main window contains the sidebar, the active section, and the
  global status bar.
- **DS-041** Confirmations open in a child window with a clear action name and
  Cancel.
- **DS-042** Long lists open in dedicated child windows: custom modules, module
  layout, workspace names, notification blocklist, ashell color lists, Niri
  outputs, environment, spawn commands, key bindings, and gestures.
- **DS-043** Closing a child window discards unapplied edits in that child unless
  the user confirms.
- **DS-044** The app keeps window state in one `App`; no daemon or separate
  process is used.

### 5.6 Internationalization

- **DS-050** All user-visible strings come from Fluent catalogs.
- **DS-051** Ship `en-US` and `it-IT`. Fall back to `en-US`.
- **DS-052** The initial language follows explicit `--lang`, stored
  preferences, `LC_ALL`, `LC_MESSAGES`, `LANG`, then `en-US`.
- **DS-053** A language switch is available in Preferences and is stored in
  `~/.config/desktop-settings/preferences.toml`.
- **DS-054** A test asserts that every key exists in both catalogs.

### 5.7 Upstream maintenance

- **DS-060** Pin ashell tag `0.12.1` (upstream manifest version `0.12.1`) and
  Niri `25.11`. Record repository, tag, commit, source path, and sha256 in
  `UPSTREAM.toml`.
- **DS-061** Ashell-derived code lives only in the `ashell-validate` crate. Its
  parser module stays close to upstream `config.rs`, so the future upstream PR
  is a minimal diff. The GUI and the model crate never contain ashell-derived
  code.
- **DS-062** The hand-written `AshellValues` model is kept in sync with the
  validator by fixture tests: a full-field fixture must read, apply, and pass
  `ashell-validate`.
- **DS-063** Do not depend on the `niri-config` crate. The Niri managed subset
  is hand-written typed model code in the model crate, tested against `niri
  validate` fixtures, and reviewed against upstream `niri-config` source when
  the pin changes. `scripts/upstream-check.sh` verifies the pinned manifest
  checksum.
- **DS-064** A scheduled workflow runs `scripts/upstream-check.sh` weekly. It
  verifies the pinned ashell and Niri file checksums, reports newer ashell and
  Niri release tags, and opens or updates one issue when a pin check fails. It
  does not diff schema fields automatically and never pushes code. Veila and
  Stasis pins are recorded in `UPSTREAM.toml` and are not fetched or
  hash-checked by this script; review them manually when their upstream sources
  change.
- **DS-065** `scripts/upstream-update.sh ashell|niri <tag>` prints the manual
  update steps and exits non-zero. Maintainers update `UPSTREAM.toml` pins,
  review the derived parser or model against upstream source, and run the
  validator and model fixture tests.
- **DS-066** Track the future upstream ashell command `ashell config validate`.
  When it exists, `ashell-validate` may delegate to it; the GUI keeps using the
  standalone binary.

### 5.8 Default applications

- **DS-067** The Applications section and `dsctl apps list|show|set|reset`
  set XDG default associations for common roles and individual MIME types.
  They edit only `${XDG_CONFIG_HOME}/mimeapps.list`.
- **DS-068** The section and CLI commands require `niri` on `PATH` plus
  `features.niri` and `features.applications` enabled (both default true).
  Terminal associations are out of scope; there is no portable XDG role for
  terminals.
- **DS-069** Only `[Default Applications]` is written. Comments, ordering,
  unknown declarations, and the `[Added Associations]` and
  `[Removed Associations]` sections are preserved byte-for-byte.
  See `docs/specs/default-applications.md`.

### 5.9 Uniform theming

- **DS-085** `desktop-settings-core::theming` reads the persisted Ashell
  `[appearance]` table read-only and builds a typed snapshot (normalized
  colors incl. derived secondary/surface/outline/muted, fonts, weight, scale,
  dark/light, corner radius, workspace colors). Invalid colors, labels,
  weights, scales, or radius tokens fail snapshot creation.
- **DS-086** Propagation writes 26 target outputs: GTK3/4/2, Qt5/6 (including
  OBS Studio themes when configured), KDE/Konsole, Flatpak, COSMIC (direct RON
  config), Niri (lossless KDL colors), Raffi (lossless YAML theme/colors/fonts),
  Veila (lossless TOML palette/widget colors/fonts), Wayle (lossless TOML
  palette + theme-provider), DankMaterialShell (custom Material theme JSON +
  settings pointer), environment.d, Portal, Firefox-family
  (Firefox, Waterfox, LibreWolf, Floorp, Zen) and Thunderbird profiles in
  native, XDG, and Flatpak locations, VSCodium/Code, Alacritty, Kitty, Ghostty,
  Foot, Wezterm (safe generated config only when no user config exists), Cava,
  Electron (including Flatpak Logseq), and galculator with marker-protected
  atomic writes, backup rotation, `0600` new files, per-target reports, and
  toggleable COSMIC-style minimize/maximize/close controls (`WindowButtons`,
  fixed right-side order) with a generated `desktop-settings-cosmic` icon
  theme selected in GTK/Qt/KDE/environment.d/Flatpak; the theme also publishes
  each glyph under the plain and Breeze `draw-*` decoration names with
  byte-identical content so KDE/Qt headerbars render the same controls.
  Fonts from Ashell `[appearance]` (`font_name`, `font_weight`, `scale_factor`)
  are propagated to target font settings when `font_name` is present (GTK2/3/4
  `gtk-font-name`, Qt5/6 `[Fonts] general/fixed`, KDE `kdeglobals` UI/fixed
  fonts + Konsole profile `Font`, COSMIC `font`/`mono_font` RON fields,
  Firefox-family/Thunderbird `user.js` font name/size prefs, VSCodium/Code
  editor and terminal fonts/size/weight, Alacritty/Kitty/Ghostty/Foot/Wezterm
  font family/size, Galculator display/button fonts, LibreOffice Writer
  `DefaultFont` family/height, Raffi general/preview fonts, and Veila widget
  `font_family`/`font_weight`/`font_size`); absent `font_name` leaves existing
  target fonts unchanged. Niri, Cava, Flatpak, environment.d, Portal, Wayle,
  DankMaterialShell, and Electron have no direct font key and inherit/derive
  fonts through their existing config mounts/flags/terminal.
  System/toolkit targets (GTK2/3/4, Qt5/6, KDE/Konsole, Flatpak, COSMIC, Niri,
  environment.d, Portal) always generate defaults even without consuming
  applications (Niri requires the `niri` executable on `PATH`);
  single-application targets
  (Firefox-family/Thunderbird, VSCodium/Code, terminals, Cava, Electron/Logseq,
  Galculator, LibreOffice, Raffi, Veila, Wayle, DankMaterialShell, and the OBS
  Studio part of Qt6) stay presence-gated. VSCodium/Code merges `settings.json` in place as JSONC,
  preserving comments, formatting, trailing commas, key order, and unrelated or
  duplicate members. LibreOffice color schemes are written into a marker-owned
  XML block in native and Flatpak `registrymodifications.xcu`, preserving
  foreign XML and comments; absent profile directories are skipped. The
  Ashell config and shell config are never modified.
- **DS-087** The GUI Theming section is visible only when the Ashell component
  is detected (`ashell` plus `ashell-validate`) and `features.theming` is
  enabled (default true), and resolves the config path through `ConfigPaths`
  overrides. Missing configs show an inactive state;
  invalid/reload errors are shown. The GUI's own theme and header bar come
  from GTK4 appearance (DS-088), not from the Ashell snapshot. The section
  shows palette swatches/values, fonts, dark/light, target availability, Show
  minimize/Show maximize/Show close checkboxes (fixed order), Reload, and
  Apply. Apply also aligns KDE foreground/background tokens with the shared
  palette (foreground/muted/header background). Apply requires the confirmation
  child window, runs as a worker operation with pending/stale handling,
  reports every target result, and reads the persisted config (never an
  unapplied draft). Loading, Reload, Ashell Reload, and successful Ashell
  Apply refresh the section from disk.
- **DS-088** The external `iced-headerbar` (`v0.4.3`) and `iced-gtk-theme`
  (`v0.1.2`) crates from `https://github.com/skea999/iced-headerbar` provide
  the pure GTK4 appearance reader/layout parser, the extended tinted palette
  and generic COSMIC/GNOME-style widget styles (`iced-gtk-theme`, iced behind
  its default `theme` feature), and the COSMIC-style header bar widget
  (`iced-headerbar`, which depends on `iced-gtk-theme` and re-exports the
  reader). Both are reusable; the theme crate is independent of the header bar
  and builds without iced when its `theme` feature is disabled. The parser uses
  plain text readers with no GTK/C bindings or unsafe code. The GUI always draws the
  reusable COSMIC-style client-side iced header bar on every window: a 47 px
  transparent surface with 12 px top-only corners, centered bold 14 px title,
  32 px pill minimize/maximize/close controls with hover/pressed overlays, and
  a full-bar drag area. Controls show localized tooltips with keyboard
  shortcuts (Alt+F9 minimize, Alt+F10 maximize/restore, Alt+F4 close); the
  maximize control shows a restore glyph when maximized and double-clicking
  the bar toggles maximize. Window maximize state is tracked per window,
  synced on focus/resize, and queryable from the windowing backend. The main
  window uses a flat weak-background sidebar with localized labels, a
  primary-tinted selected item, scrollable navigation, and fixed footer actions
  matching Ursine; content and child windows sit on rounded cards with muted
  subtitles, semibold headings, 8 px rounded buttons, and 6 px rounded inputs
  and pick lists with a primary focus border; editable colors across Ashell, Niri, Raffi, and Veila use inline visual palette pickers (swatch triggers with an 8×5 grid, clear where safe, no numeric or hex entry, one palette open at a time), Ashell lists theme colors and per-entry workspace color swatches at the top of its view, and the Niri view starts with a resolution dropdown per output (localized preferred sentinel, presets, current custom value) with Mode before Name in the outputs window; surfaces carry a subtle primary tint derived from the six GTK4 colors, and errors/notices use tinted semantic banners. Responsive layout (ADR 0008) uses a `640×480` minimum, wide `>= 900 px`, compact `760–899 px` with a `64 px` monochrome SVG icon rail and localized tooltips, and narrow `< 760 px` with stacked form rows, no fixed MIME column, centered content capped at `1040 px`, and width tracked from window events. Windows
  are `transparent=true` with
  `decorations=false` and paint a rounded window background through
  `iced-gtk-theme` (`window_background_style`; top corners 12 px, square
  bottom); there
  is no decoration-preference mode or server/client switch. Appearance refresh
  checks GTK4 file metadata fingerprints before spawning a worker, so focus
  events skip work when `settings.ini`/`gtk.css` are unchanged; a changed file
  triggers a re-read. App appearance and
  window-button layout have GTK4 as the single source of truth under
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/`. `settings.ini` `[Settings]`
  supplies `gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, and `gtk-font-name`; recognized decoration-layout button
  tokens are deduplicated and bounded to minimize/maximize/close, malformed
  multi-colon layouts are rejected, syntactically valid layouts with no
  supported buttons (for example `:` or `:menu`) keep an explicit empty
  layout, and missing/invalid layouts use the
  default right-side minimize/maximize/close layout. `gtk.css` supplies
  `@define-color` palette variables (`headerbar_*`, `window_*`, `theme_*`,
  `accent_bg_color`, `theme_selected_bg_color`, `success_color`,
  `warning_color`, `destructive_bg_color`, `error_bg_color`). The app theme is
  a custom iced `Palette` built from `gtk.css` when the palette is complete;
  otherwise it uses Light when GTK4 appearance is present and not dark, and
  Dark when dark or when GTK4 appearance is missing. There is no Ashell-snapshot
  app theme fallback and no COSMIC/KDE config reading for app appearance or
  decoration. COSMIC remains a theming writer destination only; KDE and GTK3
  are no longer read back, and `baseline_window_buttons` reads only GTK4
  `settings.ini`. Appearance refreshes at startup, on Theming/Ashell
  refresh/apply, and when a window gains focus. GTK4 is the single source
  because the desktop stack owns appearance; pure text readers avoid GTK/C
  bindings and unsafe code; the crate is reusable.
- **DS-089** `dsctl theming` provides CLI parity: `status [--config PATH]
  [--json]`, `show [--config PATH] [--json]`, and `apply [--config PATH]
  [--json] [--show-minimize true|false] [--no-minimize]
  [--show-maximize true|false] [--no-maximize]
  [--show-close true|false] [--no-close]`. All commands require
  `features.theming` enabled and the Ashell component (`ashell` plus
  `ashell-validate`) like the GUI, resolve
  HOME and `ConfigPaths` with the optional Ashell override, print per-target
  availability/report rows, and serialize typed JSON. `status` and `show` also
  report the read-only GTK4 `system_appearance` inputs used by the GUI header
  bar (source `gtk4`, presence, dark state, button layout, optional palette,
  theme/font names) in text and JSON (see DS-088 and `docs/cli/`). Invalid
  palette/parse/config/HOME/missing-component/feature-config errors exit `2`;
  failed target results exit `1`; written/skipped results exit `0`. `theming apply` writes
  only the generated
  COSMIC standard files under the resolved config root
  (`com.system76.CosmicTheme.{Dark,Light}/v2/*` and
  `com.system76.CosmicTheme.Mode/v1/{is_dark,auto_switch}`) as a writer
  destination; it does not write the pre-existing
  `com.system76.CosmicComp/v1/decoration_preference` input, and the app does
  not read COSMIC config for its own appearance. No separate desktop-settings
  theme file exists.
- **DS-090** Theming writes stay strictly under validated absolute non-root
  user-owned roots: `HOME`, `config_home` (absolute non-empty
  `XDG_CONFIG_HOME`, else `~/.config`), and `data_home` (absolute non-empty
  `XDG_DATA_HOME`, else `~/.local/share`), each checked separately (rejecting
  `/`, canonical `/`, and non-normal components; relative/empty XDG values fall
  back to defaults). Writes are confined per owning root: COSMIC, GTK3/GTK4,
  Qt, Environment, and native LibreOffice use `config_home`; KDE/Konsole data
  files and Flatpak overrides use `data_home` (KDE/Konsole `kdeglobals` and
  `konsolerc` use `config_home`); GTK2 and other home-relative targets use
  `HOME`.
  Writes reject symlinks and `..` in parent components, validate/normalize
  snapshot colors and labels at the public apply boundary, escape target syntax
  (Wezterm Lua, RON) and reject newline/`=` in INI/env values, and require
  explicit confirmation in the GUI. Tests use temp homes and never write host
  `/tmp` or outside the workspace.
- **DS-091** Theming labels, target names, statuses, report outcomes, notices,
  and confirmation strings exist in both `en-US` and `it-IT` catalogs with
  key-parity tests.
- **DS-092** The theming backend and its Ashell palette conversion retain the
  Ursine ISC attribution in `NOTICE` and `UPSTREAM.toml`; the COSMIC writer is
  a local hand-written RON schema with no added git dependencies.

## 6. Safety Requirements

- **DS-070** No secrets, tokens, or credentials are read or stored.
- **DS-071** Config paths are canonicalized and must be regular files or
  symlinks to regular files. Refuse directories, devices, and sockets.
- **DS-072** Refuse files larger than 1 MiB.
- **DS-073** Write with the existing file mode; never widen permissions. New
  files use `0600`.
- **DS-074** Never run shell commands built from config values. Niri validation
  passes the config path as one argv element.
- **DS-075** Temporary files are created in the target directory with a unique
  name and removed on failure.
- **DS-076** The app never writes outside the component config paths, the
  preferences file, and the confirmed uniform-theming targets confined under
  their validated user-owned roots: `HOME`, `config_home` (absolute non-empty
  `XDG_CONFIG_HOME`, else `~/.config`), and `data_home` (absolute non-empty
  `XDG_DATA_HOME`, else `~/.local/share`).
- **DS-077** GUI, CLI, man page, and CLI documentation always move in lockstep
  (ADR 0007). Every GUI capability has a headless `dsctl` equivalent. Every
  CLI command, subcommand, option, argument value, item kind/alias,
  environment variable, gate, error, and behavior change is documented in
  `man/dsctl.1` and kept consistent with the detailed `docs/cli/` reference.
  List editors expose per-item add, update, delete, and move commands; a
  whole-document JSON replacement is not sufficient. A feature is not complete
  until GUI, CLI, man page, and docs expose it. Never ship a GUI-only action,
  a CLI option missing from the man page, or undocumented CLI behavior.
- **DS-078** Every feature, option, and bugfix has at least one automated test.
  A change is not complete until its behavior is covered; tests are never
  skipped.
- **DS-083** `dsctl apply --data` deep-merges submitted JSON objects over the
  current values; an explicitly supplied empty object `{}` clears that
  map/object, and map-valued fields (Stasis `profiles`, ReGreet `env`, Ashell
  icon/label maps) are replaced wholesale so entries can be deleted.
  `dsctl item … update --data` keeps partial per-item merging; repeatable
  `--clear <KEY>` removes top-level item keys (used for Niri recent-window
  `hotkey_overlay_title` absent/null/string parity).
- **DS-084** Legacy `dsctl awww --image` is config-gated (`features.legacy_awww:
  true` in `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`,
  default false; the previous
  `DESKTOP_SETTINGS_LEGACY_AWWW` environment variable is removed): it validates
  and persists the Niri startup entry with `--resize <mode>` (shared persisted
  preference, default `crop`; values `no`, `crop`, `fit`, `stretch`) before
  running `awww img --resize <mode> -- <image>`. Validation or
  external-change failures abort before the runtime update; runtime updates
  still run when the config already records the image, and runtime failures
  after persistence report the partial state clearly. Without the feature,
  legacy availability is false, the GUI section is hidden, and `dsctl awww`
  refuses with a clear message naming the config path while raw binary detection
  still reports the executable.
- **DS-097** greetd validation runs the standalone `greetd-validate` binary
  on a private temporary copy. Its parser is extracted from greetd `0.10.3`
  (`greetd/src/config/mod.rs` and `inish/src/lib.rs`), with a thin adapter that
  enforces missing `[terminal]`/`[default_session]`, missing or invalid
  `terminal.vt` (`"next"`, `"current"`, `"none"`, integer `1..=63`), upstream
  type errors, empty or control/format-character strings, and incomplete
  `[initial_session]` blocking Apply; unknown keys are warnings. `dsctl
  show|validate|set|item|apply` and GUI Validate/Apply use the subprocess
  validator; missing validators/components fail closed, while the privileged
  helper keeps its embedded strict parse as root-side defense in depth.
- **DS-094** Veila validation runs the standalone `veila-validate` binary
  (schema `0.6.0`) on a private temporary copy with the original config
  directory passed as the base for relative includes and user themes. Unknown
  keys are warnings; malformed TOML, types, colors, enums, idle bounds, invalid
  theme names, and invalid existing included files block Apply; missing include
  files are ignored like upstream load semantics. Theme/include targets are
  confined to canonical paths under the config root (including symlink and
  traversal rejection; absolute external includes rejected), capped at 64 entries and
  4 MiB cumulative bytes with deduplicated canonical paths, opened
  non-blocking (`O_NONBLOCK|O_CLOEXEC`, layers also `O_NOFOLLOW`) before
  regular/size checks, and included values are not echoed in errors.
  `dsctl show|validate|set|item|apply` and GUI Validate/Apply use the subprocess
  validator; missing validators/components fail closed.
- **DS-095** Stasis validation runs the standalone `stasis-validate` binary
  (FeralOS schema `1.6.3`, forward-compatible with reference `1.7.0` lid/game
  keys) on a private temporary copy. Malformed RUNE, unknown keys/action
  fields, wrong types, invalid regexes, bad indentation, duplicate or unclosed
  blocks, missing `default`, invalid modes, empty profiles/containers,
  fieldless action blocks, and excessive value/block/variable nesting (limit
  64) block Apply; duplicate detection uses linear sets, resolved `$env` values
  are not echoed in diagnostics, and the main path opens non-blocking with
  `O_NONBLOCK|O_CLOEXEC` plus `fstat` regular/size checks. `dsctl
  show|validate|set|item|apply` and GUI Validate/Apply use the subprocess
  validator; missing validators/components fail closed.
- **DS-096** Raffi validation runs the standalone `raffi-validate` binary
  (embedded Raffi `0.27.0` JSON schema) on a private temporary copy. The
  embedded schema is validated by a local interpreter (no `jsonschema`
  dependency): malformed YAML, wrong types, enums, required fields, bounds,
  and invalid clipboard regexes/timeout block Apply; unknown keys are warnings,
  versionless flat configs migrate in memory, and local lossless-model checks
  remain layered on top so flow mappings and managed block scalars are
  rejected. `dsctl show|validate|set|item|apply` and GUI Validate/Apply use the
  subprocess validator; missing validators/components fail closed.
- **DS-093** FeralOS awww session is the default awww flow guarded by
  `features.awww_session` (default true): detection is
  `awww` on `PATH` without requiring Niri or legacy markers; the GUI section
  provides image input/picker (resetting directory/entries and stale errors on
  open), resize mode dropdown (`no`, `crop`, `fit`, `stretch`; default `crop`;
  persisted in `preferences.toml`), confirmation, pending/error/notice states,
  and a worker that runs only `awww img --resize <mode> -- <canonical path>`
  without editing Niri config or startup entries.
  After success it ensures the parent (`0700`) and empty
  `~/.config/wayle/.wallpaper-seeded` seed-guard marker (`0600`, opened
  `O_NOFOLLOW|O_CREAT|O_APPEND`, checked regular via `fstat`) and surfaces
  marker errors; HOME must be absolute with only normal components and must not
  be/canonicalize to `/`. CLI parity is `dsctl awww-session --image PATH
  [--resize MODE] [--json]` with validation, runtime errors, marker
  creation/failure, and exit codes; explicit `--resize` persists the preference
  and JSON reports `resize`.
- **DS-079** Privileged helper uploads use a private `0700` directory with
  `0600` files, opened with `O_NOFOLLOW` and checked by `fstat` for regular
  file, owner, and 1 MiB cap. The helper requires a valid `PKEXEC_UID` and
  returns generic parse errors without config contents. New privileged greeter
  files use `0600`; the helper accepts only the `greetd` and `regreet`
  components under `/etc/greetd`, validates each draft with the matching
  strict parser, allows creation from an empty original with external-change
  checks, preserves existing modes, and rejects symlink/non-regular targets,
  backups, and atomically replaces with the shared helpers. The polkit policy
  text covers root-owned greeter configuration; user feature config never uses
  the helper.
- **DS-080** Validators run in their own process group. A timeout terminates
  the group and returns without waiting for blocked output readers. Subprocess
  stdout/stderr are capped per stream (64 KiB default) with truncation surfaced;
  each validator report caps `errors` and `warnings` at 200 issues plus the
  `additional issues omitted; report truncated` marker.
- **DS-081** Bounded regular-file reads apply to configs, preferences, desktop
  entries, and mimeapps files. Application discovery ignores relative XDG
  paths, directory symlinks, cycles, and entries over 1 MiB; final-component
  `.desktop` symlinks are followed when they resolve to regular files
  (including Flatpak export entries), while dangling symlinks and non-regular
  targets are ignored.
- **DS-082** `awww` image paths are canonicalized to regular absolute files and
  passed after `--`.
- **DS-096** User feature flags live in
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` as YAML
  `features:` booleans for `ashell`, `niri`, `greetd`, `regreet`, `veila`,
  `stasis`, `raffi`, `awww_session`, `legacy_awww`, `theming`, and
  `applications` (all default true except `legacy_awww` false). Parsing uses
  `yaml-rust2`; unknown keys/nested custom
  configuration/comments/ordering are preserved by line-preserving updates.
  Empty/comment-only documents, a YAML `null`/`~` root, and `features: null`/`~`
  yield defaults; other non-mapping roots/`features` values, multiple YAML
  documents, and non-boolean known feature values return clear errors. Missing
  files use defaults. Loads reject symlinks, non-regular files, >1 MiB files,
  and group/world-writable modes; no root ownership or `/etc` access is
  required. New files are created user-owned with mode `0644` and parent
  `0755`; existing modes are preserved. Invalid or unreadable configuration
  fails closed: `Detection` uses `SystemConfig::disabled()` (all gated features
  disabled) and surfaces the error in Settings; `dsctl detect` warns and
  continues disabled. Disabled features hide GUI sections, make components
  unavailable, and refuse CLI operations; every component CLI command (`show`,
  `validate`, `set`, `item`, `apply`, `reset`) requires both its feature flag
  and component/validator availability. `detect` keeps raw binary paths and
  reports disabled availability. The always-visible Settings GUI page toggles
  features (labels/descriptions in en-US and it-IT) with path/load error
  display, Reload, confirmation, worker pending/error/notice states, and
  post-save refresh without restart; `dsctl settings show|set` and global
  `--settings-config PATH` provide CLI parity (invalid config exits `2`). Writes
  use the direct validated atomic/backup path to the user-owned file without
  pkexec; `assets/desktop-settings-config.yaml` remains the commented reference
  sample and is not installed under `/etc`. See `docs/system-settings.md`.

## 7. Architecture

### 7.1 Shape

Cargo workspace with ten crates and seven shipped binaries. Split by
responsibility: `core` is framework-agnostic, GUI and CLI are thin adapters,
and the external `iced-headerbar` (`v0.4.3`) / `iced-gtk-theme` (`v0.1.2`)
crates are reusable GTK4 appearance/theme and header-bar libraries. See
[ADR 0004](adr/0004-validator-and-model-workspace.md).

| Crate | Kind | Ships | Contains |
|-------|------|-------|----------|
| `desktop-settings-gui` | lib + thin bin `desktop-settings` | GUI binary | iced UI, app state, GTK4 appearance integration from `iced-gtk-theme`, transparent rounded window background and styles from `iced-gtk-theme`, COSMIC-style client-side header bar from `iced-headerbar` |
| `desktop-settings-cli` | lib + thin bin `dsctl` | headless CLI | detect, show, validate, apps list/show/set/reset, settings show/set, theming status/show/apply, set, apply, reset, preferences, about, per-item item, awww-session, config-gated awww |
| `desktop-settings-core` | library only | nothing | detection, paths, prefs, user feature config, validation orchestration, backup/atomic/apply pipeline, uniform theming snapshot/targets/writers, XDG application discovery/mimeapps, wallpaper runtime, privileged helper |
| `desktop-settings-model` | library only | nothing | hand-written typed models + lossless readers/appliers |
| `desktop-settings-i18n` | library only | nothing | Fluent catalogs + loader |
| `ashell-validate` | lib + thin bin `ashell-validate` | validator CLI | ashell-derived schema + validation (PR candidate) |
| `veila-validate` | lib + thin bin `veila-validate` | validator CLI | Veila-derived schema, layering, color/enum/idle validation |
| `stasis-validate` | lib + thin bin `stasis-validate` | validator CLI | Stasis-derived RUNE schema/parser (GPL-3.0-only crate) |
| `raffi-validate` | lib + thin bin `raffi-validate` | validator CLI | Raffi `0.27.0` embedded JSON schema + local schema validator (Apache-2.0 schema) |
| `greetd-validate` | lib + thin bin `greetd-validate` | validator CLI | greetd `0.10.3` extracted config/`inish` parser + adapter (GPL-3.0-only crate) |

Dependency direction (one-way, no cycles):

```text
gui -> core -> model
cli -> core -> model
gui, cli -> i18n
gui -> iced-headerbar (`widget` feature for `HeaderBar` + `iced_theme`) and iced-gtk-theme (`theme` feature for palette/styles)
core, cli -> iced-headerbar (default features off: pure GTK4 reader re-exported from iced-gtk-theme, no iced)
iced-headerbar -> iced-gtk-theme; iced-gtk-theme has no consumer dependency
external git dependencies pinned to tag v0.4.0 (iced-headerbar 0.4.0, iced-gtk-theme 0.1.0); optional iced under theme/widget features
ashell-validate, greetd-validate, veila-validate, stasis-validate, raffi-validate: standalone, depend on nothing of ours
```

Crate roots live under `src/<crate>/`: each crate holds `Cargo.toml` and its
compiled source files directly, with no nested `src/` directory. Tests and
fixtures live in the workspace `tests/` tree. Shared versions come from
`[workspace.dependencies]`; shared metadata from `[workspace.package]`.

```text
src/
├── desktop-settings-gui/        # GUI crate (bin: desktop-settings)
│   ├── Cargo.toml
│   ├── lib.rs                   # run(), module exports
│   ├── main.rs                  # thin: parse args, init logging, run
│   ├── app.rs                   # App state, update, view, subscriptions
│   ├── cli.rs                   # GUI argument surface
│   └── (theme/styles come from external iced-gtk-theme crate)
├── desktop-settings-cli/        # headless CLI crate (bin: dsctl)
│   ├── Cargo.toml
│   ├── lib.rs                   # run(): clap commands and dispatch
│   └── main.rs                  # thin: call run()
├── desktop-settings-core/       # framework-agnostic logic
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── applications.rs          # XDG desktop-entry discovery + effective defaults
│   ├── detect.rs                # binary/validator/feature detection
│   ├── paths.rs                 # config path resolution + overrides
│   ├── prefs.rs                 # app preferences file
│   ├── privilege.rs             # root-owned helper + pkexec integration
│   ├── subprocess.rs            # bounded validator subprocess orchestration
│   ├── system_config.rs         # user desktop-settings/config.yaml feature flags
│   ├── validate.rs              # validator and Niri validation orchestration
│   ├── wallpaper.rs             # awww-session/legacy awww runtime helpers
│   ├── theming/                 # Ashell snapshot, COSMIC writer, target writers
│   │   ├── mod.rs
│   │   ├── apply.rs
│   │   ├── apps.rs
│   │   ├── ashell.rs
│   │   ├── color.rs
│   │   ├── cosmic.rs
│   │   ├── libreoffice.rs
│   │   ├── niri.rs
│   │   └── write.rs
│   └── fs/                      # atomic write, backups, guards, private temp files
│       ├── mod.rs
│       ├── apply.rs
│       ├── atomic.rs
│       ├── backup.rs
│       ├── guard.rs
│       └── private.rs
├── desktop-settings-model/      # typed models + lossless readers/appliers
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── error.rs
│   ├── lines.rs
│   ├── mimeapps.rs
│   ├── toml.rs
│   ├── ashell/{apply,mod,read,values}.rs
│   ├── greetd/{apply,mod,read,values}.rs
│   ├── niri/{apply,mod,read,values,wallpaper}.rs
│   ├── raffi/{addons,apply,mod,read,values,websearch,yaml}.rs
│   ├── regreet/{apply,mod,read,values}.rs
│   ├── stasis/{apply,mod,read,rune,values}.rs
│   └── veila/{apply,color,mod,read,validation,values,visuals}.rs
├── desktop-settings-i18n/       # Fluent catalogs + loader
│   ├── Cargo.toml
│   ├── lib.rs
│   └── locales/{en-US,it-IT}/desktop-settings.ftl
├── ashell-validate/             # validator crate (ashell-derived code lives here only)
│   ├── Cargo.toml
│   ├── lib.rs                   # exposes parse_and_validate + report types
│   ├── main.rs                  # thin CLI: <path> [--json], exit codes
│   ├── config.rs                # pinned ashell tag schema + validation, no GUI deps
│   ├── report.rs                # ValidationReport, JSON types
│   └── shim.rs                  # local shim types
├── veila-validate/              # Veila-derived validator crate
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── main.rs                  # <path> [--json] [--base-dir DIR]
│   ├── schema.rs                # typed schema + unknown-key warnings
│   ├── validate.rs              # theme/include layering + semantic checks
│   ├── color.rs                 # upstream color syntax
│   ├── io.rs                    # bounded non-blocking file reads
│   └── report.rs
├── greetd-validate/             # greetd-derived validator crate (GPL-3.0-only)
│   ├── Cargo.toml
│   ├── config.rs                # upstream config/mod.rs parser
│   ├── error.rs                 # upstream parser error variants
│   ├── inish.rs                 # upstream inish parser
│   ├── lib.rs
│   ├── main.rs                  # <path> [--json]
│   ├── validator.rs             # adapter: reports, VT bounds, text checks
│   └── files.rs                 # bounded non-blocking reads
├── stasis-validate/             # Stasis-derived validator crate (GPL-3.0-only)
│   ├── Cargo.toml
│   ├── lib.rs
│   ├── main.rs                  # <path> [--json]
│   ├── rune.rs                  # strict RUNE subset parser + schema
│   ├── io.rs                    # bounded non-blocking file reads
│   └── report.rs
└── raffi-validate/              # Raffi schema validator crate
    ├── Cargo.toml
    ├── lib.rs
    ├── main.rs                  # <path> [--json]
    ├── validate.rs              # embedded-schema validator + semantic checks
    ├── raffi-schema.json        # upstream v0.27.0 schema (Apache-2.0)
    ├── LICENSE-APACHE
    ├── io.rs                    # bounded non-blocking file reads
    └── report.rs
```

Tests never live under `src/<crate>/`. Crate roots contain compiled code and
their manifest only. All tests and fixtures live in the workspace `tests/`
tree and are wired to their crate with explicit `[[test]]` entries, following
the Ursine layout:

```text
tests/
├── ashell-validate/
│   ├── parser.rs           # parser + report tests (crate: ashell-validate)
│   ├── cli.rs              # exit codes, JSON report (crate: ashell-validate)
│   ├── fixtures.rs         # fixture checks
│   ├── upstream.rs         # pinned upstream fixture checks
│   └── fixtures/
│       ├── ashell-full.toml
│       ├── feralos-config.toml
│       ├── invalid-enum.toml
│       ├── invalid-post-tag.toml
│       ├── invalid-syntax.toml
│       ├── normalization.toml
│       ├── post-tag-only.toml
│       └── unknown-field.toml
├── desktop-settings-model/
│   ├── ashell.rs           # TOML read/apply tests (crate: desktop-settings-model)
│   ├── greetd.rs           # greetd model tests
│   ├── niri.rs             # KDL read/apply tests
│   ├── raffi.rs            # Raffi model tests
│   ├── raffi_addons.rs     # Raffi addon tests
│   ├── raffi_indent.rs     # Raffi indentation tests
│   ├── raffi_nested.rs     # Raffi nested config tests
│   ├── raffi_websearch.rs  # Raffi web-search tests
│   ├── regreet.rs          # ReGreet model tests
│   ├── stasis.rs           # Stasis model tests
│   ├── veila.rs            # Veila model tests
│   ├── mimeapps.rs         # mimeapps model tests
│   ├── toml_cache.rs       # TOML render-cache tests
│   ├── wallpaper.rs        # wallpaper entry tests
│   └── fixtures/
│       ├── extra.kdl
│       ├── feralos-niri-base.kdl
│       ├── feralos-niri-config.kdl
│       └── niri-full.kdl
├── veila-validate/
│   ├── parser.rs           # schema/semantic tests (crate: veila-validate)
│   ├── fixtures.rs         # fixture checks
│   ├── cli.rs              # exit codes, JSON report, bounds
│   └── fixtures/           # valid/invalid Veila TOML + layers
├── stasis-validate/
│   ├── parser.rs           # RUNE/schema tests (crate: stasis-validate)
│   ├── fixtures.rs         # FeralOS/upstream/lid-grace fixtures
│   ├── cli.rs              # exit codes, JSON report, bounds
│   └── fixtures/           # valid/invalid RUNE
├── raffi-validate/
│   ├── parser.rs           # schema/semantic tests (crate: raffi-validate)
│   ├── fixtures.rs         # fixture checks
│   ├── cli.rs              # exit codes, JSON report, bounds
│   └── fixtures/           # valid/invalid Raffi YAML
├── greetd-validate/
│   ├── parser.rs           # schema/semantic tests (crate: greetd-validate)
│   ├── upstream.rs         # ported greetd config/inish parser tests
│   ├── fixtures.rs         # fixture checks
│   ├── cli.rs              # exit codes, JSON report, bounds
│   └── fixtures/           # valid/invalid greetd config fixtures
├── desktop-settings-core/
│   ├── applications.rs     # app discovery + mimeapps tests
│   ├── apply.rs            # apply/conflict tests
│   ├── atomic.rs           # atomic replace tests
│   ├── backup.rs           # backup rotation tests
│   ├── detect.rs           # detection matrix
│   ├── guard.rs            # file guard tests
│   ├── paths.rs            # path resolution tests
│   ├── prefs.rs            # preferences tests
│   ├── privilege.rs        # privileged helper tests
│   ├── system_config.rs    # user feature config tests
│   ├── theming.rs          # palette, target writer, GTK4 baseline tests
│   ├── validate.rs         # subprocess orchestration with fake binaries
│   ├── wallpaper.rs        # wallpaper runtime tests
│   └── fixtures/           # Ashell appearance fixtures + fake-bin scripts
├── desktop-settings-cli/
│   ├── cli.rs              # dsctl commands (crate: desktop-settings-cli)
│   ├── man.rs              # dsctl man page coverage test
│   └── fixtures/fake-bin/  # fake component/validator executables
├── desktop-settings-gui/
│   ├── app.rs              # GUI state/refresh/section tests
│   └── header.rs           # header geometry/style and window surface tests
├── desktop-settings-i18n/
│   └── i18n.rs             # catalog key-parity tests
└── support/
    ├── controls.rs
    ├── temp.rs
    └── validator.rs
```

Each crate declares its tests with `[[test]] name = "..." path =
"../../tests/<crate>/<file>.rs"`. `cargo test --workspace --all-targets
--locked` compiles and runs them.

### 7.2 Runtime

- iced 0.14 with the Elm architecture: `App`, `Message`, `update`, `view`,
  `subscription`.
- Multi-window through `iced::window::{open, close, Id}` and a per-window state
  map.
- Renderer: wgpu with the tiny-skia fallback.
- App appearance/header bar inputs are read from GTK4 only via
  `iced-headerbar` (bounded pure-Rust reads; no GTK/C bindings); windows are
  transparent, disable compositor decorations, paint a rounded top-only window
  background, and use the crate's COSMIC-style client-side iced header bar.
- No daemon, no background service, no network, no auto-start, no file watcher.
- The GUI never links ashell upstream code.

### 7.3 Ashell integration

- `src/ashell-validate` owns the ashell schema and validation derived from
  the pinned ashell tag `0.12.1` (upstream manifest version `0.12.1`)
  `config.rs`.
- The validator runs as a subprocess on any proposed file; exit `1` blocks
  Apply.
- `desktop-settings-model` holds hand-written `AshellValues` and a lossless
  `toml_edit` reader/applier. It is kept in sync with the validator through
  fixture tests.
- There is no in-process ashell validation in the GUI.

### 7.3.1 greetd, Veila, Stasis, Raffi, and log-notify integration

- `src/greetd-validate` owns the greetd `0.10.3` extracted config/`inish`
  parser and validation adapter (GPL-3.0-only crate); `src/veila-validate` owns the Veila `0.6.0` schema/validation extraction;
  `src/stasis-validate` owns the Stasis `1.6.3`-aligned strict RUNE parser and
  schema (GPL-3.0-only crate); `src/raffi-validate` embeds Raffi's `0.27.0`
  JSON schema (Apache-2.0) with a local schema interpreter. All run as
  subprocesses on proposed files; exit `1` blocks Apply and a missing validator
  fails closed.
- `desktop-settings-model` keeps the hand-written typed values and lossless
  readers/appliers; the validators remain mandatory for validation.
- Draft Veila validation passes the original config directory as `--base-dir`
  so relative includes and user themes resolve as on disk.
- `log-notify` is the owner project (ISC); desktop-settings edits only the
  userspace config `${XDG_CONFIG_HOME:-$HOME/.config}/log-notify/log-notify.toml`
  and never writes `/etc/log-notify/log-notify.toml`. The GUI **Copy system
  config** button and `dsctl copy-system-config log-notify` copy the system
  file into the user path after validation. Validation runs upstream
  `log-notify --config PATH --validate` (log-notify `0.3.0`) plus the local
  lossless model checks.
- Source pins, licenses, and not-extracted validator decisions are recorded in
  `UPSTREAM.toml`, `NOTICE`, and `docs/validators.md`.

### 7.4 Niri integration

- `desktop-settings-model` holds the hand-written Ursine subset
  (`NiriValues`), with lossless `kdl`-span readers and appliers.
- Validation shells out to the installed `niri validate -c <temp>`.
- The app never links `niri-config`, smithay, libinput, or udev.
- The pinned `niri-config` manifest checksum is verified by
  `scripts/upstream-check.sh`; managed declarations are reviewed manually when
  the pin changes.

### 7.5 Dependencies

- GUI: `iced` 0.14, `clap`, `env_logger`, `serde_json`, `toml`; depends on
  `desktop-settings-core`, `desktop-settings-model`,
  `desktop-settings-i18n`, `iced-headerbar` (`widget` feature), and
  `iced-gtk-theme` (`theme` feature).
- CLI: `clap`, `serde`, `serde_ignored`, `serde_json`, `toml`, `toml_edit`;
  depends on `desktop-settings-core`, `desktop-settings-model`,
  `desktop-settings-i18n`, and `iced-headerbar` (default features off).
- Core: `libc`, `rustix`, `serde`, `serde_json`, `thiserror`, `toml`,
  `toml_edit`, `yaml-rust2`; depends on `desktop-settings-model` and
  `iced-headerbar` (default features off).
- Model: `kdl` (`=6.5.0` with `v1-fallback`), `serde`, `thiserror`, `toml`,
  `toml_edit` (`serde`), `yaml-rust2`.
- i18n: `fluent-bundle`, `thiserror`, `unic-langid`.
- `iced-gtk-theme` (external git dependency, tag `v0.4.3`, version `0.1.2`):
  `rustix`; optional `iced` 0.14 behind the default `theme` feature
  (`--no-default-features` omits iced); owns the pure GTK4 appearance
  reader/layout parser, extended tinted palette, rounded window background, and
  generic COSMIC/GNOME-style widget styles. No GTK/C bindings or unsafe code.
- `iced-headerbar` (external git dependency, tag `v0.4.3`): depends on
  `iced-gtk-theme`; optional `iced` 0.14 behind the default `widget` feature;
  provides the COSMIC-style `HeaderBar` widget and header styles/re-exports.
- `ashell-validate`: `hex_color`, `regex`, `serde`, `serde_ignored`,
  `serde_json`, `toml`.
- `veila-validate`: `libc`, `serde`, `serde_json`, `toml`.
- `stasis-validate`: `libc`, `regex`, `serde`, `serde_json` (no `rune-cfg`
  dependency).
- `raffi-validate`: `libc`, `regex`, `serde`, `serde_json`, `yaml-rust2` (no
  `jsonschema` dependency).
- `greetd-validate`: `libc`, `serde`, `serde_json`, `toml` (GPL-3.0-only
  crate; no daemon/inish/PAM dependencies).
- Shared dependency versions live in `[workspace.dependencies]`; `Cargo.lock`
  pins the exact resolved versions.
- No dependency may add a daemon, network listener, or background service.

## 8. Quality Gates

The gate is the same blocking sequence used by Ursine, run in the Alpine
container. `scripts/verify.sh` is the definitive CI sequence:

1. `cargo fmt --all -- --check`
2. clippy and tests in one pass:
   `RUSTC_WORKSPACE_WRAPPER=clippy-driver CLIPPY_ARGS=-Dwarnings cargo test --workspace --all-targets --locked`
3. `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`
4. `typos`
5. `pii-scan` self-test and tracked-file/staged-blob scan (email and phone,
   including `.agents/`/`.opencode/`, binary/NUL-safe, token-hash allowlist)
6. `editorconfig-checker`
7. `shellcheck -x` and `shfmt -d` on scripts and hooks
8. `taplo fmt --check`
9. `actionlint`
10. `zizmor .github/workflows`
11. `gitleaks detect --source . --log-opts=--all --redact --no-banner`
12. `scripts/advisory-review-check.sh` (blocking: fails once deny.toml
    Review-by has passed)
13. `cargo deny check advisories` (report only: iced/wgpu/winit stack)
14. `cargo audit --deny warnings` (report only: iced/wgpu/winit stack)
15. `cargo deny check licenses bans sources` (blocking; license/bans/sources
    graph covers x86_64 and aarch64 musl)
16. `cargo machete` (blocking)
17. `cargo geiger` (blocking)
18. `jscpd` with the 50-token, threshold-0 config (blocking)
19. duplicate crate version rows outside
    `scripts/duplicate-crate-allowlist.txt` on the shipped musl target
    (blocking; version drift, unknown crates, and stale rows fail; see
    `docs/coverage/dependency-duplicates.md`)
20. `cargo cyclonedx` SBOM (normalized refs/timestamp/serial for determinism)
21. `scripts/docs-check.sh` (version/status consistency and `markdownlint-cli2`)
22. release build (`cargo clean --release`, `cargo build --release --locked`) and
    binary smoke (all seven release binaries `--version`, static-pie and musl
    checks)
23. `scripts/release-package-smoke.sh <version>` (deterministic tarballs,
    checksums, modes, notices, and source-archive exclusions)
24. Nix flake checks and package build (tag-only `nix.yml`, outside this gate
    and not a dependency of release publish)

A missing blocking tool is a failure. The vulnerability reports are
intentionally report-only; the advisory Review-by date gate is blocking. The
ignored advisories were reviewed on 2026-12-16 with review by 2027-06-15:
lru panic-safety is mitigated by release `panic = "abort"`, ttf-parser is
unmaintained with no patch, and paste via metal is Apple/target-only.

Additional application tests:

- Ashell: full example config parses; every field has a UI mapping; unknown
  fields warn and survive; invalid syntax and enum values block; whitespace and
  comments survive a round trip.
- Niri: every managed section reads and writes; comments and includes survive;
  invalid KDL blocks; `niri validate` rejects a semantic error; no managed node
  is duplicated by an edit.
- Apply: backup rotation, atomic replace, symlink target, mode preservation,
  external-change conflict, failed validation leaves the file byte-identical.
- Detection: binary present/absent combinations; config-only does not enable.
- UI state: dirty transitions, child-window open/close, confirmation gating.
- System appearance/header: GTK4-only `settings.ini` `[Settings]` scoping and
  present/dark Light/Dark selection (dark or missing means Dark), `gtk.css`
  complete palette parsing and custom palette selection, bounded no-follow
  regular-file reads, no COSMIC/KDE app config readback,
  deduplicated/bounded GTK4 header button layouts with malformed multi-colon
  rejection and explicit empty layouts (`:`, `:menu`), GTK4-only minimize
  readback, pure reader usable without iced, and
  CLI `theming status/show` GTK4 appearance output. Header tests cover the
  47 px height, 12 px top-only radius, 32 px pill controls with
  hover/pressed overlays, tooltips/maximized view construction, rounded
  window background, styled theme reloads, transparent window settings,
  maximize state tracking, Alt+F4/F9/F10 shortcut mapping, and unchanged-file
  focus refresh skipping; `iced-headerbar` crate tests cover the pure parser,
  theme conversion, compounding alpha and HSL shade parsing, and widget
  styles/geometry/tooltips.
- i18n: en-US and it-IT key parity.

## 9. Build and Release

- Alpine 3.24 container, pinned Rust 1.89. `ci/Containerfile` installs the
  pinned `niri=25.11-r2` from the Alpine 3.24 base repositories before adding
  the `@edge-main`/`@edge` repositories. `@edge-main` supplies the pinned
  `musl`/`musl-dev`/`musl-utils` `1.2.6-r9` overlay fixing CVE-2026-107891;
  other edge tools (gitleaks, cargo-geiger, cargo-machete) are unversioned.
  The image copies the system musl `libc.a`/CRT objects into
  rustup's self-contained musl sysroot so the static-pie release binaries link
  system musl 1.2.6-r9; `scripts/verify.sh` verifies all seven release binaries
  are static-pie and rejects legacy musl 1.2.3 strings in the sysroot.
- `ci/Containerfile` is the single build, test, static-analysis, and packaging
  image. It installs the Rust toolchain under `/opt/rustup` and `/opt/cargo`
  and runs as non-root `builder` (UID/GID 1000); Makefile and GitHub CI,
  release, and upstream workflows also pass the host non-root UID/GID so
  mounted `/work/artifacts` files stay host-owned.
- Nix flake exposes `packages.<system>.default` and `checks` for
  `x86_64-linux` and `aarch64-linux`.
- Tagged releases publish a binary tarball containing `desktop-settings`,
  `dsctl`, `ashell-validate`, `greetd-validate`, `veila-validate`, `stasis-validate`,
  `raffi-validate`, the
  `libexec/desktop-settings-privileged` helper copy, the polkit action policy,
  the desktop entry, the icon, README, LICENSE, NOTICE, UPSTREAM.toml,
  THIRD-PARTY-NOTICES.md, and a sha256 file. Tarball members use numeric root
  ownership (UID/GID 0), fixed `0755`/`0644` modes (binaries/helper `0755`;
  policy, desktop entry, icon, and docs `0644`), sorted order, and fixed
  mtime/gzip metadata so repeated packaging is byte-identical.
  The separate third-party notice asset carries the full deterministic license
  bundle: crate metadata, SHA-256-deduplicated
  license/copyright texts from locked sources, and SPDX fallback texts without
  invented copyright (licenses are enforced by cargo-deny and recorded in the
  SBOMs). The Nix package installs the generated `THIRD-PARTY-NOTICES.md` in
  `share/doc/desktop-settings` and applies the release archive plus
  gitignore/secret/temp filters to its source; installing the helper at
  `/usr/libexec` and policy at `/usr/share/polkit-1/actions` remains an
  administrator/package-manager step. They also publish a source tarball
  `desktop-settings-<version>-source.tar.gz` with fixed modes and sha256,
  excluding local agent/skill tooling (`.agents/`, `.agent-memory/`,
  `.opencode/`, `.opencode-agents-version`, `skills-lock.json`, `opencode.json`)
  and `references/` via `.gitattributes`, plus deterministic CycloneDX SBOM
  files (normalized work paths/refs, commit timestamp, and serial number).
  Release artifacts receive GitHub build provenance attestations; detached
  GPG/cosign signing of tags/checksums remains deferred. The helper and policy
  must be installed root-owned by the package manager or an administrator;
  privileged greeter writes fail closed without them.
- `ci.yml` runs the blocking gate on pushes to `main` and pull requests.
  `nix.yml` runs independently on `v*` tags and is not a dependency of
  `release.yml` publish; a Nix check failure does not block GitHub release
  publication. `release.yml` validates the tag against `Cargo.toml` and
  `CHANGELOG.md`, checks the tag is clean, scopes contents write to its publish
  job, and publishes on `v*` tags. CI, release, and upstream workflows create
  writable `home`, `cargo-home`, and (for release) `dist` directories under a
  fresh `${RUNNER_TEMP}/desktop-settings-artifacts` path, reject symlinked
  artifact roots, mount that directory at `/work/artifacts`, and point Cargo
  cache paths, SBOM/dist copies, attestations, uploads, and reports there
  instead of using any PR-controlled checkout `artifacts/` path.
- The Nix flake source filter uses the same exclusions as the release source
  archive for local agent/skill tooling, `opencode.json`, and `references/`.

## 10. Acceptance Criteria

- [x] App starts on Niri 25.11-r2 and shows enabled component sections.
- [x] Ashell section is absent when `ashell` or `ashell-validate` is not on
      `PATH`; greetd, Veila, Stasis, and Raffi sections are absent when their
      validator is missing; Niri section is absent when `niri` is not on `PATH`.
- [x] Every pinned ashell tag field is reachable in the UI and round-trips.
- [x] Every managed Niri group in `docs/coverage/niri.md` is reachable and
      round-trips.
- [x] Comments, includes, ordering, and unknown nodes survive both editors.
- [x] Invalid TOML, invalid enum values, and invalid KDL never reach disk.
- [x] `niri validate` failure blocks Niri Apply; greetd, Veila, Stasis, and Raffi
      validator failures block their Apply paths.
- [x] Apply writes a backup and atomically replaces the target.
- [x] Child windows open for confirmations and long lists.
- [x] English and Italian catalogs are complete.
- [x] Uniform theming from the Ashell palette is available in GUI and CLI,
      writes COSMIC RON and safe Wezterm config, and writes LibreOffice color
      schemes through a marker-owned `registrymodifications.xcu` block for
      native and Flatpak profiles. The GUI header bar and app theme read GTK4
      only (`gtk-4.0/settings.ini` and `gtk.css` palette) through
      `iced-headerbar` and always draw the COSMIC-style client-side header bar
      (`transparent=true`, `decorations=false`, rounded top-only window
      background); COSMIC is a writer destination only.
- [x] Full blocking gate and Nix package pass.
- [x] Tagged release contains the musl binary tarball and checksum.
- [x] Repository is public at `skea999/desktop-settings`.

## 11. Risks

| Risk | Impact | Mitigation |
|------|--------|------------|
| `AshellValues` model drifts from `ashell-validate` parser | Invalid writes or false rejections | Full-field fixture, round-trip tests, every Apply validated by the binary, upstream pin check and manual schema review |
| Full ashell hand-written model is large | Long implementation | Typed structs per section, fixture-driven tests, sections split in UI |
| Lossless KDL editing is hard | Comments or includes damaged | Span-based text replacement, golden fixtures, property tests |
| Niri output format changes | Validation mismatch | Target 25.11-r2, use official binary, record version in About |
| wgpu fails in VM | App cannot render | tiny-skia fallback enabled in iced |
| Build time grows | Slow CI | No niri-config/smithay; single container; Cargo cache |
| External edits race with Apply | User loses changes | Conflict detection, Reload/Overwrite confirmation |
| `raffi-validate` schema misses upstream Raffi | False acceptance or rejection | Pin `0.27.0` schema sha256 in UPSTREAM.toml, embedded schema unchanged, upstream example tests and fixtures reviewed |
| `greetd-validate` schema misses upstream greetd | False acceptance or rejection | Pin `0.10.3` source/config/man hashes in UPSTREAM.toml, fixture tests + upstream sample/man rule review |
| `ashell-validate` missing on user systems | Ashell section unusable | Section hidden without the binary; packaging ships both binaries |
| `greetd-validate`/`veila-validate`/`stasis-validate`/`raffi-validate` missing on user systems | greetd/Veila/Stasis/Raffi sections unusable | Sections hidden without their validators; packaging and Nix install all five validator binaries |
| `raffi-validate` missing on user systems | Raffi section unusable | Section hidden without its validator; packaging and Nix install all five validator binaries |
| Stasis validator schema misses FeralOS pin | False acceptance or rejection | Pin `1.6.3` in UPSTREAM.toml, test FeralOS fixture + upstream examples, document 1.7 forward keys |
