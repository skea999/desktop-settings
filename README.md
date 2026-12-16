# desktop-settings

A native settings application for **ashell**, **Niri**, **greetd**,
**ReGreet**, **Veila**, **Stasis**, and **Raffi**, plus a wallpaper picker for
**awww**, written in Rust with iced. It edits configuration files directly.
No daemon, no IPC, no background service.

**Status:** alpha; v0.59.1 released. The Ashell, Niri, greetd, ReGreet,
Veila, Stasis, and Raffi editors, plus the awww wallpaper picker,
validation/apply pipeline, CLI, i18n, packaging, and release automation are
implemented.

## Features

- Full editor for ashell `0.12.1` `~/.config/ashell/config.toml`.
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
- Sections are hidden when their required binaries are absent: `ashell` plus
  `ashell-validate`, `niri`, `greetd`, `regreet`, `veila`, `stasis`, or
  `raffi`. `awww` additionally requires `niri`.
- Lossless edits: comments, ordering, includes, and unknown keys are preserved.
- Blocking validation before every write.
- Explicit Apply per component, timestamped backup, atomic replace.
- Main window plus child windows for confirmations and long lists.
- English and Italian interface, ready for more translations.
- Headless `dsctl` with `detect`, `show`, `validate`, `set`, `apply`, `reset`,
  `preferences`, `about`, and per-item `item` commands; every GUI capability
  has a CLI equivalent.

## Stack

- Rust 2024, MSRV 1.89
- iced 0.14 with wgpu and a tiny-skia fallback
- Alpine 3.24 build container
- Nix flake and GitHub release tarball
- GPL-3.0-or-later

## Target environment

- Niri `25.11-r2` from Alpine 3.24
- ashell `0.12.1`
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
desktop entry, the icon, README, LICENSE, NOTICE, and UPSTREAM.toml, plus its
sha256 file. It also publishes a source tarball
`desktop-settings-<version>-source.tar.gz` with sha256 and the generated
CycloneDX SBOM files. Tags must match the `Cargo.toml` version and have a
`CHANGELOG.md` entry before release.

## Privileged greeter writes

Writing `/etc/greetd/config.toml` or `/etc/greetd/regreet.toml` needs root.
The release tarball and Nix package install `dsctl` twice: `bin/dsctl` and
`libexec/desktop-settings-privileged` (mode 0755), plus
`share/polkit-1/actions/org.desktop-settings.policy`. A package manager or an
administrator must install them at `/usr/libexec` and
`/usr/share/polkit-1/actions`. Keep the helper root-owned and not group- or
world-writable. Without the installed helper and policy, privileged writes fail
closed.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

Ashell and Niri parser sources retain their upstream copyright and GPL
attribution.
