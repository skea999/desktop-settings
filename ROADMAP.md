# Roadmap

**Status:** alpha — v0.68.0 released
**Updated:** 2026-12-16

## Milestones

| Phase | Target | Status | What |
|-------|--------|--------|------|
| v0.1 | Scaffold | Done | Cargo package, Alpine CI image, gate scripts, minimal window |
| v0.2 | Config core | Done | `ashell-validate` binary, typed models, lossless edits |
| v0.3 | Ashell editor | Done | Full pinned ashell configuration UI |
| v0.4 | Niri editor | Done | Ursine-parity Niri UI |
| v0.5 | Safety | Done | Apply, backups, atomic writes, conflict detection, child windows |
| v0.6 | Hardening | Done | Full test gate, SBOM, packaging, upstream automation |
| P7 | Release | Done | Nix package, musl tarball, tagged release, public documentation |

## Pipeline

| Feature | Prio | Status | Notes |
|---------|------|--------|-------|
| Documentation and intent | P0 | Done | First push |
| Build skeleton | P0 | Done | Cargo, container, scripts |
| Eight-crate workspace | P0 | Done | core, model, i18n, CLI, three validators |
| `ashell-validate` binary | P0 | Done | Parser plus JSON report |
| `veila-validate` binary | P0 | Done | Veila 0.6.0 schema/layering/color/enum/idle validator |
| `stasis-validate` binary | P0 | Done | FeralOS Stasis 1.6.3 RUNE schema validator |
| Niri subset | P0 | Done | `niri validate` as oracle |
| Multi-window shell | P0 | Done | iced 0.14 child windows |
| Full ashell UI | P0 | Done | Large surface |
| Niri UI | P0 | Done | Ursine parity |
| Apply pipeline | P0 | Done | Lossless, backup, atomic |
| Full gate | P0 | Done | Ursine parity |
| Nix and release | P1 | Done | Package and tarball |
| Upstream `ashell config validate` | P2 | Backlog | Draft proposal; issue not yet opened. Proposal: `docs/upstream-proposal.md` |
| `greetd` support | P2 | Done | Detection, typed config, GUI, per-item CLI, tests |
| `greetd-regreet` support | P2 | Done | Detection, typed config, GUI, per-item CLI, tests |
| `awww` support | P2 | Done | Detection, wallpaper picker, GUI, CLI, tests |
| `veila` support | P2 | Done | Detection, typed config, GUI, per-item CLI, tests |
| `stasis` support | P2 | Done | Detection, typed config, GUI, per-item CLI, tests |
| `raffi` support | P2 | Done | Detection, typed config, GUI, per-item CLI, tests |

## Timeline

No dates. Order and verification gates only.

**Next review:** after maintainer review of `docs/upstream-proposal.md`.
