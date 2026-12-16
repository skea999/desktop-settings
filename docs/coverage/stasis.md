# Stasis coverage

Upstream: Stasis 1.4. Status: **complete** for RUNE configuration coverage
(typed model, GUI, and CLI); upstream has no validator command, so the local
typed RUNE parser validates managed structures.

Implemented groups:

| Area | Coverage |
|---|---|
| scalar keys | `default:` and profile scalars: `enable_loginctl_integration`, `enable_dbus_inhibit`, `pre_suspend_command`, `prepare_sleep_command`, `monitor_gamepad`, `monitor_games`, `pause_on_lid_close`, `monitor_media`, `ignore_remote_media`, `debounce_seconds`, `lid_close_action`, `lid_open_action`, `notify_on_unpause`, `notify_before_action`, `notification_icon`, `low_power_when_idle`, `low_power_when_idle_timeout`; GUI fields, CLI `set` |
| list knobs | `game_blacklist`, `extra_games`, `media_blacklist`, `inhibit_apps`, `suspend_inhibit_apps`, `suspend_inhibit_media`; string and `r"..."`/`/.../` regex entries; inline and multiline arrays; GUI rows with add/edit/delete and per-item CLI add/update/delete/move (`game-blacklist`, `extra-games`, `media-blacklist`, `inhibit-apps`, `suspend-inhibit-apps`, `suspend-inhibit-media`) for `default` and with `--profile <name>` for profiles |
| action blocks | `startup`, `early_dpms`, `lock_screen`, `dpms`, `suspend`, `brightness`, and custom blocks with `timeout`, `command`, `resume_command`, `notification`, `notification_icon`, `notify_seconds_before`; GUI add/delete/edit for desktop, `ac`, and `battery` scopes with action-name/duplicate validation; per-block CLI CRUD (`action-blocks`, `ac-action-blocks`, `battery-action-blocks`) for `default` and with `--profile <name>` for profiles, plus `set` field paths; comments and unknown fields in existing blocks are preserved |
| chassis variants | `default.ac` and `default.battery` plan containers with typed action lists; GUI actions sections; per-item CLI and `set default.ac.<action>.<field>` / `set default.battery.<action>.<field>` |
| profiles | top-level profile blocks with `mode` (`overlay`/`fresh`, including mode-only profiles) plus globals, lists, actions, and `ac`/`battery` overrides; GUI profile table/editor with add/select/rename/delete and full scalar, list, action, and chassis editing; rename input commits on submit or the Rename button with visible invalid/duplicate errors; CLI `item stasis profiles add/update/delete/rename`, `set profiles.<name>.<field>`, profile-scoped `--profile <name>` list/action/chassis item CRUD, and `profiles add` without data or with empty `{}` data defaults to `mode "overlay"`; an identical-body rename rewrites the header in place, preserving body comments, unknown fields/blocks, metadata, and unknown top-level blocks; deleting one profile and adding an unrelated profile with a different body removes the old block and inserts a clean new block; adding or renaming to an unknown top-level block name is rejected without duplicating a block |
| lid grace | the upstream `lid-grace-period.rune` semantics use `pause_on_lid_close false`, lid actions, and `ac`/`battery` suspend timeouts; the example parses and round-trips with the existing typed fields and chassis plans |
| validation | local parser rejects missing/duplicate `default`, wrong scalar/list/action types, malformed or unterminated arrays, bad indentation, duplicate managed keys/blocks, invalid profile modes/names, and misplaced action fields; top-level block collisions are rejected; reserved `ac`/`battery`/`end` names, newlines/colons, duplicates, fieldless custom action blocks, and empty profiles are rejected before render across default/profiles/`ac`/`battery`; action names are validated on edit/add/rename/apply; GUI validates profile/action names and duplicates on edit, surfaces render errors, blocks Apply on parse/validation errors, and leaves invalid initial source bytes untouched; unknown blocks, keys, comments, and `@` metadata are retained verbatim; CRLF files keep CRLF and mixed/bare-CR files are rejected on edit; quoted values escape backslash/quotes/newline/tab/CR and reject other controls, U+2028/U+2029, and Unicode bidi/format controls; regex entries round-trip backslashes and reject trailing backslashes and embedded double quotes clearly; `apply` reparses rendered RUNE and verifies managed values round-trip; CLI `profiles add` with no data or empty `{}` data defaults to `mode "overlay"` |

CLI JSON semantics: `dsctl item stasis profiles update --data` keeps partial
item merging, while `dsctl apply stasis --data` deep-merges partial objects and
treats `profiles` as a wholesale map: `"profiles":{}` clears all profiles and a
non-empty `profiles` object replaces the map. Mode-only profiles remain valid;
fieldless profiles and custom actions are rejected before write.

Deferred / limitations:

- Renaming an action block (editing its name) deletes and re-inserts that
  action block, so comments inside the renamed action block are not preserved.
  Profile renames rewrite only the header and preserve the block body;
  comments elsewhere and unknown fields in existing edited blocks remain
  intact.
- Stasis ships no upstream validation binary. Validation is the local typed
  RUNE parser plus render/round-trip validation; unknown declarations are
  preserved rather than validated, and fieldless custom action blocks or
  profiles with no managed settings are rejected instead of silently
  disappearing on reparse.
