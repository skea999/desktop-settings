# Theming coverage

Upstream palette source: Ashell tag `0.12.1` `[appearance]`. Theming core adapted from Ursine
(`src/ursine-core/src/modules/theming/`, ISC; see NOTICE and UPSTREAM.toml).
Status: **complete** (core, GUI, and CLI phase 2). COSMIC is written directly
as RON config under the resolved config root without adding git crates; Wezterm
writes a generated config only when no user config exists. LibreOffice color
schemes are written via marker-owned `registrymodifications.xcu` XML for native
and Flatpak profiles. App appearance and the GUI header bar read GTK4 only
through the reusable `iced-gtk-theme` crate, which owns the extended tinted
palette and generic widget styles; `iced-headerbar` provides the COSMIC-style
header bar widget and re-exports the reader. The reader resolves bounded local
same-directory CSS `@import` files and infers dark mode from the palette
background when `color-scheme` is absent, so foreign wrapper CSS works too. `iced-gtk-theme` paints the
rounded window background and is independently importable by other iced apps. COSMIC and KDE are writer destinations only.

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
newline/`=` in INI/env values (the foot `[main] font=Family:size=N` value is
built from the validated label and checked point size, not arbitrary input),
and escape RON controls/quotes/backslashes. The
Ashell config and all read-only sources are never modified.

In the table, `${XDG_CONFIG_HOME:-~/.config}` resolves to `config_home` and
`${XDG_DATA_HOME:-~/.local/share}` resolves to `data_home`; `~` is the
validated `HOME`.

| Target | Written artifact | Availability |
|---|---|---|
| GTK3 | `${XDG_CONFIG_HOME:-~/.config}/gtk-3.0/settings.ini` (`gtk-theme-name` with adw-gtk3-dark when installed, `gtk-application-prefer-dark-theme`, `gtk-font-name` from Ashell UI family + scaled point, decoration layout) + complete generated `gtk.css` (every libadwaita named color — accent/destructive/success/warning/error bg/fg/color sets, window/view/headerbar/sidebar/secondary-sidebar/card/dialog/popover/thumbnail/overview surfaces, borders/backdrops/shades/scrollbar outline — plus GTK3 legacy aliases (`theme_*`, `insensitive_*`, `content_view_bg`, `panel_*`, `link_*`, `wm_*`), explicit palette rules for GTK3 fallback themes (window/headerbar/buttons/entries/menus/tooltips), and `.titlebutton` restyle; no top-level `color-scheme` declaration, which GTK rejects as a pseudo-class selector — dark mode comes from `settings.ini`); custom `gtk.css` without marker preserved; existing LibreOffice registry untouched by GTK3; LibreOffice has its own target row | always |
| GTK4 | `${XDG_CONFIG_HOME:-~/.config}/gtk-4.0/settings.ini` (`gtk-application-prefer-dark-theme`, `gtk-font-name` from Ashell UI family + scaled point, decoration layout) + complete generated `gtk.css` (same full libadwaita palette + legacy aliases; `windowcontrols` restyle; no top-level `color-scheme` declaration); custom `gtk.css` without marker preserved | always |
| GTK2 | `~/.gtkrc-2.0` color scheme + `gtk-font-name` from Ashell UI family + scaled point; custom file without marker preserved | always |
| Qt5/Qt6 | `${XDG_CONFIG_HOME:-~/.config}/qt5ct/colors/desktop-settings-ashell.conf` and `qt6ct` equivalent + `color_scheme` merged into `qt*ct.conf`; `[Fonts] general` (Ashell UI family/point/weight) and `fixed` (Monospace family/point/weight) merged into `qt*ct.conf` when Ashell exposes `font_name`; OBS Studio `.ovt` variant + `user.ini` merge under `${XDG_CONFIG_HOME:-~/.config}/obs-studio` only when present (attached to Qt6) | always for Qt5/Qt6 defaults; OBS config dir for OBS |
| KDE | `${XDG_DATA_HOME:-~/.local/share}/color-schemes/desktop-settings-ashell.colors` + merged `${XDG_CONFIG_HOME:-~/.config}/kdeglobals` (`ColorScheme`, `[WM] ButtonsOnLeft=`, `ButtonsOnRight=IAX/AX`, `Font`/`MenuFont`/`ToolBarFont`/`SmallestReadableFont` from Ashell UI family/point/weight and `FixedFont` from Monospace) + Konsole scheme/profile under `${XDG_DATA_HOME:-~/.local/share}/konsole` (profile `[Appearance] Font`) and `DefaultProfile` merged into `${XDG_CONFIG_HOME:-~/.config}/konsolerc` | always |
| Flatpak | `${XDG_DATA_HOME:-~/.local/share}/flatpak/overrides/global` `[Context] filesystems=` read-only mounts for gtk-3.0/gtk-4.0/kdeglobals/qt5ct/qt6ct/color-schemes/icons plus `[Environment] QT_QPA_PLATFORMTHEME=kde`; writes per-app configs when present: LocalSend `data/org.localsend.localsend_app/shared_preferences.json` (`flutter.ls_theme`, `flutter.ls_color`, `flutter.ls_custom_color`; created when the Flatpak app is installed even before first launch), Organic Maps `config/OrganicMaps/settings.ini` (`NightMode`), Rclone Manager `data/com.rclone.manager/settings.json` (`runtime.theme`) | always; per-app keys when app data exists or LocalSend Flatpak install is present |
| Environment | `${XDG_CONFIG_HOME:-~/.config}/environment.d/95-desktop-settings-theme.conf` (`QT_QPA_PLATFORMTHEME=qt6ct`/`qt5ct` when that tool is available; Qt apps receive the qtct fonts) | always |
| Portal | no direct file; reported skipped because the portal derives color/font from GTK/Qt/KDE | always |
| Firefox | every Firefox-family browser (Firefox, Waterfox, LibreWolf, Floorp, Zen) and Thunderbird profile in host, XDG-config, and Flatpak roots (`~/.mozilla/firefox`, `~/.waterfox`, `$XDG_CONFIG_HOME/waterfox`, `~/.var/app/net.waterfox.waterfox/.waterfox`, equivalent LibreWolf/Floorp/Zen roots including Flatpak `config/librewolf/librewolf`, `~/.thunderbird`, Flatpak Mozilla/Thunderbird): `chrome/userChrome.css` (marker-owned; custom preserved) with `!important` palette tokens for Firefox and Thunderbird 115+/151 (`--layout-*`, `--tree-view-*`, sidebar/tab/button tokens and chrome surfaces) + merged `user.js` prefs (`toolkit.legacyUserProfileCustomizations.stylesheets=true`, `ui.systemUsesDarkTheme`, `browser.theme.content-theme`, `browser.theme.toolbar-theme`, and `font.name.sans-serif.x-western` (Ashell UI family), `font.name.monospace.x-western` (Monospace), `font.size.variable.x-western` (scaled 16px), `font.size.monospace.x-western` (scaled 13px) when `font_name` is set); escaped/outside profiles rejected | `profiles.ini` present |
| VSCodium/Code | in-place JSONC merge of `User/settings.json` `workbench.colorCustomizations` + terminal palette + `editor.fontFamily`/`editor.fontSize`/`editor.fontWeight` and `terminal.integrated.fontFamily`/`terminal.integrated.fontSize` when `font_name` is set, preserving comments, formatting, trailing commas, key order, and unrelated/duplicate members | `${XDG_CONFIG_HOME:-~/.config}/VSCodium` or `Code` |
| Alacritty | `${XDG_CONFIG_HOME:-~/.config}/alacritty/desktop-settings-ashell.toml` (`[font] size` + `[font.normal] family` from Ashell when `font_name` is set, `[window] decorations_theme_variant` = `Dark`/`Light` from the snapshot so the Adwaita CSD header bar matches the mode) + `general.import` entry in `alacritty.toml`; the Wayland CSD header itself only supports the Adwaita dark/light variants, not custom palette colors | config dir or binary present |
| Kitty | `${XDG_CONFIG_HOME:-~/.config}/kitty/desktop-settings-theme.conf` (`font_family`/`font_size` from Ashell when `font_name` is set) + exact uncommented `include` in `kitty.conf` | config dir or binary present |
| Ghostty | marker-delimited block in `${XDG_CONFIG_HOME:-~/.config}/ghostty/config` (`font-family`/`font-size` from Ashell when `font_name` is set) | config dir or binary present |
| Foot | marker-owned `[colors]` section in `${XDG_CONFIG_HOME:-~/.config}/foot/foot.ini` + `[main] font=Family:size=N` (`Family` from Ashell UI font) when `font_name` is set; custom `[colors]` without marker preserves the file and skips the target | config dir or binary present |
| Wezterm | marker-owned `${XDG_CONFIG_HOME:-~/.config}/wezterm/wezterm.lua` with the Ashell palette, full ANSI palette (no `color_scheme`), and `font = wezterm.font('Family')`/`font_size` when `font_name` is set, created/updated only when no user config exists; existing `WEZTERM_CONFIG_FILE`, resolved XDG, `~/.config/wezterm`, host, or `~/.wezterm.lua` config preserved | config dir, `~/.wezterm.lua`, or binary present |
| Cava | marker-owned `[color]` section in `${XDG_CONFIG_HOME:-~/.config}/cava/config`; custom section preserved; Cava exposes no font key and uses the terminal font | config dir present |
| Electron | `--gtk-version=4` appended once to `${XDG_CONFIG_HOME:-~/.config}/electron-flags.conf`, including Flatpak Logseq `~/.var/app/com.logseq.Logseq/config/electron-flags.conf` (GTK4 exposes the propagated GTK fonts); when Logseq is detected, merges marker-owned inline palette CSS into `:custom-css-url` in `~/.logseq/config/config.edn` (HSL/Tailwind/Radix and legacy `--ls-*` tokens, fonts/size) preserving comments and unrelated keys, preserving a foreign `:custom-css-url` or non-map file | flags file, `.logseq`/`Logseq` config dir, Logseq Flatpak install, or binary present |
| Galculator | five `display_*_color` keys merged into `[general]` of `${XDG_CONFIG_HOME:-~/.config}/galculator/galculator.conf` + `display_result_font`/`display_stack_font`/`display_module_font`/`button_font` from Ashell UI family + scaled point when `font_name` is set, other keys preserved | binary or config present |
| COSMIC | direct RON writer under `${XDG_CONFIG_HOME:-~/.config}/cosmic/com.system76.CosmicTheme.{Dark,Light}/v2/<field>` and `com.system76.CosmicTheme.Mode/v1/{is_dark,auto_switch}`; hand-written libcosmic RON schema with `ColorRepr` `#rrggbbaa` values plus `font`/`mono_font` (`family` from Ashell UI/Monospace and `weight` variant from `font_weight`) when `font_name` is set, no git dependencies, symlink-escape rejection; does not write the pre-existing `com.system76.CosmicComp/v1/decoration_preference` input | always |
| Niri | lossless KDL color merge in `${XDG_CONFIG_HOME:-~/.config}/niri/config.kdl` using the Niri model: root `layout` background, border/focus-ring/tab-indicator active/inactive/urgent colors + gradients, insert-hint color + gradient, shadow color/inactive-color; `overview` derived darker backdrop and workspace-shadow color; `recent-windows` highlight active/urgent colors; existing output background/backdrop colors and output/workspace layout override colors; existing window-rule border/focus-ring/tab-indicator/shadow colors and layer-rule shadow colors; themed gradient endpoints preserving angle/relative-to/interpolation, translucent shadow and insert-hint colors, and cursor theme/size when the snapshot carries a cursor; Niri has no font configuration key; preserves comments, includes, unknown nodes, non-color fields, and the presence/absence of optional overrides; manual Niri color edits are overwritten by theming apply | `niri` executable on `PATH` |
| LibreOffice | marker-owned XML block in `${XDG_CONFIG_HOME:-~/.config}/libreoffice/4/user/registrymodifications.xcu` and Flatpak `~/.var/app/org.libreoffice.LibreOffice/config/libreoffice/4/user/registrymodifications.xcu` defining/selecting `desktop-settings-ashell` ColorScheme (real LO XCU items/colors, decimal RGB), enabling `Office.Common/Appearance/LibreOfficeTheme=1` with `ApplicationAppearance` dark/light, and Writer `DefaultFont` family/height items (Standard/Heading/List/Caption/Index) from Ashell when `font_name` is set, preserving foreign XML/comments; skips when no profile dir exists | native or Flatpak LibreOffice profile dir |
| Raffi | lossless YAML merge in `${XDG_CONFIG_HOME:-~/.config}/raffi/raffi.yaml` via the Raffi model: `general.theme` (`dark`/`light`), `general.theme_colors` (`bg_base`, `bg_input`, `accent`, `accent_hover`, `text_main`, `text_muted`, derived accent-tinted `selection_bg`, `border`), `general.preview.colors` (`bg` blended over base, `bg_block`, `text_main`, `text_muted`, `accent`, `border`), and when `font_name` is set `general.font_family`/`general.font_size` plus `general.preview.font_family`/`font_size` (80% of UI point size)/`mono_font_family` from Ashell fonts; preserves comments, addons, unknown keys, lists, and unrelated general settings; manual Raffi theme edits are overwritten by theming apply | `raffi` on `PATH` or `${XDG_CONFIG_HOME:-~/.config}/raffi` present |
| Veila | lossless TOML merge in `${XDG_CONFIG_HOME:-~/.config}/veila/config.toml` via the Veila model: background `color`, `[visuals.palette]` (`foreground`, `muted`, `pending`, `rejected`), input/avatar/status/power/keyboard/battery/grid/weather/now-playing/username/clock/date/reveal/eye/caps-lock widget colors, and when `font_name` is set text/widget `font_family`/`font_weight`/`font_size` including existing layer rows; preserves comments, includes, unknown keys, theme selection, lock/idle/battery/weather settings, backdrop/layer rows, and unrelated fields; manual Veila theme edits are overwritten by theming apply | `veila` on `PATH` or `${XDG_CONFIG_HOME:-~/.config}/veila` present |
| Wayle | lossless TOML merge in `${XDG_CONFIG_HOME:-~/.config}/wayle/config.toml`: sets `[styling] theme-provider = "wayle"` and `[styling.palette]` `bg`, `surface`, `elevated`, `fg`, `fg-muted`, `primary`, `red`, `yellow`, `green`, and `blue` from the Ashell palette; preserves bar, modules, comments, and unrelated settings; manual Wayle theme edits are overwritten by theming apply | `wayle` on `PATH` or config dir present |
| DankMaterialShell | writes `${XDG_CONFIG_HOME:-~/.config}/DankMaterialShell/desktop-settings-ashell.json` (complete dark/light Material 3 color variants derived from Ashell) and merges `currentThemeName = "custom"` + absolute `customThemeFile` into `settings.json` via JSONC-preserving merge; preserves comments, configVersion, plugins, and unrelated settings; manual DMS theme edits are overwritten by theming apply | `dms` on `PATH` or config dir present |

`theming apply` sets the standard `org.gnome.desktop.interface color-scheme`
GSetting to `prefer-dark` (dark snapshot) or `default` (light) after the target
writes; xdg-desktop-portal, libadwaita, Electron, and Gecko read that channel.

## FeralOS desktop application coverage

Checked against FeralOS `internal_rules.yaml` desktop package sets:

- KDE desktop: `plasma` and `dolphin` use the KDE/Qt targets, `konsole` uses
  the KDE/Konsole target, and `ursine` uses the COSMIC target.
- Niri desktop: `dms-shell`/`dms-window-buttons` use the DankMaterialShell
  target, `alacritty` uses its target, and `libreoffice`, `galculator`,
  `firefox`, `cosmic-*`, and GNOME/GTK apps use their app, COSMIC, or GTK
  targets.
- niriWayle desktop: `wayle` uses the Wayle target, `veila`/`raffi` use their
  targets, and `firefox`, `thunderbird`, `libreoffice`, `galculator`,
  `obs-studio`, `alacritty`, `cosmic-*`, GNOME/GTK apps, and Flatpak GTK apps
  (`KeyRack`, `Flatseal`, `rclone-manager` via the Flatpak GTK mounts) use the
  corresponding targets; `com.logseq.Logseq` uses the Electron GTK4/font
  flags plus the Logseq global-config palette CSS.
- niriAshell desktop: KDE Flatpaks (`org.kde.okular`, `org.kde.ark`,
  `org.kde.kcalc`) use KDE color-scheme keys plus mounted `kdeglobals` /
  `color-schemes` and `QT_QPA_PLATFORMTHEME=kde`; LibreOffice Flatpak writes
  `config/libreoffice/4/user/registrymodifications.xcu`; Thunderbird Flatpak
  supports both `org.mozilla.Thunderbird` and `org.mozilla.thunderbird`;
  Waterfox Flatpak covers `.waterfox`, `config/waterfox`, and legacy
  `.config/waterfox` plus profile scan fallback; LocalSend (preferences created
  when the Flatpak is installed), Organic Maps, and Rclone Manager use their
  per-app keys listed above.
- COSMIC desktop: `cosmic-*` and `ursine` use the COSMIC target.
- CLI/TUI tools from `standardPackages` inherit terminal colors from the
  terminal targets.
- User-installed Waterfox, LibreWolf, Floorp, Zen, and Thunderbird profiles are
  covered by the Firefox target in native, XDG-config, and Flatpak locations.

## Implementation notes

- Font propagation uses Ashell `[appearance]` `font_name` (UI family; absent
  leaves every target's configured fonts untouched), `font_weight` (100–900,
  mapped to Qt legacy weights, Qt/COSMIC weight variants, Veila numeric
  weight, and VSCode numeric weight strings), and `scale_factor` (`11pt *
  scale_factor`, rounded and clamped to 6–32pt; Firefox sizes use scaled 16px
  variable / 13px monospace defaults). Fixed-width fields and
  Firefox-family/VSCodium monospace settings use the snapshot `mono` family
  (`Monospace`). Niri, Cava, Flatpak, environment.d, Portal, Wayle,
  DankMaterialShell, and Electron have no direct font key; Flatpak/Electron
  inherit GTK/Qt fonts through their mounted/flag-driven configs,
  Wayle/DankMaterialShell receive palette only, Portal derives font settings,
  Cava uses the terminal font, and Niri has no font field.

- All targets in the table above are implemented; target availability still
  decides whether a row is offered. GUI and CLI use the typed core API (see
  below). System/toolkit ecosystem targets (GTK2/3/4, Qt5/6, KDE/Konsole,
  Flatpak, COSMIC, environment.d, Portal) are always available and generated
  even when no consuming application is installed; Niri is generated only when
  the `niri` executable is present on `PATH`; single-application targets
  (Firefox-family/Thunderbird, VSCodium/Code, Alacritty, Kitty, Ghostty, Foot,
  Wezterm, Cava, Electron/Logseq, Galculator, LibreOffice, Raffi, Veila, Wayle,
  DankMaterialShell, and the optional OBS Studio part of Qt6) remain
  presence-gated.
- VSCodium/Code JSONC merging splices only affected values: comments,
  whitespace, formatting, trailing commas, key order, and unrelated or duplicate
  members stay byte-for-byte; the first matching target key is updated, and
  malformed JSONC or invalid UTF-8 fails the target without writing.

## COSMIC-style window controls

The three COSMIC-style window-control toggles (`show_minimize`,
`show_maximize`, `show_close`; all default true) are fixed on the right in the
order minimize, maximize, close; they are toggleable but not reorderable. GTK3
and GTK4 write `gtk-decoration-layout` (`:minimize,maximize,close`, or the
enabled subset, or `:` for none), and KDE writes
`kdeglobals [WM] ButtonsOnRight` (`I`, `A`, `X` in that fixed order) with
`ButtonsOnLeft=` empty. The toggles read back through the same GTK4-only
layout reader used for the GUI header bar: `[Settings] gtk-decoration-layout`
from `gtk-4.0/settings.ini`. GTK4 layout values with multiple `:` separators
are invalid and fall back to the right-side trio; recognized tokens are
deduplicated and bounded to minimize/maximize/close. KDE and GTK3 are not read
back, and COSMIC/KDE configs are not read for app appearance.

`theming apply` also writes
`${XDG_DATA_HOME:-$HOME/.local/share}/icons/desktop-settings-cosmic/` with
COSMIC-style SVG controls (`window-minimize`, `window-maximize`,
`window-restore`, `window-close`, plus `-symbolic` variants) colored from the
snapshot foreground. Each glyph is additionally published under the plain
names (`close`, `minimize`, `maximize`, `restore`, `unmaximize`, plus
`-symbolic`) and the Breeze decoration names (`draw-close`, `draw-minimize`,
`draw-maximize`, `draw-restore`, `draw-unmaximize`, plus `-symbolic`) with
byte-identical content, so Qt/KDE headerbars that look those names up resolve
the same controls as GTK. Its `index.theme` inherits the detected active icon
theme (GTK4/GTK3 settings, `kdeglobals`, qtct, or the previous custom theme's
base; fallback `Adwaita`, plus `hicolor`). The theme is selected in GTK3/GTK4
`gtk-icon-theme-name`, qtct `icon`, `kdeglobals [Icons] Theme`, and
`environment.d` `ICON_THEME`; Flatpak mounts `xdg-data/icons:ro` so sandboxed
GTK/Qt/KDE apps see it. Apps resolving standard `window-*` icon names from the
icon theme pick up the same controls; apps that hard-code titlebar icons
outside toolkit/icon-theme configuration are not forced.

## CLI

`dsctl theming` exposes the typed core API with an optional Ashell config
override (`--config`) and the existing `ConfigPaths` resolution. All three
subcommands require the Ashell component (`ashell` plus `ashell-validate`) like
the GUI and exit `2` when either binary is missing. `theming status` and
`theming show` also report the read-only GTK4 `system_appearance` inputs used
by the GUI header bar (source `gtk4`, presence, dark state, button layout,
optional `gtk.css` palette, theme/font names) in text and JSON (see
`docs/cli/`). `theming apply` never writes
`CosmicComp/v1/decoration_preference` and does not feed app appearance.

- `dsctl theming status [--config PATH] [--json]` reports availability,
  source, the show_minimize/show_maximize/show_close state (read back from GTK4
  `gtk-4.0/settings.ini` only), and every target row. A missing config is
  inactive (`available: false`) and exits `0`; invalid or unreadable
  `HOME`/XDG root exits `2`.
- `dsctl theming show [--config PATH] [--json]` prints the normalized
  snapshot (colors, fonts, weight, scale, dark/light, radius, workspace
  colors) plus target availability and the window-control toggles.
- `dsctl theming apply [--config PATH] [--json] [--show-minimize true|false]
  [--no-minimize] [--show-maximize true|false] [--no-maximize]
  [--show-close true|false] [--no-close]` applies to every available target and prints per-target
  results (`results[].target/outcome/detail` in JSON). Invalid colors, invalid
  parse, missing Ashell config, or an unusable/root `HOME` or XDG root exit
  `2`. A target
  failure is reported per target and exits `1`; written/skipped-only runs exit
  `0`.
- Writes come only from the core writers under the validated user-owned roots
  (`HOME`, `config_home`, `data_home`; each non-root, normal components, never
  outside its owning root); the Ashell config and shell config are read-only.

## App header bar and theme

The GUI renders the COSMIC-style client-side iced header bar from
`iced-headerbar` on every window (title, full-bar draggable area,
minimize/maximize/close controls), disables compositor decorations
(`decorations=false`), and enables transparent windows (`transparent=true`)
with a rounded window background from `iced-gtk-theme`
(`window_background_style`). The external `iced-gtk-theme` crate provides the
pure GTK4 appearance reader/layout parser, the extended tinted iced palette,
and generic widget styles; `iced-headerbar` provides re-exports, header theme
conversion, and the COSMIC-style iced header bar widget behind its `widget`
feature (default; optional iced dependency);
building it without default features leaves the reader/layout parser working
without iced. These are plain text readers with no GTK/C bindings or unsafe
code; reads are bounded (1 MiB per file), no-follow, and nonblocking
regular-file checks under the resolved `config_home`. GTK4 is the single
source of truth, and the crate is reusable. COSMIC and KDE are writer
destinations only, not sources for the app's own appearance or decoration.

- The header bar widget mirrors COSMIC's client-side header bar geometry and
  controls: 47 px tall transparent surface with only the top corners rounded
  (12 px), centered bold 14 px title, 7/7/8/7 px padding, and 32 px pill window
  controls spaced 8 px apart with text-colour hover/pressed overlays. The
  bottom edge stays flush with the window body; there is no rounded lower bar.
  Controls show localized tooltips with keyboard shortcuts (Alt+F9 minimize,
  Alt+F10 maximize/restore, Alt+F4 close); maximize switches to a restore
  glyph while maximized and double-clicking the bar toggles maximize. Window
  maximize state is tracked per window and synced on focus/resize. Button
  order comes from GTK4 `gtk-decoration-layout` only. The window
  background paints the theme background color with matching 12 px top corners
  and square bottom corners; transparent window clearing makes those corners
  visible.

- Reads `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` `[Settings]`
  for `gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, and `gtk-font-name`.
- Reads `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/gtk.css` `@define-color`
  palette variables: `headerbar_*`, `window_*`, `theme_*`, `accent_bg_color`,
  `theme_selected_bg_color`, `success_color`, `warning_color`,
  `destructive_bg_color`, and `error_bg_color`.
- App theme: builds a custom palette from `gtk.css` when the palette is
  complete; otherwise uses Light when GTK4 appearance is present and not dark,
  and Dark when dark or when GTK4 appearance is missing (a CSS `color-scheme`
  value overrides the settings dark preference). There is no Ashell-snapshot
  app theme fallback and no COSMIC/KDE config read for app appearance or
  decoration; the app always draws its own client-side header bar.
- Header button order/count comes only from GTK4 `gtk-decoration-layout` in
  `[Settings]` (for example `:minimize,maximize,close` vs `:maximize,close` or
  `close:`); layouts with more than one `:` separator are rejected. Recognized
  button tokens are deduplicated and bounded to the three supported controls;
  syntactically valid layouts with no supported buttons (for example `:` or
  `:menu`) keep an explicit empty layout; missing or invalid values use the
  default right-side minimize/maximize/close layout. The window-control
  baseline reads back through the same GTK4-only reader; KDE `kdeglobals` and
  GTK3 are no longer read back.
- Refreshes on startup, Theming/Ashell refresh and Apply, and window focus.
  Focus refresh compares a metadata fingerprint of `settings.ini` and
  `gtk.css` first: unchanged files skip the worker/generation bump, while a
  changed file triggers a re-read.
  `theming apply` writes COSMIC's `CosmicTheme.{Dark,Light}/v2/*` and
  `CosmicTheme.Mode/v1/*` files and never writes
  `CosmicComp/v1/decoration_preference`; the app ignores that file.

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
  reload errors are displayed. The GUI's own theme and header bar follow GTK4
  appearance (see above), independent of the Ashell snapshot.
- The section renders color swatches and palette values, fonts, dark/light
  mode, radius, workspace colors, target availability rows, the Show
  minimize/Show maximize/Show close checkboxes (fixed order, right side),
  Reload, and Apply. The checkboxes are read back from GTK4
  `gtk-decoration-layout` and applied to GTK3/GTK4/KDE layouts. The same apply
  generates `${XDG_DATA_HOME:-$HOME/.local/share}/icons/desktop-settings-cosmic/`
  with COSMIC-style minimize, maximize, restore, and close SVGs that inherit
  the detected active icon theme, selects it in GTK3/GTK4, Qt5/6, KDE,
  environment.d, and Flatpak (which mounts `xdg-data/icons:ro`). The icon
  theme is shared by toolkit stacks that resolve standard `window-*` icon
  names; apps with hard-coded titlebar icons outside toolkit configuration are
  not forced. KDE `.colors` foreground tokens use the shared palette:
  `ForegroundNormal`/`ForegroundActive` use foreground, `ForegroundInactive`
  uses the shared muted token, and `[Colors:Header]` uses the same background
  as GTK `headerbar_bg_color`.
- Apply opens the existing confirmation child window. Confirmed applies run
  through the GUI worker runtime (inline, manual queue, or threaded in tests),
  disable duplicate actions while pending, and report every target result plus
  success/partial error notices. The Ashell config is unchanged by theming
  apply.
- Loading, Reload, Ashell Reload, and successful Ashell Apply refresh the
  status, snapshot, target rows, minimize state, and GTK4 app appearance from
  disk.
- Global GUI chrome: the COSMIC-style client-side iced header bar from
  `iced-headerbar` and app theme come from GTK4 `gtk-4.0/settings.ini` and
  `gtk-4.0/gtk.css`, applied through a cached `Theme` copy (`App::theme`) to
  every window and widget; `iced-gtk-theme` paints the matching rounded window
  surface and supplies all surface/control style helpers. Extended palette colors derive from the six GTK4 colors: surfaces are
  subtly tinted toward the primary accent, secondary roles are tinted neutral,
  and success/warning/error keep their GTK4 values. Sidebar/button styles stay
  readable via `Pair::new` contrast selection. Error/notice messages use tinted
  semantic banners. The visual system adds a weak-background sidebar rail
  with grouped localized labels and a primary-tinted selected item, an elevated
  content card (and matching child-window cards), muted subtitle/caption text,
  semibold headings, a bottom status bar, 8 px rounded action buttons, and
  6 px rounded text inputs/pick lists with a primary focus border. Sidebar
  navigation scrolls independently while the utility footer stays fixed.
  Responsive layout (ADR 0008): `640×480` minimum; wide `>= 900 px` full
  sidebar; compact `760–899 px` `64 px` monochrome SVG icon rail with localized
  tooltips and active-primary icons; narrow `< 760 px` stacked form rows,
  fluid MIME rows, and `12 px` padding; content card capped at `1040 px`.
  A complete `gtk.css` palette is used directly; otherwise Light when GTK4
  appearance is present and not dark, and Dark when dark or missing. COSMIC/KDE
  configs are not read for app appearance or decoration.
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
per-target written/skipped/failed reports, GTK4-only minimize toggle read-back,
Niri color writer merging/recoloring comments/includes/gradients/overrides and
failing without clobber on invalid KDL, Raffi theme/theme_colors/preview color
merging preserving YAML comments/addons/unrelated settings and skipping absent
Raffi, Veila palette/widget/background color merging preserving TOML comments
and unrelated settings and skipping absent Veila, Waterfox/native/XDG/Flatpak
and other Firefox-family profile coverage, Wayle palette/theme-provider TOML
merge and DankMaterialShell custom theme/settings JSON merge preserving
unrelated config, font propagation across all
font-capable targets (family, weight, scaled point size, unquoted and quoted
Ashell labels, absent `font_name` preserving existing target fonts), read-only
Ashell config, and serialization shapes.

`iced-headerbar` crate tests cover button layout parsing (default/layout parsing,
unknown-token filtering, cross-side deduplication bounded to three controls,
multi-colon rejection, explicit empty layouts, and normalization) and the pure
GTK4 appearance reader and iced theme conversion:
`gtk-4.0/settings.ini` `[Settings]` section scoping (`gtk-decoration-layout`,
dark preference, theme/font), malformed multi-colon layout rejection,
`gtk-4.0/gtk.css` `@define-color` complete palette parsing (including
compounding `alpha(color, ratio)` with existing alpha), present/dark
Light/Dark selection (dark or missing GTK4 appearance means Dark), CSS
`color-scheme` override, bounded/no-follow/symlink/directory/FIFO read
rejection, custom palette iced theme conversion and fallbacks, header geometry
constants, transparent top-only header style, pill control overlay styles
across Dark/Light/custom themes, HSL lightness `shade()` with alpha
preservation, and maximized/tooltip header construction. The tests live in the
external repository (`tests/layout.rs` and `tests/gtk4.rs`).

`tests/desktop-settings-cli/cli.rs` covers status/show JSON fields, GTK4
appearance inputs, default
and override config paths, apply writes under a temp HOME, target report
outcomes (including COSMIC and Wezterm written), minimize toggle effects and
`--no-minimize`, invalid colors/missing config exit `2`, failed target exit
`1` with no outside-home writes, root HOME rejection, `WEZTERM_CONFIG_FILE`
preservation, missing component/validator fail-closed behavior for
`show`/`theming`, unchanged Ashell config, and CLI/GUI command parity.

`tests/desktop-settings-gui/app.rs` covers section visibility/inactive state,
palette rendering and custom GTK4 theme, confirmation gating, apply success
and per-target failure reports, minimize toggle, error handling,
GTK4-driven header bar/theme appearance with layout and palette,
no COSMIC/KDE app config readback, reload/re-apply theme updates (ignoring
drafts until applied), deferred worker pending/stale handling, and
deterministic inline/manual executors.
`tests/desktop-settings-gui/header.rs` covers the GUI header integration:
47 px height/12 px top radius/32 px pill geometry constants, transparent
top-only header surface over the rounded window background, pill control
overlay styles across Dark/Light/custom themes, and header-bar view
construction with tooltips/maximized state; `tests/desktop-settings-gui/header.rs`
also covers the sidebar/content/status surface styles, selected nav accent,
button states, and rounded input/pick-list styles across Dark, Light, and
custom palettes; `tests/desktop-settings-gui/app.rs`
covers GTK4 palette/layout reloads, explicit empty layouts, header style
updates, transparent window settings (`exit_on_close_request=false`, child
minimum size), maximize state tracking, Alt+F4/F9/F10 shortcut mapping, and
unchanged-GTK4-file focus refresh skipping.
`tests/desktop-settings-i18n/i18n.rs` asserts every theming key exists in both
catalogs. All tests use the shared Cargo target temp helper (no host `/tmp`
writes).
