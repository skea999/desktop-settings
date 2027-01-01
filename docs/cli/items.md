# Item operations

`dsctl item` edits one entry of a managed list or map while preserving the rest
of the file. It is the per-item parity layer required by
[ADR 0005](../adr/0005-cli-per-item-parity.md).

## Syntax

```text
dsctl item <COMPONENT> <KIND> <ACTION> [ITEM OPTIONS]
```

Components: `ashell`, `niri`, `greetd`, `regreet`, `veila`, `stasis`, `raffi`, `log-notify`.

Actions: `add`, `update`, `delete`, `move`, `rename`.

Every invocation requires the component feature flag and its required binaries
(and validator where applicable), validates the resulting document, backs up,
and atomically replaces the config.

## Options

| Option | Meaning |
| --- | --- |
| `--key <NAME>` | Item identity for keyed kinds: output/env name, bind key, workspace name, custom name, rule identity, color base, etc. |
| `--index <N>` | Explicit item index for index-based kinds or disambiguation when `--key` matches multiple items. |
| `--rule <NAME>` | Parent rule identity for `window-excludes` / `layer-excludes`. |
| `--rule-index <N>` | Parent rule index for ambiguous exclude operations; only valid for exclude kinds. |
| `--data <JSON>` | JSON payload for `add` / `update` / `rename`. For string-list kinds, a JSON string (`"value"`) is accepted. |
| `--clear <KEY>` | Update only: remove one top-level JSON key from the merged object. Repeatable. |
| `--to <N>` | Destination index for `move`. |
| `--profile <NAME>` | Stasis profile scope for profile-scoped lists/actions (default, AC, battery action blocks and string lists). |
| `--config PATH` | Override component config path. |
| `--overwrite` | Bypass external-change conflict detection. |

## Selection and identity rules

- **Index-based kinds** require `--index` for `update`, `delete`, and `move`:
  `spawn`, `layered-blobs`, `tablet-calibration-matrix`,
  `touch-calibration-matrix`. `add` appends or extends as documented below.
- **Keyed kinds** select by `--key`, or by `--index` when supplied. If a key
  matches more than one item, the command exits `2` asking for `--index`.
- **String lists** use the string value as identity; `--key value` is accepted
  on `add` in addition to `--data '"value"'`.
- **Ashell module lists** (`modules-left`, `modules-center`, `modules-right`)
  accept either a string module name or a JSON array group (for example
  `["Tempo","Privacy"]`). A group's identity is its serialized JSON.
- **Window/layer rule identity** includes the rule selector plus boolean flags
  and normalized exclude entries. `window-rules` key matches `app_id` or
  `title`; `layer-rules` key matches `namespace`.
- **Rule excludes** (`window-excludes`, `layer-excludes`) modify an
  `excludes` array under a parent rule. Select the parent with `--rule NAME`
  (window rules match `app_id` or `title`; layer rules match `namespace`) or
  `--rule-index N`; `--index` selects the exclude entry. Ambiguous `--rule`
  names require `--rule-index`. Adding or updating an exclude rejects duplicate
  normalized match identities (`app_id`/`title`/`namespace` plus boolean match
  flags).
- **`--profile`** is only valid for Stasis profile-scoped kinds (`game-blacklist`,
  `extra-games`, `media-blacklist`, `inhibit-apps`, `suspend-inhibit-apps`,
  `suspend-inhibit-media`, `action-blocks`, `ac-action-blocks`,
  `battery-action-blocks`). It edits inside `profiles.<name>`.
- **`rename`** is only valid for Stasis `profiles`.
- **`--clear`** is only valid with `update` on object items (not string lists,
  number lists, `env`, profiles, or modeline tokens). For mixed string/object
  lists (`system-info-indicators`, `appearance-workspace-colors`,
  `appearance-special-workspace-colors`), it works when the selected entry is
  an object and exits `2` when the selected entry is a string.

## Action behavior

- `add`:
  - Parses `--data`; for keyed kinds `--key` fills a missing identity in
    `--data` and must match any identity already present in `--data`. For
    `window-rules`, `--key` matches `app_id` or `title` and fills `app_id` only
    when neither field is present.
  - Rejects duplicate identities.
  - Stasis `profiles add` without `--data` (or `{}`) defaults to
    `{"mode":"overlay"}`.
  - Niri/Ashell/Veila string-list adds accept `--key value` without `--data`.
- `update`:
  - Selects by `--key`/`--index`, merges object patches recursively, then
    removes keys requested with `--clear`.
  - String-list items replace the selected value; Ashell string/group/module
    lists replace or merge according to item shape.
  - Merged results are revalidated against the component schema/validator.
  - Rule-exclude `add` and `update` reject duplicate normalized match
    identities (`app_id`/`title`/`namespace` plus boolean match flags).
- `delete`: removes the selected item. Deleting the last Niri array item may
  remove the empty block from the config (for example an empty `binds` block);
  validation must still pass. Deleting `output-modeline` tokens is rejected
  because modelines have a fixed 11-argument shape.
- `move`: requires `--to`. Selection matches `update`/`delete`: keyed kinds
  accept `--key` (or `--index`), index-based kinds require `--index`, and
  output hot-corner/modeline or rule-exclude entries require their parent
  selector plus `--index`. Reorders the array. Not available for `profiles`,
  `env`, or Stasis action blocks.
- `rename` (profiles only): `--key OLD --data '"new-name"'` or
  `--key OLD --data '{"name":"new-name"}'`. Renaming to an existing profile
  or invalid profile name exits `2`; same-name rename verifies the source
  exists.

## Niri kinds

Niri config paths refer to the JSON shape from `dsctl show niri --json`.
Managed coverage and deferred items are in
[coverage/niri.md](../coverage/niri.md).

| Kind | Config path / payload | Selection and actions |
| --- | --- | --- |
| `outputs` | `outputs[]` object; e.g. `{"name":"DP-1","scale":2}` | Key `name`; add/update/delete/move. |
| `environment` | `environment[]` object `{"name":"FOO","value":"1"}` | Key `name`; add/update/delete/move. |
| `spawn` | `spawn_at_startup[]` object; e.g. `{"command":["waybar"]}` | Index-based; add appends; update/delete/move use `--index`. |
| `binds` | `keybinds[]` object; e.g. `{"key":"Mod+E","actions":[{"name":"spawn","args":["foot"]}]}` | Key `key`; duplicate bind keys rejected. |
| `recent-windows-binds` (aliases: `recent-windows-bind`, `recent-binds`, `mru-binds`) | `recent_windows_binds[]` object with `key`, `action`, optional `scope`, `filter`, `allow_inhibiting`, `hotkey_overlay_title` | Key `key`; validated by Niri recent-window bind model. |
| `workspaces` | `workspaces[]` object; e.g. `{"name":"web","open_on_output":"DP-1"}` | Key `name`; add/update/delete/move. |
| `window-rules` | `window_rules[]` object; e.g. `{"app_id":"firefox","open_floating":true}` | Key `app_id` or `title`; identity includes flags/excludes. |
| `layer-rules` | `layer_rules[]` object; e.g. `{"namespace":"notifications","opacity":0.8}` | Key `namespace`; identity includes flags/excludes. |
| `window-excludes` | `window_rules[].excludes[]` object | Parent via `--rule`/`--rule-index`; exclude via `--index`; add/update/delete/move. |
| `layer-excludes` | `layer_rules[].excludes[]` object | Parent via `--rule`/`--rule-index`; exclude via `--index`; add/update/delete/move. |
| `layout-preset-column-widths` | `layout_preset_column_widths[]` string tokens, e.g. `"proportion 0.5"`, `"fixed 1200"` | String list; key value or index; add/update/delete/move. |
| `layout-preset-window-heights` | `layout_preset_window_heights[]` string tokens, e.g. `"proportion 0.25"` | String list. |
| `switch-lid-open` | `switch_events.lid_open[]` string command tokens | String list. |
| `switch-lid-close` | `switch_events.lid_close[]` string command tokens | String list. |
| `switch-tablet-mode-on` | `switch_events.tablet_mode_on[]` string tokens | String list. |
| `switch-tablet-mode-off` | `switch_events.tablet_mode_off[]` string tokens | String list. |
| `output-hot-corners` | `outputs[].hot_corners.corners[]` string corner tokens | Requires `--key OUTPUT`; on add sets `off=false`; index operations on corners. |
| `output-modeline` | `outputs[].modeline[]` fixed 11 string arguments | Requires `--key OUTPUT`; `add --data '["arg1", ...]'` (or one command string split into 11); update by index; move; delete token rejected. |
| `tablet-calibration-matrix` | `input_tablet.calibration_matrix` finite numbers | Number list; add expects a 6-number JSON array; update by `--index` with one finite number; delete/move by index; final matrix must remain valid. |
| `touch-calibration-matrix` | `input_touch.calibration_matrix` finite numbers | Same as tablet matrix. |

Examples:

```bash
dsctl item niri outputs add --data '{"name":"DP-1","scale":2}'
dsctl item niri outputs update --key DP-1 --data '{"scale":3}'
dsctl item niri outputs move --key DP-1 --to 0
dsctl item niri outputs delete --key DP-1
dsctl item niri binds add --key Mod+E --data '{"key":"Mod+E","actions":[{"name":"spawn","args":["foot"]}]}'
dsctl item niri environment add --data '{"name":"FOO","value":"1"}'
dsctl item niri spawn add --data '{"command":["waybar"]}'
dsctl item niri spawn delete --index 0
dsctl item niri window-excludes add --rule firefox --data '{"title":"C"}'
dsctl item niri layer-excludes add --rule-index 0 --data '{"namespace":"osd"}'
dsctl item niri switch-lid-open add --data '"notify-send"'
dsctl item niri output-hot-corners add --key eDP-1 --data '"bottom-right"'
dsctl item niri tablet-calibration-matrix add --data '[1.0,0.0,0.0,0.0,1.0,0.0]'
```

## Ashell kinds

Ashell config paths refer to `dsctl show ashell --json`. Full field coverage is
in [coverage/ashell.md](../coverage/ashell.md).

| Kind | Config path / payload | Selection and actions |
| --- | --- | --- |
| `custom-modules` | `CustomModule[]` object; e.g. `{"name":"alpha","command":"a"}` | Key `name`; unknown keys rejected on update; `icons` map replaced wholesale. |
| `custom-buttons` | `settings.CustomButton[]` object; key `name` | Key `name`; duplicate names rejected. |
| `modules-left` (alias `module-left`) | `modules.left[]` string or string-array group | String or group; key identifies string item; add/update/delete/move. |
| `modules-center` (alias `module-center`) | `modules.center[]` string or group | Same. |
| `modules-right` (alias `module-right`) | `modules.right[]` string or group | Same. |
| `notifications-blocklist` (alias `notification-blocklist`) | `notifications.blocklist[]` string | String list. |
| `tray-blocklist` | `tray.blocklist[]` string | String list. |
| `system-info-disk-mounts` (aliases `disk-mounts`, `system-info-mounts`) | `system_info.disk.mounts[]` string | String list. |
| `settings-indicators` (alias `indicators`) | `settings.indicators[]` string | String list. |
| `workspaces-names` (alias `workspace-names`) | `workspaces.workspace_names[]` string | String list. |
| `system-info-indicators` (alias `system-indicators`) | `system_info.indicators[]` string or `{"Disk":"/home","Name":"Mount"}` | String or Disk object; identity is string or `Disk`/`Name`; duplicate rejected; `Disk` must be non-empty. |
| `tempo-formats` (alias `formats`) | `tempo.formats[]` string | String list. |
| `tempo-timezones` (alias `timezones`) | `tempo.timezones[]` string | String list. |
| `media-player-indicator-fields` (aliases `media-indicator-fields`, `indicator-fields`) | `media_player.indicator_fields[]` string | String list. |
| `appearance-workspace-colors` (alias `workspace-colors`) | `appearance.workspace_colors[]` string or `{"base":"#222222", ...}` | Color string or object with non-empty `base`; identity is string or `base`. |
| `appearance-special-workspace-colors` (alias `special-workspace-colors`) | `appearance.special_workspace_colors[]` string or color object | Same. |

Examples:

```bash
dsctl item ashell custom-modules add --data '{"name":"alpha","command":"a"}'
dsctl item ashell modules-left add --data '["Tempo","Privacy"]'
dsctl item ashell modules-left add --key clock --data '"clock"'
dsctl item ashell appearance-workspace-colors add --data '"#111111"'
dsctl item ashell system-info-indicators add --data '{"Disk":"/home","Name":"Mount"}'
```

## ReGreet kind

| Kind | Config path / payload | Notes |
| --- | --- | --- |
| `env` | `env` map; `--key NAME --data '{"value":"/bin/sh"}'` | Add/update/delete by `--key`; data accepts only the `value` key; move/rename/`--clear` unavailable; duplicate keys rejected. |

## Raffi kind

| Kind | Config path / payload | Notes |
| --- | --- | --- |
| `web-search` | `web_searches[]` object; e.g. `{"name":"DDG","keyword":"ddg","url":"https://duckduckgo.com/?q={query}"}` | Key `name`; add/update/delete/move. |

## Veila kinds

| Kind | Config path / payload | Notes |
| --- | --- | --- |
| `background-outputs` | `background.outputs[]` object; e.g. `{"name":"eDP-1","path":"/wallpaper.png"}` | Key `name` required; duplicate rejected; add/update/delete/move. |
| `slideshow-files` | `background.slideshow.files[]` string | String list; key value or index. |
| `layered-blobs` | `background.layered.blobs[]` | Index-based; add/update/delete/move with `--index`. |
| `now-playing-include` | `now_playing.include_players[]` string | String list. |
| `now-playing-exclude` | `now_playing.exclude_players[]` string | String list. |
| `visuals-backdrop` | `visuals.backdrop[]` object; e.g. `{"name":"card","enabled":true,"show_when":"weather"}` | `name` optional; keyed by `name` if present, use `--index` for unnamed rows. |
| `visuals-layer` | `visuals.layer[]` object; e.g. `{"name":"layer","kind":"text"}` | `name` optional; keyed by `name` if present, use `--index` for unnamed rows. |

Examples:

```bash
dsctl item veila background-outputs add --data '{"name":"eDP-1","path":"/wallpaper.png"}'
dsctl item veila visuals-backdrop add --data '{"enabled":true,"mode":"blur"}'
dsctl item veila visuals-backdrop update --index 0 --data '{"enabled":false}'
dsctl item veila slideshow-files add --data '"/home/user/bg.png"'
```

## Stasis kinds

Stasis kinds support optional `--profile NAME` for profile-scoped lists/actions.
String-list items accept plain literals or regex values (`r"..."`); action
blocks use object payloads with fields such as `name`, `timeout`, `command`,
`resume_command`, `notification`, `notification_icon`,
`notify_seconds_before`.

| Kind | Config path / payload | Notes |
| --- | --- | --- |
| `game-blacklist` | `default.game_blacklist[]` (or profile) string | String list; regex strings accepted. |
| `extra-games` | `default.extra_games[]` string | String list. |
| `media-blacklist` | `default.media_blacklist[]` string | String list. |
| `inhibit-apps` | `default.inhibit_apps[]` string | String list. |
| `suspend-inhibit-apps` | `default.suspend_inhibit_apps[]` string | String list. |
| `suspend-inhibit-media` | `default.suspend_inhibit_media[]` string | String list. |
| `action-blocks` | `default.actions[]` object | Key `name`; names cannot be `default`, `ac`, `battery`, or `end`; no move; add/update/delete. |
| `ac-action-blocks` | `default.ac[]` action objects | Key `name`; same restrictions. |
| `battery-action-blocks` | `default.battery[]` action objects | Key `name`; same restrictions. |
| `profiles` | `profiles` map | Key profile name; add/update/delete/rename; no move; `--data` optional on add (defaults `{"mode":"overlay"}`). |

Examples:

```bash
dsctl item stasis game-blacklist add --data '"chess"'
dsctl item stasis game-blacklist add --profile gaming --data '"r\"steam.*\""'
dsctl item stasis action-blocks add --data '{"name":"early_dpms","timeout":120,"command":"hyprctl dispatch dpms off","resume_command":"hyprctl dispatch dpms on"}'
dsctl item stasis action-blocks update --key startup --data '{"notification":"Started","notify_seconds_before":5}'
dsctl item stasis profiles add --key gaming --data '{"mode":"fresh"}'
dsctl item stasis profiles rename --key gaming --data '"competitive"'
dsctl item stasis profiles delete --key competitive
```

## log-notify kind

`dsctl item log-notify sources <action>` edits `[[source]]` entries in
`~/.config/log-notify/log-notify.toml` (the user config only). Item identity is
the source `path` key; use `--key /var/log/foo.log` or `--index`. `--data` takes
a JSON object with fields `path`, `pattern`, `summary`, optional `body`,
`urgency` (`low`/`normal`/`critical`), `cooldown_secs`, `queue_capacity`, and
`enabled`.

## Error cases

- Wrong component for a kind: `kind is not available for component` exit `2`.
- Duplicate item or rule-exclude identity: `identity already exists` exit `2`.
- Missing selector: `this item needs --key` or `this item needs --index` exit
  `2`; ambiguous key asks for `--index`.
- Invalid payload/schema/validator rejection: exit `1` for validation rejection
  in apply-style steps or `2` for schema/parse/usage errors, with no write.
- `--clear` with non-update or non-object item (including string entries in
  mixed lists) exits `2`.
- `rename` outside Stasis profiles exits `2`.
- `--rule-index` outside exclude kinds exits `2`.
