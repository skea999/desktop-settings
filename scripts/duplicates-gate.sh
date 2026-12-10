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

step "dependency duplicates"
if cargo tree -d --locked --workspace >"$REPORT" 2>&1; then
  count=$(grep -cE '^[a-z0-9_-]+ v[0-9]' "$REPORT" || true)
  echo "duplicates: $count duplicate crate versions in the dependency graph"
  echo "duplicates: report: $RUN_DIR/duplicates/dependency-duplicates.txt"
  ALLOWLIST=$ROOT/scripts/duplicate-crate-allowlist.txt
  unknown=0
  while IFS= read -r crate; do
    [ -n "$crate" ] || continue
    if ! grep -qxF "$crate" "$ALLOWLIST"; then
      echo "duplicates: $crate is duplicated and not in the stack allowlist" >&2
      unknown=1
    fi
  done <<EOF_CRATES
$(grep -oE '^[a-z0-9_-]+ v[0-9]' "$REPORT" | sed 's/ v[0-9].*//' | sort -u)
EOF_CRATES
  if [ "$unknown" -ne 0 ]; then
    echo "duplicates: add a justification only for iced/ashell stack crates" >&2
    STATUS=1
  fi
else
  echo "duplicates: cargo tree failed" >&2
  STATUS=1
fi

exit "$STATUS"
