#!/bin/sh
# The test gate: clippy-driver compiles with -D warnings while building tests,
# then runs every target. One pass, same command locally and in CI.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

export RUSTC_WORKSPACE_WRAPPER=clippy-driver
export CLIPPY_ARGS=-Dwarnings
export RUST_MIN_STACK=16777216

cargo test --workspace --all-targets --locked
