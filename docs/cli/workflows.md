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

If the system feature file is invalid, `detect` warns on stderr and reports
gated features disabled. `settings show` fails with exit `2` so the error is
visible in automation.

Use an alternate feature file for testing or an isolated prefix:

```bash
dsctl --settings-config ./fixture-config.yaml detect
dsctl --settings-config ./fixture-config.yaml settings show
```

## Read and validate configs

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

## System feature flags

```bash
dsctl settings show
dsctl settings show --json
dsctl settings set legacy_awww true
dsctl settings set theming false
```

The fixed `/etc/desktop-settings/config.yaml` path requires root ownership and
safe mode; writes to `/etc` use the privileged helper automatically. Use
`--settings-config PATH` for test overrides (still regular-file/no-symlink/
size/mode checked, without root ownership requirement).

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
```

- Ashell config is read-only.
- `theming status` and `theming show` include effective `system_appearance`
  in JSON (and matching text lines): decoration preference, client header-bar
  visibility, GTK button layout left/right, and COSMIC theme
  availability/palette, read read-only from the resolved
  `HOME`/`XDG_CONFIG_HOME` roots.
- `cosmic/com.system76.CosmicComp/v1/decoration_preference` is pre-existing
  COSMIC input and is never generated or modified by `theming apply`. When
  missing or invalid, desktop-settings falls back to `client_side` (showing its
  client-side header bar), whereas upstream COSMIC itself defaults to
  `ServerSide`. Missing/invalid COSMIC theme files report
  `cosmic_theme.available: false`; GTK button layout reads GTK3 then GTK4, falls
  back to KDE `kdeglobals` `[WM]` `ButtonsOnLeft`/`ButtonsOnRight` (`I`, `A`,
  `X`), then right-side `minimize`, `maximize`, `close`.
- Omitted `--show-minimize`/`--no-minimize` preserves the existing minimize
  state read from GTK/KDE settings.
- Any target failure prints per-target results and exits `1`.
- Missing/invalid palette or config/roots exits `2`.
- Targets are confined under validated user-owned roots: `HOME`,
  `XDG_CONFIG_HOME` (default `~/.config`), `XDG_DATA_HOME` (default
  `~/.local/share`). The GUI reads the generated COSMIC theme and GTK
  button-layout files along with pre-existing COSMIC decoration preference,
  so its client-side header bar and palette update after Apply/Reload/focus
  with no separate app theme settings.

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
dsctl awww-session --image /home/user/wallpapers/feral.png
dsctl awww-session --image /home/user/wallpapers/feral.png --json
```

- Resolves and canonicalizes the image, runs `awww img -- <canonical>`, and
  ensures the empty marker `~/.config/wayle/.wallpaper-seeded`.
- Never edits Niri config or startup entries.
- JSON output: `{"image":"/path/image.png","marker":"/home/user/.config/wayle/.wallpaper-seeded"}`.

### Legacy Niri/awww wallpaper entries

Requires `features.legacy_awww: true`, `awww` on `PATH`, and Niri available
(`features.niri` plus `niri`).

```bash
dsctl awww --image /home/user/wallpapers/feral.png
dsctl awww --remove
dsctl awww --image /home/user/wallpapers/feral.png --config ./config.kdl --overwrite
```

Updates Niri startup entries with validation/backup/atomic apply, then runs
the runtime wallpaper update. A runtime failure after a successful config
apply reports the saved config and exits `2`.

## Preferences and language

```bash
dsctl preferences
dsctl preferences --lang it-IT
dsctl --lang it-IT detect
DESKTOP_SETTINGS_LANG=it-IT dsctl detect
```

`preferences --lang` stores the canonical language tag in
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/preferences.toml`.
Unsupported values exit `2`.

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
veila-validate path/to/config.toml [--json]
stasis-validate path/to/stasis.rune [--json]
```

Their exit codes are `0` valid, `1` invalid, `2` usage/read error. Each report
caps `errors` and `warnings` at 200 entries plus
`additional issues omitted; report truncated`. The GUI exposes the same
editing/validation/apply capabilities; `dsctl` is the headless parity surface.
