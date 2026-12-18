# desktop-settings — Domain Vocabulary

Use these terms consistently in code, docs, commits, and conversation.

## Terms

**Component**
One configurable program: `ashell`, `niri`, `greetd`, `ReGreet`, `Veila`,
`Stasis`, `Raffi`, or `awww`. A component has a binary, a config path, a
parser, a validator, and a UI section.
_Avoid_: module, plugin, target.

**Section**
The navigation entry and editor for one component. A section is hidden when
its required binaries (including a mandatory validator where applicable) are
absent or its system feature flag is disabled.
_Avoid_: tab, page, screen.

**Managed field**
A Niri config value that the app exposes. The managed set is documented in
`docs/coverage/niri.md` (Ursine baseline plus additional managed groups), not
the full Niri schema; deferred and unmanaged items are listed there.
_Avoid_: editable field, supported field.

**Upstream pin**
The exact upstream repository, tag, commit, source path, and sha256 recorded in
`UPSTREAM.toml`.
_Avoid_: version, dependency.

**Validator**
The binary that decides whether a proposed config is acceptable. Ashell,
Veila, and Stasis use the standalone `ashell-validate`, `veila-validate`, and
`stasis-validate` binaries. Niri uses `niri validate -c`.
_Avoid_: checker, linter.

**Model crate**
`desktop-settings-model`: hand-written typed structs for the fields the app
manages, plus lossless readers and appliers. It contains no upstream ashell
code and no iced code.
_Avoid_: schema, vendor.

**Validator crate**
`ashell-validate`, `veila-validate`, `stasis-validate`: standalone binaries.
They are the only crates allowed to contain ashell-, Veila-, or Stasis-derived
code. `ashell-validate` is the upstream PR candidate.
_Avoid_: library, helper.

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

**Upstream pin verification**
The output of `scripts/upstream-check.sh`: blocking sha256 checks of the
recorded ashell source and Niri manifest pins, confirmation that the derived
ashell parser exists, and advisory reports of the latest ashell and Niri
release tags. It does not diff schema fields; managed fields are reviewed
manually when a pin changes. Veila and Stasis pins in `UPSTREAM.toml` are not
fetched or hash-checked by the script; verify them manually.
_Avoid_: drift report, schema diff, update.

**Include**
A Niri `include` directive that loads another KDL file. The app preserves
includes and edits only the root config.
_Avoid_: import, dependency.
