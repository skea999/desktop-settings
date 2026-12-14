# Veila coverage

Upstream: current Veila. Status: **partial**.

Implemented: `theme`; `[lock]` all declared fields; `[idle]`; `[battery]`;
`[fingerprint]`; `[weather]`.

Missing groups:

| Group | Fields / notes |
|---|---|
| `[background]` | **model/CLI done:** mode, path, video_path, outputs, slideshow, color, scaling, gradient, radial, blur/dim/tint. **Missing:** layered, GUI |
| `[visuals]` | avatar, backdrop, battery, caps_lock, clock, date, eye, grid, input, keyboard, layer, now_playing, outputs, palette, placeholder, power, power_status, reveal, status, username, weather |
| `[now_playing]` | **model/CLI done:** include_players, exclude_players. **Missing:** GUI |
| includes/themes | theme lookup and include files are read-only today |

Open: sentinel/runtime validation stays in the backlog until upstream
provides it.
