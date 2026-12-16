#!/bin/sh
# Blocking advisory-review deadline gate.
# Advisory scans remain report-only per user policy; this check only fails
# when deny.toml's Review-by date has passed without review.
# Usage: scripts/advisory-review-check.sh [--deny-file PATH] [--today DATE]
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

DENY_FILE="deny.toml"
TODAY=""
SELF_TEST=0
while [ "$#" -gt 0 ]; do
  case "$1" in
  --self-test)
    SELF_TEST=1
    shift
    ;;
  --deny-file)
    DENY_FILE=$2
    shift 2
    ;;
  --today)
    TODAY=$2
    shift 2
    ;;
  *)
    echo "advisory-review-check: unknown argument $1" >&2
    exit 2
    ;;
  esac
done

fail() {
  echo "advisory-review-check: $*" >&2
  exit 1
}

valid_date() {
  case "$1" in
  [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]) ;;
  *) return 1 ;;
  esac
  norm=$(date -u -d "$1" +%Y-%m-%d 2>/dev/null) || return 1
  [ "$norm" = "$1" ]
}

check() {
  deny_file=$1
  today=$2
  [ -f "$deny_file" ] || fail "missing deny file: $deny_file"
  review_by=$(sed -n 's/^[[:space:]]*# Review-by: \([0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]\)[[:space:]]*$/\1/p' "$deny_file" | head -1)
  [ -n "$review_by" ] ||
    fail "missing '# Review-by: YYYY-MM-DD' in $deny_file"
  valid_date "$review_by" || fail "invalid Review-by date: $review_by"
  valid_date "$today" || fail "invalid today date: $today"
  if awk -v today="$today" -v by="$review_by" 'BEGIN { exit !(today > by) }'; then
    fail "advisory review overdue: today=$today review-by=$review_by; review deny.toml advisories and update the date"
  fi
  if ! grep -qE '^[[:space:]]*# Reviewed: [0-9]{4}-[0-9]{2}-[0-9]{2}[[:space:]]*$' "$deny_file"; then
    fail "missing '# Reviewed: YYYY-MM-DD' in $deny_file"
  fi
  printf 'advisory-review-check: PASS (today=%s review-by=%s)\n' \
    "$today" "$review_by"
}

self_test() {
  work="$ROOT/artifacts/advisory-review/self-test.$$"
  rm -rf "$work"
  mkdir -p "$work" || {
    echo "advisory-review-check self-test: cannot create temp dir" >&2
    return 2
  }
  chmod 700 "$work" 2>/dev/null || true
  fixture="$work/deny.toml"
  printf '# Reviewed: 2026-12-16\n# Review-by: 2027-06-15\n' >"$fixture"
  status=0
  if ! sh "$0" --deny-file "$fixture" --today 2027-06-15 >/dev/null 2>&1; then
    echo "advisory-review-check self-test: review-by date was rejected" >&2
    status=1
  fi
  if sh "$0" --deny-file "$fixture" --today 2027-06-16 >/dev/null 2>&1; then
    echo "advisory-review-check self-test: elapsed review-by date passed" >&2
    status=1
  fi
  printf '# Review-by: 2027-06-15\n' >"$fixture"
  if sh "$0" --deny-file "$fixture" --today 2026-12-16 >/dev/null 2>&1; then
    echo "advisory-review-check self-test: missing Reviewed date passed" >&2
    status=1
  fi
  printf '# Reviewed: 2026-12-16\n# Review-by: 2027-02-30\n' >"$fixture"
  if sh "$0" --deny-file "$fixture" --today 2026-12-16 >/dev/null 2>&1; then
    echo "advisory-review-check self-test: invalid date passed" >&2
    status=1
  fi
  printf '# Reviewed: 2026-12-16\n# Review-by: 2027-06-15\n' >"$fixture"
  if sh "$0" --deny-file "$fixture" --today not-a-date >/dev/null 2>&1; then
    echo "advisory-review-check self-test: invalid today passed" >&2
    status=1
  fi
  rm -rf "$work"
  if [ "$status" -ne 0 ]; then
    echo "advisory-review-check self-test: FAIL" >&2
    return 1
  fi
  echo "advisory-review-check self-test: PASS"
}

if [ "$SELF_TEST" -eq 1 ]; then
  self_test
  exit $?
fi

if [ -z "$TODAY" ]; then
  TODAY=$(date -u +%Y-%m-%d) || fail "cannot read current date"
fi
check "$DENY_FILE" "$TODAY"
