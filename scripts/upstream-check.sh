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

WORK="$ROOT/$RUN_DIR/upstream"
mkdir -p "$WORK" || exit 2

FIXTURE_SHA256="1585104157bacad66f31474c9353298bc25b5a8ed18c4e1114b1bf789adedf2c"
FIXTURE_STRIPPED_SHA256="06539ca24a40bcc418f181bcea532221066ce0b7222780069375c6f832ddd235"

step() { printf '\n==> %s\n' "$*"; }

section() {
  awk -v s="$1" '$0 == "[" s "]" { f = 1; next } /^\[/ { f = 0 } f' UPSTREAM.toml
}

value() {
  section "$1" | sed -n "s/^$2 = \"\(.*\)\"/\1/p" | head -1
}

fetch() {
  # Download to a file so trailing newlines survive; command substitution would
  # strip them and produce false checksum mismatches.
  curl -fsSL -o "$2" "$1" 2>/dev/null
}

hash_file() {
  sha256sum "$1" | cut -d' ' -f1
}

latest_tag() {
  curl -fsSL "https://api.github.com/repos/$1/releases/latest" 2>/dev/null |
    sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' |
    head -1
}

self_test() {
  fixture="$WORK/self-test-fixture.txt"
  printf 'pin-check fixture with trailing newline\n' >"$fixture" || {
    echo "upstream-check self-test: cannot create fixture" >&2
    exit 1
  }
  fetched="$WORK/self-test-download"
  rm -f "$fetched"
  if ! fetch "file://$fixture" "$fetched" || [ ! -s "$fetched" ]; then
    echo "upstream-check self-test: download failed" >&2
    exit 1
  fi
  if ! cmp -s "$fixture" "$fetched"; then
    echo "upstream-check self-test: downloaded bytes changed" >&2
    exit 1
  fi
  actual=$(hash_file "$fetched")
  stripped=$(printf '%s' "$(cat "$fixture")" | sha256sum | cut -d' ' -f1)
  if [ "$actual" != "$FIXTURE_SHA256" ]; then
    echo "upstream-check self-test: file hash mismatch: $actual" >&2
    exit 1
  fi
  if [ "$stripped" != "$FIXTURE_STRIPPED_SHA256" ]; then
    echo "upstream-check self-test: stripped fixture hash mismatch: $stripped" >&2
    exit 1
  fi
  if [ "$actual" = "$stripped" ]; then
    echo "upstream-check self-test: newline-preserving hash equals stripped hash" >&2
    exit 1
  fi
  echo "upstream-check self-test: PASS"
}

case "${1:-}" in
--self-test)
  [ "$#" -eq 1 ] || {
    echo "usage: scripts/upstream-check.sh [--self-test]" >&2
    exit 2
  }
  self_test
  exit 0
  ;;
"")
  [ "$#" -eq 0 ] || {
    echo "usage: scripts/upstream-check.sh [--self-test]" >&2
    exit 2
  }
  ;;
*)
  echo "usage: scripts/upstream-check.sh [--self-test]" >&2
  exit 2
  ;;
esac

STATUS=0

check_file() {
  component=$1
  owner_repo=$2
  commit=$3
  path=$4
  expected=$5
  url="https://raw.githubusercontent.com/$owner_repo/$commit/$path"
  content_file="$WORK/$component-download"

  step "$component: $path at $commit"
  rm -f "$content_file"
  if ! fetch "$url" "$content_file" || [ ! -s "$content_file" ]; then
    echo "$component: could not fetch $url" >&2
    STATUS=1
    return
  fi

  actual=$(hash_file "$content_file")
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
ashell_snapshot=$(value ashell snapshot)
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
[ -n "$ashell_latest" ] && echo "ashell latest release: $ashell_latest (pinned snapshot ${ashell_snapshot:-$ashell_tag}; base tag $ashell_tag)"
[ -n "$niri_latest" ] && echo "niri latest release: $niri_latest (pinned $niri_tag)"

printf '\n==> upstream-check: %s\n' "$([ "$STATUS" -eq 0 ] && echo PASS || echo FAIL)"
exit "$STATUS"
