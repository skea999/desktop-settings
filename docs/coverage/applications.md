# Applications coverage

Upstream: XDG mimeapps spec. Status: **complete** for the approved scope.

Visibility: `niri` on `PATH` plus `features.niri` and
`features.applications` enabled (both default true); `dsctl apps` enforces the
same gate and refuses when disabled.

Implemented:

- `[Default Applications]` reads and writes;
- common roles: browser, mail, files, image, video, audio, PDF, editor;
- advanced MIME table with search and pagination (50 rows per page);
- role reset and per-type unset;
- effective defaults from user, config-dir, legacy, and system files;
- installed-app discovery with `NoDisplay`/`Hidden` filtering and XDG
  precedence;
- CLI `apps list [--search TEXT]`, `show`, `set`, and `reset` with `--role
  ROLE` or `--type MIME` (plus `--desktop ID` for `set`).

Out of scope by decision: `[Added Associations]` and
`[Removed Associations]` are preserved but not edited; no terminal role.

Write behavior: CRLF files keep CRLF and mixed/bare-CR files are rejected on
edit.
