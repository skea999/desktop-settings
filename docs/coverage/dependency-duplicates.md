# Dependency duplicates audit

Scope: the shipped `x86_64-unknown-linux-musl` graph used by the gate.
`cargo tree -d --target all` also reports platform-only pairs for Windows,
macOS, Android, and Redox, plus the same version repeated per target. Those
crates are not compiled into this product and are not gated.

## Fixed

| Crate | Cause | Fix |
|---|---|---|
| `self_cell` | `fluent-bundle` 0.15 used 0.10 while iced used 1.x | `fluent-bundle` 0.16 uses 1.x; one version remains |
| `toml_datetime` | our `toml` 0.9 used 0.7 while the lock's Android-only `toml_edit` 0.25 used 1.x | `toml` 1 and `toml_edit` 0.25 now share 1.1.3 |
| `toml_edit` | our 0.23 vs Android-only `proc-macro-crate` 0.25 | both now 0.25.21 |
| `winnow` 0.7 | our old `toml`/`toml_edit` selection | removed; 0.6 and 1.0 remain |

## Remaining on the shipped target

| Crate | Versions | Immediate source | Controllable |
|---|---|---|---|
| calloop | 0.13, 0.14 | winit 0.30 vs iced's smithay-clipboard | no |
| calloop-wayland-source | 0.3, 0.4 | follows the two smithay-client-toolkit versions | no |
| foldhash | 0.1, 0.2 | wgpu hashbrown 0.15 vs 0.16 | no |
| font-types | 0.10, 0.12 | cosmic-text 0.15 harfrust vs swash branches | no |
| hashbrown | 0.15, 0.16, 0.17 | wgpu (0.15/0.16) plus shared indexmap 2.14 (0.17) | no |
| kdl | 4.7, 6.5 | our model's `v1-fallback` recursively pulls kdl 4 | keep: Niri 25.11 needs KDL v1 |
| linux-raw-sys | 0.4, 0.12 | rustix 0.38 vs 1.1 | no |
| miette | 5.10, 7.6 | kdl 4 vs kdl 6 | only by dropping KDL v1 |
| read-fonts | 0.35, 0.41 | cosmic-text font branches | no |
| rustc-hash | 1.1, 2.1 | cosmic-text/naga/wgpu vs iced/fluent-bundle | no |
| rustix | 0.38, 1.1 | older winit vs newer wayland/softbuffer | no |
| skrifa | 0.37, 0.44 | cosmic-text font branches | no |
| smithay-client-toolkit | 0.19, 0.20 | winit 0.30 vs iced smithay-clipboard | no |
| syn | 2.0, 3.0 | build-only proc-macro generations | no |
| thiserror | 1.0, 2.0 | calloop 0.13, gpu-allocator, ndk, kdl 4, miette 5, sctk 0.19 vs modern crates | no |
| thiserror-impl | 1.0, 2.0 | follows thiserror | no |
| unicode-width | 0.1, 0.2 | miette 5 and 7 vs naga codespan-reporting | no |
| winnow | 0.6, 1.0 | kdl 6 exact pin vs toml_parser | name stays duplicated even after unifying toml |

## What drives the duplicates

- **iced/wgpu/winit/cosmic-text:** calloop, calloop-wayland-source,
  smithay-client-toolkit, rustix, linux-raw-sys, hashbrown, foldhash,
  font-types, read-fonts, skrifa, rustc-hash, unicode-width 0.2.
- **Niri KDL v1 support:** kdl 4, miette 5, and part of thiserror 1. KDL v2
  rejects bare `true`, `false`, and `null`; Niri 25.11 uses those tokens, so
  dropping `v1-fallback` breaks real configs and the full-field fixture.
- **Proc-macro ecosystem:** syn 2/3, part of thiserror 1.

## ashell

**ashell contributes no crate to this workspace.** It is a separate upstream
checkout with no path dependency. Its iced version matches ours in the core
crates, but ashell uses an `iced_layershell` fork without winit, so it does not
even have the calloop/smithay-client-toolkit duplicates. The previous
"iced/ashell stack" label was wrong. The correct label is the iced/wgpu/winit/
cosmic-text stack plus the KDL v1 parser.

## Conclusion

Only `kdl` is a direct dependency whose duplicate is forced by a product
requirement: Niri KDL v1. The TOML stack is now unified on the newest branch.
Everything else is transitive and would require patching or forking the
iced/wgpu/winit stack. Any new duplicated crate outside
`scripts/duplicate-crate-allowlist.txt` fails the gate.
