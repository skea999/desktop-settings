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

Validation: reads and writes parse the full document with `yaml-rust2`.
Runtime validation runs the standalone `raffi-validate` binary (Raffi `0.27.0`
embedded JSON schema) on a private temporary copy; `dsctl`/GUI also retain the
local strict model checks. Unknown keys are warnings; malformed YAML, multiple
documents, non-mapping roots, schema type/enum/range/required errors, and
invalid clipboard regex/timeout settings are errors. Versionless v0 flat configs
migrate in memory like upstream `--check-config`. The GUI Raffi section and CLI
Raffi commands fail closed when `raffi-validate` is missing. Every apply reparses the generated YAML and checks
that the managed values round-trip before returning it. Top-level `version`,
`general`, `addons`, and unmanaged keys such as `launchers` are accepted and
preserved.

Raw CLI writes (`dsctl set raffi`) go through the typed Raffi model with a
whitelist of managed paths; unknown paths fail, controls (including U+2028 and
U+2029) are rejected, and block lists are reconciled instead of leaving stale
lines.

Indentation: values are read by the real YAML parser, and in-place edits infer
the document indentation step. Two-space and four-space YAML files preserve
their layout for general scalars, nested tables, lists, web searches, and
addon toggles without duplicate keys.

Write behavior: YAML scalars that could be read as another type or syntax
(`true`, `null`, numbers, leading indicators, `#`, whitespace, `foo: bar`) are
quoted, including flow-list items; quotes, backslashes, newline, tab, and CR
round-trip through escapes, while other controls and U+2028/U+2029 are
rejected. Section headers are matched by parsed key and colon, preserving
trailing comments such as `general: # General settings`. Empty inline
mappings (`addons: {}`, `theme_colors: {}`) and null headers are normalized
to block mappings with comments intact when children are inserted; non-empty
flow mappings are rejected clearly at parse and edit instead of producing
invalid YAML. Comments and unknown keys outside rewritten blocks are
preserved. CRLF files keep CRLF and mixed/bare-CR files are rejected on edit.
Theming: the `raffi` target merges the Ashell palette into
`general.theme`, `general.theme_colors` (including `text_main`/`text_muted` font
colors, derived accent-tinted `selection_bg`, and hover/border colors), and
`general.preview.colors` (including preview text colors and a base-blended
preview backdrop) through the lossless Raffi model applier when Raffi is present
(`raffi` on `PATH` or `~/.config/raffi` exists); when Ashell `font_name` is set
it also writes `general.font_family`/`general.font_size` and
`general.preview.font_family`/`font_size` (80% of the UI point size)/
`mono_font_family`; comments, addons, unknown keys, lists, and unrelated general
settings are preserved. The GUI
Raffi editor and CLI Raffi commands display an informational notice that manual
Raffi theme edits can be overwritten when `theming apply` / Theming Apply runs;
the theming target detail also carries the overwrite hint.

Launchers remain deferred.
