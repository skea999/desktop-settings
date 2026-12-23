#!/bin/sh
# Full verification: static analysis, docs, release build, and binary smoke.
# This is the exact sequence CI runs on push/PR.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

printf '\n==> verify: results in %s\n' "$RUN_DIR"

printf '\n==> niri version\n'
if ! command -v niri >/dev/null 2>&1; then
  echo "verify: niri missing from PATH" >&2
  exit 1
fi
niri_version=$(niri --version)
case "$niri_version" in
"niri 25.11" | "niri 25.11 "*) ;;
*)
  echo "verify: expected niri 25.11 (Alpine 25.11-r2), got: $niri_version" >&2
  exit 1
  ;;
esac

sh scripts/static-check.sh all
sh scripts/docs-check.sh

printf '\n==> release build\n'
# Relink from a clean release target so binaries linked against an older
# bundled musl sysroot cannot survive cargo's fingerprint cache.
cargo clean --release
cargo build --release --locked

RELEASE_DIR=$ROOT/artifacts/target/release
for binary in desktop-settings dsctl ashell-validate veila-validate stasis-validate raffi-validate greetd-validate; do
  if [ ! -x "$RELEASE_DIR/$binary" ]; then
    echo "verify: release binary missing: $binary" >&2
    exit 1
  fi
done

printf '\n==> binary smoke\n'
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
for binary in desktop-settings dsctl ashell-validate veila-validate stasis-validate raffi-validate greetd-validate; do
  path="$RELEASE_DIR/$binary"
  "$path" --version
  printf '%s: ' "$binary"
  file "$path"
  case "$(file "$path")" in
  *"static-pie linked"* | *"pie executable"*"statically linked"* | *"statically linked"*"pie executable"*) ;;
  *)
    echo "verify: $binary is not a static-pie executable" >&2
    exit 1
    ;;
  esac
  musl_refs=$(strings "$path" | grep -Eo 'musl/src/musl-[0-9][0-9.]*' | sort -u || true)
  if printf '%s\n' "$musl_refs" | grep -qx 'musl/src/musl-1\.2\.3'; then
    echo "verify: $binary references old musl 1.2.3" >&2
    exit 1
  fi
  if [ -n "$musl_refs" ] && [ "$musl_refs" != "musl/src/musl-1.2.6" ]; then
    echo "verify: $binary references unexpected musl: $musl_refs" >&2
    exit 1
  fi
  if ldd "$path" 2>&1 | grep -q 'not found'; then
    echo "verify: missing shared library in $binary" >&2
    ldd "$path" >&2
    exit 1
  fi
done

printf '\n==> package smoke\n'
VERSION=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)
sh scripts/release-package-smoke.sh "$VERSION"

printf '\n==> verify: PASS\n'
