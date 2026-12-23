#!/bin/sh
# Documentation checks: version/status consistency and markdown lint.
# The markdown config excludes references, artifacts, target, vendor,
# and the changelog.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

fail() {
  echo "docs-check: $*" >&2
  exit 1
}

VERSION=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)
[ -n "$VERSION" ] || fail "cannot read workspace version from Cargo.toml"
FLAKE_VERSION=$(sed -n 's/^[[:space:]]*version = "\([^"]*\)";$/\1/p' flake.nix |
  head -1)
[ "$FLAKE_VERSION" = "$VERSION" ] ||
  fail "flake.nix version ($FLAKE_VERSION) does not match Cargo.toml ($VERSION)"
grep -qF "## [$VERSION]" CHANGELOG.md ||
  fail "CHANGELOG.md has no entry for $VERSION"
for doc in README.md ROADMAP.md docs/PROJECT.md; do
  grep -qF "v$VERSION" "$doc" ||
    fail "$doc does not mention the current version v$VERSION"
done

grep -qE '"status"[[:space:]]*:[[:space:]]*"release-'"$VERSION"'"' \
  state/session-state.json ||
  fail "state/session-state.json status does not match release-$VERSION"
grep -qF "**Release:** \`v$VERSION\`" handoff/latest.md ||
  fail "handoff/latest.md does not name release v$VERSION"
grep -qF "v$VERSION" MILESTONES.md ||
  fail "MILESTONES.md does not mention release v$VERSION"

[ -f man/dsctl.1 ] || fail "man/dsctl.1 is missing"
grep -q '^\.TH DSCTL 1 ' man/dsctl.1 ||
  fail "man/dsctl.1 is missing the DSCTL man header"
grep -qF "dsctl $VERSION" man/dsctl.1 ||
  fail "man/dsctl.1 version does not match Cargo.toml ($VERSION)"
if ! command -v mandoc >/dev/null 2>&1; then
  echo "docs-check: mandoc missing (run in the CI image)" >&2
  exit 1
fi
mandoc -T lint -W warning man/dsctl.1

awk '
  /^## \[/ {
    if ($0 == "## [Unreleased]") {
      if (unreleased_seen) {
        printf "docs-check: duplicate CHANGELOG heading: %s\n", $0 > "/dev/stderr"
        bad = 1
      }
      if (release_seen) {
        printf "docs-check: CHANGELOG Unreleased must be first: %s\n", $0 > "/dev/stderr"
        bad = 1
      }
      unreleased_seen = 1
      next
    }
    if ($0 !~ /^## \[[0-9]+\.[0-9]+\.[0-9]+\] — [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]$/) {
      printf "docs-check: malformed CHANGELOG heading: %s\n", $0 > "/dev/stderr"
      bad = 1
      next
    }
    release_seen = 1
    version = $0
    sub(/^## \[/, "", version)
    sub(/\].*$/, "", version)
    date = $0
    sub(/^.* — /, "", date)
    split(version, v, ".")
    if (have_version) {
      if (v[1] + 0 > pv1 + 0 ||
          (v[1] + 0 == pv1 + 0 && v[2] + 0 > pv2 + 0) ||
          (v[1] + 0 == pv1 + 0 && v[2] + 0 == pv2 + 0 && v[3] + 0 >= pv3 + 0)) {
        printf "docs-check: CHANGELOG versions must be strictly descending: %s\n", $0 > "/dev/stderr"
        bad = 1
      }
    }
    if (have_date && date > prev_date) {
      printf "docs-check: CHANGELOG dates must be newest first: %s\n", $0 > "/dev/stderr"
      bad = 1
    }
    pv1 = v[1]; pv2 = v[2]; pv3 = v[3]
    prev_date = date
    have_version = 1
    have_date = 1
  }
  END { exit bad ? 1 : 0 }
' CHANGELOG.md || fail "CHANGELOG.md has malformed/unsorted release headings or dates"

if ! command -v markdownlint-cli2 >/dev/null 2>&1; then
  echo "docs-check: markdownlint-cli2 missing (run in the CI image)" >&2
  exit 1
fi

markdownlint-cli2 "**/*.md" "#references/**" "#artifacts/**" "#target/**" "#vendor/**" "#.agents/**" "#.opencode/**"
