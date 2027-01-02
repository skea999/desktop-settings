# dsctl CLI reference

Complete reference for `dsctl`, the headless command-line interface of
`desktop-settings` v0.81.0. `dsctl` exposes every GUI capability for safe,
lossless configuration editing and validation.

## Development rule: GUI, CLI, man page, and docs move together

GUI, `dsctl`, `man/dsctl.1`, and this `docs/cli/` package must always stay in
lockstep. A change to a GUI feature/option/behavior updates the CLI in the
same change; a CLI change updates `man/dsctl.1` in the same change and exposes
the GUI equivalent where applicable. A feature is not complete until GUI, CLI,
man page, and documentation all agree. See [ADR 0007](../adr/0007-gui-cli-man-parity.md),
[CONTRIBUTING.md](../../CONTRIBUTING.md), and `DS-077` in
[docs/PROJECT.md](../PROJECT.md).

## Documentation map

- [Man page](../../man/dsctl.1) — installed `dsctl(1)` manual; every command,
  option, value, alias, environment variable, and exit status.
- [Commands](commands.md) — detailed subcommand, option, output, and exit-code
  reference.
- [Items](items.md) — every per-item kind, alias, action, identity rule, and
  JSON payload shape.
- [Workflows](workflows.md) — common tasks, JSON output examples, and safe
  edit recipes.

## Where `dsctl` lives

- Release tarballs ship `dsctl` beside `desktop-settings`, `ashell-validate`,
  `veila-validate`, `stasis-validate`, and `raffi-validate`, plus
  `share/man/man1/dsctl.1`.
- Local container build output: `artifacts/target/release/dsctl` after
  `make build`; the man page source is `man/dsctl.1`.
- Nix package: `nix build .#default` installs `bin/dsctl` and
  `share/man/man1/dsctl.1`.
- Release binaries are static-pie musl executables.
- Built-in help: `dsctl --help` and `dsctl <command> --help`.
- Version: `dsctl --version` prints `dsctl 0.81.0`.

## Quick start

```bash
# Inspect binaries, feature gates, and availability.
dsctl detect

# Show version, schemas, validators, and component binaries.
dsctl about

# Read the current values of one component.
dsctl show ashell
dsctl show niri --json

# Validate an existing config or a draft without writing.
dsctl validate ashell
dsctl validate niri --config /path/to/config.kdl --data 'layout { gaps 8 }'

# Change one field and apply it.
dsctl set ashell --path appearance.bar.surface --value '"solid"'

# Add one list item by JSON payload.
dsctl item niri outputs add --data '{"name":"DP-1","scale":2}'

# Apply a JSON patch document.
dsctl apply stasis --data '{"default":{"monitor_games":false}}'

# Export and re-apply JSON values.
dsctl show niri --json > niri-values.json
dsctl apply niri --data "$(cat niri-values.json)"

# Manage default applications, features, theming, and wallpaper.
dsctl apps list --search firefox
dsctl settings show --json
dsctl theming show --json
dsctl theming apply --no-minimize
dsctl awww-session --image /path/to/wallpaper.png --json
```

## Invocation

```text
dsctl [GLOBAL OPTIONS] <COMMAND> [COMMAND OPTIONS]
```

Global options may appear before or after a subcommand because they are
registered as global flags.

| Option | Environment | Meaning |
| --- | --- | --- |
| `--lang <LANG>` | `DESKTOP_SETTINGS_LANG` | Override interface language. |
| `--settings-config <PATH>` | — | Override the user feature config path. |
| `--mimeapps-config <PATH>` | `DESKTOP_SETTINGS_MIMEAPPS_CONFIG` | Override the `mimeapps.list` path for `apps show/set/reset`. |
| `-h`, `--help` | — | Print help and exit `0`. |
| `-V`, `--version` | — | Print CLI version and exit `0`. |

### Language

Supported locales are `en-US` and `it-IT` (inputs such as `en` or `it` resolve
to them). Precedence for `dsctl detect` output labels:

1. `--lang` / `DESKTOP_SETTINGS_LANG`
2. stored preference from `dsctl preferences --lang`
3. `LC_ALL`
4. `LC_MESSAGES`
5. `LANG`
6. `en-US` fallback

`dsctl preferences --lang` stores the canonical tag and rejects unsupported
values with exit `2`. `dsctl preferences --awww-resize MODE` stores the awww
resize preference (`no`, `crop`, `fit`, `stretch`) without changing the stored
language. Most machine-readable command output and errors are
language-neutral English; `detect` status words are localized.

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Command succeeded; validation passed; all target writes succeeded. |
| `1` | Validation rejected a config or a strict parser rejected a file; or one or more theming targets failed. |
| `2` | Usage error, unsupported value/path, disabled feature, missing component/validator, missing/invalid config, external change without `--overwrite`, permission/helper/write failure, validator runtime/usage/I/O error, or unsupported language. |

- Runtime errors print `dsctl: <message>` to stderr.
- Validator exit `0` is valid, `1` is rejection (dsctl exit `1`), and `2` or
  any other non-zero/signal status is a runtime error (dsctl exit `2`). The
  validator report is printed on stdout/stderr before rejection or runtime
  errors; truncated validator output prints
  `dsctl: validator output was truncated` to stderr.
- `validate` without `--data` requires an existing config file; a missing file
  exits `2` with a clear error and does not run the validator.
- If a backup was created, successful writes print
  `applied <path> (backup: <backup-path>)`; no-op/uncreated backups print
  `applied <path>`.

## Safe write model

Every mutating command follows the same pipeline:

1. Read the existing file and keep the original bytes.
2. Build proposed bytes as a lossless edit of the current content.
3. Run the component validator or strict parser; invalid output blocks Apply.
4. Check that the file did not change on disk since it was read. A conflict
   exits `2` and advises rerunning with `--overwrite`.
5. Create a timestamped sibling backup (five kept per file).
6. Atomically replace the target, preserving Unix mode/ownership/xattrs where
   supported.

Additional guarantees:

- Comments, unknown keys, ordering, includes, and unmanaged blocks survive
  edits. TOML uses `toml_edit`; Niri uses span-preserving KDL edits; Stasis
  RUNE and Raffi YAML use line-preserving editors.
- Unknown TOML paths are rejected by `set`; pre-existing unknown keys remain
  untouched and cannot be edited through `set`.
- `--overwrite` only bypasses the external-change check. Validation and
  backups still run.
- `reset` is intentionally restricted to Ashell; other components are never
  emptied by `reset`.
- Root-owned `/etc/greetd/*` writes use the fixed root helper via `pkexec`
  when the target directory is not writable. User feature config writes under
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` are direct
  and never invoke the helper.
- Reads and writes are capped at 1 MiB; oversized drafts are rejected before
  writing.

## Feature gates

Feature flags live in `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`
(override with `--settings-config PATH`). Defaults enable every feature except `legacy_awww`.
A missing file uses safe defaults; an unreadable or invalid existing file fails
closed: all gated features are disabled, the config error is surfaced first,
and gated commands exit `2` reporting the config error instead of a disabled
feature flag.

| Feature | Default | Gates |
| --- | --- | --- |
| `ashell` | `true` | Ashell commands; requires `ashell` and `ashell-validate` |
| `niri` | `true` | Niri commands; requires `niri` |
| `greetd` | `true` | greetd commands; requires `greetd` and `greetd-validate` |
| `regreet` | `true` | ReGreet commands; requires `regreet` |
| `veila` | `true` | Veila commands; requires `veila` and `veila-validate` |
| `stasis` | `true` | Stasis commands; requires `stasis` and `stasis-validate` |
| `raffi` | `true` | Raffi commands; requires `raffi` and `raffi-validate` |
| `awww_session` | `true` | FeralOS awww session; requires `awww` |
| `legacy_awww` | `false` | Legacy awww/Niri startup editor; requires `awww` and `niri` |
| `theming` | `true` | Theming commands; requires Ashell component |
| `applications` | `true` | Default applications commands; requires `niri` and `features.niri` |

The `show`, `validate`, `set`, `item`, `apply`, and `reset` commands check both
the component feature flag and required binaries. `apps` checks
`features.applications`, `features.niri`, and `niri` on `PATH`. `theming`
checks `features.theming` and Ashell availability. `awww` checks
`features.legacy_awww`, `awww`, and Niri availability. `awww-session` checks
`features.awww_session` and `awww`.

## Default config paths

`XDG_CONFIG_HOME` is used when it is an absolute path; otherwise the config
home is `$HOME/.config`.

| Item | Default path | Override |
| --- | --- | --- |
| Ashell | `${XDG_CONFIG_HOME:-$HOME/.config}/ashell/config.toml` | `--config PATH` |
| Niri | `${XDG_CONFIG_HOME:-$HOME/.config}/niri/config.kdl` | `--config PATH` |
| greetd | `/etc/greetd/config.toml` | `--config PATH` |
| ReGreet | `/etc/greetd/regreet.toml` | `--config PATH` |
| Veila | `${XDG_CONFIG_HOME:-$HOME/.config}/veila/config.toml` | `--config PATH` |
| Stasis | `${XDG_CONFIG_HOME:-$HOME/.config}/stasis/stasis.rune` | `--config PATH` |
| Raffi | `${XDG_CONFIG_HOME:-$HOME/.config}/raffi/raffi.yaml` | `--config PATH` |
| Default apps | `${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list` | `--mimeapps-config PATH` (`DESKTOP_SETTINGS_MIMEAPPS_CONFIG`) |
| Preferences | `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/preferences.toml` | — |
| Feature config | `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` | `--settings-config PATH` |

An explicit `--config PATH` for a component command skips default config-path
resolution for that component. For `validate --data`, `--config PATH` supplies
the base directory for Niri includes and Veila relative includes/themes. An
explicit `--mimeapps-config PATH` (or `DESKTOP_SETTINGS_MIMEAPPS_CONFIG`) skips
default mimeapps path resolution for `apps show/set/reset`.

## Output conventions

- Human-readable text goes to stdout; warnings, errors, and notices go to
  stderr.
- `show` prints TOML by default for Ashell, greetd, ReGreet, and Veila; with
  `--json` it prints JSON. Niri, Stasis, and Raffi always print JSON.
  `show --json` output is suitable as input for `apply --data`.
- `detect` prints `binary: path-or-not-found` lines plus
  `<component> available: available|not found|disabled` (localized).
- `about` prints versions/schemas, Niri version when available, validator
  paths, and component binary paths.
- `apps list` prints `desktop-id<TAB>display-name` lines.
- `apps show` prints `mime=value` for roles or a single value for `--type`.
- `settings show` prints `path: ...` plus one `feature: true|false` line per
  feature; `--json` emits `{"path":"...","features":{...}}`.
- `theming status/show` support `--json`; both include `system_appearance`
  (GTK4 source/present/dark, button layout left/right, palette colors, theme
  and font names) in JSON and matching text lines. The app reads only GTK4
  appearance: `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini`
  (`gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, `gtk-font-name`) and `gtk-4.0/gtk.css` `@define-color`
  palette variables. Missing GTK4 files report `present: false`, default
  buttons and `colors: null`. See [commands.md](commands.md) for the shape.
  `theming apply` still writes every available target, including COSMIC theme
  files and GTK/KDE decoration layouts; COSMIC is a writer destination only,
  not an app appearance source. `theming apply` never generates or modifies
  `CosmicComp/v1/decoration_preference`. Toolkit/ecosystem targets (GTK2/3/4,
  Qt5/6, KDE/Konsole, Flatpak, COSMIC, Niri, environment.d, Portal) are always
  generated even without consuming apps (Niri requires `niri` on `PATH`);
  single-application targets remain presence-gated. Fonts from Ashell
  `[appearance]` (`font_name`, `font_weight`, `scale_factor`) are propagated
  to every target with font fields when `font_name` is present; absent
  `font_name` leaves target fonts unchanged. Niri commands print a
  notice that manual Niri color edits can be overwritten by
  `dsctl theming apply`; the Niri GUI editor shows the same notice. Raffi
  commands and the Raffi GUI theme section show an equivalent notice for Raffi
  theme fields. Veila commands and the Veila GUI theme section show the same
  notice for Veila theme fields.
- Theming writes COSMIC-style window controls (`desktop-settings-cosmic` icon
  theme) and exposes `show_minimize`/`show_maximize`/`show_close` toggles
  (fixed minimize, maximize, close order) across GTK/Qt/KDE/Flatpak configs.
- `awww-session --json` emits `{"image":"...","marker":"...","resize":"crop"}`.
- `awww`/`awww-session` accept `--resize MODE` (`no`, `crop`, `fit`, `stretch`;
  default stored preference `crop`); the legacy flow writes `--resize MODE`
  into Niri startup entries, and explicit values persist in
  `desktop-settings/preferences.toml` (`awww_resize`).

## Components and validators

| Component | Managed config | Validator | Required binaries | Coverage |
| --- | --- | --- | --- | --- |
| `ashell` | Ashell tag `0.12.1` TOML | `ashell-validate` subprocess | `ashell`, `ashell-validate` | [ashell.md](../coverage/ashell.md) |
| `niri` | Niri `25.11` KDL managed subset | installed `niri validate -c` | `niri` | [niri.md](../coverage/niri.md) |
| `greetd` | `/etc/greetd/config.toml` | `greetd-validate` subprocess | `greetd`, `greetd-validate` | [greetd.md](../coverage/greetd.md) |
| `regreet` | `/etc/greetd/regreet.toml` | strict built-in parser | `regreet` | [regreet.md](../coverage/regreet.md) |
| `veila` | Veila schema `0.6.0` TOML | `veila-validate` subprocess | `veila`, `veila-validate` | [veila.md](../coverage/veila.md) |
| `stasis` | FeralOS Stasis `1.6.3` RUNE | `stasis-validate` subprocess | `stasis`, `stasis-validate` | [stasis.md](../coverage/stasis.md) |
| `raffi` | Raffi YAML named subset | `raffi-validate` subprocess | `raffi`, `raffi-validate` | [raffi.md](../coverage/raffi.md) |
| `log-notify` | log-notify `0.3.0` TOML (userspace config only) | `log-notify --config PATH --validate` + local model | `log-notify` | [log-notify.md](../coverage/log-notify.md) |

Standalone validator CLIs (`ashell-validate`, `greetd-validate`,
`veila-validate`, `stasis-validate`, `raffi-validate`) accept `<path>` and
`--json`, cap each error/warning list at 200 entries plus a truncation marker,
and use exit `0` valid, `1` invalid, `2` usage/read error. See [validators.md](../validators.md).

## Related documentation

- [Feature configuration](../system-settings.md)
- [Theming destinations and palette mapping](../coverage/theming.md)
- [Default applications behavior](../coverage/applications.md)
- [Per-item parity decision](../adr/0005-cli-per-item-parity.md)
- [Product specification](../PROJECT.md)
