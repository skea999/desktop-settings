#!/bin/sh
# Smoke-test release tarball assembly, extracted modes, and archive exclusions.
# Usage: scripts/release-package-smoke.sh [version]
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

VERSION=${1:-$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)}
[ -n "$VERSION" ] || {
  echo "release-package-smoke: cannot read version" >&2
  exit 1
}

fail() {
  echo "release-package-smoke: $*" >&2
  exit 1
}

WORK="$ROOT/$RUN_DIR/package-smoke"
DIST="$WORK/dist"
EXTRACT="$WORK/extract"
rm -rf "$WORK"
mkdir -p "$DIST" "$EXTRACT"
chmod 700 "$WORK" "$DIST" "$EXTRACT"

DIST_DIR="$DIST" sh scripts/release-package.sh "$VERSION" >/dev/null ||
  fail "release-package.sh failed"

PACKAGE="desktop-settings-${VERSION}-x86_64-linux"
SOURCE_PACKAGE="desktop-settings-${VERSION}-source"
TARBALL="$DIST/$PACKAGE.tar.gz"
SOURCE_TARBALL="$DIST/$SOURCE_PACKAGE.tar.gz"

for file in "$TARBALL" "$TARBALL.sha256" "$SOURCE_TARBALL" \
  "$SOURCE_TARBALL.sha256"; do
  [ -f "$file" ] || fail "missing release asset: $file"
done
NOTICE_ASSET="$DIST/desktop-settings-${VERSION}-third-party-notices.md"
[ -f "$NOTICE_ASSET" ] || fail "missing third-party notices asset: $NOTICE_ASSET"
grep -q '^| Crate | Version | License | Copyright | Repository |$' "$NOTICE_ASSET" ||
  fail "third-party notices header missing"
grep -q '^| ' "$NOTICE_ASSET" || fail "third-party notices rows missing"

(cd "$DIST" && sha256sum -c "$PACKAGE.tar.gz.sha256" >/dev/null) ||
  fail "binary tarball checksum mismatch"
(cd "$DIST" && sha256sum -c "$SOURCE_PACKAGE.tar.gz.sha256" >/dev/null) ||
  fail "source tarball checksum mismatch"

tar --no-same-owner -xzf "$TARBALL" -C "$EXTRACT"
PKG="$EXTRACT/$PACKAGE"
[ -d "$PKG" ] || fail "extracted package directory missing: $PKG"

expect_mode() {
  actual=$(stat -c '%a' "$1")
  [ "$actual" = "$2" ] ||
    fail "mode $actual != $2 for $1"
}
expect_mode "$PKG/bin/desktop-settings" 755
expect_mode "$PKG/bin/dsctl" 755
expect_mode "$PKG/bin/ashell-validate" 755
expect_mode "$PKG/bin/veila-validate" 755
expect_mode "$PKG/bin/stasis-validate" 755
expect_mode "$PKG/libexec/desktop-settings-privileged" 755
expect_mode "$PKG/share/applications/desktop-settings.desktop" 644
expect_mode "$PKG/share/icons/hicolor/scalable/apps/desktop-settings.svg" 644
expect_mode "$PKG/share/polkit-1/actions/org.desktop-settings.policy" 644
expect_mode "$PKG/README.md" 644
expect_mode "$PKG/LICENSE" 644
expect_mode "$PKG/NOTICE" 644
expect_mode "$PKG/UPSTREAM.toml" 644
expect_mode "$PKG/THIRD-PARTY-NOTICES.md" 644

cmp -s "$PKG/bin/dsctl" "$PKG/libexec/desktop-settings-privileged" ||
  fail "privileged helper copy differs from dsctl"

for binary in desktop-settings dsctl ashell-validate veila-validate stasis-validate; do
  output=$("$PKG/bin/$binary" --version)
  case "$output" in
  *"$VERSION"*) ;;
  *) fail "$binary --version did not report $VERSION: $output" ;;
  esac
done

VEILA_VALID="$WORK/veila-valid.toml"
printf 'theme = "default"\n[background]\nmode = "solid"\ncolor = "#102030"\n' >"$VEILA_VALID"
"$PKG/bin/veila-validate" "$VEILA_VALID" --json >/dev/null ||
  fail "packaged veila-validate rejected valid fixture"
printf '[background]\nmode = "bad"\n' >"$WORK/veila-invalid.toml"
if "$PKG/bin/veila-validate" "$WORK/veila-invalid.toml" >/dev/null 2>&1; then
  fail "packaged veila-validate accepted invalid fixture"
fi
STASIS_VALID="$WORK/stasis-valid.rune"
printf 'default:\n  debounce_seconds 5\nend\n' >"$STASIS_VALID"
"$PKG/bin/stasis-validate" "$STASIS_VALID" --json >/dev/null ||
  fail "packaged stasis-validate rejected valid fixture"
printf 'default:\n  unknown_key true\nend\n' >"$WORK/stasis-invalid.rune"
if "$PKG/bin/stasis-validate" "$WORK/stasis-invalid.rune" >/dev/null 2>&1; then
  fail "packaged stasis-validate accepted invalid fixture"
fi

if tar -tzf "$SOURCE_TARBALL" |
  grep -Eq "^desktop-settings-${VERSION}/(\.agents|\.agent-memory|\.opencode|\.opencode-agents-version|skills-lock\.json|opencode\.json|references)(/|$)"; then
  fail "source tarball still contains excluded tooling/reference paths"
fi

DIST2="$WORK/dist2"
mkdir -p "$DIST2"
DIST_DIR="$DIST2" sh scripts/release-package.sh "$VERSION" >/dev/null ||
  fail "second release-package.sh run failed"
cmp -s "$TARBALL" "$DIST2/$PACKAGE.tar.gz" ||
  fail "binary tarball is not deterministic"
cmp -s "$NOTICE_ASSET" "$DIST2/desktop-settings-${VERSION}-third-party-notices.md" ||
  fail "third-party notices are not deterministic"

printf '==> release-package-smoke: PASS\n'
