# ADR 0002 — Lossless writes, validation, and recovery

**Status:** accepted
**Date:** 2026-12-03
**Decision owners:** skea999

## Context

`~/.config/ashell/config.toml` and `~/.config/niri/config.kdl` are hand-edited
files. They contain comments, custom ordering, includes, and keys the app does
not understand. A settings GUI that rewrites the whole file damages that work.
A half-written or invalid file can make ashell fall back to defaults or make
Niri reject the config.

## Decision

- **Lossless by default.** Ashell edits use `toml_edit` and change only the
  fields the user touched. Niri edits use parsed spans and replace only the
  affected source ranges. Comments, blank lines, ordering, includes, and unknown
  nodes survive.
- **Explicit Apply per component.** Edits stay in memory. There is no auto-save.
  Ashell and Niri have independent dirty states and Apply buttons.
- **Blocking validation.** Ashell writes the proposed TOML to a private temp
  file and runs `ashell-validate`. Niri writes a temporary copy and runs
  `niri validate -c`; top-level relative `include` paths are absolutized
  against the original config file's directory in that copy only so nested
  includes resolve as they do for the real file. Any hard error blocks Apply.
- **Warnings are visible.** Unknown ashell keys and semantic normalizations are
  reported. A normalization that changes a user value requires confirmation.
- **Backups.** Before each write, copy the current file to a timestamped sibling:
  `<file>.desktop-settings-backup-YYYYMMDDTHHMMSS`. Keep five copies per file.
- **Atomic replace.** Write a temporary file in the target directory, flush it,
  preserve the existing mode, then rename over the target. Resolve symlinks so
  dotfile-managed files keep their link.
- **Conflict detection.** If the file changed on disk after loading, block Apply
  and offer Reload or Overwrite. Overwrite requires confirmation.
- **Destructive actions use child windows.** Reset to defaults, overwrite, and
  delete operations require a separate confirmation window.
- **Included Niri files are read-only.** The app edits the root `config.kdl`
  only. Included files are preserved untouched.

## Alternatives considered

| Alternative | Why rejected |
|-------------|--------------|
| Canonical rewrite | Destroys comments, ordering, unknown keys, and includes |
| Auto-save | A half-edited invalid file reaches the running component |
| Validate only on startup | The app would write broken files and rely on the component to recover |
| No backups | Users lose the previous working config after a mistake |
| In-place write | A crash or full disk can truncate the config |
| Follow symlinks and replace the link | Breaks dotfile repositories |

## Consequences

- The editor needs a field-to-path map for ashell and a node-to-span map for
  Niri.
- Tests must assert byte-level preservation for untouched regions.
- Failed writes and failed validation leave the original file byte-identical.
- The user always has a recent backup and a visible validation result.
