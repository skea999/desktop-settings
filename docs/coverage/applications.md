# Applications coverage

Upstream: XDG mimeapps spec. Status: **complete** for the approved scope.

Implemented:

- `[Default Applications]` reads and writes;
- common roles: browser, mail, files, image, video, audio, PDF, editor;
- advanced MIME table with search and pagination (50 rows per page);
- role reset and per-type unset;
- effective defaults from user, config-dir, legacy, and system files;
- installed-app discovery with `NoDisplay`/`Hidden` filtering and XDG
  precedence;
- CLI `apps list|show|set|reset`.

Out of scope by decision: `[Added Associations]` and
`[Removed Associations]` are preserved but not edited; no terminal role.

Write behavior: CRLF files keep CRLF and mixed/bare-CR files are rejected on
edit.
