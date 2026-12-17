# desktop-settings

A native settings application for **ashell**, **Niri**, **greetd**,
**ReGreet**, **Veila**, **Stasis**, and **Raffi**, plus a wallpaper picker for
**awww**, written in Rust with iced. It edits configuration files directly.
No daemon, no IPC, no background service.

**Status:** alpha; v0.65.0 released. The Ashell editor, Niri managed subset,
greetd, ReGreet, Veila, Stasis, and Raffi config-subset editors, plus the awww
wallpaper picker, uniform theming from the Ashell palette (GUI + CLI), global
GUI theme, validation/apply pipeline, CLI, i18n, packaging, and release
automation are implemented. Niri and Raffi still have explicitly deferred
coverage documented in `docs/coverage/`.

## Features

- Full editor for ashell `config.toml` pinned to post-tag snapshot
  `0.12.1-171-g650887e` (base tag `0.12.1`; upstream manifest version `0.12.1`).
- Ursine-parity editor for the managed subset of Niri
  `~/.config/niri/config.kdl`.
- Editor for the greetd greeter `config.toml` and the ReGreet `regreet.toml`.
  Root-owned greeter configs are written through a fixed root-owned
  `/usr/libexec/desktop-settings-privileged` helper and a polkit action with a
  fixed target, validation, backup, and atomic replace. Missing or unsafe
  helper installations fail closed.
- Editor for the Veila `~/.config/veila/config.toml` managed subset.
- Editor for the Stasis `~/.config/stasis/stasis.rune` managed scalar subset.
- Wallpaper picker for `awww`, shown only when both `awww` and `niri` are
  present: runs `awww img`, then rewrites the matching `awww img` (or legacy
  `swww img`) `spawn-at-startup` entry so the choice survives login. The
  picker creates the entry when missing and can remove the wallpaper and
  daemon startup entries again.
- Uniform theming adapted from Ursine (ISC): reads the read-only Ashell
  `[appearance]` palette and applies it to GTK3/4/2, Qt5/6, KDE, Flatpak,
  environment.d, Firefox, VSCodium/Code, Alacritty, Kitty, Ghostty, Foot,
  Cava, Electron, and galculator with marker-protected atomic writes, backups,
  home containment, a three-button minimize toggle, and per-target reports.
  The GUI Theming section shows swatches/palette/fonts/targets, gates Apply
  behind confirmation, runs writes off the UI thread, and themes the whole GUI
  with the Ashell palette (falling back to `Theme::Dark`). COSMIC reports
  unavailable/skipped because `cosmic-config`/`cosmic-theme` are git-only
  dependencies disallowed by `deny.toml`; Wezterm is intentionally report-only
  because `wezterm.lua` has no safe merge point. The Ashell config is never
  modified. See `docs/coverage/theming.md`.
- Sections are hidden when their required binaries are absent: `ashell` plus
  `ashell-validate`, `niri`, `greetd`, `regreet`, `veila`, `stasis`, or
  `raffi`. `awww` additionally requires `niri`.
- Lossless edits: comments, ordering, includes, and unknown keys are preserved.
- Blocking validation before every write.
- Explicit Apply per component, timestamped backup, atomic replace.
- Main window plus child windows for confirmations and long lists.
- English and Italian interface, ready for more translations.
- Headless `dsctl` with `detect`, `show`, `validate`, `set`, `apply`, `reset`,
  `preferences`, `about`, per-item `item`, and `theming status|show|apply`
  commands; every GUI capability has a CLI equivalent. `dsctl theming apply`
  prints per-target results and exit `1` on target failures or `2` on
  palette/parse/config errors.

## Stack

- Rust 2024, MSRV 1.89
- iced 0.14 with wgpu and a tiny-skia fallback
- Alpine 3.24 build container (musl 1.2.6-r7 from edge/main)
- Nix flake and GitHub release tarball
- GPL-3.0-or-later

## Target environment

- Niri `25.11-r2` from Alpine 3.24
- ashell post-tag snapshot `0.12.1-171-g650887e` (base tag `0.12.1`)
- Wayland

## Documents

- [Intent](docs/intent/desktop-settings.md)
- [Product specification](docs/PROJECT.md)
- [Implementation plan](docs/TASKS.md)
- [Decisions](docs/adr/)
- [Domain vocabulary](CONTEXT.md)
- [Roadmap](ROADMAP.md)

## Build

All builds and tests run in the Alpine container. The host is not used.

```bash
make container   # build the CI image
make build       # release binary in artifacts/target/release/
make check       # full blocking gate
```

The release binary is currently a static-pie musl executable.

Nix:

```bash
nix build .#default
nix develop
```

The release workflow publishes a binary tarball with `desktop-settings`,
`dsctl`, `ashell-validate`, the privileged helper copy, the polkit policy, the
desktop entry, the icon, README, LICENSE, NOTICE, UPSTREAM.toml, and
THIRD-PARTY-NOTICES.md, plus its sha256 file. Tarball members use numeric root
ownership (UID/GID 0), fixed modes (binaries/helper `0755`; policy, desktop
entry, icon, and docs `0644`), sorted member order, and fixed timestamps/gzip
metadata so repeated packaging is byte-identical. A separate
`desktop-settings-<version>-third-party-notices.md` asset carries the compact
dependency notice table.
It also publishes a source tarball
`desktop-settings-<version>-source.tar.gz` with sha256 and normalized
CycloneDX SBOM files; the source archive uses fixed `0644`/`0755` modes and
excludes local agent/skill tooling (`.agents/`, `.agent-memory/`, `.opencode/`,
`.opencode-agents-version`, `skills-lock.json`, `opencode.json`) and local
`references/` checkouts; see NOTICE. The Nix flake source applies the same
exclusions. Tags must match the `Cargo.toml` version and have a `CHANGELOG.md`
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
sudo install -o root -g root -m 0755 libexec/desktop-settings-privileged /usr/libexec/desktop-settings-privileged
sudo install -o root -g root -m 0644 share/polkit-1/actions/org.desktop-settings.policy /usr/share/polkit-1/actions/
sudo install -o root -g root -m 0644 share/applications/desktop-settings.desktop /usr/share/applications/
sudo install -o root -g root -m 0644 share/icons/hicolor/scalable/apps/desktop-settings.svg /usr/share/icons/hicolor/scalable/apps/
sudo stat -c '%U:%G %a %n' /usr/libexec/desktop-settings-privileged /usr/share/polkit-1/actions/org.desktop-settings.policy
```

The final command must report `root:root 755` for
`/usr/libexec/desktop-settings-privileged` and `root:root 644` for
`/usr/share/polkit-1/actions/org.desktop-settings.policy`.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

Ashell and Niri parser sources retain their upstream copyright and GPL
attribution. The uniform theming backend in `desktop-settings-core` and its
palette/theme integration are adapted from Ursine's theming module (ISC); see
[NOTICE](NOTICE) and [UPSTREAM.toml](UPSTREAM.toml).
