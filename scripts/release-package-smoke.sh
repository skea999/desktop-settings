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
  "$SOURCE_TARBALL.sha256" "$DIST/SHA256SUMS"; do
  [ -f "$file" ] || fail "missing release asset: $file"
done
NOTICE_ASSET="$DIST/desktop-settings-${VERSION}-third-party-notices.md"
[ -f "$NOTICE_ASSET" ] || fail "missing third-party notices asset: $NOTICE_ASSET"
grep -q '^| Crate | Version | License | Copyright | Repository |$' "$NOTICE_ASSET" ||
  fail "third-party notices header missing"
grep -q '^| ' "$NOTICE_ASSET" || fail "third-party notices rows missing"
grep -q '^## Standard license fallbacks$' "$NOTICE_ASSET" ||
  fail "third-party notices fallback section missing"
grep -q '^## License texts$' "$NOTICE_ASSET" ||
  fail "third-party notices license texts section missing"
grep -q '^| block | 0.1.6 | MIT | MIT |$' "$NOTICE_ASSET" ||
  fail "third-party notices standard fallback row missing"
grep -q '^| iced_core | 0.14.0 | MIT |' "$NOTICE_ASSET" ||
  fail "third-party notices crate row missing"
grep -qF -- "- \`kdl 6.5.0\`: \`NOTICE\`" "$NOTICE_ASSET" ||
  fail "third-party notices missing representative crate NOTICE file"
grep -qF 'Permission is hereby granted, free of charge' "$NOTICE_ASSET" ||
  fail "third-party notices missing MIT license text"
grep -qF 'Version 2.0, January 2004' "$NOTICE_ASSET" ||
  fail "third-party notices missing Apache-2.0 license text"
grep -qF 'Redistribution and use in source and binary forms' "$NOTICE_ASSET" ||
  fail "third-party notices missing BSD license text"
grep -qF "built-in SPDX standard text for \`MIT\`" "$NOTICE_ASSET" ||
  fail "third-party notices missing standard SPDX fallback attribution"

notice_field() {
  awk -v label="$1" '
    index($0, "- " label ": ") == 1 {
      value = substr($0, length("- " label ": ") + 1)
      if (value ~ /^[0-9]+$/) print value
    }
  ' "$NOTICE_ASSET"
}
notice_packages=$(notice_field 'Third-party packages')
notice_files=$(notice_field 'Packages with shipped license files')
notice_fallbacks=$(notice_field 'Packages using standard SPDX fallback text')
notice_texts=$(notice_field 'Unique license texts')
notice_bytes=$(notice_field 'Total license text bytes')
for value in "$notice_packages" "$notice_files" "$notice_fallbacks" \
  "$notice_texts" "$notice_bytes"; do
  case "$value" in
  '' | *[!0-9]*) fail "third-party notices summary field missing or invalid" ;;
  esac
done
[ "$notice_packages" -gt 0 ] || fail "third-party notices package count is zero"
[ $((notice_files + notice_fallbacks)) -eq "$notice_packages" ] ||
  fail "third-party notices audit counts do not add up"
[ "$notice_fallbacks" -gt 0 ] ||
  fail "third-party notices fallback audit count is zero"
[ "$notice_bytes" -gt 100000 ] ||
  fail "third-party notices license text payload looks metadata-only"
notice_headings=$(grep -cF "### License text \`sha256:" "$NOTICE_ASSET" || true)
[ "$notice_headings" -eq "$notice_texts" ] ||
  fail "third-party notices license text entry count mismatch"

(cd "$DIST" && sha256sum -c "$PACKAGE.tar.gz.sha256" >/dev/null) ||
  fail "binary tarball checksum mismatch"
(cd "$DIST" && sha256sum -c "$SOURCE_PACKAGE.tar.gz.sha256" >/dev/null) ||
  fail "source tarball checksum mismatch"
(cd "$DIST" && sha256sum -c SHA256SUMS >/dev/null) ||
  fail "aggregate checksum manifest mismatch"
for asset in \
  "$PACKAGE.tar.gz" "$PACKAGE.tar.gz.sha256" \
  "$SOURCE_PACKAGE.tar.gz" "$SOURCE_PACKAGE.tar.gz.sha256" \
  "desktop-settings-${VERSION}-third-party-notices.md"; do
  awk -v name="$asset" '$2 == name { found = 1 } END { exit(found ? 0 : 1) }' \
    "$DIST/SHA256SUMS" ||
    fail "aggregate checksum manifest missing $asset"
done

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
expect_mode "$PKG/bin/raffi-validate" 755
expect_mode "$PKG/bin/greetd-validate" 755
expect_mode "$PKG/libexec/desktop-settings-privileged" 755
expect_mode "$PKG/share/applications/desktop-settings.desktop" 644
expect_mode "$PKG/share/icons/hicolor/scalable/apps/desktop-settings.svg" 644
expect_mode "$PKG/share/man/man1/dsctl.1" 644
expect_mode "$PKG/share/polkit-1/actions/org.desktop-settings.policy" 644
grep -q '^Icon=desktop-settings$' "$PKG/share/applications/desktop-settings.desktop" ||
  fail "packaged desktop entry Icon does not match the app id and icon file"
grep -q '^StartupWMClass=desktop-settings$' "$PKG/share/applications/desktop-settings.desktop" ||
  fail "packaged desktop entry StartupWMClass does not match the app id"
grep -q 'width="64" height="64"' "$PKG/share/icons/hicolor/scalable/apps/desktop-settings.svg" ||
  fail "packaged desktop-settings icon has no intrinsic size"
expect_mode "$PKG/README.md" 644
expect_mode "$PKG/LICENSE" 644
expect_mode "$PKG/NOTICE" 644
expect_mode "$PKG/UPSTREAM.toml" 644
expect_mode "$PKG/THIRD-PARTY-NOTICES.md" 644
grep -q '^\.TH DSCTL 1 ' "$PKG/share/man/man1/dsctl.1" ||
  fail "packaged dsctl man page missing TH header"
grep -qF "dsctl $VERSION" "$PKG/share/man/man1/dsctl.1" ||
  fail "packaged dsctl man page version does not match $VERSION"

cmp -s "$PKG/bin/dsctl" "$PKG/libexec/desktop-settings-privileged" ||
  fail "privileged helper copy differs from dsctl"
cmp -s "$PKG/THIRD-PARTY-NOTICES.md" "$NOTICE_ASSET" ||
  fail "bundled third-party notices differ from release asset"

expect_static_pie() {
  path=$1
  case "$(file "$path")" in
  *"static-pie linked"* | *"pie executable"*"statically linked"* | *"statically linked"*"pie executable"*) ;;
  *) fail "packaged binary is not static-pie: $path" ;;
  esac
  musl_refs=$(strings "$path" | grep -Eo 'musl/src/musl-[0-9][0-9.]*' | sort -u || true)
  if [ -n "$musl_refs" ] && [ "$musl_refs" != "musl/src/musl-1.2.6" ]; then
    fail "packaged binary references unexpected musl: $path ($musl_refs)"
  fi
}

for binary in desktop-settings dsctl ashell-validate veila-validate stasis-validate raffi-validate greetd-validate; do
  output=$("$PKG/bin/$binary" --version)
  case "$output" in
  *"$VERSION"*) ;;
  *) fail "$binary --version did not report $VERSION: $output" ;;
  esac
  expect_static_pie "$PKG/bin/$binary"
done

ASHELL_VALID="$ROOT/tests/ashell-validate/fixtures/feralos-config.toml"
"$PKG/bin/ashell-validate" "$ASHELL_VALID" --json >/dev/null ||
  fail "packaged ashell-validate rejected valid fixture"
printf 'position = [\n' >"$WORK/ashell-invalid.toml"
if "$PKG/bin/ashell-validate" "$WORK/ashell-invalid.toml" >/dev/null 2>&1; then
  fail "packaged ashell-validate accepted invalid fixture"
fi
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
RAFFI_VALID="$WORK/raffi-valid.yaml"
printf 'version: 1\ngeneral:\n  theme: dark\n' >"$RAFFI_VALID"
"$PKG/bin/raffi-validate" "$RAFFI_VALID" --json >/dev/null ||
  fail "packaged raffi-validate rejected valid fixture"
printf 'version: 1\ngeneral:\n  launch: sideways\n' >"$WORK/raffi-invalid.yaml"
if "$PKG/bin/raffi-validate" "$WORK/raffi-invalid.yaml" >/dev/null 2>&1; then
  fail "packaged raffi-validate accepted invalid fixture"
fi
GREETD_VALID="$WORK/greetd-valid.toml"
printf '[terminal]\nvt = 1\n[default_session]\ncommand = "agreety"\n' >"$GREETD_VALID"
"$PKG/bin/greetd-validate" "$GREETD_VALID" --json >/dev/null ||
  fail "packaged greetd-validate rejected valid fixture"
printf '[terminal]\nvt = "bogus"\n[default_session]\ncommand = "agreety"\n' >"$WORK/greetd-invalid.toml"
if "$PKG/bin/greetd-validate" "$WORK/greetd-invalid.toml" >/dev/null 2>&1; then
  fail "packaged greetd-validate accepted invalid fixture"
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
cmp -s "$DIST/SHA256SUMS" "$DIST2/SHA256SUMS" ||
  fail "aggregate checksum manifest is not deterministic"

printf '==> release-package-smoke: PASS\n'
