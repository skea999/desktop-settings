#!/bin/sh
# Report upstream parser drift.
#
# Pin integrity is blocking: the remote file at the recorded commit must match
# the recorded sha256. A newer upstream release is reported but does not fail;
# update it deliberately with scripts/upstream-update.sh.
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

STATUS=0
step() { printf '\n==> %s\n' "$*"; }

section() {
  awk -v s="$1" '$0 == "[" s "]" { f = 1; next } /^\[/ { f = 0 } f' UPSTREAM.toml
}

value() {
  section "$1" | sed -n "s/^$2 = \"\(.*\)\"/\1/p" | head -1
}

latest_tag() {
  curl -fsSL "https://api.github.com/repos/$1/releases/latest" 2>/dev/null |
    sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' |
    head -1
}

check_file() {
  component=$1
  owner_repo=$2
  commit=$3
  path=$4
  expected=$5
  url="https://raw.githubusercontent.com/$owner_repo/$commit/$path"

  step "$component: $path at $commit"
  content=$(curl -fsSL "$url" 2>/dev/null || true)
  if [ -z "$content" ]; then
    echo "$component: could not fetch $url" >&2
    STATUS=1
    return
  fi

  actual=$(printf '%s' "$content" | sha256sum | cut -d' ' -f1)
  if [ "$actual" != "$expected" ]; then
    echo "$component: PIN MISMATCH" >&2
    echo "  expected: $expected" >&2
    echo "  actual:   $actual" >&2
    STATUS=1
  else
    echo "$component: pin verified"
  fi
}

ashell_repo=$(value ashell repository)
ashell_commit=$(value ashell commit)
ashell_path=$(value ashell source)
ashell_sha=$(value ashell sha256)
ashell_tag=$(value ashell tag)
ashell_parser=$(value ashell parser)
check_file ashell "${ashell_repo#https://github.com/}" \
  "$ashell_commit" "$ashell_path" "$ashell_sha"

step "ashell parser: $ashell_parser"
if [ -f "$ashell_parser" ]; then
  echo "ashell: derived parser present"
else
  echo "ashell: derived parser missing at $ashell_parser" >&2
  STATUS=1
fi

niri_repo=$(value niri repository)
niri_commit=$(value niri commit)
niri_path=$(value niri manifest)
niri_sha=$(value niri manifest_sha256)
niri_tag=$(value niri tag)
check_file niri "${niri_repo#https://github.com/}" \
  "$niri_commit" "$niri_path" "$niri_sha"

step "newer upstream releases (advisory)"
ashell_latest=$(latest_tag MalpenZibo/ashell || true)
niri_latest=$(latest_tag niri-wm/niri || true)
[ -n "$ashell_latest" ] && echo "ashell latest release: $ashell_latest (pinned $ashell_tag)"
[ -n "$niri_latest" ] && echo "niri latest release: $niri_latest (pinned $niri_tag)"

printf '\n==> upstream-check: %s\n' "$([ "$STATUS" -eq 0 ] && echo PASS || echo FAIL)"
exit "$STATUS"
