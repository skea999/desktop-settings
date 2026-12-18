#!/bin/sh
# Print sorted crate directory names for every Cargo.toml workspace member.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

[ -f Cargo.toml ] || {
  echo "workspace-crates: Cargo.toml missing" >&2
  exit 2
}

names=$(awk '
  /^\[workspace\]/ { in_workspace = 1; next }
  /^\[/ { in_workspace = 0 }
  in_workspace && /^members[[:space:]]*=/ { in_members = 1 }
  in_members {
    line = $0
    while (match(line, /"[^"]+"/)) {
      member = substr(line, RSTART + 1, RLENGTH - 2)
      count = split(member, parts, "/")
      print parts[count]
      line = substr(line, RSTART + RLENGTH)
    }
    if (index($0, "]") > 0) in_members = 0
  }
' Cargo.toml | LC_ALL=C sort)

[ -n "$names" ] || {
  echo "workspace-crates: no workspace members found" >&2
  exit 1
}
printf '%s\n' "$names"
