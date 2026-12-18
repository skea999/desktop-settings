# Stasis coverage

Upstream: Stasis `1.6.3` (FeralOS package pin; reference `1.7.0` adds only the
lid-pause and game-detection keys, accepted forward-compatibly). Status:
**complete** for RUNE configuration coverage (typed model, GUI, CLI, and
extracted `stasis-validate` runtime validator).

Implemented groups:

| Area | Coverage |
|---|---|
| scalar keys | `default:` and profile scalars: `enable_loginctl_integration`, `enable_dbus_inhibit`, `pre_suspend_command`, `prepare_sleep_command`, `monitor_gamepad`, `monitor_games`, `pause_on_lid_close`, `monitor_media`, `ignore_remote_media`, `debounce_seconds`, `lid_close_action`, `lid_open_action`, `notify_on_unpause`, `notify_before_action`, `notification_icon`, `low_power_when_idle`, `low_power_when_idle_timeout`; GUI fields, CLI `set` |
| list knobs | `game_blacklist`, `extra_games`, `media_blacklist`, `inhibit_apps`, `suspend_inhibit_apps`, `suspend_inhibit_media`; string and `r"..."` regex entries (the validator accepts only `r"..."`; the model also accepts `/.../` input and normalizes rendered RUNE to `r"..."`); inline and multiline arrays; GUI rows with add/edit/delete and per-item CLI add/update/delete/move (`game-blacklist`, `extra-games`, `media-blacklist`, `inhibit-apps`, `suspend-inhibit-apps`, `suspend-inhibit-media`) for `default` and with `--profile <name>` for profiles |
| action blocks | `startup`, `early_dpms`, `lock_screen`, `dpms`, `suspend`, `brightness`, and custom blocks with `timeout`, `command`, `resume_command`, `notification`, `notification_icon`, `notify_seconds_before`; GUI add/delete/edit for desktop, `ac`, and `battery` scopes with action-name/duplicate validation; per-block CLI CRUD (`action-blocks`, `ac-action-blocks`, `battery-action-blocks`) for `default` and with `--profile <name>` for profiles, plus `set` field paths; comments and unknown fields in existing blocks are preserved by the model |
| chassis variants | `default.ac` and `default.battery` plan containers with typed action lists; GUI actions sections; per-item CLI and `set default.ac.<action>.<field>` / `set default.battery.<action>.<field>` |
| profiles | top-level profile blocks with `mode` (`overlay`/`fresh`, including mode-only profiles) plus globals, lists, actions, and `ac`/`battery` overrides; GUI profile table/editor with add/select/rename/delete and full scalar, list, action, and chassis editing; rename input commits on submit or the Rename button with visible invalid/duplicate errors; CLI `item stasis profiles add/update/delete/rename`, `set profiles.<name>.<field>`, profile-scoped `--profile <name>` list/action/chassis item CRUD, and `profiles add` without data or with empty `{}` data defaults to `mode "overlay"`; an identical-body rename rewrites the header in place, preserving body comments, unknown fields/blocks, metadata, and unknown top-level blocks; deleting one profile and adding an unrelated profile with a different body removes the old block and inserts a clean new block; adding or renaming to an unknown top-level block name is rejected without duplicating a block |
| lid grace | the upstream `lid-grace-period.rune` semantics use `pause_on_lid_close false`, lid actions, and `ac`/`battery` suspend timeouts; the example parses and round-trips with the existing typed fields and chassis plans and validates with `stasis-validate` |
| validation | extracted `stasis-validate` (FeralOS 1.6.3 schema plus 1.7.0 forward keys) rejects malformed RUNE, unknown keys/action fields, wrong scalar/list/action types, invalid regexes, bad indentation/tabs, duplicate keys/blocks (linear set checks), unclosed blocks, missing/duplicate `default`, invalid profile modes/names, empty profiles/chassis containers, fieldless action blocks, and overly deep value/block/variable nesting (limit 64) instead of overflowing; `use_loginctl` and legacy aliases produce warnings; resolved `$env` values are not echoed in errors; the CLI opens the main path non-blocking (`O_NONBLOCK` plus `O_CLOEXEC`) and checks regular file/size via `fstat` before reading. The local model parser also preserves unknown declarations for lossless edits and rejects reserved `ac`/`battery`/`end` names, newlines/colons, duplicates, fieldless custom action blocks, and empty profiles before render across default/profiles/`ac`/`battery`; CRLF files keep CRLF and mixed/bare-CR files are rejected on edit; quoted values escape and reject controls, U+2028/U+2029, and Unicode bidi/format controls; regex entries round-trip backslashes and reject trailing backslashes and embedded double quotes; `apply` reparses rendered RUNE and verifies managed values round-trip |

CLI JSON semantics: `dsctl item stasis profiles update --data` keeps partial
item merging, while `dsctl apply stasis --data` deep-merges partial objects and
treats `profiles` as a wholesale map: `"profiles":{}` clears all profiles and a
non-empty `profiles` object replaces the map. Mode-only profiles remain valid;
fieldless profiles and custom actions are rejected before write.

Validation wiring: `dsctl show|validate|set|item|apply` and GUI Validate/Apply run
`stasis-validate` on a private temporary copy; a missing validator hides the
Stasis section and fails validation/apply closed. Schema provenance (Stasis
1.6.3 tag/commit, reference 1.7.0 commit, `rune-cfg` 0.5.0/0.8.0 note) and
license compatibility are recorded in `UPSTREAM.toml`, `NOTICE`, and
`docs/validators.md`.

Deferred / limitations:

- Renaming an action block (editing its name) deletes and re-inserts that
  action block, so comments inside the renamed action block are not preserved.
  Profile renames rewrite only the header and preserve the block body;
  comments elsewhere and unknown fields in existing edited blocks remain
  intact.
- The model still preserves unknown declarations for lossless editing, while
  the mandatory validator rejects them on validate/apply. FeralOS Stasis 1.6.3
  ignores 1.7-only lid/game keys at runtime even though the validator accepts
  them for reference-example compatibility; align the package pin before
  relying on those keys.
