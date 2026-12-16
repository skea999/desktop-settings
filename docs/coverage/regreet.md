# ReGreet coverage

Upstream: current ReGreet sample. Status: **complete**.

Implemented: skip_selection; background path and fit; environment variables;
GTK dark theme, cursor theme, cursor blink, font, icon theme, theme;
appearance greeting; commands reboot, poweroff, x11_prefix; clock format,
resolution, timezone, label width, locale, justification, valign, halign.

Missing: none in `regreet.sample.toml`.

Write behavior: editing a managed key inside a TOML inline table merges the
key and preserves unknown entries, comments, and decorations. Raw CLI
`dsctl set regreet` preserves item decorations and trailing comments and edits
nested inline tables keywise. `dsctl apply regreet --data` deep-merges partial
objects; an explicit `env: {}` clears the environment map and a non-empty
`env` object replaces it wholesale.

Open: no upstream validation command; reset disabled; strict local semantic
validation in `RegreetConfig::parse` / `apply`, CLI, GUI, and the privileged
helper rejects empty/default-only files and values with invalid background fit,
duration resolution, alignment/justification, label width, timezone/locale,
command arrays, or control/line-separator strings, while preserving unknown
keys for lossless edits. `/etc/greetd` writes use the fixed root-owned
`/usr/libexec/desktop-settings-privileged` helper and the
`org.desktop-settings.policy` polkit action when the directory is not writable.
The package manager or an administrator must install both; privileged writes
fail closed without them. New files use mode `0600`; staged uploads are
caller-owned private files, and helper parse errors do not include config
contents. Helper invocations allow only the exact `privileged-apply` command
shape, reject setuid/setgid bits and file capabilities, and require real and
effective uid 0 before reading `PKEXEC_UID`.
