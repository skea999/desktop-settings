#!/bin/sh
# Deliberately update an upstream pin.
#
# Usage: scripts/upstream-update.sh ashell|niri <tag>
#
# Pins are never changed silently. The ashell parser is derived in
# src/ashell-validate/config.rs; there is no vendored copy or patch series.
set -eu

if [ "$#" -ne 2 ]; then
  echo "usage: $0 ashell|niri <tag>" >&2
  exit 2
fi

case "$1" in
ashell)
  echo "upstream-update: update UPSTREAM.toml (tag, version, commit, sha256), then review src/ashell-validate/config.rs against upstream src/config.rs" >&2
  exit 2
  ;;
niri)
  echo "upstream-update: update UPSTREAM.toml and diff managed niri-config declarations before committing" >&2
  exit 2
  ;;
*)
  echo "unknown component: $1" >&2
  exit 2
  ;;
esac
