# Raffi coverage

Upstream: current Raffi. Status: **partial**.

Implemented `general` scalars: theme, font_size, font_family, window_width,
window_height, padding, opacity, show_preview, close_on_action, launch,
raise_running, max_history, sort_mode.

Missing:

| Area | Notes |
|---|---|
| `general` extras | **done:** preview.*, theme_colors (GUI + CLI). **Missing:** main_view, fallbacks, terminal_classes |
| `addons` | **done** enable-only checkboxes; per-addon fields deferred by ADR 0006 |
| `launchers` | `launchers.yaml` entries, arguments, conditions |
| `version` | top-level schema version |

Addon toggles are enable-only per ADR 0006. Launchers need a list editor with
add/update/delete/move and CLI parity.
