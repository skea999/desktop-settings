# awww coverage

Upstream: current awww. Status: **action-only**.

awww has no configuration file. Implemented behavior:

- wallpaper picker and direct path entry;
- canonicalizes the image to an absolute regular file and runs
  `awww img -- <path>`;
- rewrites every matching `awww img` or legacy `swww img` startup entry; a
  malformed entry missing its path (such as `awww img`) keeps `img` and gets
  the path appended instead of corrupting the command;
- adds `awww-daemon` and the image entry when missing;
- CLI and GUI validate and persist the Niri entry before running `awww img`;
  validation or external-change failures abort before the runtime update,
  runtime updates still run when the config already records the image, and
  runtime failures after persistence report the partial state clearly;
- removal deletes every matching wallpaper and daemon entry;
- CLI `dsctl awww --image` and `--remove`.

Missing: image thumbnails and transition controls. Both are optional UX, not
configuration coverage. The section requires `awww` and `niri`.
