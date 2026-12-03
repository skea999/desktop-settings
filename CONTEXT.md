# desktop-settings — Domain Vocabulary

Use these terms consistently in code, docs, commits, and conversation.

## Terms

**Component**
One configurable program: `ashell` or `niri`. A component has a binary, a
config path, a parser, a validator, and a UI section.
_Avoid_: module, plugin, target.

**Section**
The navigation entry and editor for one component. A section is hidden when the
component binary is absent.
_Avoid_: tab, page, screen.

**Managed field**
A Niri config value that the app exposes. The managed set is the Ursine subset,
not the full Niri schema.
_Avoid_: editable field, supported field.

**Upstream pin**
The exact upstream repository, tag, commit, source path, and sha256 recorded in
`UPSTREAM.toml`.
_Avoid_: version, dependency.

**Pristine vendor**
The byte-identical upstream parser source stored under `vendor/`. It is never
compiled directly.
_Avoid_: copy, fork.

**Parser-only patch**
The patch in `patches/ashell/` that turns the pristine ashell file into the
compiled parser module by removing watcher and UI coupling.
_Avoid_: strip, hack.

**Validator**
The code or command that decides whether a proposed config is acceptable.
Ashell uses the in-process typed parser. Niri uses `niri validate -c`.
_Avoid_: checker, linter.

**Apply**
The explicit action that validates, backs up, and atomically writes one
component's config.
_Avoid_: save, commit, sync.

**Backup**
A timestamped sibling copy created immediately before Apply. Five are kept per
file.
_Avoid_: snapshot, copy.

**Child window**
A separate iced window owned by the main window, used for confirmations and
long lists.
_Avoid_: dialog, modal, popup.

**Drift report**
The output of `scripts/upstream-check.sh` describing added, removed, or changed
fields between the pinned parser and the latest upstream source.
_Avoid_: diff, update.

**Include**
A Niri `include` directive that loads another KDL file. The app preserves
includes and edits only the root config.
_Avoid_: import, dependency.
