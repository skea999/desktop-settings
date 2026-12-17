# Configuration coverage

Reconnaissance of every integration against its upstream schema.
Status values:

- **complete** — every upstream setting this app manages is editable.
- **partial** — some groups are preserved but not editable.
- **action-only** — the upstream app has no config file.

The goal is to move every `partial` row to `complete`, one release at a time.

| Integration | Upstream | Status | File |
|---|---|---|---|
| ashell | `0.12.1-171-g650887e` (post-tag `0.12.1` snapshot) | complete | [ashell.md](ashell.md) |
| niri | 25.11 | partial | [niri.md](niri.md) |
| greetd | current | complete | [greetd.md](greetd.md) |
| ReGreet | current | complete | [regreet.md](regreet.md) |
| Veila | current | complete | [veila.md](veila.md) |
| Stasis | 1.4 | complete | [stasis.md](stasis.md) |
| Raffi | current | partial | [raffi.md](raffi.md) |
| awww | current | action-only | [awww.md](awww.md) |
| XDG defaults | mimeapps spec | complete | [applications.md](applications.md) |
| theming | ashell `[appearance]` palette | partial (core+GUI/CLI complete; COSMIC deferred, Wezterm report-only by design) | [theming.md](theming.md) |

Dependency duplicate audit: [dependency-duplicates.md](dependency-duplicates.md).

Runtime validation for greetd, ReGreet, and Veila remains deferred until
upstream provides validators. greetd and ReGreet have local strict semantic
validation in model parse/apply, CLI, GUI, and helper paths; Veila keeps
structural and closed-enum validation.
