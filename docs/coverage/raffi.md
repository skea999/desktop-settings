# Raffi coverage

Upstream: current Raffi. Status: **partial**.

Implemented `general` scalars: theme, font_size, font_family, window_width,
window_height, padding, opacity, show_preview, close_on_action, launch,
raise_running, max_history, sort_mode.

Missing:

| Area | Notes |
|---|---|
| `general` extras | **done:** preview.*, theme_colors, main_view, fallbacks, terminal_classes (GUI + CLI) |
| `addons` | **done** enable-only checkboxes; per-addon fields deferred by ADR 0006. **done:** `web_searches` list. |
| `launchers` | **deferred backlog:** `launchers.yaml` entries, arguments, conditions. Not implemented. |
| `version` | top-level schema version |

Addon toggles are enable-only per ADR 0006. Launchers need a list editor with
add/update/delete/move and CLI parity.

Write behavior: YAML scalars that could be read as another type or syntax
(`true`, `null`, numbers, leading indicators, `#`, whitespace, `foo: bar`) are
quoted, including flow-list items; quotes, backslashes, newline, tab, and CR
round-trip through escapes, while other controls and U+2028/U+2029 are
rejected. CRLF files keep CRLF and mixed/bare-CR files are rejected on edit.
