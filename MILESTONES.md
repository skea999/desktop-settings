## 2027-01-02 — v0.81.0 — Visual palette pickers, Niri resolution dropdown, KDE headerbar icon parity

- GUI-only color UX: inline visual palette pickers replace every numeric/hex color entry
  across Ashell, Niri, Raffi, and Veila; Ashell theme colors moved to the top of its view
  with per-entry workspace color swatches (add/delete); Niri view starts with a per-output
  resolution dropdown (preferred sentinel clears mode, presets, custom value) and Mode
  renders before Name in the outputs window.
- `desktop-settings-cosmic` icon theme publishes each window-control glyph under plain
  names and Breeze `draw-*` decoration names byte-identical to the canonical `window-*`
  icons, so KDE/Qt headerbars render the same COSMIC controls as GTK.
- Repo tooling: opencode plugin pinned to `opencode-rules@latest`.

## 2027-01-02 — v0.80.0 — COSMIC window controls and KDE foreground parity

- Added toggleable minimize/maximize/close COSMIC-style window controls across
  GTK/Qt/KDE/Flatpak/environment via generated `desktop-settings-cosmic` icon
  theme and shared decoration layouts; GUI/CLI/man parity.
- KDE color scheme foreground/header tokens aligned with shared palette.
- Fixed app theming for Alacritty Wayland CSD variant, LibreOffice enabled
  ColorScheme, LocalSend Flatpak prefs/titlebar in runtimes without adw-gtk3,
  Logseq global-config palette/font CSS, Thunderbird/Waterfox/!important
  Gecko chrome tokens, and the standard `org.gnome.desktop.interface`
  color-scheme GSetting.
- Full container gate green.

## 2027-01-02 — v0.79.1 — desktop-settings Dock icon identity

- Set Wayland `application_id`/X11 WM_CLASS to `desktop-settings` on main and
  child windows, added `StartupWMClass`, and declared SVG intrinsic size so the
  ashell Dock resolves the desktop-settings icon like Ursine.
- Full container gate green.

## 2027-01-01 — v0.79.0 — awww resize modes

- Added resize-mode dropdown (`crop` default, `fit`, `stretch`, `no`) to both
  awww sections with persisted `preferences.toml` preference; CLI parity via
  `--resize` and `preferences --awww-resize`; legacy Niri startup entries and
  runtime invocations carry `--resize`.
- Full container gate green.

## 2027-01-01 — v0.78.0 — log-notify integration

- Added userspace-only log-notify configuration editing with GUI/CLI/man
  parity, copy-system-config workflow, and upstream `log-notify --validate`
  (v0.3.0) plus lossless model validation synced to the current schema.
- Full container gate green.

## 2026-12-31 — v0.77.1 — KDE RGB triplet color schemes

- KDE `.colors` values switched to decimal `r,g,b` triplets (KConfig/QColor
  format) and all standard KDE color sections/effects plus `[WM]` colors were
  added; fixes KDE Flatpak/native apps rendering black backgrounds.

## 2026-12-31 — v0.77.0 — Flatpak app theming paths and keys

- KDE color schemes write modern KDE5/6 keys and `[WM]` colors; Flatpak mounts
  host `kdeglobals` and `color-schemes` and sets `QT_QPA_PLATFORMTHEME=kde`.
- Corrected LibreOffice Flatpak path (`config/libreoffice/4/user`), added
  Thunderbird lowercase app ID and Mozilla profile-scan fallback, Waterfox
  `config/waterfox`.
- Added LocalSend/Organic Maps/Rclone Manager Flatpak config keys
  (`shared_preferences.json`, Organic Maps `NightMode`,
  Rclone Manager `runtime.theme`), and expanded Mozilla chrome CSS variables.

## 2026-12-31 — v0.76.4 — Ursine-style sidebar menu

- Sidebar uses one flat scrollable navigation list, footer with localized
  version line and compact action buttons, and matching icon rail below
  900 px; removed group headings and refreshed subtitle copy.
- Full container gate green.

## 2026-12-30 — v0.76.3 — complete generated GTK palette

- GTK3/GTK4 theming now generates a complete self-contained `gtk.css` from
  the normalized shell snapshot: all libadwaita named colors (accent,
  destructive/success/warning/error sets, surfaces, borders, backdrops,
  shades, scrollbar outline, overview/thumbnail) plus GTK3 legacy aliases
  (`theme_*`, `insensitive_*`, `content_view_bg`, `panel_*`, `link_*`, `wm_*`).
- Tests assert every required token appears exactly once and never an
  `@import`; docs updated. Full container gate green.

## 2026-12-30 — v0.76.2 — derived DMS palette tokens

- `iced-gtk-theme` 0.1.2 derives missing `success`/`warning` tokens for DMS
  palettes (`success = primary`, `warning = mix(error, primary, 0.5)`),
  restoring the theme primary/selection palette instead of default iced Dark.
- Updated crate pins and Flake hashes for `v0.4.3`.

## 2026-12-30 — v0.76.1 — dark theme import fix

- Updated `iced-headerbar` to 0.4.2 and `iced-gtk-theme` to 0.1.1 (`v0.4.2`):
  bounded local same-directory CSS `@import` resolution and background-luminance
  dark-mode inference when `color-scheme` is absent.
- Partial dark GTK4 CSS now selects the Dark fallback over a light preference;
  complete imported palettes select the custom GTK4-tinted theme.
- Added GUI regression coverage for an imported shell wrapper palette and
  updated the partial-CSS fallback test.

## 2026-12-29 — v0.76.0 — themed SVG navigation icons

- Added 18 embedded monochrome SVG navigation icons under `assets/icons/nav/`
  and enabled iced's `svg` feature.
- Full sidebar uses 16 px tinted icons; compact rail uses 18 px icons with
  localized tooltips; active icons use the primary accent.
- Updated ADR 0008 and release metadata.

## 2026-12-29 — v0.75.0 — responsive layout with minimum threshold

- Main-window responsive modes: wide `>= 900`, compact `760–899`, narrow
  `< 760`; minimum `640×480`; width tracked from window events.
- Compact sidebar collapses to a `64 px` monochrome icon rail with localized
  tooltips and active-primary icons; narrow forms stack vertically and Apps
  loses fixed MIME width.
- Added ADR 0008 documenting responsive rules, thresholds, and icon TODO.

## 2026-12-29 — v0.74.0 — shared iced-gtk-theme crate

- Extracted theme ownership into `iced-gtk-theme` (`v0.1.0`) inside the
  `iced-headerbar` (`v0.4.0`) workspace: GTK4 reader, tinted extended palette,
  tokens, and generic widget styles.
- Removed the local `desktop-settings-gui/theme.rs`; the GUI imports the shared
  crate directly, while `iced-headerbar` depends on it and keeps backwards-
  compatible re-exports.

## 2026-12-29 — v0.73.0 — GTK4-tinted theme palette

- Build a custom iced extended palette from the six extracted GTK4 colors:
  primary-tinted surface hierarchy, softened primary states, tinted
  secondary controls, and preserved success/warning/error roles.
- Tinted error/notice banners in theming, settings, and editor views.
- Softer selected-sidebar hover/pressed accent mixes.

## 2026-12-29 — v0.72.0 — visual polish for the settings shell

- Grouped scrollable sidebar rail with localized `Components`/`System` labels,
  primary-tinted active navigation, and a fixed utility footer.
- Elevated content and child-window cards, muted subtitles, semibold heading
  hierarchy, and a distinct bottom status bar.
- Rounded secondary/primary/danger buttons with disabled alpha states;
  rounded text inputs and pick lists with a primary focus border.
- `theme.rs` gains surface, card, status, divider, nav, input, and pick-list
  style helpers covered by palette tests.

## 2026-12-29 — v0.71.0 — header interaction polish and focus refresh fingerprint

- Window controls gained localized tooltips with keyboard shortcuts (Alt+F9
  minimize, Alt+F10 maximize/restore, Alt+F4 close), the maximize control
  switches to a restore glyph while maximized, and double-clicking the header
  toggles maximize/restore. Maximize state is tracked per window and synced on
  focus/resize events.
- Focus refresh compares a metadata fingerprint of GTK4 `settings.ini` and
  `gtk.css` first; unchanged files skip the worker and appearance-generation
  bump.
- `iced-headerbar` `v0.3.0`: optional per-control tooltips, maximize/restore
  state, double-click maximize callback, and GTK-compatible HSL `shade()`
  with alpha preservation.

## 2026-12-28 — v0.70.0 — COSMIC header bar review and iced-headerbar 0.2.0

- The GUI now uses the COSMIC-style header bar widget from `iced-headerbar`
  `v0.2.0` instead of a local copy: transparent 47 px surface with top-only
  12 px radius, rounded top-only window background (`theme.rs`), centered bold
  14 px non-wrapping title, centered 32 px pill controls, full-bar drag area,
  and transparent-window rendering.
- Review fixes: OS/compositor close requests reach the dirty/pending close
  guard (`exit_on_close_request=false`), child windows have a header-safe
  minimum size, confirmation windows are taller, the resolved theme is
  cached, and the `gsettings` color-scheme step is bounded (timeout/output
  cap). `iced-headerbar` v0.2.0 keeps explicit empty
  `gtk-decoration-layout` values and multiplies alpha in
  `alpha(color, ratio)`.

## 2026-12-25 — v0.69.1 — the GTK4 dark switch = the color-scheme GSetting

- The theming no longer writes the deprecated gtk-application-prefer-dark-theme key into the gtk-4.0 settings.ini (libadwaita rejected it at every app start); the dark switch = the org.freedesktop.appearance color-scheme GSetting applied by the theming run (loud note in the report). The gtk-3.0 settings.ini keeps the key (valid in GTK3).

## 2026-12-24 — v0.69.0 — User feature configuration

- Moved feature configuration from `/etc/desktop-settings/config.yaml` to
  user-owned `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`.
  Loads/writes run as the normal user with direct validated backup/atomic
  apply, no root ownership or pkexec path; removed the settings privileged
  helper component and `/etc` install from tarball/Nix. GUI, CLI, man page,
  docs, and packaging updated.
- Refined Raffi global theme output: explicit main/muted text colors in UI and
  preview, accent-tinted readable selection background, blended preview
  backdrop, and preview font size at 80% of the UI point size.
- Expanded Niri global theme mapping: border/focus-ring/tab-indicator/insert-hint
  colors and gradient endpoints, translucent shadows/insert hint, derived
  overview backdrop, existing output/workspace and rule color overrides.
- Fixed generated GTK `gtk.css` by removing the top-level `color-scheme`
  declaration that GTK rejected as an invalid pseudo class.
- Added Firefox-family profile theming for Waterfox (native/XDG/Flatpak),
  LibreWolf, Floorp, and Zen; added Wayle and DankMaterialShell theming
  targets and documented FeralOS internal_rules app coverage.

## 2026-12-23 — Unreleased — Raffi and greetd validators

- Added standalone `raffi-validate` (Raffi `0.27.0` embedded JSON schema,
  local schema interpreter, v0 flat migration, clipboard pattern checks) and
  made it mandatory for the Raffi component in detection, CLI/GUI validation,
  packaging, and Nix; unknown keys remain warnings.
- Added standalone `greetd-validate` (greetd `0.10.3` extracted
  `config`/`inish` parser with strict VT/text adapter checks, GPL-3.0-only) and
  made it mandatory for greetd across detection, CLI/GUI validation, packaging,
  and Nix; unknown keys remain warnings.

## 2026-12-24 — v0.69.0 — the feature config moves to the user config dir

- The feature configuration lives at
  `$HOME/.config/desktop-settings/config.yaml` (user-owned reads/writes; the
  `/etc` install and the pkexec settings path retired — the privileged helper
  keeps only the root-owned greetd/regreet writes).
- Theming covers FeralOS apps and Firefox-family profiles (Waterfox,
  LibreWolf, Floorp, Zen), with the gtk.css color-scheme declaration removed
  and Niri colors/gradients/shadows fully mapped.
- Standalone `raffi-validate` and `greetd-validate` ship in the release
  layout alongside the GUI/CLI validators.

## 2026-12-23 — v0.68.0 — Raffi and Veila theming, Ashell font propagation

- Added Raffi and Veila theming destinations with overwrite notices in the GUI
  editors and CLI commands; total targets now 24.
- Propagated Ashell `font_name`, `font_weight`, and `scale_factor` fonts to
  every font-capable target (GTK2/3/4, Qt5/6, KDE/Konsole, COSMIC,
  Firefox/Thunderbird, VSCodium/Code, terminals, Galculator, LibreOffice,
  Raffi, Veila); absent `font_name` preserves existing target fonts.

## 2026-12-23 — v0.67.2 — Nix sandbox test portability

- Removed host-PATH `niri` assumption from GUI theming confirmation test so
  `nix flake check` passes in the isolated Nix sandbox.

## 2026-12-23 — v0.67.1 — dsctl man page, Niri theming, Flatpak discovery fix

- Added installed `man/dsctl.1` and ADR 0007 GUI/CLI/man triple parity with
  clap-tree man coverage tests, mandoc linting, release/Nix installation.
- Added always-available system/toolkit theming defaults, conditional Niri
  color target with overwrite notice, and Flatpak symlink desktop-entry
  discovery fix (issue #2).

## 2026-12-17 — v0.67.0 — YAML feature settings, LibreOffice, full licenses

- Root-owned `/etc/desktop-settings/config.yaml` feature flags replace the
  `DESKTOP_SETTINGS_LEGACY_AWWW` env variable; always-visible Settings page +
  CLI show/set + privileged helper target; default YAML asset packaged across
  tarball/Nix/FeralOS APKBUILD.
- LibreOffice theming destination added (21 targets) via marker-owned
  registrymodifications.xcu ColorScheme XML for native and Flatpak profiles.
- Full third-party license bundle with dedup/SPDX fallbacks integrated into
  release tarball, asset, smoke test, docs, and Nix package.

## 2026-12-17 — Unreleased — round-4 review/security hardening

- Hardened Stasis validator (depth limits, linear duplicate detection, no
  `$env` echo, non-blocking main open) and Veila validator (include caps,
  canonical confinement/dedupe, symlink/traversal rejection, no-follow
  non-blocking opens, no included value echo) with deep/FIFO/escape tests.
- Rejected canonical `/` and non-normal HOME components; hardened wallpaper
  marker (`0700` dirs, `0600` no-follow file, `fstat`, surfaced errors) and
  CLI/GUI callers; reset awww-session picker state and error key.
- Added fail-closed CLI `show`/`theming` component+validator gates, theming
  snapshot boundary validation/normalization with Lua/INI/RON escaping,
  Wezterm env/comment coverage, Nix source secret filters and generated
  third-party notices install; documented full license-text gap.
- Hardened container checks passed: fmt, check --all-targets --locked,
  workspace tests, clippy -D warnings, typos, PII self-test+scan, duplicate
  self-test+gate, docs-check, editorconfig, shellcheck/shfmt, taplo.

## 2026-12-17 — v0.66.0 — FeralOS desktop alignment

- Ashell pinned to tag 0.12.1 (validator/model/GUI synced; post-tag-only fields
  removed); FeralOS ashell-config fixed and regression-fixtured.
- FeralOS awww session section added (awww img + seed marker, no Niri startup
  edits) as default; legacy Niri-startup awww retained behind default-off
  `DESKTOP_SETTINGS_LEGACY_AWWW=1` opt-in.
- Niri draft validation resolves relative includes against the real config
  directory with relative/nested/absolute/FeralOS tests.
- Theming destinations completed: direct COSMIC RON themes, Thunderbird,
  Wezterm safe writer, GTK prefer-dark, Flatpak Electron, Konsole, OBS; and
  Ashell source retained. LibreOffice XML merge still untouched.
- Mandatory standalone `veila-validate` and `stasis-validate` crates/binaries
  extracted and wired into detection/CLI/GUI validation/release/Nix; Stasis
  aligns FeralOS 1.6.3; validators backlog documented in docs/validators.md.
- FeralOS aports stasis config moved to skel with session seeding; desktop-
  settings APKBUILD refreshed after release.

## 2026-12-17 — Unreleased — Mandatory Veila and Stasis validators

- Added standalone `veila-validate` (Veila `0.6.0` schema, theme/include
  layers, colors, enums, idle bounds, `--base-dir` draft support) and
  `stasis-validate` (FeralOS Stasis `1.6.3` schema plus reference `1.7.0`
  lid/game keys, strict RUNE parser without `rune-cfg` dependency;
  GPL-3.0-only crate/binary) modeled on `ashell-validate`.
- Wired mandatory validators through detection, component visibility, core
  bounded subprocess validation, CLI `validate|set|item|apply`, and GUI
  Validate/Apply/hidden sections; added fake and real-validator tests,
  FeralOS/upstream fixtures, packaging/Nix/APKBUILD installs, notices/pins,
  coverage docs, and `docs/validators.md`.

## 2026-12-17 — v0.65.0 — Ashell-sourced uniform theming

- Ported Ursine theming backend into core using Ashell `[appearance]` as the
  color/font source: palette extraction, defaults, validation, dark/light,
  target detection, atomic marker-protected writers for GTK3/4/2, Qt5/6,
  KDE, Flatpak, environment.d, Firefox, VSCodium/Code, terminals, Cava,
  Electron, and galculator; Wezterm report-only; COSMIC unavailable/skipped
  due disallowed git-only crates.
- Added `dsctl theming status|show|apply` CLI parity and GUI Theming section
  with swatches, target status, show-minimize toggle, confirmation-gated
  apply/report and i18n. Desktop-settings GUI now builds a global custom iced
  theme from Ashell colors across all windows and updates on reload/apply.
- Tests for palette mapping/defaults/invalid values, writers, CLI, GUI,
  global theme, i18n; docs/coverage/theming.md and attribution updated.

## 2026-12-17 — v0.64.2

- Alejandra-formatted flake.nix inline tooling list; Nix lint clean.

## 2026-12-17 — v0.64.1

- Subprocess helper retries transient ETXTBSY after just-written executable
  scripts, fixing Nix-sandbox wallpaper test failure without weakening
  bounded timeout/process-group behavior.

## 2026-12-16 — v0.64.0 — round-3 review fixes

- Fixed async Awww form synchronization/pending state across edit-during-
  validate/apply/remove/confirm; TomlRenderCache baseline binding and
  validation-before-unchanged-fast-path; helper no-overwrite atomic recheck,
  upload mode/nlink/parent checks; validator identity cache keys and
  per-component map; stale Validate form errors; quit/close pending-worker
  guard; Raffi rollback newer-edit preservation; custom-module delete identity;
  deterministic random validation temp names.
- Closed remaining performance tails: blocking validation waiter/descendant
  bounds, async Apps discovery/MIME split and index reuse, async Niri version
  probe with timeout, in-place Veila JSON edits with static path tokens,
  trailing debounce timer, bounded awww/pkexec subprocesses, worker spawn
  fallback.
- Compliance/CI/docs: binary/NUL-safe pre-commit and PII scanning with
  per-token allowlist/redacted output, `.gitignore`/`.dockerignore` coverage,
  agent tooling excluded from Nix/release sources, pinned opencode rules,
  refreshed advisory review with blocking expiry check, deterministic tarballs
  and SBOMs, compact third-party notices, build provenance attestation,
  state/handoff/changelog policy cleanup. Containerfile copies system musl
  1.2.6-r7 static libc/crt objects into toolchain self-contained for release
  static-pie binaries; verify.sh asserts musl 1.2.6 and rejects 1.2.3.

# Milestones

## 2026-12-17 — Unreleased — awww dual behavior and theming completion

- Legacy awww/Niri startup-entry detection, GUI section, and `dsctl awww` are
  now default-off behind `DESKTOP_SETTINGS_LEGACY_AWWW=1`, with clear refusal
  while all legacy code and tests remain intact. Added the default FeralOS
  awww-session component (`awww` on PATH, no Niri/legacy requirement): GUI
  image picker/path, confirmation, pending/error/notice, worker `awww img --`
  only, best-effort empty `~/.config/wayle/.wallpaper-seeded` marker, and
  untouched Niri config; CLI parity `dsctl awww-session --image PATH [--json]`.
- Added core detection/marker helpers, fake-awww core/GUI/CLI tests, en-US/
  it-IT keys, and coverage docs; refreshed theming coverage for COSMIC RON,
  Wezterm safe writer, Thunderbird, Konsole, OBS, GTK prefer-dark, Flatpak
  Electron/Logseq, and preserved/deferred LibreOffice, and updated CLI theming
  tests to expect COSMIC and Wezterm written.

## 2026-12-17 — Unreleased — Ashell tag 0.12.1 pin sync

- Re-pinned Ashell upstream metadata to tag `0.12.1` (commit
  `b5302b1fa813e83036728fdfa782498041a8d545`) across `UPSTREAM.toml`,
  NOTICE, README, docs, coverage, state, handoff, and changelog.
- Re-synced `ashell-validate`, `AshellValues`, GUI/CLI, and fixtures to the tag
  schema: removed post-tag `keyboard_locks`, `settings.wifi_password_agent`,
  `Cover`/`CoverAndText` media formats, and builtin `Minimap`/`KeyboardLocks`
  modules; tag keeps `notifications.history_limit` clamping without raising to
  `toast_limit`. Added negative tests for post-tag-only fields/values.
- Fixed FeralOS shipped `ashell-config/config.toml` to tag syntax
  (`appearance.bar.surface = "solid"`, `radius = "lg"`), refreshed its APKBUILD
  sha512/pkgrel to 8, and added the config as a validator/model regression
  fixture; no other invalid fields were found.

## 2026-12-17 — Unreleased — theming phase 2

- Exposed uniform theming in `dsctl theming status|show|apply` (JSON,
  `--config` override, minimize toggle/no-minimize alias, per-target reports,
  exit 2 palette/config errors and exit 1 target failures) and the GUI Theming
  section (inactive/error state, palette swatches/fonts/dark/targets, reload,
  confirmation-gated worker Apply, reports, en-US/it-IT keys).
- Global GUI iced theme from Ashell snapshot colors with derived readable
  palette and `Theme::Dark` fallback; refreshes on load/reload/successful
  Ashell Apply while ignoring drafts until applied.
- Recorded intentional COSMIC unavailable/COSMIC+Wezterm limits, Ursine ISC
  attribution, and docs/coverage/CHANGELOG/state updates.

## 2026-12-16 — v0.63.0 — async GUI and remaining performance pass

- Cached Fluent bundles and single-pass PATH detection; CI cargo registry cache
  with pinned action; dev/test dependency debug=0; documented geiger per-crate
  requirement.
- GUI validation, file I/O/apply, pkexec, awww, and Apps read/write run off the
  UI thread via iced Tasks with per-component pending states, operation ids,
  stale-draft aborts, overwrite confirmation preservation, and deterministic
  inline/manual/threaded test executors; draft rendering coalesces with flush
  before Validate/Apply.
- Shared `TomlRenderCache` baseline `DocumentMut` per TOML form (Ashell, Veila,
  greetd, ReGreet) avoids re-serializing/parsing old values each edit while
  preserving lossless output and invalid-input retention.

## 2026-12-16 — v0.62.0 — performance optimization pass

- Removed TOML read DocumentMut clone and unchanged-apply serialization/parse
  roundtrips; validation polling uses bounded backoff and ephemeral drafts skip
  fsync; i18n avoids empty-argument allocations; GUI resolves startup paths
  once and skips Niri version probing in tests; dev/test debuginfo reduced.
- GUI Apps tab caches discovered apps, effective defaults, role options,
  MIME→app index, and search rows with reload/write invalidation; Veila caches
  its JSON tree and static path tokens; list child views borrow slices; GUI
  validation reuses cached reports keyed by component/draft/detection across
  Validate/Apply/overwrite while invalidating on edits/reloads/detection.

## 2026-12-16 — v0.61.1

- Privileged-helper setuid/setgid tests no longer panic when the sandbox
  rejects special mode bits; Nix flake check remains green.

## 2026-12-16 — v0.61.0 — review-2 security, correctness, and compliance fixes

- Privileged helper copy restricts execution to exact `privileged-apply`
  arguments, rejects other `dsctl` subcommands/flags before parsing, rejects
  setuid/setgid/file capabilities, and requires real/effective root in
  production; atomic temp writes use descriptor chmod, bounded no-follow
  backup reads, and pre-rename content checks; Greetd/ReGreet enforce strict
  semantic validation in CLI/GUI/helper/Apply.
- Stasis validates action names across all containers, rejects fieldless
  profiles/actions and reserved names, and reparses/verifies managed
  round-trips; Niri/Stasis/RUNE/TOML escapes and reparse checks cover unicode
  separators and trailing regex backslashes.
- Raffi handles commented/inline section headers and empty/flow maps; CLI
  TOML set preserves decor/inline tables; CLI awww persists before runtime
  and always updates runtime; `apply --data` clears/replaces maps; recent-bind
  titles support absent/null/string; malformed Niri wallpaper entries append
  paths safely.

- Release binary tarballs use numeric root ownership (UID/GID 0) and fixed
  modes with per-member assertions and a package smoke test; source archives
  use fixed modes and exclude `.agents/`, `.agent-memory/`, `.opencode/`,
  `.opencode-agents-version`, `skills-lock.json`, and `references/` via
  `.gitattributes`. README documents root:root install and verification.
- `scripts/upstream-check.sh` hashes downloaded files without stripping
  trailing newlines and includes a self-test; `UPSTREAM.toml`, schema
  constants, NOTICE, README, docs, coverage, and state record the ashell tag
  `0.12.1` pin (upstream manifest version `0.12.1`).
- Upstream drift workflow builds and runs the hardened non-root CI image;
  artifact directories use owner-only `0700` modes; `nix.yml` no longer
  accepts flake config; CI image overlays musl 1.2.6-r7 for CVE-2026-107891;
  `Cargo.lock` updates `owned_ttf_parser` to 0.25.3 and `ab_glyph` to 0.2.33.
- Docs/state/CHANGELOG cleanup and expanded `scripts/docs-check.sh`.

## 2026-12-16 — v0.60.0

- CI/dev image runs as non-root `builder` (UID/GID 1000); Makefile and GitHub
  CI/release containers pass the host non-root UID/GID with toolchain under
  `/opt/rustup` and `/opt/cargo`, preserving read-only rootfs/mounts,
  capability drop, and no-new-privileges.

## 2026-12-16 — v0.59.1

- CI, release, and upstream workflows pre-create writable artifact
  directories for capability-dropped containers on GitHub-hosted runners.

## 2026-12-16 — v0.59.0

- Veila color fields support lossless string and RGB array representations
  with validation and closed-enum checks across model, CLI, and GUI.

## 2026-12-15 — v0.58.0 — Niri recent-windows binds

- Added Niri 25.11 `recent-windows { binds { ... } }` support across the typed
  model, lossless KDL reader/applier, validation, CLI per-item CRUD, GUI list
  editor and both locales, with explicit absent-block versus empty-block
  semantics, tests, coverage docs, and changelog entry.
- Duplicate/malformed keys, mouse/wheel/touchpad triggers, unsupported standard
  bind properties, and unknown forms are rejected or preserved untouched as
  documented.

## 2026-12-15 — v0.57.0 — Niri layout overrides

- Added per-output and per-workspace `layout {}` overrides across model,
  lossless KDL apply, validation, CLI item JSON and nested scalar paths, GUI
  controls, both locales, coverage docs, changelog, and tests.
- Workspace overrides reject `insert-hint` and `empty-workspace-above-first`;
  unknown nodes, untouched overrides, and comments remain preserved.
