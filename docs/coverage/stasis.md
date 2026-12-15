# Stasis coverage

Upstream: Stasis 1.4. Status: **complete** for RUNE configuration coverage
(typed model, GUI, and CLI); upstream has no validator command, so the local
typed RUNE parser validates managed structures.

Implemented groups:

| Area | Coverage |
|---|---|
| scalar keys | `default:` and profile scalars: `enable_loginctl_integration`, `enable_dbus_inhibit`, `pre_suspend_command`, `prepare_sleep_command`, `monitor_gamepad`, `monitor_games`, `pause_on_lid_close`, `monitor_media`, `ignore_remote_media`, `debounce_seconds`, `lid_close_action`, `lid_open_action`, `notify_on_unpause`, `notify_before_action`, `notification_icon`, `low_power_when_idle`, `low_power_when_idle_timeout`; GUI fields, CLI `set` |
| list knobs | `game_blacklist`, `extra_games`, `media_blacklist`, `inhibit_apps`, `suspend_inhibit_apps`, `suspend_inhibit_media`; string and `r"..."`/`/.../` regex entries; inline and multiline arrays; GUI rows with add/edit/delete and per-item CLI add/update/delete/move (`game-blacklist`, `extra-games`, `media-blacklist`, `inhibit-apps`, `suspend-inhibit-apps`, `suspend-inhibit-media`) |
| action blocks | `startup`, `early_dpms`, `lock_screen`, `dpms`, `suspend`, `brightness`, and custom blocks with `timeout`, `command`, `resume_command`, `notification`, `notification_icon`, `notify_seconds_before`; GUI add/delete/edit for desktop, `ac`, and `battery` scopes; per-block CLI CRUD (`action-blocks`, `ac-action-blocks`, `battery-action-blocks`) and `set` field paths; comments and unknown fields in existing blocks are preserved |
| chassis variants | `default.ac` and `default.battery` plan containers with typed action lists; GUI actions sections; per-item CLI and `set default.ac.<action>.<field>` / `set default.battery.<action>.<field>` |
| profiles | top-level profile blocks with `mode` (`overlay`/`fresh`) plus globals, lists, actions, and `ac`/`battery` overrides; CLI `item stasis profiles add/update/delete` and `set profiles.<name>.<field>`; unknown profile blocks and metadata are preserved |
| lid grace | the upstream `lid-grace-period.rune` semantics use `pause_on_lid_close false`, lid actions, and `ac`/`battery` suspend timeouts; the example parses and round-trips with the existing typed fields and chassis plans |
| validation | local parser rejects missing/duplicate `default`, wrong scalar/list/action types, malformed or unterminated arrays, bad indentation, duplicate managed keys/blocks, invalid profile modes/names, and misplaced action fields; unknown blocks, keys, comments, and `@` metadata are retained verbatim |

Deferred / limitations:

- Profile blocks are editable through the typed model and CLI but do not yet
  have a dedicated GUI profile table. The GUI preserves existing profile blocks
  byte-for-byte while editing `default:`, list knobs, and action blocks.
- Renaming an action block re-renders that block, so comments inside the
  renamed block are not preserved; comments elsewhere and unknown fields in
  existing blocks remain intact.
- Stasis ships no upstream validation binary. Validation is the local typed
  RUNE parser; unknown declarations are preserved rather than validated.
