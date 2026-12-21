# Theming coverage

Upstream palette source: Ashell tag `0.12.1` `[appearance]`. Theming core adapted from Ursine
(`src/ursine-core/src/modules/theming/`, ISC; see NOTICE and UPSTREAM.toml).
Status: **complete** (core, GUI, and CLI phase 2). COSMIC is written directly
as RON config under the resolved config root without adding git crates; Wezterm
writes a generated config only when no user config exists. LibreOffice color
schemes are written via marker-owned `registrymodifications.xcu` XML for native
and Flatpak profiles.

## Snapshot source

`desktop-settings-core::theming` reads the resolved Ashell config read-only
and never writes it. Supported `[appearance]` fields:

- colors: `background_color` (Simple hex or Complete table; `weak` feeds
  `surface`, `strong` feeds `outline`), `primary_color`, `success_color`,
  `warning_color`, `danger_color` (normalized as `error`), `text_color`
  (normalized as `foreground`), `workspace_colors`,
  `special_workspace_colors`; Complete appearance colors validate
  `base`/`strong`/`weak`/`text`;
- fonts: `font_name` (control characters, `=`, quotes, and surrounding
  whitespace rejected; absent means leave configured fonts alone),
  `font_weight` enum to numeric CSS weight (100–900), `scale_factor` (finite,
  `0 < scale <= 2`);
- radius: `appearance.bar.radius` and `appearance.modules.*.radius` tokens
  (`none=0`, `sm=4`, `md=8`, `lg=16`, `xl=32`; CSS shorthand arrays accepted);
  the first positive value becomes `corner_radius`.

Omitted fields mirror Ashell defaults: background `#1a1b26` with weak
`#24273a` and strong `#414868`, primary `#7aa2f7`, success `#9ece6a`, warning
`#e0af68`, danger `#f7768e`, text `#a9b1d6`, workspace colors
`#7aa2f7`/`#9ece6a`, weight 400, scale 1.0.

Derived colors use Ursine's color math: `secondary = mix(primary, background,
0.65)`, `muted = mix(background, foreground, 0.55)`, with DMS-compatible
fallbacks for `surface` (`mix(background, foreground, 0.06)`) and `outline`
(`mix(background, foreground, 0.3)`) when Complete tokens are absent. `dark`
comes from background luminance. Invalid hex values, wrong shapes, invalid
weights/scales/radius tokens, and unsafe labels fail snapshot creation.

## Targets

All writes are under validated user-owned roots: resolved `HOME`, `config_home`
(absolute non-empty `XDG_CONFIG_HOME`, else `~/.config`), and `data_home`
(absolute non-empty `XDG_DATA_HOME`, else `~/.local/share`). Each root must be
absolute with only normal components and must not be or canonicalize to `/`;
relative/empty XDG values fall back to the defaults. Writes are confined to the
root that owns them. They are atomic and idempotent, with the core backup
rotation (five siblings), `desktop-settings` markers where content is merged,
parent path containment checks, and symlink/`..` rejection. The public apply
boundary validates and normalizes snapshot colors (`#rrggbb`/`#rrggbbaa`),
labels (no controls, `=`, or quotes), cursor/icon fields, weight/scale, and
radius bounds; writers also escape Wezterm Lua single-quoted strings, reject
newline/`=` in INI/env values, and escape RON controls/quotes/backslashes. The
Ashell config and all read-only sources are never modified.

In the table, `${XDG_CONFIG_HOME:-~/.config}` resolves to `config_home` and
`${XDG_DATA_HOME:-~/.local/share}` resolves to `data_home`; `~` is the
validated `HOME`.

| Target | Written artifact | Availability |
|---|---|---|
| GTK3 | `${XDG_CONFIG_HOME:-~/.config}/gtk-3.0/settings.ini` (`gtk-theme-name` with adw-gtk3-dark when installed, `gtk-application-prefer-dark-theme`, font, decoration layout) + generated `gtk.css` (palette, GTK3 legacy aliases, `.titlebutton` restyle); custom `gtk.css` without marker preserved; existing LibreOffice registry untouched by GTK3; LibreOffice has its own target row | always |
| GTK4 | `${XDG_CONFIG_HOME:-~/.config}/gtk-4.0/settings.ini` (`gtk-application-prefer-dark-theme`, font, decoration layout) + generated `gtk.css` (`windowcontrols` restyle); custom `gtk.css` without marker preserved | always |
| GTK2 | `~/.gtkrc-2.0` color scheme; custom file without marker preserved | always |
| Qt5/Qt6 | `${XDG_CONFIG_HOME:-~/.config}/qt5ct/colors/desktop-settings-ashell.conf` and `qt6ct` equivalent + `color_scheme` merged into `qt*ct.conf`; OBS Studio `.ovt` variant + `user.ini` merge under `${XDG_CONFIG_HOME:-~/.config}/obs-studio` when present (attached to Qt6) | config dir or `/usr/bin`, `/usr/local/bin` tool present; OBS config dir for OBS |
| KDE | `${XDG_DATA_HOME:-~/.local/share}/color-schemes/desktop-settings-ashell.colors` + merged `${XDG_CONFIG_HOME:-~/.config}/kdeglobals` (`ColorScheme`, `[WM] ButtonsOnLeft=`, `ButtonsOnRight=IAX/AX`, font) + Konsole scheme/profile under `${XDG_DATA_HOME:-~/.local/share}/konsole` and `DefaultProfile` merged into `${XDG_CONFIG_HOME:-~/.config}/konsolerc`; `kdeglobals` `[WM]` buttons also feed the minimize/header-bar readback fallback when GTK layouts are absent or invalid | `kwriteconfig5/6`, `kdeglobals`, color-schemes, Konsole, or `konsolerc` present |
| Flatpak | `${XDG_DATA_HOME:-~/.local/share}/flatpak/overrides/global` `[Context] filesystems=` read-only mounts for gtk-3.0/gtk-4.0/qt5ct/qt6ct | `/usr/bin/flatpak` |
| Environment | `${XDG_CONFIG_HOME:-~/.config}/environment.d/95-desktop-settings-theme.conf` (`QT_QPA_PLATFORMTHEME=qt6ct`/`qt5ct` when that tool is available) | always |
| Portal | no direct file; reported skipped because the portal derives color/font from GTK/Qt/KDE | portal config or `/usr/share/xdg-desktop-portal` |
| Firefox | every Firefox and Thunderbird profile in host/flatpak `profiles.ini`: `chrome/userChrome.css` (marker-owned; custom preserved) + merged `user.js` prefs; escaped/outside profiles rejected | `profiles.ini` present |
| VSCodium/Code | in-place JSONC merge of `User/settings.json` `workbench.colorCustomizations` + terminal palette, preserving comments, formatting, trailing commas, key order, and unrelated/duplicate members | `${XDG_CONFIG_HOME:-~/.config}/VSCodium` or `Code` |
| Alacritty | `${XDG_CONFIG_HOME:-~/.config}/alacritty/desktop-settings-ashell.toml` + `general.import` entry in `alacritty.toml` | config dir or binary present |
| Kitty | `${XDG_CONFIG_HOME:-~/.config}/kitty/desktop-settings-theme.conf` + exact uncommented `include` in `kitty.conf` | config dir or binary present |
| Ghostty | marker-delimited block in `${XDG_CONFIG_HOME:-~/.config}/ghostty/config` | config dir or binary present |
| Foot | marker-owned `[colors]` section in `${XDG_CONFIG_HOME:-~/.config}/foot/foot.ini`; custom section without marker preserved | config dir or binary present |
| Wezterm | marker-owned `${XDG_CONFIG_HOME:-~/.config}/wezterm/wezterm.lua` with the Ashell palette and full ANSI palette (no `color_scheme`), created/updated only when no user config exists; existing `WEZTERM_CONFIG_FILE`, resolved XDG, `~/.config/wezterm`, host, or `~/.wezterm.lua` config preserved | config dir, `~/.wezterm.lua`, or binary present |
| Cava | marker-owned `[color]` section in `${XDG_CONFIG_HOME:-~/.config}/cava/config`; custom section preserved | config dir present |
| Electron | `--gtk-version=4` appended once to `${XDG_CONFIG_HOME:-~/.config}/electron-flags.conf`, including Flatpak Logseq `~/.var/app/com.logseq.Logseq/config/electron-flags.conf` | flags file, Logseq dir, or binary present |
| Galculator | five `display_*_color` keys merged into `[general]` of `${XDG_CONFIG_HOME:-~/.config}/galculator/galculator.conf`, other keys preserved | binary or config present |
| COSMIC | direct RON writer under `${XDG_CONFIG_HOME:-~/.config}/cosmic/com.system76.CosmicTheme.{Dark,Light}/v2/<field>` and `com.system76.CosmicTheme.Mode/v1/{is_dark,auto_switch}`; hand-written libcosmic RON schema with `ColorRepr` `#rrggbbaa` values, no git dependencies, symlink-escape rejection; does not write the pre-existing `com.system76.CosmicComp/v1/decoration_preference` input | always |
| LibreOffice | marker-owned XML block in `${XDG_CONFIG_HOME:-~/.config}/libreoffice/4/user/registrymodifications.xcu` and Flatpak `~/.var/app/org.libreoffice.LibreOffice/.config/libreoffice/4/user/registrymodifications.xcu` defining/selecting `desktop-settings-ashell` ColorScheme (real LO XCU items/colors, decimal RGB), preserving foreign XML/comments; skips when no profile dir exists | native or Flatpak LibreOffice profile dir |

## Implementation notes

- All targets in the table above are implemented; target availability still
  decides whether a row is offered. GUI and CLI use the typed core API (see
  below).
- VSCodium/Code JSONC merging splices only affected values: comments,
  whitespace, formatting, trailing commas, key order, and unrelated or duplicate
  members stay byte-for-byte; the first matching target key is updated, and
  malformed JSONC or invalid UTF-8 fails the target without writing.

## Three-button baseline

`show_minimize` defaults to true; GTK3/GTK4 write
`gtk-decoration-layout=:minimize,maximize,close` (or `:maximize,close` when
false), KDE writes `ButtonsOnRight=IAX` (or `AX`) with `ButtonsOnLeft=`, and
the state reads back (`show_minimize` is true when the layout contains the
minimize button) through the same GTK3-then-GTK4-then-KDE layout reader used
for the GUI header bar: `[Settings] gtk-decoration-layout` from
`gtk-3.0/settings.ini` then `gtk-4.0/settings.ini`, falling back to KDE
`kdeglobals` `[WM]` `ButtonsOnLeft`/`ButtonsOnRight` (`I` minimize, `A`
maximize, `X` close; unknown letters invalidate the KDE layout and duplicate
recognized letters are deduplicated), then the built-in right-side
`minimize,maximize,close` default. GTK layout values with multiple `:`
separators are invalid and fall through to the KDE/default reader.

## CLI

`dsctl theming` exposes the typed core API with an optional Ashell config
override (`--config`) and the existing `ConfigPaths` resolution. All three
subcommands require the Ashell component (`ashell` plus `ashell-validate`) like
the GUI and exit `2` when either binary is missing. `theming status` and
`theming show` also report the read-only `system_appearance` inputs
(decoration preference and `header_bar_visible`, GTK button layout, and
optional COSMIC palette) in text and JSON; `theming apply` never writes
`CosmicComp/v1/decoration_preference`.

- `dsctl theming status [--config PATH] [--json]` reports availability,
  source, the minimize toggle state (read back from GTK3/GTK4 `settings.ini`
  with KDE `kdeglobals` fallback), and every target row. A missing config is
  inactive (`available: false`) and exits `0`; invalid or unreadable
  `HOME`/XDG root exits `2`.
- `dsctl theming show [--config PATH] [--json]` prints the normalized
  snapshot (colors, fonts, weight, scale, dark/light, radius, workspace
  colors) plus target availability and the minimize toggle.
- `dsctl theming apply [--config PATH] [--json] [--show-minimize true|false]
  [--no-minimize]` applies to every available target and prints per-target
  results (`results[].target/outcome/detail` in JSON). Invalid colors, invalid
  parse, missing Ashell config, or an unusable/root `HOME` or XDG root exit
  `2`. A target
  failure is reported per target and exits `1`; written/skipped-only runs exit
  `0`.
- Writes come only from the core writers under the validated user-owned roots
  (`HOME`, `config_home`, `data_home`; each non-root, normal components, never
  outside its owning root); the Ashell config and shell config are read-only.

## App header bar and theme

The GUI renders its own client-side iced header bar on every window (title,
draggable area, and minimize/maximize/close buttons) and follows COSMIC's
standard generated skin instead of a custom app-only config:

- Reads `${XDG_CONFIG_HOME:-$HOME/.config}/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark`
  and selects `com.system76.CosmicTheme.Dark/v2/*` or `Light/v2/*`.
- Maps `background.base` -> background, `background.on` -> foreground,
  `accent.base` -> primary, `success.base` -> success, `warning.base` -> warning,
  `destructive.base` -> danger/error, and `corner_radii.radius_s` -> header-bar
  radius into an iced custom palette.
- Reads `cosmic/com.system76.CosmicComp/v1/decoration_preference`, a
  pre-existing COSMIC input that `theming apply` does not generate (only
  `CosmicTheme.{Dark,Light}/v2/*` and `CosmicTheme.Mode/v1/*` are generated).
  Upstream COSMIC defaults to `ServerSide`; the app uses `ClientSide` only as a
  fallback when the file is missing or invalid, so it still draws its client
  header bar on compositors without server decorations. When the file exists,
  `ServerSide` hides the client bar and requests compositor decorations, while
  `ClientSide` draws the client bar with window decorations disabled.
- Reads standard `gtk-decoration-layout` from `[Settings]` in
  `gtk-3.0/settings.ini` then `gtk-4.0/settings.ini` for button order/count
  (for example `:minimize,maximize,close` vs `:maximize,close` or `close:`);
  layouts with more than one `:` separator are rejected. When no valid GTK
  layout is present, falls back to KDE `kdeglobals` `[WM]`
  `ButtonsOnLeft`/`ButtonsOnRight` (`I` minimize, `A` maximize, `X` close;
  unknown letters invalidate the KDE layout). Recognized button tokens are
  deduplicated and bounded to the three supported controls; missing/invalid
  values use the default right-side minimize/maximize/close layout.
- The hand-written RON reader is bounded (nesting-depth and node-count limits,
  trailing input rejected); malformed or truncated appearance files fall back.
- Refreshes on startup, Theming/Ashell refresh and Apply, and window focus.
  Missing/invalid COSMIC skin files fall back to the Ashell snapshot palette
  and then `Theme::Dark`.

## GUI

The Theming section is shown when the Ashell component is detected (`ashell`
plus `ashell-validate`) and the `features.theming` flag is enabled (default
true; toggle it from the Settings page or `dsctl settings set theming false`).
The `dsctl theming` commands refuse with a clear message when the flag is
disabled and otherwise require the Ashell component like the GUI. It reads the
Ashell config path from `ConfigPaths` (including `--ashell-config`). It reads
the persisted file only; unsaved Ashell drafts are never used until Apply writes
them.

- Inactive/missing config is shown clearly; invalid colors/parse errors and
  reload errors are displayed, and the theme falls back to `Theme::Dark`.
- The section renders color swatches and palette values, fonts, dark/light
  mode, radius, workspace colors, target availability rows, the Show minimize
  checkbox, Reload, and Apply.
- Apply opens the existing confirmation child window. Confirmed applies run
  through the GUI worker runtime (inline, manual queue, or threaded in tests),
  disable duplicate actions while pending, and report every target result plus
  success/partial error notices. The Ashell config is unchanged by theming
  apply.
- Loading, Reload, Ashell Reload, and successful Ashell Apply refresh the
  status, snapshot, target rows, minimize state, and GUI theme from disk.
- Global GUI chrome: the iced header bar and theme read COSMIC's generated
  `CosmicTheme.{Dark,Light}/v2/*` and `CosmicTheme.Mode/v1/*` files, the
  pre-existing `CosmicComp/v1/decoration_preference` input, and standard GTK
  `gtk-decoration-layout` files. Core `ThemeSnapshot` colors also remain the
  fallback and become an iced custom `Palette` via
  `desktop_settings_gui::theme::from_theming_snapshot`; COSMIC colors take
  precedence through `theme::from_cosmic_theme`. Applied through `App::theme`
  to every window and widget; extended palette colors derive from that base so
  sidebar/button styles stay readable. Unavailable or invalid snapshots fall
  back to `Theme::Dark`.
- All labels, target names, statuses, outcomes, notices, and confirmation
  strings are in both `en-US` and `it-IT` catalogs with key-parity tests.

## Tests

`tests/desktop-settings-core/theming.rs` (with fixtures in
`tests/desktop-settings-core/fixtures/`) covers Simple/Complete/default
palettes, invalid colors/labels/weights/scales/radius, dark and light
detection, target availability in temp homes, marker preservation, all applied
writers (including COSMIC RON, Wezterm safe config, Thunderbird profiles,
Konsole/KDE, OBS, GTK prefer-dark, Flatpak Electron/Logseq, and LibreOffice
XCU injection/idempotency/escaping), idempotency, backup rotation, mode preservation,
symlink/`..` escape rejection, malicious-snapshot boundary rejection and
normalization, Lua/RON escaping helpers, comment-preserving `user.js` merge,
per-target written/skipped/failed reports, minimize toggle read-back,
read-only Ashell config, and serialization shapes. System appearance tests
cover COSMIC generated-theme precedence, pre-existing decoration preference and
`ClientSide` fallback, bounded RON parsing (nesting depth, node count, and
trailing garbage), deduplicated/bounded GTK header button layouts with
`[Settings]` section scoping and malformed multi-colon rejection, and KDE
`kdeglobals` `[WM]` button layout readback for appearance and minimize state
(including GTK precedence, invalid letters, empty layouts, and deduplication).

`tests/desktop-settings-cli/cli.rs` covers status/show JSON fields, default
and override config paths, apply writes under a temp HOME, target report
outcomes (including COSMIC and Wezterm written), minimize toggle effects and
`--no-minimize`, invalid colors/missing config exit `2`, failed target exit
`1` with no outside-home writes, root HOME rejection, `WEZTERM_CONFIG_FILE`
preservation, missing component/validator fail-closed behavior for
`show`/`theming`, unchanged Ashell config, and CLI/GUI command parity.

`tests/desktop-settings-gui/app.rs` covers section visibility/inactive state,
palette rendering and custom global theme, confirmation gating, apply success
and per-target failure reports, minimize toggle, error/fallback handling,
COSMIC-driven header bar/theme precedence with decoration preference and GTK
button layouts, reload/re-apply theme updates (ignoring drafts until applied),
deferred worker pending/stale handling, and deterministic inline/manual
executors.
`tests/desktop-settings-i18n/i18n.rs` asserts every theming key exists in both
catalogs. All tests use the shared Cargo target temp helper (no host `/tmp`
writes).
