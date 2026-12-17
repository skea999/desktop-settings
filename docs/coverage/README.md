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
| theming | ashell `[appearance]` palette | complete (LibreOffice safe merge deferred; existing registry preserved) | [theming.md](theming.md) |
| System feature config | `/etc/desktop-settings/config.yaml` | complete (Settings GUI + `dsctl settings` + privileged helper) | [system-settings.md](../system-settings.md) |

Dependency duplicate audit: [dependency-duplicates.md](dependency-duplicates.md).

Runtime validation is mandatory for ashell, Veila, and Stasis through their
standalone validator binaries (`ashell-validate`, `veila-validate`,
`stasis-validate`); Niri uses the external `niri validate -c`. greetd, ReGreet,
and Raffi keep local strict semantic validation in model parse/apply, CLI, GUI,
and helper paths until upstream provides validators. Extracted and
not-extracted validator decisions, versions, licenses, and dependencies are
documented in [docs/validators.md](../validators.md).
