# greetd coverage

Upstream: current greetd. Status: **complete**.

Implemented: `[terminal]` vt and switch; `[general]` source_profile, runfile,
service; `[default_session]` command, user, service; `[initial_session]`
command, user, service.

Missing: none in the upstream `config.toml` sample.

Open: no upstream validation command. Empty config is rejected by greetd, so
reset-to-defaults is disabled for this component. Writes to `/etc/greetd`
need pkexec.
