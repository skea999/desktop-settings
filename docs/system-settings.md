# Feature configuration

`desktop-settings` reads a user-owned YAML file to decide which features,
sections, and CLI operations are enabled. The file lives in the user's XDG
config directory, so normal user runs can read and write it without root.

## Location and schema

Default path:
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`.

`--settings-config PATH` overrides the path for tests and isolated automation.
Reference sample: `assets/desktop-settings-config.yaml`.

```yaml
# Feature configuration for desktop-settings.
features:
  ashell: true
  niri: true
  greetd: true
  regreet: true
  veila: true
  stasis: true
  raffi: true
  log_notify: true
  awww_session: true
  legacy_awww: false
  theming: true
  applications: true
```

Known feature keys are typed booleans:

| Feature | Default | Gates |
|---|---|---|
| `ashell` | `true` | Ashell editor section and Ashell CLI operations |
| `niri` | `true` | Niri editor section and Niri CLI operations; also required by legacy awww and Applications |
| `greetd` | `true` | greetd editor section and CLI operations |
| `regreet` | `true` | ReGreet editor section and CLI operations |
| `veila` | `true` | Veila editor section and CLI operations |
| `stasis` | `true` | Stasis editor section and CLI operations |
| `raffi` | `true` | Raffi editor section and CLI operations |
| `awww_session` | `true` | FeralOS awww session section and `dsctl awww-session` |
| `legacy_awww` | `false` | Legacy awww/Niri startup-entry section and `dsctl awww` |
| `theming` | `true` | Theming section and `dsctl theming` commands (also requires Ashell) |
| `applications` | `true` | Applications section and `dsctl apps` commands (also requires Niri) |

Missing keys use their defaults. All features default to enabled except
`legacy_awww`. An empty/comment-only document, a YAML `null`/`~` root, or
`features: null`/`~` is treated as empty and yields defaults; other non-mapping
roots or `features` values are rejected. Unknown feature keys, unknown top-level
namespaces, nested custom configuration, comments, and ordering are accepted and
preserved when the file is edited. A known feature value that is not a YAML
boolean, malformed YAML, or multiple YAML documents returns a clear error.

Users may edit the file manually; properties such as ordering and comments
survive Settings page saves and `dsctl settings set` updates. The previous
`DESKTOP_SETTINGS_LEGACY_AWWW` environment variable is removed; enable the
legacy flow with `features.legacy_awww: true` instead.

## Loading and safety

- Missing file yields safe defaults.
- The path must be a regular file, not a symlink, at most 1 MiB, and not group-
  or world-writable. It is owned by the user; no root ownership or `/etc`
  access is required. Explicit overrides apply the same regular-file,
  no-symlink, size, and mode checks.
- New files are created with mode `0644` and a traversable `0755` parent
  directory; existing file modes are preserved. Writes validate the proposed
  YAML, check for external changes, create a timestamped backup, and replace
  atomically.
- Invalid or unreadable configuration returns a clear error and fails closed.
  All gated features are disabled and the error is exposed in the Settings
  page. `dsctl detect` warns on stderr and continues with gated features
  disabled, while `dsctl settings show`/`set` fail with exit code `2` and the
  error.
- Raw binary detection still reports executables on `PATH` while availability
  becomes false/disabled for a feature set to false.
- The older `/etc/desktop-settings/config.yaml` install path is not read.
  Copy any desired feature values into the user config file.

## Settings GUI page

The always-visible `Settings` sidebar section lists every known feature with a
checkbox, label, and description, and shows the feature config path and any load
or apply error.

- **Reload** rereads the YAML file and refreshes feature-gated availability,
  sidebar entries, theming state, and detection.
- **Save** updates only changed known flags through a line-preserving YAML
  edit, opens the usual confirmation window, and runs the write off the UI
  thread with pending, error, and notice states.
- Saves write directly to the user-owned config file; no administrator
  authentication or privileged helper is involved.
- After save, feature-gated availability, the sidebar, theming state, and
  detection refresh without restarting. If the active section became disabled,
  the GUI switches to the Overview section. The Settings page remains available
  even when every feature is disabled.

## CLI parity

```bash
dsctl settings show [--json]
dsctl settings set <feature> <true|false>
dsctl --settings-config PATH settings show
```

- `show` prints `path:` followed by one `<feature>: true|false` line per known
  feature; `--json` emits `{ "path": "...", "features": { ... } }`.
- `set` validates the feature name and strict `true`/`false` value, preserves
  comments/unknown content, and writes directly through the same validated
  backup/atomic path as the GUI.
- `--settings-config PATH` is a global option for tests and automation. It is
  not read from an environment variable.
- Setting any component feature to false hides the GUI section, makes the
  component unavailable, and makes its CLI commands (`show`, `validate`, `set`,
  `item`, `apply`, `reset`, `theming`, `apps`, `awww`, `awww-session`) refuse
  with a clear disabled-feature message. `dsctl detect` reports the executable
  path and a `disabled` availability value.

## Packaging and privileged writes

The release tarball and Nix package no longer install a feature config under
`/etc/desktop-settings`. The `desktop-settings-privileged` helper and polkit
policy remain only for root-owned greeter writes:
`/etc/greetd/config.toml` and `/etc/greetd/regreet.toml`. Feature config writes
never invoke pkexec and need no helper.
