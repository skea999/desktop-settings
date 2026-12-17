# Theming coverage

Upstream palette source: Ashell post-tag snapshot `0.12.1-171-g650887e`
`[appearance]`. Theming core adapted from Ursine
(`src/ursine-core/src/modules/theming/`, ISC; see NOTICE and UPSTREAM.toml).
Status: **complete** (core, GUI, and CLI phase 2). COSMIC is intentionally
unavailable and Wezterm is intentionally report-only; both were ported from
Ursine with those documented limits rather than silent writes.

## Snapshot source

`desktop-settings-core::theming` reads the resolved Ashell config read-only
and never writes it. Supported `[appearance]` fields:

- colors: `background_color` (Simple hex or Complete table; `weak` feeds
  `surface`, `strong` feeds `outline`), `primary_color`, `success_color`,
  `warning_color`, `danger_color` (normalized as `error`), `text_color`
  (normalized as `foreground`), `workspace_colors`,
  `special_workspace_colors`; Complete appearance colors validate
  `base`/`strong`/`weak`/`text`;
- fonts: `font_name` (control characters, `=` and surrounding whitespace
  rejected; absent means leave configured fonts alone), `font_weight` enum to
  numeric CSS weight (100–900), `scale_factor` (finite, `0 < scale <= 2`);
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

All writes are under the resolved home directory, atomic and idempotent, with
the core backup rotation (five siblings), `desktop-settings` markers where
content is merged, parent path containment checks, and symlink rejection on
every parent component. The Ashell config and all read-only sources are never
modified.

| Target | Written artifact | Availability |
|---|---|---|
| GTK3 | `~/.config/gtk-3.0/settings.ini` (`gtk-theme-name`, font, decoration layout) + generated `gtk.css` (palette, GTK3 legacy aliases, `.titlebutton` restyle); custom `gtk.css` without marker preserved | always |
| GTK4 | `~/.config/gtk-4.0/settings.ini` + generated `gtk.css` (`windowcontrols` restyle); custom `gtk.css` without marker preserved | always |
| GTK2 | `~/.gtkrc-2.0` color scheme; custom file without marker preserved | always |
| Qt5/Qt6 | `~/.config/qt5ct/colors/desktop-settings-ashell.conf` and `qt6ct` equivalent + `color_scheme` merged into `qt*ct.conf` | config dir or `/usr/bin`, `/usr/local/bin` tool present |
| KDE | `~/.local/share/color-schemes/desktop-settings-ashell.colors` + merged `kdeglobals` (`ColorScheme`, `[WM] ButtonsOnLeft=`, `ButtonsOnRight=IAX/AX`, font) | `kwriteconfig5/6`, `kdeglobals`, or color-schemes dir present |
| Flatpak | `~/.local/share/flatpak/overrides/global` `[Context] filesystems=` read-only mounts for gtk-3.0/gtk-4.0/qt5ct/qt6ct | `/usr/bin/flatpak` |
| Environment | `~/.config/environment.d/95-desktop-settings-theme.conf` (`QT_QPA_PLATFORMTHEME=qt6ct`/`qt5ct` when that tool is available) | always |
| Portal | no direct file; reported skipped because the portal derives color/font from GTK/Qt/KDE | portal config or `/usr/share/xdg-desktop-portal` |
| Firefox | every profile in host/flatpak `profiles.ini`: `chrome/userChrome.css` (marker-owned; custom preserved) + merged `user.js` prefs | `profiles.ini` present |
| VSCodium/Code | merged JSONC `User/settings.json` `workbench.colorCustomizations` + terminal palette, other keys preserved | `.config/VSCodium` or `.config/Code` |
| Alacritty | `desktop-settings-ashell.toml` + `general.import` entry in `alacritty.toml` | config dir or binary present |
| Kitty | `desktop-settings-theme.conf` + exact uncommented `include` in `kitty.conf` | config dir or binary present |
| Ghostty | marker-delimited block in `~/.config/ghostty/config` | config dir or binary present |
| Foot | marker-owned `[colors]` section in `foot.ini`; custom section without marker preserved | config dir or binary present |
| Wezterm | intentionally skipped: `wezterm.lua` has no safe merge point; reported skipped with detail | config dir or binary present |
| Cava | marker-owned `[color]` section in `~/.config/cava/config`; custom section preserved | config dir present |
| Electron | `--gtk-version=4` appended once to `electron-flags.conf` | flags file or binary present |
| Galculator | five `display_*_color` keys merged into `[general]` of `galculator.conf`, other keys preserved | binary or config present |
| COSMIC | intentionally unavailable/skipped | see below |

## Deferred targets and reasons

- **COSMIC**: Ursine writes `com.system76.CosmicTheme.Dark`/`.Light` and
  `com.system76.CosmicTheme.Mode` with `cosmic-config` and `cosmic-theme`,
  which are pinned as git dependencies. This workspace's `deny.toml` allows no
  git sources (`allow-git = []`), and writing the per-field RON config tree by
  hand would duplicate the full libcosmic theme schema and risk corrupting user
  themes. The target therefore reports unavailable/skipped with a detail naming
  `cosmic-config`, `cosmic-theme`, and `deny.toml`, and writes nothing.
- **Wezterm**: ported behavior is report-only (`no safe merge point; colors
  left to the user`), matching the Ursine spec. It is available when
  `~/.config/wezterm` or `wezterm` exists but is always reported skipped.
- **GUI and CLI**: implemented in phase 2 over the typed core API (see below).

## Three-button baseline

`show_minimize` defaults to true; GTK3/GTK4 write
`gtk-decoration-layout=:minimize,maximize,close` (or `:maximize,close` when
false), KDE writes `ButtonsOnRight=IAX` (or `AX`) with `ButtonsOnLeft=`, and
the state reads back from the written `settings.ini` files.

## CLI

`dsctl theming` exposes the typed core API with an optional Ashell config
override (`--config`) and the existing `ConfigPaths` resolution:

- `dsctl theming status [--config PATH] [--json]` reports availability,
  source, minimize toggle state, and every target row. A missing config is
  inactive (`available: false`) and exits `0`; invalid or unreadable HOME
  exits `2`.
- `dsctl theming show [--config PATH] [--json]` prints the normalized
  snapshot (colors, fonts, weight, scale, dark/light, radius, workspace
  colors) plus target availability and the minimize toggle.
- `dsctl theming apply [--config PATH] [--json] [--show-minimize true|false]
  [--no-minimize]` applies to every available target and prints per-target
  results (`results[].target/outcome/detail` in JSON). Invalid colors, invalid
  parse, missing Ashell config, or an unusable/root HOME exit `2`. A target
  failure is reported per target and exits `1`; written/skipped-only runs exit
  `0`.
- Writes come only from the core writers under the validated `HOME` (never
  root, never outside home); the Ashell config and shell config are read-only.

## GUI

The Theming section is shown when the Ashell component is detected (`ashell`
plus `ashell-validate`), matching the component rule, and reads the Ashell
config path from `ConfigPaths` (including `--ashell-config`). It reads the
persisted file only; unsaved Ashell drafts are never used until Apply writes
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
- Global GUI theme: core `ThemeSnapshot` colors become an iced custom
  `Palette` (`background`, `text=foreground`, `primary`, `success`, `warning`,
  `danger=error`) via `desktop_settings_gui::theme::from_theming_snapshot`,
  applied through `App::theme` to every window and widget. Extended palette
  colors derive from that base so sidebar/button styles stay readable.
  Unavailable or invalid snapshots fall back to `Theme::Dark`.
- All labels, target names, statuses, outcomes, notices, and confirmation
  strings are in both `en-US` and `it-IT` catalogs with key-parity tests.

## Tests

`tests/desktop-settings-core/theming.rs` (with fixtures in
`tests/desktop-settings-core/fixtures/`) covers Simple/Complete/default
palettes, invalid colors/labels/weights/scales/radius, dark and light
detection, target availability in temp homes, marker preservation, all applied
writers, idempotency, backup rotation, mode preservation, symlink/`..` escape
rejection, per-target written/skipped/failed reports, minimize toggle
read-back, read-only Ashell config, and serialization shapes.

`tests/desktop-settings-cli/cli.rs` covers status/show JSON fields, default
and override config paths, apply writes under a temp HOME, target report
outcomes, minimize toggle effects and `--no-minimize`, invalid colors/missing
config exit `2`, failed target exit `1` with no outside-home writes, root HOME
rejection, unchanged Ashell config, and CLI/GUI command parity.

`tests/desktop-settings-gui/app.rs` covers section visibility/inactive state,
palette rendering and custom global theme, confirmation gating, apply success
and per-target failure reports, minimize toggle, error/fallback handling,
reload/re-apply theme updates (ignoring drafts until applied), deferred worker
pending/stale handling, and deterministic inline/manual executors.
`tests/desktop-settings-i18n/i18n.rs` asserts every theming key exists in both
catalogs. All tests use the shared Cargo target temp helper (no host `/tmp`
writes).
