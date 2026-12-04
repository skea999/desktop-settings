#!/bin/sh
set -eu
[ -f "$1" ] || exit 2
[ "${2:-}" = "--json" ] || exit 2
[ "$(stat -c %a "$1")" = "600" ] || exit 2
[ "$(stat -c %a "$(dirname "$1")")" = "700" ] || exit 2
printf '{"valid":true,"errors":[],"warnings":[]}\n'
