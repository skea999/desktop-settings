#!/bin/sh
# Assemble the release tarball from a release build.
#
# Usage: scripts/release-package.sh <version> [target-dir]
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

VERSION=${1:?usage: release-package.sh <version> [target-dir]}
TARGET=${2:-artifacts/target/release}
DIST=${DIST_DIR:-dist}
PACKAGE="desktop-settings-${VERSION}-x86_64-linux"
STAGE="${DIST}/${PACKAGE}"

if [ ! -x "$TARGET/desktop-settings" ]; then
  echo "release-package: missing release binary: $TARGET/desktop-settings" >&2
  exit 1
fi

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
install -m644 README.md LICENSE "$STAGE/"

tar -C "$DIST" -czf "${DIST}/${PACKAGE}.tar.gz" "$PACKAGE"
(cd "$DIST" && sha256sum "${PACKAGE}.tar.gz" >"${PACKAGE}.tar.gz.sha256")
printf '%s\n' "$PACKAGE"
