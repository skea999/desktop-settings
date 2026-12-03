# Roadmap

**Status:** pre-alpha — documentation and repository established
**Updated:** 2026-12-03

## Milestones

| Ver | Target | Status | What |
|-----|--------|--------|------|
| v0.1 | Scaffold | In progress | Cargo package, Alpine CI image, gate scripts, minimal window |
| v0.2 | Config core | Planned | Ashell parser patch, Niri subset model, lossless edits, validators |
| v0.3 | Ashell editor | Planned | Full ashell 0.12.1 configuration UI |
| v0.4 | Niri editor | Planned | Ursine-parity Niri UI |
| v0.5 | Safety | Planned | Apply, backups, atomic writes, conflict detection, child windows |
| v0.6 | Hardening | Planned | Full test gate, fuzzing, SBOM, packaging, upstream automation |
| v1.0 | Release | Planned | Nix package, musl tarball, tagged release, public documentation |

## Pipeline

| Feature | Prio | Status | Notes |
|---------|------|--------|-------|
| Documentation and intent | P0 | Done | First push |
| Build skeleton | P0 | Next | Cargo, container, scripts |
| Ashell parser patch | P0 | Planned | Pristine vendor plus patch |
| Niri subset | P0 | Planned | `niri validate` as oracle |
| Multi-window shell | P0 | Planned | iced 0.14 child windows |
| Full ashell UI | P0 | Planned | Large surface |
| Niri UI | P0 | Planned | Ursine parity |
| Apply pipeline | P0 | Planned | Lossless, backup, atomic |
| Full gate | P0 | Planned | Ursine parity |
| Nix and release | P1 | Planned | Package and tarball |
| Upstream `ashell config validate` | P2 | Backlog | Drop the parser patch if accepted |

## Timeline

No dates. Order and verification gates only.

**Next review:** after Phase 1 scaffold.
