# Handoff

**Active state:** `state/session-state.json`
**Release:** `v0.81.0` (final release commit)
**Changelog:** `CHANGELOG.md`

## Current position

Post-`v0.80.0` (unreleased): GUI-only color UX overhaul — inline visual palette pickers replace every numeric/hex color entry across Ashell, Niri, Raffi, and Veila (swatch trigger + 8x5 grid, clear only where safe; gradient endpoints pick From/To and preserve angle/relative-to/in, creating `NiriGradient::template()` when absent); Ashell theme colors including per-entry workspace color swatches (add/delete) moved to the top of the Ashell view; Niri view starts with a per-output resolution dropdown (localized preferred sentinel clears `mode`, presets `NIRI_MODE_PRESETS`, custom value appended) and Mode renders before Name in the outputs window. New types `ColorTarget`/`GradientEnd` and messages `ColorPickerToggle/Close/Picked`, `AshellWorkspaceColorAdd/Delete`; i18n keys `ashell-theme-colors`, `ashell-workspace-color-add`, `niri-resolution`, `niri-output-mode-preferred`, `color-*` in both catalogs. Repo tooling: `opencode.json` plugin pinned to `opencode-rules@latest`. GUI tests: 250 pass including 16 new palette/resolution behaviors; Niri rule tests must use property-style matches (`match app-id="x"`) and inline gradient syntax (`active-gradient from=.. to=..`) — children-block gradients and child-node matches are unmodeled and blocked by apply guards. CLI/man unchanged (same underlying fields). KDE/Qt headerbar icon alignment: the generated `desktop-settings-cosmic` icon theme now also publishes every glyph under plain names (`close/minimize/maximize/restore/unmaximize` + `-symbolic`) and Breeze `draw-*` decoration names, byte-identical to the canonical `window-*` icons, so Qt/KDE CSD lookups resolve the same COSMIC controls. CHANGELOG `[Unreleased]` written; `docs/PROJECT.md` GUI section updated.

`v0.80.0` adds toggleable COSMIC-style window controls (minimize/maximize/close) and a generated `desktop-settings-cosmic` icon theme across GTK/Qt/KDE/Flatpak/environment, aligns KDE foreground/header colors with the shared palette, and fixes app theming (Alacritty CSD variant, LibreOffice LibreOfficeTheme, LocalSend Flatpak prefs/GTK3 fallback chrome, Logseq global-config CSS, Thunderbird/Waterfox Gecko tokens, standard org.gnome.desktop.interface color-scheme GSetting). `v0.79.1` fixes the ashell Dock icon by setting the iced window application id to `desktop-settings` (matching desktop entry/icon and StartupWMClass) plus icon sizing. `v0.79.0` adds awww resize-mode selection (`crop` default, `fit`, `stretch`, `no`) to both awww sections with persisted `preferences.toml` `awww_resize`, CLI parity (`--resize`, `preferences --awww-resize`), and legacy Niri startup rewriting. `v0.78.0` adds userspace-only log-notify configuration editing with GUI/CLI/man parity, copy-system-config from `/etc`, and upstream `log-notify --validate` (v0.3.0) plus local lossless model validation. `v0.76.4` is the release tag for the Ursine-style sidebar menu (see CHANGELOG). `v0.76.3` completed the self-contained GTK theming palette; `v0.76.2` fixed DMS success/warning derivation; `v0.76.1` fixed dark theme imports; `v0.76.0` delivered the work summarized below. It adds Raffi and Veila
theming targets (26 now including Wayle and DankMaterialShell) with overwrite
notices and Ashell font propagation across font-capable targets; Raffi theming
also maps main/muted text colors, a derived accent-tinted selection background,
blended preview backdrop, and 80%-scaled preview fonts; Niri theming maps all
modeled root/override colors and gradient endpoints with proper translucent
shadows and insert-hint alpha; Firefox theming covers Waterfox, LibreWolf,
Floorp, and Zen native/XDG/Flatpak profiles. Post-release work adds the
mandatory standalone
`raffi-validate` validator (Raffi `0.27.0` embedded schema) and
`greetd-validate` validator (greetd `0.10.3` extracted `config`/`inish`
parser with strict VT/text adapter checks, GPL-3.0-only). Post-release review rounds 5 and 6 are
committed and pushed: full container gate (`make check`) passes with zero
clippy/typos/duplicates findings and passing release binary/package smoke.
A complete `dsctl` documentation package lives under `docs/cli/` (overview,
commands, all item kinds, workflows) alongside the installed `man/dsctl.1`
manual. Development rule (ADR 0007): GUI, CLI, man page, and `docs/cli/` must
always move together; every GUI option needs a CLI equivalent and every CLI
option/value/alias/gate/behavior needs a `man/dsctl.1` entry. The GUI draws its
COSMIC-style client-side iced header bar via the external `iced-headerbar` crate
(`github.com/skea999/iced-headerbar`, GPL-3.0-or-later, pinned tag `v0.3.0`,
widget feature for the shared `HeaderBar` + `iced_theme`) over a transparent
window with a rounded top-only window background (`theme.rs`), and reads GTK4
`gtk-4.0/settings.ini` + `gtk-4.0/gtk.css` as its only app
appearance source, refreshing on startup, theming apply/reload, and window
focus. The v0.70.0 review pass routes OS close requests through the
dirty/pending close guard (`exit_on_close_request=false`), adds a child-window
minimum size and taller confirmation window, caches the resolved `Theme`, and
bounds the `gsettings` color-scheme step via the subprocess helper. v0.71.0
adds localized control tooltips/keyboard shortcuts (Alt+F9/F10/F4), the
maximize restore glyph and double-click toggle, per-window maximize tracking,
and skips unchanged GTK4 focus refreshes via metadata fingerprints. v0.72.0
adds the visual shell: grouped scrollable sidebar with localized labels and
primary-tinted active state, fixed utility footer, elevated content/dialog
cards, muted subtitles, semibold heading hierarchy, status bar, rounded
action buttons, and rounded inputs/pick lists with a primary focus border;
v0.73.0 builds the extended iced palette from all six GTK4 colors with
primary-tinted surfaces, softened selected nav states, and tinted error/notice
banners; v0.74.0 extracts all shared theme code into `iced-gtk-theme` v0.1.0 (`iced-headerbar` v0.4.0 workspace); desktop-settings imports it directly and keeps no local theme module. v0.75.0 adds responsive layout from ADR 0008: `640×480` minimum, wide/compact/narrow breakpoints, `64 px` monochrome icon rail with localized tooltips, stacked narrow form rows, and centered `1040 px` content cap; v0.76.0 replaces navigation glyphs with embedded monochrome symbolic SVG icons tinted from the shared palette (muted idle, primary active) via iced svg/resvg; ADR 0008 updated. v0.77.0 fixes Flatpak app theming (KDE keys/mounts/env, LibreOffice config path, Thunderbird/Waterfox Flatpak discovery, LocalSend/Organic Maps/Rclone Manager keys, expanded Mozilla chrome CSS); v0.77.1 fixes KDE color scheme serialization to decimal RGB triplets and adds all standard KDE sections/effects/WM colors; fixes black KDE backgrounds. COSMIC/KDE remain theming writer destinations only. Theming always
generates defaults for microsystem targets (GTK2/3/4, Qt5/6, KDE/Konsole,
Flatpak, COSMIC, environment.d, Portal) even without apps; Niri requires the
niri executable on PATH; single-app targets stay presence-gated. Raffi theme target merges Ashell palette into raffi.yaml via lossless model;
Veila theme target merges palette/widget/background colors and widget fonts
into veila/config.toml via lossless TOML model; Ashell font_name/font_weight/
scale_factor fonts propagate to every target with font settings when
font_name is set (GTK2/3/4, Qt5/6, KDE/Konsole, COSMIC, Firefox/Thunderbird,
VSCodium/Code, Alacritty, Kitty, Ghostty, Foot, Wezterm, Galculator,
LibreOffice, Raffi, Veila), leaving target fonts untouched when absent; GUI
Niri/Raffi/Veila editors and CLI Niri/Raffi/Veila commands warn that manual
theme edits can be overwritten by theming apply. Niri colors are written
losslessly via the Niri model and GUI/CLI warn that manual Niri color edits can
be overwritten by theming apply. Review rounds 3-4 hardening fixed
concurrency, parser-budget, dependency-cache, discovery, YAML-edit, security
mode, validator/RUNE/Niri parity, CLI parity/docs, CI artifact isolation, and
code/test findings; user feature configuration now lives at
`${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml` and is read and
written directly by the user (no root ownership or pkexec settings path).

Round 5-6 hardening shipped:

- Fail-closed feature config on present-invalid files
  (`SystemConfig::disabled()`), null YAML forms accepted/edited, user-owned
  path with regular/no-symlink/mode checks and direct backup/atomic writes,
  greeter helper size/no-op checks and parent validation, atomic
  ownership/group/mode/xattr preservation, bounded reads and prefs caps,
  PATH/executable detection fixes, desktop-entry shadowing fixes, FIFO-safe
  wallpaper marker.
- CLI per-item parity hardened: all component commands require feature flag +
  binary/validator availability, fail-closed show/item/theming, theming
  minimize preservation, missing/empty baseline creation, Veila unnamed
  visuals, Ashell map replacement, bounded niri version probe, unknown TOML
  path rejection, item `--key` identity validation, explicit `--config`
  without HOME/XDG.
- Theming: validated XDG config/data roots (defaults `~/.config`,
  `~/.local/share`), per-root containment, symlink/UTF-8 rejection, JSONC
  comment/order/duplicate-preserving merge with depth limit, deterministic
  GTK/Flatpak/WezTerm probes, LibreOffice XCU merge.
- GUI: raw text input buffers that commit on debounce/flush, read_error vs
  validation error separation, per-component validation state, per-window
  confirmations/picker queues, apps load/write generation handling, validation
  dependency fingerprints computed/stabilized in worker with bounded reads,
  feature/availability rechecks at action time, debounced error retry, Niri
  probe deduplication.
- Model/validators: Stasis RUNE model-validator parity (optional `=`, float
  u64 semantics, namespaces, escapes, comments, action ordering, expansion
  node/byte budgets), Niri partial-apply preservation, multi-match unmanaged
  rules, duplicate keybind/config handling, normalized recent-window bind
  identity, animations exclusivity, TOML inline-array/AoT rename merges,
  Raffi/YAML comment preservation, validator report caps (200 + marker),
  Veila canonical confinement, ashell source-snippet redaction.
- CI/release: checkout `fetch-depth: 0`, exact workspace SBOM set, aggregate
  `SHA256SUMS` generation/verification and idempotent publish, upstream failure
  condition fix, pinned `niri=25.11-r2` and `musl`/`musl-dev`/`musl-utils`
  `1.2.6-r9`, verify all seven static-pie release binaries, docs-check in gate,
  `cargo-audit`/`cargo-deny` missing-tool failures, Makefile chmod errors
  enforced.

Declared integration coverage: Ashell, greetd, ReGreet, Veila, Stasis, and XDG
defaults complete. Niri managed subset with documented deferred items
(`docs/coverage/niri.md`: split scroll-factor forms, unknown rule predicates).
Raffi partial (YAML config parsing, indentation, addons, web searches;
launchers deferred backlog). awww is action-only.

## Key decisions

- `ashell-validate` is the only crate containing ashell-derived code; pin tag
  `0.12.1` (commit `b5302b1fa813e83036728fdfa782498041a8d545`). `UPSTREAM.toml`
  and `scripts/upstream-check.sh` verify pinned ashell/Niri hashes and report
  latest release tags; field diffing and Veila/Stasis pin checks are manual.
- Component availability requires matching binaries and its user feature flag
  in `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`;
  invalid/unreadable config fails closed with all gated features disabled and
  error surfaced.
- Typed models hold hand-written values; TOML uses `toml_edit` diffing, while
  RUNE/YAML use the shared line-preserving editor. Unknown keys, comments,
  ordering, and preserved-only blocks survive edits.
- GUI edits are drafts in memory; Apply validates, backs up, and atomically
  replaces. External changes open an overwrite confirmation.
- CLI parity is per item: every GUI list/map editor has `dsctl` item commands.
- Theming writes confined to validated user-owned roots: `HOME` plus absolute
  `XDG_CONFIG_HOME`/`XDG_DATA_HOME` overrides; no symlink traversal.
- Advisory scans stay report-only; Reviewed 2026-12-16, review by 2027-06-15
  (lru panic=abort mitigation, ttf-parser unmaintained no patch, paste
  target-only). The date gate is blocking.
- Review loop policy: after each round run the full container gate, commit,
  and push to `origin/main`.

## Next work

- Continue periodic agent review rounds as requested; after each round full
  gate, commit, push to `origin/main` until agents report no sensible findings.
- Complete remaining Niri partial items in `docs/coverage/niri.md`.
- Raffi launchers remain deferred backlog.
- Continue FeralOS APKBUILD updates in `references/feralos-aports`:
  `src/stasis` and `src/desktop-settings` (local commits only; ashell-config
  tag `0.12.1` fix done, no push).
- Upstream proposal `docs/upstream-proposal.md` is a draft; issue not opened.
- Detached GPG/cosign signing of tags/checksums remains deferred; release
  artifacts have GitHub build provenance attestations.

## Read next

1. `docs/adr/0005-cli-per-item-parity.md`
2. `docs/TASKS.md` Phase 10
3. `docs/PROJECT.md`
4. `state/session-state.json`
