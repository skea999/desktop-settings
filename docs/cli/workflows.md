# Workflows and examples

Recipes for common `dsctl` tasks. All commands run as the normal user; root
writes use the fixed pkexec helper automatically where required.

## Discover the environment

```bash
dsctl detect
dsctl about
dsctl settings show
dsctl settings show --json
```

If the feature configuration file is invalid, `detect` warns on stderr and reports
gated features disabled. `settings show` fails with exit `2` so the error is
visible in automation.

Use an alternate feature file for testing or an isolated prefix:

```bash
dsctl --settings-config ./fixture-config.yaml detect
dsctl --settings-config ./fixture-config.yaml settings show
```

## Read and validate configs

Copy the packaged system log-notify config into the user config when needed:

```sh
dsctl copy-system-config log-notify
dsctl show log-notify --json
dsctl validate log-notify
```

```bash
# Human-readable managed values
dsctl show ashell
dsctl show greetd
dsctl show veila

# JSON values suitable for apply --data
dsctl show niri --json
dsctl show stasis --json
dsctl show raffi --json
dsctl show ashell --json > ashell-values.json

# Validate existing files
dsctl validate ashell
dsctl validate niri
dsctl validate veila
dsctl validate stasis

# Validate drafts without writing
dsctl validate ashell --data 'language = "en-US"'
dsctl validate niri --config ~/.config/niri/config.kdl --data 'layout { gaps 8 }'
```

`dsctl show niri --json`, `show stasis --json`, and `show raffi --json` always
emit JSON even without `--json`. For Ashell/greetd/ReGreet/Veila, `--json`
selects JSON instead of TOML.

## Edit one field with set

```bash
# Ashell TOML value
dsctl set ashell --path appearance.bar.surface --value '"solid"'
dsctl set ashell --path settings.max_volume --value 100
dsctl set ashell --path keyboard_layout.labels --value '{}'

# Niri KDL field path
dsctl set niri --path layout.gaps --value 20
dsctl set niri --path debug.preview-render --value '"screencast"'

# Veila TOML value at a dotted key path
dsctl set veila --path theme --value '"catppuccin"'

# Stasis RUNE path (section/action/profile)
dsctl set stasis --path default.enable_dbus_inhibit --value true
dsctl set stasis --path default.startup.timeout --value 120
dsctl set stasis --path default.startup.command --value '"notify-send hi"'
dsctl set stasis --path profiles.work.mode --value overlay

# Raffi YAML value / addon toggle
dsctl set raffi --path general.theme --value '"dark"'
dsctl set raffi --path addons.clipboard.enabled --value true
dsctl item raffi web-search add \
  --data '{"name":"DDG","keyword":"ddg","url":"https://duckduckgo.com/?q={query}"}'
```

Unknown TOML paths are rejected instead of silently creating dead keys. An
existing unknown key is preserved on file edits, but `set` refuses to modify
that unknown path.

## Per-item editing

Use `item` for list/map entries instead of replacing a whole document. Every
kind and selector is documented in [items.md](items.md).

```bash
# Niri outputs
dsctl item niri outputs add --data '{"name":"DP-1","scale":2}'
dsctl item niri outputs update --key DP-1 --data '{"scale":1.5}'
dsctl item niri outputs move --key DP-1 --to 0
dsctl item niri outputs delete --key DP-1

# Niri binds and environment
dsctl item niri binds add --key Mod+E \
  --data '{"key":"Mod+E","actions":[{"name":"spawn","args":["foot"]}]}'
dsctl item niri environment add --data '{"name":"FOO","value":"1"}'

# Index-based Niri lists
dsctl item niri spawn add --data '{"command":["waybar"]}'
dsctl item niri spawn update --index 0 --data '{"command":["waybar","--config","x"]}'
dsctl item niri spawn move --index 0 --to 1
dsctl item niri spawn delete --index 0

# Window rule excludes
dsctl item niri window-excludes add --rule firefox --data '{"title":"C"}'
dsctl item niri layer-excludes add --rule-index 0 --data '{"namespace":"osd"}'

# Ashell string list / grouped modules / colors
dsctl item ashell modules-left add --key clock --data '"clock"'
dsctl item ashell modules-left add --data '["Tempo","Privacy"]'
dsctl item ashell notifications-blocklist add --data '"Telegram"'
dsctl item ashell appearance-workspace-colors add --data '"#111111"'

# Veila rows (name optional for backdrop/layer)
dsctl item veila background-outputs add --data '{"name":"eDP-1","path":"/bg.png"}'
dsctl item veila visuals-backdrop add --data '{"enabled":true,"mode":"blur"}'
dsctl item veila visuals-backdrop update --index 0 --data '{"enabled":false}'

# ReGreet environment and Stasis profile/action lists
dsctl item regreet env add --key SHELL --data '{"value":"/bin/zsh"}'
dsctl item stasis action-blocks add \
  --data '{"name":"early_dpms","timeout":120,"command":"systemctl suspend"}'
dsctl item stasis game-blacklist add --profile gaming --data '"steam"'
dsctl item stasis profiles add --key gaming --data '{"mode":"fresh"}'
dsctl item stasis profiles rename --key gaming --data '"competitive"'
```

## Apply a JSON patch

`apply --data` merges a JSON object onto the current values and validates the
result. Use it for several fields or full-document recovery; use `item` for
per-item parity.

```bash
dsctl apply ashell --data '{"position":"Bottom","settings":{"max_volume":100}}'
dsctl apply niri --data '{"layout_gaps":20}'
dsctl apply veila --data '{"theme":"catppuccin"}'
dsctl apply stasis --data '{"default":{"monitor_games":false}}'
dsctl apply regreet --data '{"env":{"SHELL":"/bin/zsh"}}'
dsctl apply raffi --data '{"general":{"theme":"dark"}}'
dsctl apply greetd --data '{"terminal":{"vt":1},"default_session":{"command":"agreety"}}'
```

`--data` must be a JSON object. Nested objects merge recursively; an explicit
empty object clears that object/map. Map fields replaced wholesale include
Stasis `profiles`, ReGreet `env`, Ashell `keyboard_layout.labels`, and
`CustomModule[].icons`.

## External changes, backups, and overwrite

Every write:

1. Reads the current file (draft/baseline).
2. Validates the proposed bytes.
3. Re-checks that the file did not change before replacing it.
4. Creates a timestamped sibling backup (five retained).
5. Atomically replaces the file and prints the backup path when one exists.

If another process changed the file, the command exits `2` with
`configuration changed on disk; rerun with --overwrite to replace it`.
`--overwrite` repeats validation and backup, then replaces the file.

```bash
dsctl set niri --path layout.gaps --value 20 --overwrite
```

## Default applications

Requires `features.applications: true`, `features.niri: true`, and `niri` on
`PATH`.

```bash
dsctl apps list --search firefox
dsctl apps list
dsctl apps show --role browser
dsctl apps show --type application/pdf
dsctl apps set --role browser --desktop firefox.desktop
dsctl apps set --type application/pdf --desktop zathura.desktop
dsctl apps reset --role browser
dsctl apps reset --type application/pdf
```

`apps set` validates that the desktop ID is installed and warns on stderr if
the entry does not declare the requested MIME type. Effective `show` values
merge user, config, legacy, and system `mimeapps` sources with the user file
first. Use `--mimeapps-config PATH` or `DESKTOP_SETTINGS_MIMEAPPS_CONFIG` to
point `apps show/set/reset` at an alternate `mimeapps.list`.

## Feature flags

```bash
dsctl settings show
dsctl settings show --json
dsctl settings set legacy_awww true
dsctl settings set theming false
```

Feature flags live in the user-owned
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` path and are
read/written directly without root or the privileged helper. Use
`--settings-config PATH` for test overrides (still regular-file/no-symlink/
size/mode checked).

## Theming from Ashell palette

Requirements:

- `features.theming: true`
- `ashell` and `ashell-validate` on `PATH`
- valid Ashell config with `[appearance]` fields
- valid, non-root `HOME` and absolute XDG roots if set

```bash
dsctl theming status --json
dsctl theming show --config ./config.toml --json
dsctl theming apply --config ./config.toml --json
dsctl theming apply --no-minimize
dsctl theming apply --show-minimize true
dsctl theming apply --no-maximize --no-close
```

- Ashell config is read-only.
- `theming status` and `theming show` include effective `system_appearance`
  in JSON (and matching text lines): GTK4 source/present/dark, button layout
  left/right, custom palette colors, theme name, and font name, read
  read-only from the resolved `HOME`/`XDG_CONFIG_HOME` roots without writing.
- App appearance is GTK4 only:
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini`
  (`gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, `gtk-font-name`) and `gtk-4.0/gtk.css` `@define-color`
  palette variables. Missing GTK4 files report `present: false`, default
  button layout, `colors: null`, and null theme/font names. GTK3, KDE, and
  COSMIC config are not read for app appearance.
- `cosmic` remains a theming writer target (`CosmicTheme.{Dark,Light}/v2/*`
  and `CosmicTheme.Mode/v1/is_dark`), but `theming apply` never generates or
  modifies `cosmic/com.system76.CosmicComp/v1/decoration_preference`.
- System/toolkit targets (`gtk2`, `gtk3`, `gtk4`, `qt5`, `qt6`, `kde`,
  `flatpak`, `cosmic`, `niri`, `environment`, `portal`) always generate
  defaults even when no consuming application is installed; Niri is applied
  only when the `niri` executable is present on `PATH`. Single-application
  targets
  (`firefox`, `vscodium`, `alacritty`, `kitty`, `ghostty`, `foot`, `wezterm`,
  `cava`, `electron`, `galculator`, `libreoffice`, `raffi`, `veila`, `wayle`,
  `dms`, and the OBS part of `qt6`) remain presence-gated.
- Fonts from Ashell `[appearance]` (`font_name`, `font_weight`,
  `scale_factor`) are applied to every target with font fields when
  `font_name` is present: GTK2/3/4, Qt5/6, KDE/Konsole, COSMIC,
  Firefox-family/Thunderbird, VSCodium/Code, Alacritty, Kitty, Ghostty, Foot, Wezterm,
  Galculator, LibreOffice, Raffi, Veila, and Logseq (custom CSS). Absent
  `font_name` leaves existing target fonts unchanged; Niri, Cava, Flatpak,
  environment.d, Portal, Wayle, and DankMaterialShell have no direct font key
  and inherit/derive fonts through their existing configs/terminal.
- `--show-minimize`/`--no-minimize`, `--show-maximize`/`--no-maximize`, and
  `--show-close`/`--no-close` toggle the COSMIC-style controls; omitted
  toggles preserve the matching GTK4 `gtk-4.0/settings.ini`
  `gtk-decoration-layout` state. Button order is fixed (minimize, maximize,
  close).
- Apply writes the `desktop-settings-cosmic` icon theme (inheriting the
  detected active icon theme), selects it in GTK/Qt/KDE/environment.d and
  Flatpak, and applies the same toggles to GTK and KDE layout configs. Apps
  with hard-coded titlebar icons outside toolkit configuration are not
  forced.
- Any target failure prints per-target results and exits `1`.
- Missing/invalid palette or config/roots exits `2`.
- Targets are confined under validated user-owned roots: `HOME`,
  `XDG_CONFIG_HOME` (default `~/.config`), `XDG_DATA_HOME` (default
  `~/.local/share`). The GUI's always-visible client-side iced header bar
  reads GTK4 settings and palette files, so its palette and controls update
  after Apply/Reload/focus with no separate app theme settings.

JSON apply report example:

```json
{
  "results": [
    { "target": "gtk3", "outcome": "written", "detail": "..." },
    { "target": "portal", "outcome": "skipped", "detail": "derived from portal" }
  ]
}
```

## Wallpaper workflows

### FeralOS awww session (no Niri edits)

Requires `features.awww_session: true` and `awww` on `PATH`.

```bash
dsctl preferences --awww-resize fit
dsctl awww-session --image /home/user/wallpapers/feral.png
dsctl awww-session --image /home/user/wallpapers/feral.png --resize stretch --json
```

- Resolves and canonicalizes the image, runs
  `awww img --resize <mode> -- <canonical>`, and ensures the empty marker
  `~/.config/wayle/.wallpaper-seeded`.
- Resize modes are `no`, `crop` (default), `fit`, and `stretch`; an explicit
  `--resize` updates the stored preference.
- Never edits Niri config or startup entries.
- JSON output: `{"image":"/path/image.png","marker":"/home/user/.config/wayle/.wallpaper-seeded","resize":"fit"}`.

### Legacy Niri/awww wallpaper entries

Requires `features.legacy_awww: true`, `awww` on `PATH`, and Niri available
(`features.niri` plus `niri`).

```bash
dsctl awww --image /home/user/wallpapers/feral.png
dsctl awww --image /home/user/wallpapers/feral.png --resize stretch
dsctl awww --remove
dsctl awww --image /home/user/wallpapers/feral.png --resize fit --config ./config.kdl --overwrite
```

Updates every matching Niri startup entry with `--resize <mode>` plus the
image, validates/backups/atomically applies Niri config, then runs the runtime
wallpaper update. `--resize` accepts `no`, `crop`, `fit`, or `stretch` and
persists the preference; when omitted the stored preference is used (default
`crop`). A runtime failure after a successful config apply reports the saved
config and exits `2`.

## Preferences and language

```bash
dsctl preferences
dsctl preferences --lang it-IT
dsctl preferences --awww-resize fit
dsctl preferences --lang it-IT --awww-resize stretch
dsctl --lang it-IT detect
DESKTOP_SETTINGS_LANG=it-IT dsctl detect
```

`preferences --lang` stores the canonical language tag and
`preferences --awww-resize` stores the awww resize mode (`no`, `crop`, `fit`,
`stretch`) in
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/preferences.toml`.
Setting one option preserves the other stored preference. Unsupported values
exit `2` without changing the file.

## Scripting patterns

- Prefer `dsctl show <component> --json` plus `dsctl apply <component> --data`
  for structured bulk edits.
- Prefer `dsctl item ...` for list/map changes; it preserves unknown keys,
  comments, and ordering.
- Check exit codes: `0` success, `1` validation/target failure, `2`
  usage/runtime/availability/conflict.
- Use `--config` and `--settings-config` to isolate automation from the real
  user/system files.
- Treat validator/truncation messages on stderr as diagnostics even when a
  write succeeded.
- Keep backups/restore workflows in mind: the printed backup path is a sibling
  copy created before replacement; restore by copying it back or reusing its
  content with `--overwrite`.

## Standalone validators and GUI parity

The release also ships the validators used by `dsctl`:

```bash
ashell-validate path/to/config.toml [--json]
greetd-validate path/to/config.toml [--json]
veila-validate path/to/config.toml [--json]
stasis-validate path/to/stasis.rune [--json]
raffi-validate path/to/raffi.yaml [--json]
```

Their exit codes are `0` valid, `1` invalid, `2` usage/read error. Each report
caps `errors` and `warnings` at 200 entries plus
`additional issues omitted; report truncated`. The GUI exposes the same
editing/validation/apply capabilities; `dsctl` is the headless parity surface.
