# ashell coverage

Upstream: `0.12.1`. Status: **complete**.

Implemented groups: position, layer, region/language, logging, modules,
custom modules, settings, media player, workspace, window title, system info,
clock, battery, network, bluetooth, audio, power, updates, tray, keyboard
layout, idle inhibitor, notification, OSD, clipboard, and custom buttons.

The full-field fixture is read, applied, and passed through `ashell-validate`
in tests. No known missing field.

Open: upstream `ashell config validate` proposal; until then the standalone
validator is used.
