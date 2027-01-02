# Commands

Every `dsctl` command, option, argument value, item kind/alias, environment
variable, and exit status is also documented in the installed man page
`man/dsctl.1` (see [ADR 0007](../adr/0007-gui-cli-man-parity.md)). Global
options (`--lang`, `--settings-config`, `--mimeapps-config`, `--help`,
`--version`) also apply to every subcommand. This Markdown reference provides
the detailed behavior, JSON shapes, and examples.

## Shared options

### Config overrides

- `--config <PATH>`: override the component config path for `show`,
  `validate`, `set`, `item`, `apply`, `reset`, `theming`, and legacy `awww`.
  For `validate --data`, the path supplies the base directory for includes.
- `--settings-config <PATH>`: global override of the user feature
  configuration path (default
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`).
- `--mimeapps-config <PATH>` (environment `DESKTOP_SETTINGS_MIMEAPPS_CONFIG`):
  global override of the `mimeapps.list` path for `apps show/set/reset`
  (default `${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list`).
- `--overwrite`: bypass the external-change check before writing. Validation,
  backup rotation, atomic replace, and permission checks still run.

### Mutating commands matrix

| Command | Supported components | Writes config | Validation before write |
| --- | --- | --- | --- |
| `set` | all 7 | yes | yes |
| `item` | component-specific kinds | yes | yes |
| `apply` | all 7 | yes | yes |
| `reset` | Ashell only | yes | yes (empty Ashell config must validate) |
| `apps set/reset` | mimeapps | yes | desktop/MIME validation |
| `settings set` | feature YAML | yes | YAML/feature validation |
| `theming apply` | theme targets | yes | snapshot normalization |
| `awww` | Niri startup + runtime | Niri config | Niri validation |
| `awww-session` | runtime only | no | image/home validation |

## detect

```text
dsctl detect [--lang LANG] [--settings-config PATH]
```

Reports detected binaries, validator presence, and component availability.

Output lines:

- `<binary>: <absolute-path>` or `<binary>: not found` for each detected
  binary and standalone validator.
- `<component> available: available`, `not found`, or `disabled` depending on
  feature flags and binary requirements (status words localized).

If the feature config exists but is invalid/unreadable, a warning is
printed to stderr and all gated features are reported disabled. Exit `0`.

## about

```text
dsctl about [--lang LANG] [--settings-config PATH]
```

Prints:

- `dsctl <version>`
- `ashell schema: 0.12.1`
- `veila schema: 0.6.0`
- `stasis schema: 1.6.3`
- `niri target: 25.11-r2`
- `niri version: <detected>` when Niri is available
- standalone validator paths when found
- one line per component with its binary path or `not found`

A Niri version outside the `25.11` range prints a warning to stderr. Exit `0`.

## preferences

```text
dsctl preferences [--lang LANG] [--awww-resize MODE]
```

- Without options: prints the stored language tag, or `en-US` when unset.
- `--lang LANG`: validates the supported locale (`en-US`/`it-IT`, plus
  accepted language prefixes such as `en`/`it`), stores it in
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/preferences.toml`, then
  prints the stored canonical tag.
- `--awww-resize MODE`: stores the awww resize mode (`no`, `crop`, `fit`, or
  `stretch`; default `crop`). It preserves the stored language and other
  preferences; the command still prints the stored language.
- Unsupported language or resize value exits `2` and leaves preferences
  unchanged. Setting one option preserves the other stored preference.

## show

```text
dsctl show <COMPONENT> [--config PATH] [--json]
```

Components: `ashell`, `niri`, `greetd`, `regreet`, `veila`, `stasis`, `raffi`, `log-notify`.
Requires the component feature flag and its binaries/validator.

Reads the config and prints managed values:

| Component | Default text output | `--json` |
| --- | --- | --- |
| `ashell` | Pretty TOML of typed values | Pretty JSON |
| `greetd` | Pretty TOML | Pretty JSON |
| `regreet` | Pretty TOML | Pretty JSON |
| `veila` | Pretty TOML | Pretty JSON |
| `niri` | Always pretty JSON | Same JSON |
| `stasis` | Always pretty JSON | Same JSON |
| `raffi` | Always pretty JSON | Same JSON |
| `log-notify` | Pretty TOML | Pretty JSON |

- greetd, `veila`, `stasis`, `raffi`, and `log-notify` run their validator first; validator exit `0`
  proceeds, exit `1` prints the invalid report and exits `1` without printing
  values, and exit `2` or any other non-zero/signal status prints the report
  followed by a runtime error and exits `2`.
- Parse/schema failures while printing values exit `1`. Unreadable files
  (permissions, broken symlinks, oversized, non-UTF-8), missing validator
  binaries, and validator runtime/I/O failures exit `2` with diagnostics on
  stderr.
- Missing values use the component model defaults where the parser permits an
  empty/missing file; a missing file that a strict parser rejects exits `1`,
  while `validate` without `--data` exits `2` for a missing file.

## validate

```text
dsctl validate <COMPONENT> [--config PATH] [--data TEXT]
```

Validates an existing config file, or the draft text passed with `--data`
instead of reading the file.

- Requires the component feature flag and its binaries/validator.
- `--data` does not write anything. It is useful with `--config PATH` to
  provide the include base directory for Niri/Veila drafts.
- Without `--data`, a missing config file exits `2` with a clear error before
  running any validator.
- Validation backends:
  - Ashell: `ashell-validate` subprocess.
  - Niri: installed `niri validate -c` (draft written to a private temp file;
    includes resolved relative to the provided config path).
  - Veila: `veila-validate` subprocess; includes/themes resolved relative to
    config path.
  - greetd: `greetd-validate` subprocess (extracted upstream config parser,
    strict VT/text checks, unknown keys become warnings).
  - Stasis: `stasis-validate` subprocess.
  - Raffi: `raffi-validate` subprocess (unknown keys become warnings).
  - log-notify: `log-notify --config PATH --validate` subprocess (log-notify `0.3.0`) plus the local model checks.
  - ReGreet: strict built-in parser.
- Prints validator output passthrough. Validator exit `0` is valid (dsctl exit
  `0`), exit `1` is rejection (dsctl exit `1`), and exit `2` or any other
  non-zero/signal status is a runtime/usage/I/O error (dsctl exit `2`, report
  printed before the error message). Missing binaries/tools, missing config
  files, or read/base-path failures also exit `2`; strict built-in parser
  rejection exits `1`. Validation reports cap each errors/warnings list at 200
  entries plus a truncation marker.

Examples:

```bash
dsctl validate ashell --config ./config.toml
dsctl validate niri --config ~/.config/niri/config.kdl --data 'layout { gaps 8 }'
dsctl validate veila --data 'theme = "catppuccin"'
```

## set

```text
dsctl set <COMPONENT> --path PATH --value VALUE [--config PATH] [--overwrite]
```

Changes one field, validates the result, backs up, and applies. Requires the
component feature flag and binaries/validator. `--value` syntax depends on the
component; hyphenated values are allowed.

Path/value behavior by component:

- `ashell`, `greetd`, `regreet`: dotted TOML table path. `--value` is a TOML
  literal (`150`, `"Bottom"`, `true`, `[ "a", "b" ]`). Unknown paths are
  rejected; existing unknown keys remain preserved and cannot be edited.
- `niri`: dotted path using Niri KDL field names (for example `layout.gaps`,
  `layout.border.active-color`). Note: Niri color fields are managed by uniform
  theming; manual color edits can be overwritten by `dsctl theming apply`.
  `debug.preview-render`, and nested override paths). JSON names such as
  `layout_gaps` are only for `apply --data`/`show --json`. Values are parsed
  as the target field type: booleans use `true`/`false`, numbers are finite
  decimals/integers, strings are literal (surrounding double quotes optional;
  `debug.preview-render` takes a string such as `"screencast"`), and list
  fields accept comma-separated values where modeled.
- `veila`: dotted path into the Veila typed model. `--value` is parsed as a
  TOML value; patches are schema-validated. Veila theme fields are managed by
  uniform theming; manual theme edits can be overwritten by
  `dsctl theming apply`.
- `stasis`: dotted RUNE path. Scalar paths like `default.enable_dbus_inhibit`,
  action paths like `default.startup.command` / `default.ac.sleep.timeout`, and
  profile paths like `profiles.work.mode` are supported. Strings are taken
  literally (quotes optional); `none` clears an optional value; booleans are
  `true`/`false`; integers are non-negative decimal.
- `raffi`: dotted YAML path, including addon toggles
  `addons.<name>.enabled` (for example `addons.clipboard.enabled`; the
  `web_searches` addon is a list edited with `dsctl item raffi web-search`
- `log-notify`: dotted TOML path (`general.line_cap_bytes`, `general.dropped_log`, `general.dropped_log_max_bytes`, `general.dropped_log_backups`) or `item log-notify sources` for list edits
  instead) and `general.theme_colors.<key>` paths. YAML syntax is validated
  before write. Raffi theme fields are managed by uniform theming; manual theme
  edits can be overwritten by `dsctl theming apply`.

Examples:

```bash
dsctl set ashell --path appearance.bar.surface --value '"solid"'
dsctl set ashell --path settings.max_volume --value 150
dsctl set niri --path layout.gaps --value 20
dsctl set niri --path debug.preview-render --value '"screencast"'
dsctl set veila --path theme --value '"catppuccin"'
dsctl set stasis --path default.startup.timeout --value 120
dsctl set stasis --path profiles.work.mode --value overlay
dsctl set raffi --path addons.clipboard.enabled --value true
```

## item

```text
dsctl item <COMPONENT> <KIND> <ACTION> [ITEM OPTIONS]
```

Add, update, delete, move, or rename one list/map item while preserving the
rest of the config. Requires the component feature flag and binaries/validator.

Actions: `add`, `update`, `delete`, `move`, `rename`.

Item options:

| Option | Meaning |
| --- | --- |
| `--key <NAME>` | Item identity: output name, env name, bind key, custom name, workspace name, etc. Required for keyed items unless `--index` selects an item. |
| `--index <N>` | Explicit item position for index-based operations/selection. |
| `--rule <NAME>` | Parent window/layer rule identity for `window-excludes`/`layer-excludes`. |
| `--rule-index <N>` | Parent rule index for ambiguous `window-excludes`/`layer-excludes`. |
| `--data <JSON>` | JSON payload for `add`/`update`/`rename` (a JSON string is also accepted for string-list kinds). |
| `--clear <KEY>` | For `update`, remove a top-level key from the merged object (repeatable). |
| `--to <N>` | Destination index for `move`. |
| `--profile <NAME>` | Stasis profile scope for profile-scoped Stasis list/action kinds. |
| `--config PATH` | Override component config path. |
| `--overwrite` | Bypass external-change check. |

Behavior details:

- `add`: parses `--data` per kind; for keyed kinds `--key` fills a missing
  identity in `--data` and must match any identity already present in
  `--data`. For `window-rules`, `--key` matches `app_id` or `title` and fills
  `app_id` only when neither identity field is present. Duplicate identities
  are rejected. String-list kinds accept either `--data '"value"'` or
  `--key value`. Stasis profile `add` without data defaults to
  `{"mode":"overlay"}`.
- Rule-exclude `add`/`update` reject duplicate exclude identities using the
  same normalized match fields (`app_id`/`title`/`namespace` and boolean match
  flags).
- `update`: selects by `--key` or `--index` (index required for index-based
  kinds). Object items merge the JSON patch; `--clear KEY` removes top-level
  keys. String-list items replace the selected value. Ashell `custom-modules`
  and rule-exclude items merge fields; merges are revalidated. For mixed
  string/object lists (`system-info-indicators`, `appearance-workspace-colors`,
  `appearance-special-workspace-colors`), `--clear` is accepted when the
  selected entry is an object and rejected with exit `2` for a string entry.
- `delete`: removes selected item; Niri list kinds may remove the containing
  block when the last entry is deleted (e.g. `binds {}`). Deleting tokens from
  `output-modeline` is rejected because the modeline has a fixed 11-argument
  shape.
- `move`: requires `--to`; selects the item by `--key` for keyed kinds or
  `--index` for index-based kinds. Output hot-corner/modeline and rule-exclude
  entries require their parent selector plus `--index`. Unavailable for Stasis
  profiles, environment entries, and Stasis action blocks.
- `rename`: available only for Stasis `profiles`; `--key OLD --data
  '"new-name"'` or `--data '{"name":"new-name"}'`. Valid profile names are
  enforced.
- `--profile` is only valid for Stasis profile-scoped lists and ac/battery/
  default action blocks.
- `--clear` is valid only with `update`, and only for object items (not
  string lists, number lists, environment maps, or profiles). In mixed
  string/object lists it applies only when the selected item is an object.

See [items.md](items.md) for every kind, alias, identity rule, and payload
shape.

## apply

```text
dsctl apply <COMPONENT> --data JSON [--config PATH] [--overwrite]
```

Applies a JSON values document to the component, validates, backs up, and
writes. Requires the component feature flag and binaries/validator.

- `--data` must be a JSON object matching the shape printed by
  `dsctl show <component> --json`.
- JSON patches merge recursively onto current values, so a partial document
  changes only supplied keys. Explicit `{}` clears an object/map; map-valued
  fields (Stasis `profiles`, ReGreet `env`, Ashell `keyboard_layout.labels`,
  `CustomModule[].icons`) are replaced wholesale so entries can be deleted.
- Stasis and Veila documents are schema-checked against their templates;
  unknown keys are rejected before validation/apply.
- Whole-document `apply --data` is intended for bulk/recovery workflows; for
  per-item list edits use `item` commands (CLI per-item parity).

Examples:

```bash
dsctl apply ashell --data '{"position":"Bottom"}'
dsctl apply niri --data '{"layout_gaps":20}'
dsctl apply veila --data '{"theme":"catppuccin"}'
dsctl apply stasis --data '{"default":{"monitor_games":false}}'
dsctl apply regreet --data '{"env":{"SHELL":"/bin/zsh"}}'
dsctl apply raffi --data '{"general":{"theme":"dark"}}'
dsctl apply greetd --data '{"terminal":{"vt":1},"default_session":{"command":"agreety"}}'
```

Exit codes: `0` applied, `1` validation rejected (no write), `2` runtime or
availability error. A validator exit `2` or other non-zero/signal status is a
runtime error (exit `2`) with its report printed before the error message.

## reset

```text
dsctl reset <COMPONENT> [--config PATH] [--overwrite]
```

Resets Ashell config to defaults by proposing an empty Ashell config, running
validation, backing up, and applying. Requires Ashell availability/feature.
For any other component, exits `2` with
`reset is only available for ashell; other configs are never emptied`.

## copy-system-config

```sh
dsctl copy-system-config log-notify [--system-config PATH] [--overwrite]
```

Copies `/etc/log-notify/log-notify.toml` into the userspace config at
`${XDG_CONFIG_HOME:-$HOME/.config}/log-notify/log-notify.toml`; the system file
is never modified. The source is validated with
`log-notify --config PATH --validate` before writing. An existing user file is
rejected unless `--overwrite` is given. `--system-config` overrides the source
path (used by tests and alternate profiles).

## apps

Default applications editor backed by
`${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list`, overridden globally by
`--mimeapps-config PATH` or `DESKTOP_SETTINGS_MIMEAPPS_CONFIG`. `apps show`,
`apps set`, and `apps reset` honor the override. Requires
`features.applications: true`, `features.niri: true`, and `niri` on `PATH`.

### apps list

```text
dsctl apps list [--search TEXT]
```

Lists discovered desktop applications, optionally filtering case-insensitively
by display name or desktop ID. Output is `desktop-id<TAB>display-name`.
Final-component `.desktop` symlinks (for example Flatpak export links) are
followed when they resolve to regular files; directory symlinks, cycles,
dangling links, and non-regular targets are ignored. The GUI uses the same
discovery rules.

### apps show

```text
dsctl apps show --role ROLE
dsctl apps show --type MIME
```

Prints effective defaults (merging user/config/system sources, user file first):

- `--role ROLE`: one `mime=desktop;desktop` line per MIME key mapped to that
  role.
- `--type MIME`: a single line with handlers joined by `;`.

Roles: `browser`, `mail`, `files`, `image`, `video`, `audio`, `pdf`, `editor`.
`--role` and `--type` are mutually exclusive; exactly one is required.

### apps set

```text
dsctl apps set --desktop ID (--role ROLE | --type MIME)
```

Sets the user default for a role (all MIME keys for that role) or one MIME
type. `--desktop` must be a valid desktop ID and currently installed. If the
desktop entry does not declare the requested MIME type, a notice is printed to
stderr but the association is still written. Writes are lossless and backed
up.

### apps reset

```text
dsctl apps reset (--role ROLE | --type MIME)
```

Removes the user association for the role's MIME keys or one MIME type. Writes
are lossless and backed up.

## settings

Feature configuration commands. Reads the user-owned
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` unless
`--settings-config PATH` overrides it.

### settings show

```text
dsctl settings show [--json]
```

Text output: `path: <path>` then `<feature>: true|false` for every known
feature. JSON output:

```json
{
  "path": "/home/user/.config/desktop-settings/config.yaml",
  "features": {
    "ashell": true,
    "niri": true,
    "greetd": true,
    "regreet": true,
    "veila": true,
    "stasis": true,
    "raffi": true,
    "log_notify": true,
    "awww_session": true,
    "legacy_awww": false,
    "theming": true,
    "applications": true
  }
}
```

Invalid or unreadable config exits `2` with a clear error.

### settings set

```text
dsctl settings set <FEATURE> <true|false>
```

Validates the feature key and boolean, edits only that key while preserving
comments/order/unknown YAML, backs up, and applies directly to the user-owned
file. Prints `applied <path>` or `applied <path> (backup: <backup>)`.
Unknown feature or invalid value exits `2`.

Feature keys: `ashell`, `niri`, `greetd`, `regreet`, `veila`, `stasis`,
`raffi`, `log_notify`, `awww_session`, `legacy_awww`, `theming`, `applications`.

## theming

Uniform theming reads the Ashell config `[appearance]` palette and applies it
to available desktop targets. System/toolkit targets (GTK2/3/4, Qt5/6,
KDE/Konsole, Flatpak, COSMIC, Niri, environment.d, Portal) are always generated even
when no consuming application is installed (Niri requires the `niri` executable
on `PATH`); single-application targets stay
presence-gated (requiring the application/profile to exist). Requires
`features.theming: true` and Ashell
availability (`ashell` plus `ashell-validate`). The Ashell config is never
modified.

`theming status` and `theming show` also report the effective GTK4 system
appearance that the GUI reads for its iced header bar and palette. These reads
use the resolved `HOME`/`XDG_CONFIG_HOME` roots, are read-only, and read only
GTK4 files: `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini`
(`gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
`gtk-theme-name`, `gtk-font-name`) and
`${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/gtk.css` `@define-color` palette
variables (`headerbar_*`, `window_*`, `theme_*`, `accent_bg_color`,
`theme_selected_bg_color`, `success_color`, `warning_color`,
`destructive_bg_color`, `error_bg_color`). COSMIC, KDE, and GTK3 config are
not read for app appearance; COSMIC remains a theming writer target only.

`system_appearance` JSON shape (included in both `status --json` and
`show --json`):

```json
{
  "source": "gtk4",
  "present": true,
  "dark": true,
  "button_layout": {
    "left": ["close"],
    "right": ["minimize", "maximize"]
  },
  "colors": {
    "background": "#0a0b0c",
    "foreground": "#eeeeee",
    "primary": "#ff0000",
    "success": "#00ff00",
    "warning": "#ffff00",
    "error": "#0000ff"
  },
  "theme_name": "Adwaita-dark",
  "font_name": "Noto Sans 11"
}
```

- `source` is always `gtk4`.
- `present` reports whether GTK4 appearance files are present.
- `dark` is the GTK4 dark preference (`gtk-application-prefer-dark-theme` or
  CSS `color-scheme`, `false` when missing). Without `present` files or a
  complete CSS palette, the app uses its built-in Dark fallback.
- `button_layout.left` and `button_layout.right` list standard GTK
  `gtk-decoration-layout` button names (`minimize`, `maximize`, `close`) read
  only from `gtk-4.0/settings.ini`. KDE `kdeglobals` and GTK3 settings are
  ignored; missing or invalid GTK4 layout falls back to right-side `minimize`,
  `maximize`, `close`.
- `colors` is the custom palette from complete `gtk-4.0/gtk.css`
  `@define-color` variables, or `null` when absent/incomplete. In that case the
  app uses its built-in Light/Dark palette (present Light/Dark config follows
  `dark`; missing configuration falls back to Dark).
- `theme_name` and `font_name` come from `gtk-theme-name` and `gtk-font-name`
  in `gtk-4.0/settings.ini` (or `null` when absent).

### theming status

```text
dsctl theming status [--config PATH] [--json]
```

Reports availability, source, current minimize setting read from GTK4
`gtk-4.0/settings.ini` `gtk-decoration-layout` only, every target row
(`available` plus detail), and effective `system_appearance`. Missing Ashell
config is reported `available: false` with exit `0`; invalid Home/XDG roots
exit `2`.

JSON shape: `available`, optional `source`, `show_minimize`, `show_maximize`, `show_close`, `targets` array
of `{target, available, detail?}`, and `system_appearance` (shape above).
Text output prints the status/target lines plus flat `source`, `present`,
`dark`, `button_layout_left`, `button_layout_right`, `theme_name`,
`font_name`, and color lines (`background`, `foreground`, `primary`,
`success`, `warning`, `error`) when colors are present, else
`colors: unavailable`.

### theming show

```text
dsctl theming show [--config PATH] [--json]
```

Prints the normalized palette snapshot (background, foreground, primary,
secondary, surface, error, success, warning, outline, muted, workspace
colors, fonts, weight, scale, dark/light, radius) plus target availability,
the window-control toggles, and effective `system_appearance`. JSON adds
`targets`, `show_minimize`, `show_maximize`, `show_close`, and
`system_appearance` to the snapshot.

### theming apply

```text
dsctl theming apply [--config PATH] [--json]
  [--show-minimize true|false] [--no-minimize]
  [--show-maximize true|false] [--no-maximize]
  [--show-close true|false] [--no-close]
```

Applies the palette and fonts to every available target with per-target reports,
backups, markers, and atomic writes under validated `HOME`,
`XDG_CONFIG_HOME`, and `XDG_DATA_HOME` roots. When Ashell sets
`appearance.font_name`, its UI family, weight, and scaled point size are
propagated to every target that exposes font fields: GTK2/3/4 `gtk-font-name`,
Qt5/6 `[Fonts] general/fixed`, KDE/Konsole fonts, COSMIC `font`/`mono_font`,
Firefox-family/Thunderbird `user.js` font prefs, VSCodium/Code editor and terminal
fonts/size/weight, Alacritty/Kitty/Ghostty/Foot/Wezterm font family/size,
Galculator display/button fonts, LibreOffice Writer `DefaultFont`
family/height, Raffi general/preview fonts, and Veila widget fonts. When
`font_name` is absent, existing target fonts stay unchanged. Niri, Cava,
Flatpak, environment.d, Portal, Wayle, and DankMaterialShell have no
direct font key and inherit/derive fonts through their existing
configs/terminal. Electron appends `--gtk-version=4` and, for Logseq, merges
an inline palette/font stylesheet into `~/.logseq/config/config.edn`
`:custom-css-url` (foreign CSS preserved). Wayle receives the full
`[styling.palette]` and `theme-provider = "wayle"`; DankMaterialShell receives
a custom Material 3 theme JSON plus `settings.json`
`currentThemeName`/`customThemeFile`. Apply also sets
`org.gnome.desktop.interface color-scheme` (`prefer-dark`/`default`), enables
LibreOffice's `LibreOfficeTheme` plus `ApplicationAppearance`, pins
Alacritty's `window.decorations_theme_variant` dark/light, and writes LocalSend
Flatpak preferences when the Flatpak app is installed.
The GUI's own client-side iced
header bar and palette read GTK4 appearance only: `gtk-4.0/settings.ini` and
`gtk-4.0/gtk.css`, refreshing after apply/reload/focus; no separate
desktop-settings theme file exists, and the header bar is always drawn
client-side (`decorations=false`). COSMIC remains a theming writer destination
(`cosmic` writes generated `CosmicTheme.{Dark,Light}/v2/*` and
`CosmicTheme.Mode/v1/is_dark`), but the app does not read COSMIC or KDE config
for its own appearance. `theming apply` never generates or modifies
`CosmicComp/v1/decoration_preference`.

- `--show-minimize BOOL`, `--show-maximize BOOL`, and `--show-close BOOL`
  toggle the COSMIC-style window controls. Button order is fixed on the right:
  minimize, maximize, close. The toggles drive GTK3/GTK4
  `gtk-decoration-layout` and KDE `kdeglobals [WM] ButtonsOnRight`; readback
  uses GTK4 `gtk-4.0/settings.ini` only.
- `--no-minimize`, `--no-maximize`, and `--no-close` are aliases for the
  matching `--show-* false`; each conflicts with its positive flag.
- Omitted toggles preserve the matching existing GTK4 state.
- Apply writes a user `desktop-settings-cosmic` icon theme containing
  minimize/maximize/restore/close SVGs and inherits the detected active icon
  theme; GTK3/GTK4, Qt5/6, KDE, environment.d, and Flatpak select it (Flatpak
  mounts `xdg-data/icons:ro`). Apps with hard-coded titlebar controls outside
  toolkit theme configuration are not forced.
- Target failures are reported per target; any failed target exits `1`.
  Missing/invalid palette, config, or roots exits `2`.
- `--json` emits `{"results":[{"target":"gtk3","outcome":"written|skipped|failed","detail":"..."}]}`.

Targets (26): `gtk3`, `gtk4`, `gtk2`, `qt5`, `qt6`, `kde`, `flatpak`,
`cosmic`, `niri`, `environment`, `portal`, `firefox`, `vscodium`, `alacritty`,
`kitty`, `ghostty`, `foot`, `wezterm`, `cava`, `electron`, `galculator`,
`libreoffice`, `raffi`, `veila`, `wayle`, `dms`.
See [theming coverage](../coverage/theming.md) for paths and behavior.

## awww

```text
dsctl awww [--image PATH [--resize MODE] | --remove] [--config PATH] [--overwrite]
```

Legacy Niri/awww wallpaper workflow. Requires `features.legacy_awww: true`,
`awww` on `PATH`, and Niri available (`features.niri` plus `niri` on `PATH`).

- `--image PATH`: resolves the image, writes/updates the Niri startup entry so
  `awww` starts with `--resize MODE` and the image, validates/applies Niri
  config, then runs the runtime update `awww img --resize MODE -- <image>`.
- `--resize MODE`: one of `no`, `crop`, `fit`, `stretch`; requires `--image`.
  When present, it is stored in `preferences.toml`; when absent, the stored
  preference is used (default `crop`). The mode is written into every matching
  `awww img`/`swww img` startup entry while preserving other options and
  normalizing duplicate resize flags.
- `--remove`: removes the wallpaper/daemon startup entries from Niri config.
  It conflicts with `--image` and `--resize`.
- `--image` and `--remove` conflict; exactly one is required (missing both
  exits `2`).
- `--config PATH` overrides Niri config path.
- `--overwrite` bypasses external-change conflict detection.
- The Niri config is validated before publish; if the config apply succeeds
  but runtime wallpaper update fails, the command exits `2` with a clear
  configuration-saved/runtime-failed error.

## awww-session

```text
dsctl awww-session --image PATH [--resize MODE] [--json]
```

FeralOS awww session wallpaper without editing Niri config. Requires
`features.awww_session: true` and `awww` on `PATH`. Validates `HOME` as an
absolute non-root path and resolves/canonicalizes the image, then runs
`awww img --resize MODE -- <canonical-image>` and ensures the empty seed-guard
marker `${HOME}/.config/wayle/.wallpaper-seeded`.

- `--resize MODE`: one of `no`, `crop`, `fit`, `stretch`; when present it is
  stored in `preferences.toml`; when absent the stored preference is used
  (default `crop`).
- Text output: `wallpaper set: <image>`.
- `--json` output: `{"image":"<canonical-image>","marker":"<marker-path>","resize":"<mode>"}`.
- Runtime or marker failure exits `2`; marker failure message states wallpaper
  changed but marker could not be created.
- Never edits Niri config or startup entries.

## Internal helper

`dsctl privileged-apply ...` is hidden from normal help and used at the fixed
root-owned `/usr/libexec/desktop-settings-privileged` path by pkexec policy for
root-owned greeter configurations under `/etc/greetd`. It validates uploaded
paths, component/target allowlists, root ownership, size limits, validation,
backups, and atomic writes. Do not invoke it directly as a user command; use
`dsctl` normally so the helper is selected automatically.
