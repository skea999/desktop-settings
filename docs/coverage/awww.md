# awww coverage

Upstream: current awww. Status: **action-only**.

awww has no configuration file. Implemented behavior:

- wallpaper picker and direct path entry;
- canonicalizes the image to an absolute regular file and runs
  `awww img -- <path>`;
- rewrites every matching `awww img` or legacy `swww img` startup entry;
- adds `awww-daemon` and the image entry when missing;
- removal deletes every matching wallpaper and daemon entry;
- CLI `dsctl awww --image` and `--remove`.

Missing: image thumbnails and transition controls. Both are optional UX, not
configuration coverage. The section requires `awww` and `niri`.
