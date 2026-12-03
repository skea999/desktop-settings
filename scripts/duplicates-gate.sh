#!/bin/sh
# Source clone gate (jscpd, 50 tokens, threshold 0) plus a dependency
# duplicate report. The report is informational; the source gate is blocking.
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

step "dependency duplicates (report)"
if cargo tree -d --locked --workspace >"$REPORT" 2>&1; then
  count=$(grep -cE '^[a-z0-9_-]+ v[0-9]' "$REPORT" || true)
  echo "duplicates: $count duplicate crate versions in the dependency graph"
  echo "duplicates: report: $RUN_DIR/duplicates/dependency-duplicates.txt"
else
  echo "duplicates: cargo tree failed" >&2
  STATUS=1
fi

exit "$STATUS"
