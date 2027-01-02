# desktop-settings

A native settings application for **ashell**, **Niri**, **greetd**,
**ReGreet**, **Veila**, **Stasis**, **Raffi**, and **log-notify**, plus the FeralOS **awww**
wallpaper session, written in Rust with iced. It edits configuration files
directly. No daemon, no IPC, no background service.

**Status:** alpha; v0.80.0 released. The Ashell editor, Niri managed subset,
greetd, ReGreet, Veila, Stasis, Raffi, and log-notify config-subset editors, the
Applications editor, the FeralOS awww wallpaper session, uniform theming from
the Ashell palette (GUI + CLI), GTK4-only app appearance and header bar
(`iced-headerbar`), validation/apply pipeline, CLI, i18n, packaging, and
release automation are implemented. Niri and Raffi
still have explicitly deferred coverage documented in `docs/coverage/`.

## Features

- Full editor for ashell `config.toml` pinned to tag `0.12.1` (upstream
  manifest version `0.12.1`).
- Ursine-parity editor for the managed subset of Niri
  `~/.config/niri/config.kdl`.
- Editor for the greetd greeter `config.toml`, validated by the standalone
  `greetd-validate` binary (greetd `0.10.3` schema, mandatory), and the
  ReGreet `regreet.toml`.
  Root-owned greeter configs are written through a fixed root-owned
  `/usr/libexec/desktop-settings-privileged` helper and a polkit action with a
  fixed target, validation, backup, and atomic replace. Missing or unsafe
  helper installations fail closed.
- Editor for the Veila `~/.config/veila/config.toml` managed subset,
  validated by the standalone `veila-validate` binary (schema `0.6.0`,
  including theme/include layers, colors, enums, and idle bounds).
- Editor for the Stasis `~/.config/stasis/stasis.rune` managed subset,
  validated by the standalone `stasis-validate` binary (FeralOS schema
  `1.6.3`, forward-compatible with reference `1.7.0` lid/game keys).
- Editor for the Raffi `~/.config/raffi/raffi.yaml` managed subset, validated
  by the standalone `raffi-validate` binary (Raffi `0.27.0` JSON schema,
  unknown keys as warnings).
- Editor for the userspace log-notify config
  `~/.config/log-notify/log-notify.toml` (never `/etc`), with a **Copy system
  config** button and `dsctl copy-system-config log-notify`, validated by
  `log-notify --config PATH --validate` (log-notify `0.3.0`).
- FeralOS awww wallpaper session, shown when `awww` is on `PATH` and
  `features.awww_session` is enabled (default true), without requiring Niri:
  image path input/picker, resize mode dropdown (`no`/`crop`/`fit`/`stretch`,
  default `crop`, persisted in `preferences.toml`), confirmation, and worker
  execution of `awww img --resize <mode> -- <canonical path>`; after success it
  ensures the empty
  `~/.config/wayle/.wallpaper-seeded` seed-guard marker and surfaces marker
  failures. It never edits Niri config or startup entries. Feature availability
  is controlled by `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`
  (`features.awww_session` defaults to true). The legacy awww/Niri `spawn-at-startup` picker remains
  available only with `features.legacy_awww: true`; it shares the resize
  dropdown/preference and writes `--resize <mode>` into the Niri startup entry;
  otherwise the legacy section is hidden and `dsctl awww` refuses with a clear
  message.
- Feature configuration in
  `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`
  (`features:` booleans, all true by default except `legacy_awww: false`).
  Unknown keys/comments/ordering are preserved; the file is user-owned, loaded
  with regular-file/no-symlink/size/mode checks, and created as mode `0644`
  (parent `0755`). Invalid or unreadable config fails closed with all gated
  features disabled. Edits use the Settings page or `dsctl settings set` and
  write directly to the user file without root or pkexec. The Settings page
  lists every feature with labels and descriptions, shows load errors, reloads,
  and applies without restart while remaining accessible when all features are
  disabled. See `docs/system-settings.md`.
- Applications editor for XDG default associations in
  `${XDG_CONFIG_HOME}/mimeapps.list`: common roles (browser, mail, files,
  image, video, audio, PDF, editor) and individual MIME types, with lossless
  `[Default Applications]` writes. Visible only when `niri` is on `PATH` and
  the `niri` and `applications` feature flags are enabled (both default true);
  CLI `dsctl apps list|show|set|reset` exposes the same operations (`--search`,
  `--role`, `--type`, and `--desktop` where applicable).
- Uniform theming adapted from Ursine (ISC): reads the read-only Ashell
  `[appearance]` palette and applies it to GTK3/4/2, Qt5/6, KDE/Konsole,
  Flatpak, COSMIC (direct RON config), Niri (lossless KDL color fields),
  Raffi (lossless YAML theme/colors/fonts), Veila (lossless TOML palette/widget
  colors/fonts), Wayle (lossless TOML palette/theme-provider),
  DankMaterialShell (custom Material theme + settings pointer), environment.d,
  Portal (reported only), Firefox-family (Firefox, Waterfox, LibreWolf, Floorp,
  Zen; native/XDG/Flatpak profiles) and Thunderbird, VSCodium/Code, Alacritty,
  Kitty, Ghostty, Foot, Wezterm (safe generated config only), Cava, Electron
  (including Flatpak Logseq), OBS Studio, and galculator with marker-protected
  atomic writes, backups, and containment under validated user-owned roots
  (`HOME` plus absolute `XDG_CONFIG_HOME`/`XDG_DATA_HOME` overrides; defaults
  `~/.config` and `~/.local/share`), COSMIC-style window controls with
  minimize/maximize/close toggles and a generated `desktop-settings-cosmic`
  icon theme applied across toolkit configs, and per-target reports.
  System/toolkit targets (GTK2/3/4, Qt5/6, KDE/Konsole, Flatpak, COSMIC, Niri,
  environment.d, Portal) always generate defaults even when no consuming
  application is installed (Niri runs only when the `niri` executable is on
  `PATH`); single-application targets remain presence-gated. Fonts from Ashell
  `[appearance]` (`font_name`, `font_weight`, `scale_factor`) are propagated
  to every target with a font setting: GTK2/3/4, Qt5/6, KDE/Konsole, COSMIC,
  Firefox-family/Thunderbird, VSCodium/Code, Alacritty, Kitty, Ghostty, Foot,
  Wezterm, Galculator, LibreOffice, Raffi, and Veila; absent `font_name` leaves
  target fonts untouched. Niri, Cava, Flatpak, environment.d, Portal, Wayle,
  DankMaterialShell, and Electron have no direct font key and inherit/derive
  fonts through their existing mounts/flags/terminal.
  LibreOffice color schemes are written into a marker-owned XML block in native
  and Flatpak `registrymodifications.xcu` files, preserving foreign XML and
  comments. The GUI Theming section (gated by `features.theming`, default true)
  shows swatches/palette/fonts/targets, gates Apply behind confirmation, and
  runs writes off the UI thread. `theming apply` writes COSMIC's
  `CosmicTheme.{Dark,Light}/v2/*` and `CosmicTheme.Mode/v1/*` files without
  touching the pre-existing `CosmicComp/v1/decoration_preference` input. The
  Ashell config is never modified. Flatpak theming mounts GTK/KDE/Qt configs
  and writes per-app keys for LocalSend, Organic Maps, and Rclone Manager;
  LibreOffice/Thunderbird/Waterfox Flatpak profiles use their sandbox
  `config`/`data` paths.
- App appearance and the window header bar use GTK4 as the single source of
  truth through the external `iced-headerbar` (`v0.4.3`) and
  `iced-gtk-theme` (`v0.1.2`) crates from the same workspace repository.
  `iced-gtk-theme` owns the pure GTK4 appearance reader/layout parser, the
  extended tinted palette, and generic styles for surfaces, cards, navigation,
  buttons, inputs, pick lists, banners, and the status bar; it is independently
  importable for any iced app, and builds without iced using
  `--no-default-features`. `iced-headerbar` depends on it and provides the
  COSMIC-style client-side iced header bar: transparent 47 px surface with only
  the top corners rounded, centered bold title, and 32 px pill window controls,
  over the rounded window background from `iced-gtk-theme`. Window controls show
  localized tooltips with keyboard shortcuts (Alt+F9 minimize, Alt+F10
  maximize/restore, Alt+F4 close), switch to a restore glyph when maximized,
  and double-clicking the bar maximizes/restores. Focus refreshes skip GTK4
  re-reads when the config files are unchanged (metadata fingerprint). The
  settings shell uses a grouped scrollable sidebar rail with a primary-tinted
  active item and fixed footer, elevated content/dialog cards, muted
  subtitles, semibold headings, a status bar, rounded action buttons, and
  rounded inputs/pick lists with a primary focus border. Responsive layout
  (ADR 0008) has a `640×480` minimum: wide `>= 900 px`, compact `760–899 px`
  with a `64 px` monochrome SVG icon rail and localized tooltips, and narrow
  `< 760 px` with stacked form rows and fluid content widths.
  The GUI reads
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini` `[Settings]`
  (`gtk-decoration-layout`, `gtk-application-prefer-dark-theme`,
  `gtk-theme-name`, `gtk-font-name`) and
  `${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/gtk.css` `@define-color` palette
  variables (`headerbar_*`, `window_*`, `theme_*`, `accent_bg_color`,
  `theme_selected_bg_color`, `success_color`, `warning_color`,
  `destructive_bg_color`, `error_bg_color`). It uses the `gtk.css` custom
  palette when complete, else Light when GTK4 appearance is present and not
  dark, and Dark when dark or missing. The GUI always draws its COSMIC-style
  client-side iced header bar with `transparent=true` and `decorations=false`.
  Its windows set the Wayland application id and X11 WM_CLASS to
  `desktop-settings`, matching the desktop entry and icon so panels such as the
  ashell Dock resolve the app icon.
  There is no
  Ashell-snapshot app theme fallback and no COSMIC/KDE config read for app
  appearance or decoration; COSMIC remains a theming writer destination only,
  KDE/GTK3 are no longer read back, and the window-control toggles are
  GTK4-only. Pure text
  readers add no GTK/C bindings or unsafe code. See
  `docs/coverage/theming.md`.
- Sections are hidden when their required binaries are absent: `ashell` plus
  `ashell-validate`, `greetd` plus `greetd-validate`, `veila` plus
  `veila-validate`, `stasis` plus `stasis-validate`, `raffi` plus
  `raffi-validate`, `niri`, `regreet`,
  or `awww` (FeralOS session, no Niri requirement). Feature flags also hide disabled sections and
  make CLI operations refuse; every `dsctl` component command (`show`,
  `validate`, `set`, `item`, `apply`, `reset`) requires its feature flag plus
  component/validator availability. Applications requires `niri` plus the
  `niri` and `applications` feature flags, Theming requires `ashell` plus
  `ashell-validate` and `features.theming: true`, and the legacy awww section
  requires `awww`, `niri`, and `features.legacy_awww: true`.
- Lossless edits: comments, ordering, includes, and unknown keys are preserved;
  VSCodium/Code JSONC merges preserve comments, formatting, trailing commas,
  key order, and unrelated or duplicate members.
- Blocking validation before every write; validator reports cap each
  errors/warnings list at 200 issues plus a truncation marker, and capped
  subprocess output reports truncation.
- Explicit Apply per component, timestamped backup, atomic replace.
- Main window plus child windows for confirmations and long lists.
- English and Italian interface, ready for more translations.
- Headless `dsctl` with `detect`, `show`, `validate`, `set`, `apply`, `reset`,
  `preferences`, `about`, per-item `item`, `apps list|show|set|reset`,
  `awww-session --image`, `settings show|set`, config-gated legacy `awww`, and
  `theming status|show|apply` commands; every GUI capability has a CLI
  equivalent. `--settings-config PATH` overrides the user feature file
  globally. `dsctl theming status|show` reports the read-only GTK4 appearance
  inputs used by the GUI header bar (see `docs/cli/`); `dsctl theming apply`
  prints per-target results and exits `1` on target failures or `2` on
  palette/parse/config errors.
- Complete `dsctl` reference, item-kind tables, and workflow examples:
  [`docs/cli/README.md`](docs/cli/README.md), plus the installed man page
  [`man/dsctl.1`](man/dsctl.1) shipped as `share/man/man1/dsctl.1`.

## Stack

- Rust 2024, MSRV 1.89
- Cargo workspace: ten crates, seven release binaries (`desktop-settings`,
  `dsctl`, `ashell-validate`, `greetd-validate`, `veila-validate`, `stasis-validate`,
  `raffi-validate`)
- iced 0.14 with wgpu and a tiny-skia fallback
- External `iced-headerbar` (`v0.4.3`) and `iced-gtk-theme` (`v0.1.2`) git
  dependencies for the GTK4 appearance reader, decoration-layout parser, shared
  tinted palette and generic widget styles, and the COSMIC-style header bar;
  both build without iced when `theme`/`widget` features are disabled
- Alpine 3.24 build container (musl 1.2.6-r9 from edge/main)
- Nix flake and GitHub release tarball
- GPL-3.0-or-later (`raffi-validate` embeds Raffi's Apache-2.0 JSON schema;
  the separate `stasis-validate` and `greetd-validate` binaries are GPL-3.0-only; see `NOTICE` and `docs/validators.md`)

## Target environment

- Niri `25.11-r2` from Alpine 3.24 base repository
- ashell tag `0.12.1`
- Veila reference `0.6.0`
- Stasis FeralOS pin `1.6.3` (reference `1.7.0` lid/game keys accepted)
- Raffi `0.27.0`
- Wayland

## Documents

- [Intent](docs/intent/desktop-settings.md)
- [Product specification](docs/PROJECT.md)
- [Implementation plan](docs/TASKS.md)
- [Decisions](docs/adr/)
- [Feature configuration](docs/system-settings.md)
- [CLI reference](docs/cli/README.md)
- [CLI man page](man/dsctl.1)
- [Validators](docs/validators.md)
- [Domain vocabulary](CONTEXT.md)
- [Roadmap](ROADMAP.md)

## Build

All builds and tests run in the Alpine container. The host is not used. CI,
release, and upstream workflows keep writable artifacts, Cargo caches, and
uploads in a fresh runner-temp directory mounted at `/work/artifacts`, never a
PR-controlled checkout path.

```bash
make container   # build the CI image
make build       # release binary in artifacts/target/release/
make check       # full blocking gate
```

The release binaries are currently static-pie musl executables.

Nix:

```bash
nix build .#default
nix develop
```

The release workflow publishes a binary tarball with `desktop-settings`,
`dsctl`, `ashell-validate`, `greetd-validate`, `veila-validate`, `stasis-validate`,
`raffi-validate`, the privileged
helper copy, the polkit policy, the desktop entry, the icon, README, LICENSE,
NOTICE, UPSTREAM.toml, and THIRD-PARTY-NOTICES.md, plus its sha256 file. Tarball
members use numeric root ownership (UID/GID 0), fixed modes (binaries/helper
`0755`; policy, desktop entry, icon, and docs `0644`), sorted member order, and
fixed timestamps/gzip metadata so repeated packaging is byte-identical. A separate
`desktop-settings-<version>-third-party-notices.md` asset carries the full
dependency notice bundle: crate metadata plus SHA-256-deduplicated license and
copyright texts from locked crate sources, with deterministic SPDX fallbacks
for crates lacking standalone files.
It also publishes a source tarball
`desktop-settings-<version>-source.tar.gz` with sha256 and normalized
CycloneDX SBOM files; the source archive uses fixed `0644`/`0755` modes and
excludes local agent/skill tooling (`.agents/`, `.agent-memory/`, `.opencode/`,
`.opencode-agents-version`, `skills-lock.json`, `opencode.json`) and local
`references/` checkouts; see NOTICE. The Nix flake source applies the same
exclusions plus secret/temporary patterns from `.gitignore`, and installs the
generated `THIRD-PARTY-NOTICES.md` into `share/doc/desktop-settings`. Tags must
match the `Cargo.toml` version and have a `CHANGELOG.md`
entry before release. `scripts/release-package-smoke.sh` runs in the gate to
verify archive ownership/modes, checksums, extracted binaries, determinism, and
the exclusions. Release artifacts carry GitHub build provenance attestations
(`gh attestation verify <file> --repo skea999/desktop-settings`); detached
GPG/cosign signing of tags and checksum files remains deferred. The tag-only
`nix.yml` check is an independent workflow and does not gate release
publication.

## Privileged greeter writes

Writing `/etc/greetd/config.toml` or `/etc/greetd/regreet.toml` needs root.
The release tarball and Nix package install `dsctl` twice: `bin/dsctl` and
`libexec/desktop-settings-privileged` (mode 0755), plus
`share/polkit-1/actions/org.desktop-settings.policy`. A package manager or an
administrator must install them at `/usr/libexec` and
`/usr/share/polkit-1/actions`. Keep the helper root-owned and not group- or
world-writable. Without the installed helper and policy, privileged writes fail
closed.

Install the extracted binary tarball with root ownership and fixed modes, then
verify the helper and policy:

```bash
sudo install -o root -g root -m 0755 bin/desktop-settings /usr/bin/desktop-settings
sudo install -o root -g root -m 0755 bin/dsctl /usr/bin/dsctl
sudo install -o root -g root -m 0755 bin/ashell-validate /usr/bin/ashell-validate
sudo install -o root -g root -m 0755 bin/greetd-validate /usr/bin/greetd-validate
sudo install -o root -g root -m 0755 bin/veila-validate /usr/bin/veila-validate
sudo install -o root -g root -m 0755 bin/stasis-validate /usr/bin/stasis-validate
sudo install -o root -g root -m 0755 bin/raffi-validate /usr/bin/raffi-validate
sudo install -o root -g root -m 0755 libexec/desktop-settings-privileged /usr/libexec/desktop-settings-privileged
sudo install -o root -g root -m 0644 share/polkit-1/actions/org.desktop-settings.policy /usr/share/polkit-1/actions/
sudo install -o root -g root -m 0644 share/applications/desktop-settings.desktop /usr/share/applications/
sudo install -o root -g root -m 0644 share/icons/hicolor/scalable/apps/desktop-settings.svg /usr/share/icons/hicolor/scalable/apps/
sudo stat -c '%U:%G %a %n' /usr/libexec/desktop-settings-privileged /usr/share/polkit-1/actions/org.desktop-settings.policy
```

The final command must report `root:root 755` for
`/usr/libexec/desktop-settings-privileged` and `root:root 644` for
`/usr/share/polkit-1/actions/org.desktop-settings.policy`. Feature flags live
in the user-owned `${XDG_CONFIG_HOME:-$HOME/.config}/desktop-settings/config.yaml`
and need no root access.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

Ashell, greetd, Veila, Stasis, and Raffi validator sources retain their upstream
copyright and license attribution (`stasis-validate` and `greetd-validate` stay GPL-3.0-only;
`raffi-validate` embeds Raffi's Apache-2.0 schema). Niri uses the
external `niri validate`. The uniform theming backend in
`desktop-settings-core` and its palette/theme integration are adapted from
Ursine's theming module (ISC); see [NOTICE](NOTICE), [UPSTREAM.toml](UPSTREAM.toml),
and [docs/validators.md](docs/validators.md).
