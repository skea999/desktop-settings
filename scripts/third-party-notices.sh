#!/bin/sh
# Generate a deterministic third-party dependency notice bundle from locked
# Cargo metadata plus each crate's extracted license/copyright files (or .crate
# archive fallback when the registry source directory is absent).
# Usage: scripts/third-party-notices.sh <output.md>
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

OUT=${1:?usage: third-party-notices.sh <output.md>}
command -v cargo >/dev/null 2>&1 || {
  echo "third-party-notices: cargo missing" >&2
  exit 1
}
command -v node >/dev/null 2>&1 || {
  echo "third-party-notices: node missing" >&2
  exit 1
}

mkdir -p "$(dirname "$OUT")" || exit 2
if ! cargo metadata --locked --format-version 1 |
  node "$ROOT/scripts/render-third-party-notices.js" "$OUT"; then
  echo "third-party-notices: generation failed" >&2
  exit 1
fi
chmod 644 "$OUT"
