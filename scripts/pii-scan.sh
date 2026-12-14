#!/bin/sh
# PII scan: email addresses and phone-like numbers in tracked files.
# Scope: email + phone only. Names, postal addresses, and cities are not
# detected; do not claim otherwise.
# Known false positives go in .info-scan-allow as exact path:line entries.
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

EMAIL='[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'
PHONE='(\+[1-9][0-9 .()_-]{7,}[0-9]|\([0-9]{2,4}\)[ .-]?[0-9]{3,4}[ .-][0-9]{3,4}|[0-9]{3}[ .-][0-9]{3}[ .-][0-9]{4})'
ALLOW_FILE=.info-scan-allow
GIT_EMAIL=$(git config user.email 2>/dev/null || true)
FINDINGS=$(mktemp) || exit 2
trap 'rm -f "$FINDINGS"' EXIT

allowed() {
  file=$1
  line=$2
  [ -f "$ALLOW_FILE" ] || return 1
  awk -v entry="${file}:${line}" '
    index($0, entry) == 1 {
      rest = substr($0, length(entry) + 1)
      if (rest == "" || rest ~ /^[[:space:]]/) found = 1
    }
    END { exit(found ? 0 : 1) }
  ' "$ALLOW_FILE"
}

scan_file() {
  file=$1
  [ -f "$file" ] || return 0
  grep -Iq . "$file" 2>/dev/null || return 0
  matches=$(grep -nE -- "$EMAIL|$PHONE" "$file" 2>/dev/null || true)
  [ -n "$matches" ] || return 0
  while IFS= read -r match; do
    [ -n "$match" ] || continue
    if [ -n "$GIT_EMAIL" ]; then
      case "$match" in
      *"$GIT_EMAIL"*) continue ;;
      esac
    fi
    case "$match" in
    *"@users.noreply.github.com"* | *"@example.com"* | *"@example.org"*)
      continue
      ;;
    esac
    line=${match%%:*}
    allowed "$file" "$line" && continue
    printf '%s:%s\n' "$file" "$match" >>"$FINDINGS"
  done <<EOF_MATCHES
$matches
EOF_MATCHES
}

run_scan() {
  root=$1
  only=$2
  if [ -n "$only" ]; then
    scan_file "$root/$only"
    return
  fi
  for file in $(git ls-files); do
    case "$file" in
    .agents/* | .opencode/* | references/* | artifacts/* | target/* | Cargo.lock | *.lock | *.min.js)
      continue
      ;;
    esac
    scan_file "$file"
  done
}

self_test() {
  tmp=$(mktemp -d)
  printf 'contact: alice@%s\nphone: 555-%s\n' 'example.net' '123-4567' >"$tmp/dirty.txt"
  printf 'contact: test@example.com\nversion 1.2.3\n' >"$tmp/clean.txt"
  if sh "$0" --scan-root "$tmp" >/dev/null 2>&1; then
    echo "pii-scan self-test: dirty sample was not detected" >&2
    rm -rf "$tmp"
    return 1
  fi
  if ! sh "$0" --scan-root "$tmp" --only clean.txt >/dev/null 2>&1; then
    echo "pii-scan self-test: clean sample was rejected" >&2
    rm -rf "$tmp"
    return 1
  fi
  rm -rf "$tmp"
  echo "pii-scan self-test: PASS"
}

case "${1:-}" in
--self-test)
  self_test
  exit $?
  ;;
esac

SCAN_ROOT=""
ONLY=""
while [ "$#" -gt 0 ]; do
  case "$1" in
  --scan-root)
    SCAN_ROOT=$2
    shift 2
    ;;
  --only)
    ONLY=$2
    shift 2
    ;;
  *)
    echo "pii-scan: unknown argument $1" >&2
    exit 2
    ;;
  esac
done

if [ -n "$SCAN_ROOT" ]; then
  for file in "$SCAN_ROOT"/*; do
    [ -f "$file" ] || continue
    if [ -n "$ONLY" ] && [ "$(basename "$file")" != "$ONLY" ]; then
      continue
    fi
    scan_file "$file"
  done
else
  run_scan "$ROOT" ""
fi

if [ -s "$FINDINGS" ]; then
  echo "pii-scan: findings:" >&2
  cat "$FINDINGS" >&2
  echo "pii-scan: remove PII or allowlist an exact path:line" >&2
  exit 1
fi
echo "pii-scan: PASS"
