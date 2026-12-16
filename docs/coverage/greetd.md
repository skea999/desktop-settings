# greetd coverage

Upstream: current greetd. Status: **complete**.

Implemented: `[terminal]` vt and switch; `[general]` source_profile, runfile,
service; `[default_session]` command, user, service; `[initial_session]`
command, user, service.

Write behavior: raw CLI `dsctl set greetd` preserves item decorations and
trailing comments and traverses nested inline tables keywise, including
existing unknown keys.

Missing: none in the upstream `config.toml` sample.

Open: no upstream validation command. Strict local semantic validation in
`GreetdConfig::parse` / `apply`, CLI, GUI, and the privileged helper rejects
empty files, missing `[terminal]`/`[default_session]` sections or required
`vt`/`command` fields, invalid `terminal.vt` keywords/types/ranges, empty
session strings, and control/line-separator characters, while preserving
unknown keys for lossless edits. Empty config is rejected by greetd, so
reset-to-defaults is disabled for this component. Writes to `/etc/greetd` use
the fixed root-owned `/usr/libexec/desktop-settings-privileged` helper and the
`org.desktop-settings.policy` polkit action. The package manager or an
administrator must install both; privileged writes fail closed without them.
New files use mode `0600`; staged uploads are caller-owned private files, and
helper parse errors do not include config contents. Helper invocations allow
only the exact `privileged-apply` command shape, reject setuid/setgid bits and
file capabilities, and require real and effective uid 0 before reading
`PKEXEC_UID`.
