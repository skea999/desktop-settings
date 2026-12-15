# greetd coverage

Upstream: current greetd. Status: **complete**.

Implemented: `[terminal]` vt and switch; `[general]` source_profile, runfile,
service; `[default_session]` command, user, service; `[initial_session]`
command, user, service.

Missing: none in the upstream `config.toml` sample.

Open: no upstream validation command. Empty config is rejected by greetd, so
reset-to-defaults is disabled for this component. Writes to `/etc/greetd` use
the fixed root-owned `/usr/libexec/desktop-settings-privileged` helper and the
`org.desktop-settings.policy` polkit action. The package manager or an
administrator must install both; privileged writes fail closed without them.
New files use mode `0600`; staged uploads are caller-owned private files, and
helper parse errors do not include config contents.
