#!/bin/sh
# Generate aggregate SHA256SUMS for all top-level files in a release dist dir.
# Usage: scripts/release-checksums.sh <dist-dir>
set -eu

DIST=${1:?usage: release-checksums.sh <dist-dir>}
[ -d "$DIST" ] || {
  echo "release-checksums: dist directory missing: $DIST" >&2
  exit 2
}

LIST="$DIST/.SHA256SUMS.list.$$"
OUT="$DIST/.SHA256SUMS.tmp.$$"
trap 'rm -f "$LIST" "$OUT"' EXIT HUP INT TERM

: >"$LIST"
for path in "$DIST"/*; do
  [ -f "$path" ] || continue
  name=${path##*/}
  [ "$name" = "SHA256SUMS" ] && continue
  printf '%s\n' "$name" >>"$LIST"
done
[ -s "$LIST" ] || {
  echo "release-checksums: no files to hash in $DIST" >&2
  exit 1
}
LC_ALL=C sort -o "$LIST" "$LIST"

: >"$OUT"
while IFS= read -r name; do
  (cd "$DIST" && sha256sum "$name") >>"$OUT" || {
    echo "release-checksums: cannot hash $DIST/$name" >&2
    exit 1
  }
done <"$LIST"
chmod 644 "$OUT"
mv "$OUT" "$DIST/SHA256SUMS"
