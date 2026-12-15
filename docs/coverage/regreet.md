# ReGreet coverage

Upstream: current ReGreet sample. Status: **complete**.

Implemented: skip_selection; background path and fit; environment variables;
GTK dark theme, cursor theme, cursor blink, font, icon theme, theme;
appearance greeting; commands reboot, poweroff, x11_prefix; clock format,
resolution, timezone, label width, locale, justification, valign, halign.

Missing: none in `regreet.sample.toml`.

Open: no upstream validation command; reset disabled; `/etc/greetd` writes use
the fixed root-owned `/usr/libexec/desktop-settings-privileged` helper and the
`org.desktop-settings.policy` polkit action when the directory is not writable.
The package manager or an administrator must install both; privileged writes
fail closed without them. New files use mode `0600`; staged uploads are
caller-owned private files, and helper parse errors do not include config
contents.
