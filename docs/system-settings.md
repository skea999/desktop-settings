# System feature configuration

`desktop-settings` reads a root-owned system YAML file (mode `0644`, readable
by normal users and writable only by root) to decide which features, sections,
and CLI operations are enabled.

## Location and schema

Fixed path: `/etc/desktop-settings/config.yaml`.
Default packaging asset: `assets/desktop-settings-config.yaml`.

```yaml
# Root-owned system feature configuration for desktop-settings.
features:
  ashell: true
  niri: true
  greetd: true
  regreet: true
  veila: true
  stasis: true
  raffi: true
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

Administrators may edit the file manually; properties such as ordering and
comments survive Settings page saves and `dsctl settings set` updates. The
previous `DESKTOP_SETTINGS_LEGACY_AWWW` environment variable is removed; enable
the legacy flow with `features.legacy_awww: true` instead.

## Loading and safety

- Missing file yields safe defaults.
- Real system path (`/etc/desktop-settings/config.yaml`) must be a regular file
  owned by root (uid 0), not a symlink, at most 1 MiB, and not group- or
  world-writable. Packaged installs and files created through the privileged
  helper use `0644` `root:root`, so normal users can read them but only root
  can write them. Explicit override paths for tests/tools apply the same
  regular-file, no-symlink, size, and mode checks without requiring root
  ownership.
- Invalid or unreadable configuration returns a clear error. Detection callers
  fail closed: all gated features are disabled and the error is exposed in the
  Settings page; `dsctl detect` warns on stderr and continues with gated
  features disabled, while `dsctl settings show`/`set` fail with exit code `2`
  and the error.
- Raw binary detection still reports executables on `PATH` while availability
  becomes false/disabled for a feature set to false.

## Settings GUI page

The always-visible `Settings` sidebar section lists every known feature with a
checkbox, label, and description, and shows the system config path and any load
or apply error.

- **Reload** rereads the YAML file and refreshes feature-gated availability,
  sidebar entries, theming state, and detection.
- **Save** updates only changed known flags through a line-preserving YAML
  edit, opens the usual confirmation window, and runs the write off the UI
  thread with pending, error, and notice states.
- When the target directory is writable (test or override paths), the write is
  direct. For the real `/etc/desktop-settings` path, the write goes through the
  fixed root-owned `/usr/libexec/desktop-settings-privileged` helper and pkexec
  policy `org.desktop-settings.privileged-apply`, with external-change checks,
  validation, backup, and atomic replace.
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
  comments/unknown content, and uses the same direct-write or pkexec helper
  path as the GUI.
- `--settings-config PATH` is a global option for tests and administrators. It
  is not read from an environment variable.
- Setting any component feature to false hides the GUI section, makes the
  component unavailable, and makes its CLI commands (`show`, `validate`, `set`,
  `item`, `apply`, `reset`, `theming`, `apps`, `awww`, `awww-session`) refuse
  with a clear disabled-feature message. `dsctl detect` reports the executable
  path and a `disabled` availability value.

## Privileged helper and packaging

The helper accepts `--component settings` with the fixed target
`/etc/desktop-settings/config.yaml`; the allowed target root is
`/etc/desktop-settings`. The proposed file is validated with the same YAML
parser before backup and atomic replacement. A missing original is allowed for
creation with an empty original-byte external-change check. New files use mode
`0644` (readable by normal users, writable only by root); existing file modes
are preserved. Backups use the standard sibling backup rotation.

The polkit policy description and message cover system feature configuration
alongside root-owned greeter configuration. Packaging already installs
`assets/desktop-settings-config.yaml` in the release tarball
(`etc/desktop-settings/config.yaml`, mode `0644`), the Nix package, and the
FeralOS APKBUILD.
