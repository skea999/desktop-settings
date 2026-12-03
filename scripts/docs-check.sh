#!/bin/sh
# Markdown lint. The config excludes references, artifacts, target, vendor,
# and the changelog.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

if ! command -v markdownlint-cli2 >/dev/null 2>&1; then
  echo "docs-check: markdownlint-cli2 missing (run in the CI image)" >&2
  exit 1
fi

markdownlint-cli2 "**/*.md" "#references/**" "#artifacts/**" "#target/**" "#vendor/**" "#.agents/**" "#.opencode/**"
