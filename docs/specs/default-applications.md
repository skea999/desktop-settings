# Default Applications — Specification

Status: implemented.
Audience: implementers and reviewers of the Applications tab.
Scope: user-level XDG default-application associations.

## 1. Purpose

Let the user choose default applications for common roles and for individual
MIME types without editing `mimeapps.list` by hand.

The tab must stay guided: role dropdowns for normal use, a searchable MIME
table for power users. It must not require knowledge of MIME syntax.

## 2. Non-goals

- No terminal role. There is no portable XDG association for terminals.
- No editing of `[Added Associations]` or `[Removed Associations]`.
- No system-wide changes under `/usr/share` or `/etc`.
- No application launching, process supervision, or daemon.
- No `.desktop` file creation or editing.
- No per-compositor association profiles.

## 3. Terminology

- **Desktop ID**: the installed entry name, for example `firefox.desktop`.
- **MIME type**: a media or scheme identifier, for example `application/pdf`.
- **Role**: a named group of MIME types, for example `browser`.
- **Effective default**: the first desktop ID for a MIME type after XDG
  precedence, with the user file winning over system files.
- **User file**: `${XDG_CONFIG_HOME:-~/.config}/mimeapps.list`.

## 4. Data sources

### 4.1 Write target

The only write target is the user file. The file is created when the first
association is written.

### 4.2 Read sources

For display, the effective default is resolved in this order:

1. `$XDG_CONFIG_HOME/mimeapps.list`
2. each `$XDG_CONFIG_DIRS` entry, colon-separated, default
   `/etc/xdg`
3. legacy user file `~/.local/share/applications/mimeapps.list`
4. `/usr/share/applications/mimeapps.list` and
   `/usr/local/share/applications/mimeapps.list`

Legacy and system files are read-only. If a legacy user file exists, its
associations appear in the UI but are not modified.

### 4.3 Installed applications

Scan `applications/` under:

1. `$XDG_DATA_HOME`, default `~/.local/share`
2. each `$XDG_DATA_DIRS` entry, default `/usr/local/share:/usr/share`

Desktop IDs use XDG precedence: the first directory containing an ID wins.
Subdirectory entries become IDs with `/` replaced by `-`.

Only visible `Type=Application` entries are offered. Exclude
`NoDisplay=true` and `Hidden=true`. Show `Name`; fall back to the first
localized `Name[...]` value when `Name` is absent.

Relative XDG environment paths are ignored per the XDG Base Directory
specification. Directory symlinks are not followed, scan cycles are skipped,
and entries larger than 1 MiB or non-regular files are ignored. Final-component
`.desktop` symlinks are followed when they resolve to regular files, including
Flatpak export entries; dangling symlinks and non-regular targets are ignored.
Mimeapps read sources use the same bounded regular-file reads.

## 5. Roles

A role owns a fixed set of MIME keys. Writing a role sets every key to the
same desktop ID. Resetting a role removes every key.

| Role | MIME keys |
|---|---|
| `browser` | `x-scheme-handler/http`, `x-scheme-handler/https`, `text/html` |
| `mail` | `x-scheme-handler/mailto` |
| `files` | `inode/directory` |
| `image` | `image/png`, `image/jpeg`, `image/webp` |
| `video` | `video/mp4`, `video/x-matroska` |
| `audio` | `audio/mpeg`, `audio/ogg` |
| `pdf` | `application/pdf` |
| `editor` | `text/plain` |

Candidate apps for a role are apps declaring at least one of its MIME keys.
If none declare a key, the UI may fall back to all visible apps. The
currently configured desktop ID always appears as selected even when it does
not declare the key.

## 6. GUI behavior

### 6.1 Visibility

The Applications tab is visible only when `niri` is on `PATH` and both
`features.applications` and `features.niri` are enabled (both default true).
It shares the existing Niri-gated behavior and does not require any other
binary. `dsctl apps` enforces the same gate and refuses with a clear message
when disabled.

### 6.2 Common view

- One dropdown per role, in the table order.
- The selected value is the effective default: the user value when present,
  otherwise the first system value.
- Choosing an app writes all role keys immediately, through the normal
  validate → backup → atomic replace pipeline.
- A per-role Reset button removes the role keys from the user file.
- A role is shown as unset when no key has a user value.

### 6.3 Advanced view

- Search field filters MIME types by substring.
- The type list is the union of:
  - every `MimeType=` declared by visible apps;
  - every MIME key present in any read mimeapps file.
- With an empty search, show only types that already have a user default.
- With a search, show all matching types.
- Paginate the table (50 rows per page) with Previous/Next controls and a
  page indicator; search resets to page one.
- Each row shows the MIME type, a dropdown of apps declaring it (plus the
  current value and Unset), and an Unset button.
- Choosing an app writes only that MIME key.
- Unset removes only that MIME key from the user file.

### 6.4 Feedback

- Success shows the path written and the backup path when a backup exists.
- External-change conflicts show a clear message and leave the file
  untouched; the user retries after reloading the tab.
- Validation failures are shown inline and never written.

## 7. File format and lossless rules

- INI sections; only `[Default Applications]` is edited.
- A value is a semicolon-separated list of desktop IDs; the first ID wins.
- Preserve byte-for-byte:
  - comments and blank lines;
  - section order;
  - unknown sections and keys;
  - `[Added Associations]` and `[Removed Associations]`;
  - desktop IDs the user did not change.
- Replace only the value text of a touched key.
- Remove only a touched key line on reset.
- Insert touched keys at the end of the `[Default Applications]` section.
- Create the section only when writing into a file that lacks it.
- Preserve the file's trailing-newline state.
- A missing user file is valid and reads as empty.

## 8. Validation

- Desktop ID must end with `.desktop`.
- Desktop ID must contain no path separators (`/`, `\`) and no `..` segment.
- The desktop ID must be installed under a scanned applications directory.
- A desktop ID may be associated with a MIME type it does not declare; the
  UI shows a non-blocking notice.
- Existing unknown desktop IDs in the file are preserved and never block an
  unrelated edit.
- No shell commands are executed for this feature.

## 9. CLI contract

CLI parity is per operation, matching ADR 0005.

```text
dsctl apps list [--search TEXT]
dsctl apps show --role ROLE
dsctl apps show --type MIME
dsctl apps set --role ROLE --desktop ID
dsctl apps set --type MIME --desktop ID
dsctl apps reset --role ROLE
dsctl apps reset --type MIME
```

Rules:

- `--role` and `--type` are mutually exclusive and one is required for
  `show`, `set`, and `reset`.
- The feature gate from section 6.1 applies to every `dsctl apps` command.
- `set` rejects an uninstalled desktop ID with a non-zero exit.
- `reset` removes only user-file keys; system defaults become effective
  again.
- `show` prints `key=value` lines for a role; for a single `--type` it prints
  only the value; an unset key prints an empty value.
- The CLI writes through the same validate → backup → atomic pipeline as the
  GUI.
- The command uses `$XDG_CONFIG_HOME`; tests isolate it with `HOME` and
  `XDG_CONFIG_HOME`.

## 10. Testing requirements

- Discovery: visible apps, `NoDisplay`, `Hidden`, non-Application entries,
  duplicate IDs across data dirs, subdirectory IDs, localized names.
- Model: parse defaults, ignore other sections, empty file, missing section,
  semicolon lists, comments.
- Apply: replace one value, unset one key, set a role, reset a role, create
  the section, preserve trailing newline, preserve comments and unknown
  sections.
- Validation: reject missing IDs, path separators, and `..`.
- CLI: list, show, set, reset by role and by type, uninstalled ID failure.
- GUI: `niri` plus `features.applications` gated visibility, role write, role
  reset, advanced write/unset, external-change error.
- i18n: every GUI key exists in both catalogs.

## 11. Security and safety

- Treat all file content and desktop entries as untrusted input.
- Reject path separators and traversal in desktop IDs.
- Never execute `Exec=` values.
- Write only under the resolved XDG config home.
- Keep the existing backup rotation and atomic replace.
- Reject non-UTF-8 mimeapps files rather than rewriting them.

## 12. Acceptance criteria

1. With `niri` absent or `features.applications` disabled, the Applications
   tab is not shown.
2. With `niri` present and both features enabled, the tab shows the common
   roles and the advanced view.
3. Choosing a browser writes all three browser MIME keys in one atomic apply.
4. Resetting a role removes only that role's keys.
5. Setting one advanced type changes only that key.
6. Comments, ordering, and the two association sections survive every edit.
7. CLI set/reset performs the same changes as the GUI.
8. An uninstalled desktop ID is rejected by both GUI and CLI.
9. All new behavior is covered by automated tests.
