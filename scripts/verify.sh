#!/bin/sh
# Full verification: static analysis, docs, release build, and binary smoke.
# This is the exact sequence CI runs on push/PR.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

printf '\n==> verify: results in %s\n' "$RUN_DIR"

sh scripts/static-check.sh all
sh scripts/docs-check.sh

printf '\n==> release build\n'
cargo build --release --locked

BIN=$ROOT/artifacts/target/release/desktop-settings
if [ ! -x "$BIN" ]; then
  echo "verify: release binary missing" >&2
  exit 1
fi

for extra in dsctl ashell-validate veila-validate stasis-validate; do
  if [ ! -x "$ROOT/artifacts/target/release/$extra" ]; then
    echo "verify: release binary missing: $extra" >&2
    exit 1
  fi
done

printf '\n==> binary smoke\n'
"$BIN" --version
"$ROOT/artifacts/target/release/dsctl" --version
"$ROOT/artifacts/target/release/ashell-validate" --version
"$ROOT/artifacts/target/release/veila-validate" --version
"$ROOT/artifacts/target/release/stasis-validate" --version
file "$BIN"
SELF_CONTAINED="$RUSTUP_HOME/toolchains/1.89.0-x86_64-unknown-linux-musl/lib/rustlib/x86_64-unknown-linux-musl/lib/self-contained"
if ! cmp -s /usr/lib/libc.a "$SELF_CONTAINED/libc.a"; then
  echo "verify: rust musl sysroot libc.a is not the system musl 1.2.6 archive" >&2
  exit 1
fi
if ! strings "$SELF_CONTAINED/libc.a" | grep -q 'musl/src/musl-1\.2\.6' ||
  strings "$SELF_CONTAINED/libc.a" | grep -q 'musl/src/musl-1\.2\.3'; then
  echo "verify: rust musl sysroot does not contain system musl 1.2.6" >&2
  exit 1
fi
if ldd "$BIN" 2>&1 | grep -q 'not found'; then
  echo "verify: missing shared library" >&2
  ldd "$BIN" >&2
  exit 1
fi

printf '\n==> package smoke\n'
VERSION=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)
sh scripts/release-package-smoke.sh "$VERSION"

printf '\n==> verify: PASS\n'
