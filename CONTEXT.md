# desktop-settings — Domain Vocabulary

Use these terms consistently in code, docs, commits, and conversation.

## Terms

**Theme crate**
`iced-gtk-theme`: external GPL-3.0-or-later crate (GitHub
`skea999/iced-headerbar`, pinned tag `v0.4.0`) that provides the pure GTK4
appearance reader/layout parser, the extended palette derived from the six
GTK4 colors, and generic COSMIC/GNOME-style widget styles (surfaces, cards,
navigation, buttons, inputs, pick lists, banners, status bar). The default
`theme` feature adds the iced dependency; without it the crate is a pure
reader. Consumer apps import it directly and do not define their own palette or
styles.
_Avoid_: local theme module, per-app palette.

**Header bar crate**
`iced-headerbar`: external GPL-3.0-or-later crate (GitHub
`skea999/iced-headerbar`, pinned tag `v0.4.0`) providing the COSMIC-style
reusable `HeaderBar` widget used by desktop-settings-gui. It depends on
`iced-gtk-theme` and re-exports its GTK4 appearance reader/layout type. It uses
plain text readers with no GTK/C bindings or unsafe code.
_Avoid_: titlebar widget.

**App appearance**
The GTK4-only inputs for the GUI's own chrome:
`${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` `[Settings]` and
`gtk-4.0/gtk.css` `@define-color` palette variables. The app uses a custom
palette when `gtk.css` is complete, else Light when GTK4 appearance is present
and not dark, and Dark when dark or missing. COSMIC and KDE are theming writer
destinations, not app appearance sources.
_Avoid_: global GUI theme, COSMIC app theme, KDE readback.

**log-notify**
Owner project (`skea999/log-notify`, ISC) that tails configured log files,
matches regex patterns, and emits desktop notifications. desktop-settings edits
only the userspace config `${XDG_CONFIG_HOME:-$HOME/.config}/log-notify/log-notify.toml`;
`/etc/log-notify/log-notify.toml` is a read-only copy source exposed by the
"Copy system config" button and `dsctl copy-system-config log-notify`.
_Avoid_: system log-notify edits.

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
greetd, Veila, Stasis, and Raffi use the standalone `ashell-validate`,
`greetd-validate`, `veila-validate`, `stasis-validate`, and `raffi-validate`
binaries. Niri uses
`niri validate -c`.
_Avoid_: checker, linter.

**Model crate**
`desktop-settings-model`: hand-written typed structs for the fields the app
manages, plus lossless readers and appliers. It contains no upstream ashell
code and no iced code.
_Avoid_: schema, vendor.

**Validator crate**
`ashell-validate`, `greetd-validate`, `veila-validate`, `stasis-validate`,
`raffi-validate`: standalone binaries. They are the only crates allowed to
contain ashell-, greetd-, Veila-, Stasis-, or Raffi-derived code.
`ashell-validate` is the upstream PR candidate.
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
manually when a pin changes. greetd, Veila, Stasis, and Raffi pins in `UPSTREAM.toml`
are not fetched or hash-checked by the script; verify them manually.
_Avoid_: drift report, schema diff, update.

**Include**
A Niri `include` directive that loads another KDL file. The app preserves
includes and edits only the root config.
_Avoid_: import, dependency.
