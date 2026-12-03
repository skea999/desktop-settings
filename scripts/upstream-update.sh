#!/bin/sh
# Deliberately update an upstream pin.
#
# Usage: scripts/upstream-update.sh ashell|niri <tag>
#
# The ashell vendoring and parser patch land in Phase 2. Until then this script
# refuses to change pins silently.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: $0 ashell|niri <tag>" >&2
  exit 2
fi

case "$1" in
ashell)
  echo "upstream-update: ashell vendoring is Phase 2; update vendor/ and patches/ together" >&2
  exit 2
  ;;
niri)
  echo "upstream-update: update UPSTREAM.toml and the documented target together" >&2
  exit 2
  ;;
*)
  echo "unknown component: $1" >&2
  exit 2
  ;;
esac
