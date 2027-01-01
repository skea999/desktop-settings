# Configuration coverage

Reconnaissance of every integration against its upstream schema.
Status values:

- **complete** — every upstream setting this app manages is editable.
- **partial** — some groups are preserved but not editable.
- **action-only** — the upstream app has no config file.

The goal is to move every `partial` row to `complete`, one release at a time.

| Integration | Upstream | Status | File |
|---|---|---|---|
| ashell | `0.12.1` | complete | [ashell.md](ashell.md) |
| niri | 25.11 | partial | [niri.md](niri.md) |
| greetd | current | complete | [greetd.md](greetd.md) |
| ReGreet | current | complete | [regreet.md](regreet.md) |
| Veila | `0.6.0` | complete | [veila.md](veila.md) |
| Stasis | `1.6.3` (FeralOS pin; 1.7.0 forward keys) | complete | [stasis.md](stasis.md) |
| Raffi | current | partial | [raffi.md](raffi.md) |
| awww | current | action-only (FeralOS awww session default; legacy Niri entry opt-in) | [awww.md](awww.md) |
| XDG defaults | mimeapps spec | complete | [applications.md](applications.md) |
| log-notify | `0.3.0` (own project; `--validate`) | complete (userspace config only; copy from `/etc` button/CLI) | [log-notify.md](log-notify.md) |
| theming | ashell `[appearance]` palette | complete (26 targets including Niri/Raffi/Veila/Wayle/DankMaterialShell, Firefox-family/Waterfox profiles, XDG-root containment, JSONC-preserving merges, COSMIC direct RON, LibreOffice XCU, GTK4-only app appearance/header bar via `iced-headerbar`) | [theming.md](theming.md) |
| Feature config | `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` | complete (user-owned `0644`; Settings GUI + `dsctl settings` direct writes; invalid config fails closed) | [system-settings.md](../system-settings.md) |

Dependency duplicate audit: [dependency-duplicates.md](dependency-duplicates.md).

Runtime validation is mandatory for ashell, greetd, Veila, Stasis, and Raffi
through their standalone validator binaries (`ashell-validate`,
`greetd-validate`, `veila-validate`, `stasis-validate`, `raffi-validate`); Niri
uses the external `niri validate -c`. ReGreet keeps local strict semantic
validation in model parse/apply, CLI, GUI, and helper paths until upstream
provides a validator. Standalone validator
reports cap each `errors`/`warnings` list at 200 issues plus the
`additional issues omitted; report truncated` marker, and capped subprocess
output reports truncation. Every component CLI command (`show`, `validate`,
`set`, `item`, `apply`, `reset`) requires its feature flag plus component and
validator availability; invalid or unreadable feature config fails closed with
all gated features disabled. Extracted and not-extracted validator decisions,
versions, licenses, and dependencies are documented in
[docs/validators.md](../validators.md).
