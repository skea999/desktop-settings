#!/bin/sh
# Assemble the release tarballs from a release build and git HEAD.
#
# Usage: scripts/release-package.sh <version> [target-dir]
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

VERSION=${1:?usage: release-package.sh <version> [target-dir]}
TARGET=${2:-artifacts/target/release}
DIST=${DIST_DIR:-dist}
PACKAGE="desktop-settings-${VERSION}-x86_64-linux"
SOURCE_PACKAGE="desktop-settings-${VERSION}-source"
STAGE="${DIST}/${PACKAGE}"

fail() {
  echo "release-package: $*" >&2
  exit 1
}

for binary in desktop-settings dsctl ashell-validate; do
  [ -x "$TARGET/$binary" ] ||
    fail "missing release binary: $TARGET/$binary"
done

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/libexec" "$STAGE/share/applications" \
  "$STAGE/share/icons/hicolor/scalable/apps" \
  "$STAGE/share/polkit-1/actions"
install -m755 "$TARGET/desktop-settings" "$STAGE/bin/"
install -m755 "$TARGET/dsctl" "$STAGE/bin/"
install -m755 "$TARGET/dsctl" "$STAGE/libexec/desktop-settings-privileged"
install -m755 "$TARGET/ashell-validate" "$STAGE/bin/"
install -m644 assets/desktop-settings.desktop "$STAGE/share/applications/"
install -m644 assets/desktop-settings.svg \
  "$STAGE/share/icons/hicolor/scalable/apps/desktop-settings.svg"
install -m644 assets/org.desktop-settings.policy \
  "$STAGE/share/polkit-1/actions/"
install -m644 README.md LICENSE NOTICE UPSTREAM.toml "$STAGE/"

for required in \
  bin/desktop-settings bin/dsctl bin/ashell-validate \
  libexec/desktop-settings-privileged \
  share/applications/desktop-settings.desktop \
  share/icons/hicolor/scalable/apps/desktop-settings.svg \
  share/polkit-1/actions/org.desktop-settings.policy \
  README.md LICENSE NOTICE UPSTREAM.toml; do
  [ -f "$STAGE/$required" ] || fail "staged file missing: $required"
done

if [ "$(uname -m)" = "x86_64" ]; then
  for binary in desktop-settings dsctl ashell-validate; do
    output=$("$STAGE/bin/$binary" --version)
    case "$output" in
    *"$VERSION"*) ;;
    *) fail "$binary --version did not report $VERSION: $output" ;;
    esac
  done
fi

TARBALL="${DIST}/${PACKAGE}.tar.gz"
tar -C "$DIST" -czf "$TARBALL" "$PACKAGE"
(cd "$DIST" && sha256sum "${PACKAGE}.tar.gz" >"${PACKAGE}.tar.gz.sha256")
for entry in \
  "$PACKAGE/NOTICE" "$PACKAGE/UPSTREAM.toml" \
  "$PACKAGE/bin/desktop-settings" "$PACKAGE/bin/dsctl" \
  "$PACKAGE/bin/ashell-validate"; do
  tar -tzf "$TARBALL" | grep -qx "$entry" ||
    fail "tarball missing $entry"
done

SOURCE_TARBALL="${DIST}/${SOURCE_PACKAGE}.tar.gz"
git archive --format=tar.gz \
  --prefix="desktop-settings-${VERSION}/" \
  -o "$SOURCE_TARBALL" HEAD
(cd "$DIST" && sha256sum "${SOURCE_PACKAGE}.tar.gz" \
  >"${SOURCE_PACKAGE}.tar.gz.sha256")
source_prefix="desktop-settings-${VERSION}"
for entry in \
  "$source_prefix/Cargo.toml" "$source_prefix/NOTICE" \
  "$source_prefix/UPSTREAM.toml" \
  "$source_prefix/src/ashell-validate/config.rs"; do
  tar -tzf "$SOURCE_TARBALL" | grep -qx "$entry" ||
    fail "source tarball missing $entry"
done

rm -rf "$STAGE"
printf '%s\n' "$PACKAGE"
