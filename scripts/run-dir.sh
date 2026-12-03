#!/bin/sh
# Create one timestamped artifact directory per run.
# Usage: . scripts/run-dir.sh
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

RUN_DIR=${RUN_DIR:-"artifacts/container-dev/$(date -u +%Y%m%dT%H%M%SZ)"}
export RUN_DIR
mkdir -p "$RUN_DIR"
printf 'run dir: %s\n' "$RUN_DIR"
