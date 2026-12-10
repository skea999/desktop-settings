#!/bin/sh
# Source clone gate (jscpd, 50 tokens, threshold 0) plus a blocking
# duplicate-crate gate for the shipped musl target.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

DUP=$ROOT/$RUN_DIR/duplicates
REPORT=$DUP/dependency-duplicates.txt
mkdir -p "$DUP"

STATUS=0
step() { printf '\n==> %s\n' "$*"; }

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
NAMES=$DUP/dependency-duplicate-names.txt
ALLOWED=$DUP/dependency-duplicate-allowed.txt
if cargo tree -d --locked --workspace --target "$TARGET" >"$REPORT" 2>&1; then
  rows=$(grep -cE '^[[:alnum:]_-]+ v[0-9]' "$REPORT" || true)
  grep -oE '^[[:alnum:]_-]+ v[0-9]' "$REPORT" | sed 's/ v[0-9].*//' | sort -u >"$NAMES"
  grep -v '^#' "$ROOT/scripts/duplicate-crate-allowlist.txt" | sed '/^$/d' | sort -u >"$ALLOWED"
  names=$(wc -l <"$NAMES" | tr -d ' ')
  if [ "$rows" -gt 0 ] && [ "$names" -eq 0 ]; then
    echo "duplicates: cargo tree output no longer parses; fix the gate" >&2
    STATUS=1
  fi
  echo "duplicates: $rows version rows across $names duplicated crates"
  echo "duplicates: report: $RUN_DIR/duplicates/dependency-duplicates.txt"
  unknown=$(comm -23 "$NAMES" "$ALLOWED")
  stale=$(comm -13 "$NAMES" "$ALLOWED")
  if [ -n "$unknown" ]; then
    for crate in $unknown; do
      echo "duplicates: $crate is duplicated and not in the stack allowlist" >&2
    done
    STATUS=1
  fi
  if [ -n "$stale" ]; then
    for crate in $stale; do
      echo "duplicates: allowlist entry $crate is stale; remove it" >&2
    done
    STATUS=1
  fi
else
  echo "duplicates: cargo tree failed" >&2
  STATUS=1
fi

exit "$STATUS"
