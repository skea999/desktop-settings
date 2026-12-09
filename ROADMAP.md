# Roadmap

**Status:** alpha — v0.3.0 released
**Updated:** 2026-12-09

## Milestones

| Phase | Target | Status | What |
|-------|--------|--------|------|
| v0.1 | Scaffold | Done | Cargo package, Alpine CI image, gate scripts, minimal window |
| v0.2 | Config core | Done | `ashell-validate` binary, typed models, lossless edits |
| v0.3 | Ashell editor | Done | Full ashell 0.12.1 configuration UI |
| v0.4 | Niri editor | Done | Ursine-parity Niri UI |
| v0.5 | Safety | Done | Apply, backups, atomic writes, conflict detection, child windows |
| v0.6 | Hardening | Done | Full test gate, SBOM, packaging, upstream automation |
| P7 | Release | Done | Nix package, musl tarball, tagged release, public documentation |

## Pipeline

| Feature | Prio | Status | Notes |
|---------|------|--------|-------|
| Documentation and intent | P0 | Done | First push |
| Build skeleton | P0 | Done | Cargo, container, scripts |
| Six-crate workspace | P0 | Done | core, model, i18n, CLI, validator |
| `ashell-validate` binary | P0 | Done | Parser plus JSON report |
| Niri subset | P0 | Done | `niri validate` as oracle |
| Multi-window shell | P0 | Done | iced 0.14 child windows |
| Full ashell UI | P0 | Done | Large surface |
| Niri UI | P0 | Done | Ursine parity |
| Apply pipeline | P0 | Done | Lossless, backup, atomic |
| Full gate | P0 | Done | Ursine parity |
| Nix and release | P1 | Done | Package and tarball |
| Upstream `ashell config validate` | P2 | Backlog | Issue opened; PR after maintainer reply. Proposal: `docs/upstream-proposal.md` |
| `greetd` support | P2 | Backlog | Detection, typed config, GUI, per-item CLI, tests |
| `greetd-regreet` support | P2 | Backlog | Detection, typed config, GUI, per-item CLI, tests |
| `awww` support | P2 | Backlog | Detection, typed config, GUI, per-item CLI, tests |
| `veila` support | P2 | Backlog | Detection, typed config, GUI, per-item CLI, tests |
| `stasis` support | P2 | Backlog | Detection, typed config, GUI, per-item CLI, tests |
| `raffi` support | P2 | Backlog | Detection, typed config, GUI, per-item CLI, tests |

## Timeline

No dates. Order and verification gates only.

**Next review:** after maintainer reply on the upstream issue.
