#!/bin/sh
set -eu
[ "$1" = "validate" ] || exit 2
[ "$2" = "-c" ] || exit 2
[ -f "$3" ] || exit 2
exit 0
