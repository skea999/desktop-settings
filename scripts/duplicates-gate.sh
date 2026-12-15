#!/bin/sh
# Source clone gate (jscpd, 50 tokens, threshold 0) plus a blocking,
# version-aware duplicate-crate gate for the shipped musl target.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

DUP=$ROOT/$RUN_DIR/duplicates
REPORT=$DUP/dependency-duplicates.txt
ALLOWLIST=$ROOT/scripts/duplicate-crate-allowlist.txt
mkdir -p "$DUP"

STATUS=0
step() { printf '\n==> %s\n' "$*"; }

check_duplicates() {
  _actual=$1
  _allowlist=$2
  _work=$3
  _expected="$_work/expected-rows.txt"
  _actual_names="$_work/actual-names.txt"
  _expected_names="$_work/expected-names.txt"
  _unexpected="$_work/unexpected-rows.txt"
  _missing="$_work/missing-rows.txt"
  _unknown_names="$_work/unknown-names.txt"
  _stale_names="$_work/stale-names.txt"
  _status=0

  if ! awk '
    /^[[:space:]]*#/ || /^[[:space:]]*$/ { next }
    !/^[a-z0-9_-]+ [0-9][^[:space:]]*$/ {
      printf "duplicates: malformed allowlist line %d: %s\n", NR, $0 > "/dev/stderr"
      bad = 1
    }
    END { exit bad ? 1 : 0 }
  ' "$_allowlist"; then
    return 1
  fi

  awk '!/^[[:space:]]*#/ && !/^[[:space:]]*$/ { print $1, $2 }' \
    "$_allowlist" | LC_ALL=C sort -u >"$_expected"
  LC_ALL=C sort -u "$_actual" >"$_work/actual-rows.txt"
  _actual="$_work/actual-rows.txt"
  awk '{ print $1 }' "$_actual" | LC_ALL=C sort -u >"$_actual_names"
  awk '{ print $1 }' "$_expected" | LC_ALL=C sort -u >"$_expected_names"
  LC_ALL=C comm -23 "$_actual" "$_expected" >"$_unexpected"
  LC_ALL=C comm -13 "$_actual" "$_expected" >"$_missing"
  LC_ALL=C comm -23 "$_actual_names" "$_expected_names" >"$_unknown_names"
  LC_ALL=C comm -13 "$_actual_names" "$_expected_names" >"$_stale_names"

  if [ -s "$_unknown_names" ]; then
    while IFS= read -r crate; do
      [ -n "$crate" ] || continue
      echo "duplicates: $crate is duplicated and not in the stack allowlist" >&2
    done <<EOF_UNKNOWN
$(cat "$_unknown_names")
EOF_UNKNOWN
    _status=1
  fi
  if [ -s "$_stale_names" ]; then
    while IFS= read -r crate; do
      [ -n "$crate" ] || continue
      echo "duplicates: allowlist entry $crate is stale; remove it" >&2
    done <<EOF_STALE
$(cat "$_stale_names")
EOF_STALE
    _status=1
  fi
  if [ -s "$_unexpected" ]; then
    while IFS= read -r row; do
      [ -n "$row" ] || continue
      echo "duplicates: version drift: unexpected row '$row'" >&2
    done <<EOF_UNEXPECTED
$(cat "$_unexpected")
EOF_UNEXPECTED
    _status=1
  fi
  if [ -s "$_missing" ]; then
    while IFS= read -r row; do
      [ -n "$row" ] || continue
      echo "duplicates: version drift: allowlist expects '$row' but it is absent" >&2
    done <<EOF_MISSING
$(cat "$_missing")
EOF_MISSING
    _status=1
  fi
  return "$_status"
}

self_test() {
  _st_dir=$(mktemp -d "$DUP/selftest.XXXXXX")
  _st_work="$_st_dir/work"
  mkdir -p "$_st_work"
  cat >"$_st_dir/actual.txt" <<'EOF_ACTUAL'
alpha 1.0.0
alpha 1.1.0
beta 2.0.0
EOF_ACTUAL
  cat >"$_st_dir/good.txt" <<'EOF_GOOD'
alpha 1.0.0
alpha 1.1.0
beta 2.0.0
EOF_GOOD
  cat >"$_st_dir/unknown.txt" <<'EOF_UNKNOWN'
alpha 1.0.0
alpha 1.1.0
EOF_UNKNOWN
  cat >"$_st_dir/stale.txt" <<'EOF_STALE'
alpha 1.0.0
alpha 1.1.0
beta 2.0.0
gamma 3.0.0
EOF_STALE
  cat >"$_st_dir/missing.txt" <<'EOF_MISSING'
alpha 1.0.0
beta 2.0.0
EOF_MISSING
  cat >"$_st_dir/extra.txt" <<'EOF_EXTRA'
alpha 1.0.0
alpha 1.1.0
alpha 1.2.0
beta 2.0.0
EOF_EXTRA
  cat >"$_st_dir/malformed.txt" <<'EOF_MALFORMED'
alpha
EOF_MALFORMED
  _st_fail=0
  if ! check_duplicates "$_st_dir/actual.txt" "$_st_dir/good.txt" "$_st_work" \
    >"$_st_dir/good.out" 2>&1; then
    cat "$_st_dir/good.out" >&2
    echo "duplicates-gate self-test: valid fixture rejected" >&2
    _st_fail=1
  fi
  for case_name in unknown stale missing extra malformed; do
    if check_duplicates "$_st_dir/actual.txt" "$_st_dir/$case_name.txt" \
      "$_st_work" >/dev/null 2>&1; then
      echo "duplicates-gate self-test: $case_name fixture accepted" >&2
      _st_fail=1
    fi
  done
  rm -rf "$_st_dir"
  if [ "$_st_fail" -ne 0 ]; then
    echo "duplicates-gate self-test: FAIL" >&2
    return 1
  fi
  echo "duplicates-gate self-test: PASS"
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
  exit $?
fi

step "source clones (jscpd, 50 tokens, threshold 0)"
if command -v jscpd >/dev/null 2>&1; then
  if ! jscpd --config "$ROOT/.jscpd.json" --output "$DUP/jscpd"; then
    echo "duplicates: source clones found; refactor them, never raise the threshold" >&2
    STATUS=1
  fi
else
  echo "duplicates: jscpd missing (run in the CI image)" >&2
  STATUS=1
fi

step "dependency duplicates (x86_64-unknown-linux-musl)"
TARGET=x86_64-unknown-linux-musl
ACTUAL_ROWS=$DUP/dependency-duplicate-rows.txt
if cargo tree -d --locked --workspace --target "$TARGET" >"$REPORT" 2>&1; then
  grep -oE '^[[:alnum:]_-]+ v[0-9][^ ]*' "$REPORT" |
    sed 's/^\([^ ]*\) v/\1 /' |
    LC_ALL=C sort -u >"$ACTUAL_ROWS" || true
  rows=$(wc -l <"$ACTUAL_ROWS" | tr -d ' ')
  names=$(awk '{ print $1 }' "$ACTUAL_ROWS" | LC_ALL=C sort -u | wc -l | tr -d ' ')
  if [ "$rows" -gt 0 ] && [ "$names" -eq 0 ]; then
    echo "duplicates: cargo tree output no longer parses; fix the gate" >&2
    STATUS=1
  fi
  echo "duplicates: $rows version rows across $names duplicated crates"
  echo "duplicates: report: $RUN_DIR/duplicates/dependency-duplicates.txt"
  if ! check_duplicates "$ACTUAL_ROWS" "$ALLOWLIST" "$DUP"; then
    STATUS=1
  fi
else
  echo "duplicates: cargo tree failed" >&2
  STATUS=1
fi

exit "$STATUS"
