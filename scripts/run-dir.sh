#!/bin/sh
# Create one timestamped artifact directory per run.
# Usage: . scripts/run-dir.sh
# Callers own shell options (for example set -eu); do not mutate them here.
ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd) || exit 2
cd "$ROOT" || exit 2

RUN_DIR=${RUN_DIR:-"artifacts/container-dev/$(date -u +%Y%m%dT%H%M%SZ)"}
export RUN_DIR
mkdir -p "$RUN_DIR" || exit 2
printf 'run dir: %s\n' "$RUN_DIR"
