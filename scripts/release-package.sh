#!/bin/sh
# Assemble the release tarballs from a release build and git HEAD.
#
# Usage: scripts/release-package.sh <version> [target-dir]
# target-dir defaults to $TARGET or artifacts/target/release.
set -eu
umask 022

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

VERSION=${1:?usage: release-package.sh <version> [target-dir]}
TARGET=${2:-${TARGET:-artifacts/target/release}}
DIST=${DIST_DIR:-dist}
PACKAGE="desktop-settings-${VERSION}-x86_64-linux"
SOURCE_PACKAGE="desktop-settings-${VERSION}-source"
STAGE="${DIST}/${PACKAGE}"
LIST="${DIST}/.release-package-list.$$"
trap 'rm -f "$LIST"' EXIT HUP INT TERM

fail() {
  echo "release-package: $*" >&2
  exit 1
}

for binary in desktop-settings dsctl ashell-validate veila-validate stasis-validate raffi-validate greetd-validate; do
  [ -x "$TARGET/$binary" ] ||
    fail "missing release binary: $TARGET/$binary"
done

rm -rf "$STAGE"
mkdir -p "$STAGE/bin" "$STAGE/libexec" "$STAGE/etc/desktop-settings" \
  "$STAGE/share/applications" \
  "$STAGE/share/icons/hicolor/scalable/apps" \
  "$STAGE/share/man/man1" \
  "$STAGE/share/polkit-1/actions"
chmod 755 "$STAGE" "$STAGE/bin" "$STAGE/libexec" "$STAGE/etc" "$STAGE/etc/desktop-settings" "$STAGE/share" \
  "$STAGE/share/applications" "$STAGE/share/icons" \
  "$STAGE/share/icons/hicolor" "$STAGE/share/icons/hicolor/scalable" \
  "$STAGE/share/icons/hicolor/scalable/apps" "$STAGE/share/man" \
  "$STAGE/share/man/man1" "$STAGE/share/polkit-1" \
  "$STAGE/share/polkit-1/actions"
install -m755 "$TARGET/desktop-settings" "$STAGE/bin/"
install -m755 "$TARGET/dsctl" "$STAGE/bin/"
install -m755 "$TARGET/dsctl" "$STAGE/libexec/desktop-settings-privileged"
install -m755 "$TARGET/ashell-validate" "$STAGE/bin/"
install -m755 "$TARGET/veila-validate" "$STAGE/bin/"
install -m755 "$TARGET/stasis-validate" "$STAGE/bin/"
install -m755 "$TARGET/raffi-validate" "$STAGE/bin/"
install -m755 "$TARGET/greetd-validate" "$STAGE/bin/"
install -m644 assets/desktop-settings.desktop "$STAGE/share/applications/"
install -m644 assets/desktop-settings.svg \
  "$STAGE/share/icons/hicolor/scalable/apps/desktop-settings.svg"
install -m644 man/dsctl.1 "$STAGE/share/man/man1/dsctl.1"
install -m644 assets/org.desktop-settings.policy \
  "$STAGE/share/polkit-1/actions/"
install -m644 assets/desktop-settings-config.yaml \
  "$STAGE/etc/desktop-settings/config.yaml"
install -m644 README.md LICENSE NOTICE UPSTREAM.toml "$STAGE/"
if ! sh scripts/third-party-notices.sh "$STAGE/THIRD-PARTY-NOTICES.md"; then
  fail "third-party notice generation failed"
fi
if ! grep -q '^## License texts$' "$STAGE/THIRD-PARTY-NOTICES.md" ||
  ! grep -qF "### License text \`sha256:" "$STAGE/THIRD-PARTY-NOTICES.md"; then
  fail "third-party notices missing full license texts"
fi
chmod 644 "$STAGE/THIRD-PARTY-NOTICES.md"
cp "$STAGE/THIRD-PARTY-NOTICES.md" \
  "$DIST/desktop-settings-${VERSION}-third-party-notices.md"
chmod 644 "$DIST/desktop-settings-${VERSION}-third-party-notices.md"

for required in \
  bin/desktop-settings bin/dsctl bin/ashell-validate \
  bin/veila-validate bin/stasis-validate bin/raffi-validate bin/greetd-validate \
  libexec/desktop-settings-privileged \
  share/applications/desktop-settings.desktop \
  share/icons/hicolor/scalable/apps/desktop-settings.svg \
  share/man/man1/dsctl.1 \
  share/polkit-1/actions/org.desktop-settings.policy \
  etc/desktop-settings/config.yaml \
  README.md LICENSE NOTICE UPSTREAM.toml THIRD-PARTY-NOTICES.md; do
  [ -f "$STAGE/$required" ] || fail "staged file missing: $required"
done

if [ "$(uname -m)" = "x86_64" ]; then
  for binary in desktop-settings dsctl ashell-validate veila-validate stasis-validate raffi-validate greetd-validate; do
    output=$("$STAGE/bin/$binary" --version)
    case "$output" in
    *"$VERSION"*) ;;
    *) fail "$binary --version did not report $VERSION: $output" ;;
    esac
  done
fi

TARBALL="${DIST}/${PACKAGE}.tar.gz"
tar --sort=name --mtime='@0' --owner=0 --group=0 --numeric-owner \
  --use-compress-program='gzip -n' \
  -C "$DIST" -cf "$TARBALL" "$PACKAGE"
(cd "$DIST" && sha256sum "${PACKAGE}.tar.gz" >"${PACKAGE}.tar.gz.sha256")
for entry in \
  "$PACKAGE/NOTICE" "$PACKAGE/UPSTREAM.toml" \
  "$PACKAGE/THIRD-PARTY-NOTICES.md" \
  "$PACKAGE/etc/desktop-settings/config.yaml" \
  "$PACKAGE/share/man/man1/dsctl.1" \
  "$PACKAGE/bin/desktop-settings" "$PACKAGE/bin/dsctl" \
  "$PACKAGE/bin/ashell-validate" "$PACKAGE/bin/veila-validate" \
  "$PACKAGE/bin/stasis-validate" "$PACKAGE/bin/raffi-validate" \
  "$PACKAGE/bin/greetd-validate"; do
  tar -tzf "$TARBALL" | grep -qx "$entry" ||
    fail "tarball missing $entry"
done

# Verify every member is root-owned and has the intended fixed mode.
tar --numeric-owner -tvzf "$TARBALL" >"$LIST" ||
  fail "cannot list binary tarball"
awk -v pkg="$PACKAGE" '
  function bad(message) {
    print "release-package: " message > "/dev/stderr"
    failed = 1
  }
  function expected_mode(path) {
    if (path == pkg "/bin/desktop-settings" ||
        path == pkg "/bin/dsctl" ||
        path == pkg "/bin/ashell-validate" ||
        path == pkg "/bin/veila-validate" ||
        path == pkg "/bin/stasis-validate" ||
        path == pkg "/bin/raffi-validate" ||
        path == pkg "/bin/greetd-validate" ||
        path == pkg "/libexec/desktop-settings-privileged")
      return "-rwxr-xr-x"
    if (path == pkg "/etc/desktop-settings/config.yaml")
      return "-rw-r--r--"
    if (path == pkg "/share/polkit-1/actions/org.desktop-settings.policy" ||
        path == pkg "/share/applications/desktop-settings.desktop" ||
        path == pkg "/share/icons/hicolor/scalable/apps/desktop-settings.svg" ||
        path == pkg "/share/man/man1/dsctl.1" ||
        path == pkg "/README.md" ||
        path == pkg "/LICENSE" ||
        path == pkg "/NOTICE" ||
        path == pkg "/THIRD-PARTY-NOTICES.md" ||
        path == pkg "/UPSTREAM.toml")
      return "-rw-r--r--"
    return ""
  }
  BEGIN {
    required[1] = pkg "/bin/desktop-settings"
    required[2] = pkg "/bin/dsctl"
    required[3] = pkg "/bin/ashell-validate"
    required[4] = pkg "/bin/veila-validate"
    required[5] = pkg "/bin/stasis-validate"
    required[6] = pkg "/libexec/desktop-settings-privileged"
    required[7] = pkg "/share/polkit-1/actions/org.desktop-settings.policy"
    required[8] = pkg "/README.md"
    required[9] = pkg "/LICENSE"
    required[10] = pkg "/NOTICE"
    required[11] = pkg "/THIRD-PARTY-NOTICES.md"
    required[12] = pkg "/share/man/man1/dsctl.1"
    required[13] = pkg "/UPSTREAM.toml"
    required[14] = pkg "/etc/desktop-settings/config.yaml"
    required[15] = pkg "/bin/raffi-validate"
    required[16] = pkg "/bin/greetd-validate"
    required_count = 16
  }
  {
    mode = $1
    owner = $2
    path = $6
    if (owner != "0/0")
      bad("binary tarball member is not UID/GID 0: " owner " " path)
    if (mode == "drwxr-xr-x")
      next
    if (mode != "-rw-r--r--" && mode != "-rwxr-xr-x") {
      bad("unexpected binary tarball mode " mode " " path)
      next
    }
    want = expected_mode(path)
    if (want == "")
      bad("unexpected binary tarball member: " path)
    else if (mode != want)
      bad("wrong mode for " path ": " mode " (expected " want ")")
    seen[path] = 1
  }
  END {
    for (i = 1; i <= required_count; i++)
      if (!(required[i] in seen))
        bad("missing binary tarball member: " required[i])
    exit failed ? 1 : 0
  }
' "$LIST" || fail "binary tarball ownership/mode assertions failed"

SOURCE_TARBALL="${DIST}/${SOURCE_PACKAGE}.tar.gz"
git -c tar.umask=0022 archive --worktree-attributes --format=tar.gz \
  --prefix="desktop-settings-${VERSION}/" \
  -o "$SOURCE_TARBALL" HEAD
(cd "$DIST" && sha256sum "${SOURCE_PACKAGE}.tar.gz" \
  >"${SOURCE_PACKAGE}.tar.gz.sha256")
source_prefix="desktop-settings-${VERSION}"
for entry in \
  "$source_prefix/Cargo.toml" "$source_prefix/NOTICE" \
  "$source_prefix/UPSTREAM.toml" \
  "$source_prefix/src/ashell-validate/config.rs" \
  "$source_prefix/src/veila-validate/lib.rs" \
  "$source_prefix/src/stasis-validate/lib.rs" \
  "$source_prefix/src/raffi-validate/lib.rs" \
  "$source_prefix/src/raffi-validate/raffi-schema.json" \
  "$source_prefix/src/greetd-validate/lib.rs"; do
  tar -tzf "$SOURCE_TARBALL" | grep -qx "$entry" ||
    fail "source tarball missing $entry"
done

tar --numeric-owner -tvzf "$SOURCE_TARBALL" >"$LIST" ||
  fail "cannot list source tarball"
awk -v prefix="$source_prefix" '
  function bad(message) {
    print "release-package: " message > "/dev/stderr"
    failed = 1
  }
  {
    mode = $1
    owner = $2
    path = $6
    if (owner != "0/0")
      bad("source tarball member is not UID/GID 0: " owner " " path)
    if (mode != "drwxr-xr-x" && mode != "-rw-r--r--" &&
        mode != "-rwxr-xr-x")
      bad("unexpected source tarball mode " mode " " path)
    if (path == prefix "/skills-lock.json" ||
        path == prefix "/opencode.json" ||
        path == prefix "/.opencode-agents-version" ||
        path == prefix "/.agents" || index(path, prefix "/.agents/") == 1 ||
        path == prefix "/.agent-memory" ||
        index(path, prefix "/.agent-memory/") == 1 ||
        path == prefix "/.opencode" ||
        index(path, prefix "/.opencode/") == 1 ||
        path == prefix "/references" ||
        index(path, prefix "/references/") == 1)
      bad("source tarball contains excluded tooling/reference path: " path)
  }
  END {
    exit failed ? 1 : 0
  }
' "$LIST" || fail "source tarball ownership/mode/export-ignore assertions failed"

rm -rf "$STAGE"
sh scripts/release-checksums.sh "$DIST" ||
  fail "aggregate checksum manifest generation failed"
printf '%s\n' "$PACKAGE"
