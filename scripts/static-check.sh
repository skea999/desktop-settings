#!/bin/sh
# Canonical static analysis for desktop-settings.
# Run inside the Alpine CI image.
#
#   sh scripts/static-check.sh [rust|repo|sast|deps|duplicates|sbom|all]
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2
. scripts/run-dir.sh

GROUP=${1:-all}
STATUS=0
mkdir -p "$RUN_DIR/static" "$RUN_DIR/duplicates" "$RUN_DIR/sbom"

step() { printf '\n==> %s\n' "$*"; }
run() {
  step "$*"
  if ! "$@"; then STATUS=1; fi
}
report() {
  step "$* (report only)"
  if ! "$@"; then
    echo "static-check: report-only check failed: $*" >&2
  fi
}
have() { command -v "$1" >/dev/null 2>&1; }
need() {
  if ! have "$1"; then
    step "$1: MISSING - the gate cannot run; use the CI image"
    STATUS=1
    return 1
  fi
}

rust_group() {
  if ! cargo clippy --version >/dev/null 2>&1 || ! cargo fmt --version >/dev/null 2>&1; then
    step "rust lints: clippy/rustfmt missing - run in the CI image"
    STATUS=1
    return
  fi
  run cargo fmt --all -- --check
  run sh scripts/test-gate.sh
  step "cargo doc"
  if ! RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps; then STATUS=1; fi
}

repo_group() {
  need typos && run typos
  run bash scripts/pii-scan.sh --self-test
  run bash scripts/pii-scan.sh
  step "pre-commit self-test"
  if ! bash .githooks/pre-commit --self-test; then STATUS=1; fi
  run sh scripts/advisory-review-check.sh --self-test
  step "upstream-check self-test"
  if ! sh scripts/upstream-check.sh --self-test; then STATUS=1; fi
  if have editorconfig-checker; then
    run editorconfig-checker -exclude '(^|/)(\.agents|\.opencode|references|artifacts|target|vendor)/|^Cargo\.lock$'
  elif have ec; then
    run ec -exclude '(^|/)(\.agents|\.opencode|references|artifacts|target|vendor)/|^Cargo\.lock$'
  else
    step "editorconfig-checker: MISSING - the gate cannot run"
    STATUS=1
  fi

  SHELL_FILES=$(find scripts .githooks -type f \( -name '*.sh' -o -name 'pre-commit' \) | sort)
  if [ -n "$SHELL_FILES" ]; then
    # shellcheck disable=SC2086 # intentional split of newline-separated paths
    set -- $SHELL_FILES
    need shellcheck && run shellcheck -x "$@"
    need shfmt && run shfmt -d "$@"
  fi

  need taplo && run taplo fmt --check
  need actionlint && run actionlint
  need zizmor && run zizmor .github/workflows
}

sast_group() {
  need gitleaks && run gitleaks detect --source "$ROOT" --log-opts=--all --redact --no-banner
  if need cargo-geiger; then
    # The crate-level forbid(unsafe_code) is the gate. Full geiger traversal
    # rebuilds the entire iced/wgpu graph and is not worth the CI time.
    # cargo-geiger 0.13.0 rejects virtual workspace manifests, so each crate
    # stays a separate invocation.
    step "cargo geiger --forbid-only"
    for manifest in "$ROOT"/src/*/Cargo.toml; do
      crate=$(basename "$(dirname "$manifest")")
      if ! cargo geiger --forbid-only --output-format Json \
        --manifest-path "$manifest" \
        >"$RUN_DIR/static/geiger-$crate.json" 2>"$RUN_DIR/static/geiger-$crate.err"; then
        STATUS=1
        cat "$RUN_DIR/static/geiger-$crate.err" >&2
      fi
    done
  fi
}

deps_group() {
  # Advisory scans stay report-only per user policy; this lightweight date gate
  # is blocking so expired reviews cannot pass silently.
  run sh scripts/advisory-review-check.sh

  # Vulnerability reports are non-blocking: the iced/ashell stack pins these
  # dependencies and we must match it. Reports stay in the run directory.
  need cargo-deny && report cargo deny check advisories

  # cargo-audit is not target-aware: it also scans macOS/Windows-only crates
  # that the musl graph never compiles. Keep the deny.toml ignores and add the
  # known target-only advisory here.
  ignores=$(sed -n '/^ignore = \[/,/^\]/p' deny.toml | grep -oE 'RUSTSEC-[0-9]{4}-[0-9]{4}' || true)
  set -- --deny warnings
  for id in $ignores RUSTSEC-2024-0436; do
    set -- "$@" --ignore "$id"
  done
  need cargo-audit && report cargo audit "$@"

  # License, source, wildcard, and unused-dependency findings are blocking.
  run cargo deny check licenses bans sources
  run cargo machete
}

duplicates_group() {
  run sh scripts/duplicates-gate.sh --self-test
  run sh scripts/duplicates-gate.sh
}

sbom_group() {
  if need cargo-cyclonedx && need node; then
    EXPECTED="$RUN_DIR/sbom/expected-crates.txt"
    if ! sh scripts/workspace-crates.sh >"$EXPECTED"; then
      step "SBOM: cannot derive workspace member list"
      STATUS=1
      return
    fi
    expected_count=$(wc -l <"$EXPECTED" | tr -d ' ')
    if [ "$expected_count" -eq 0 ]; then
      step "SBOM: workspace member list is empty"
      STATUS=1
      return
    fi
    step "cargo cyclonedx"
    # Fixed work path plus normalization keeps SBOM refs/timestamps/serials
    # deterministic for the same commit instead of embedding the run dir.
    SBOM_WORK="$ROOT/artifacts/sbom-work"
    rm -rf "$SBOM_WORK"
    mkdir -p "$SBOM_WORK"
    cp Cargo.toml Cargo.lock rust-toolchain.toml "$SBOM_WORK/"
    cp -R src "$SBOM_WORK/src"
    if cargo cyclonedx --manifest-path "$SBOM_WORK/Cargo.toml" \
      --format json --all --override-filename desktop-settings --quiet \
      >"$RUN_DIR/sbom/cyclonedx.log" 2>&1; then
      rc=0
    else
      rc=$?
    fi
    printf 'cyclonedx exit: %s\n' "$rc" >>"$RUN_DIR/sbom/cyclonedx.log"
    if [ "$rc" -ne 0 ]; then
      STATUS=1
      cat "$RUN_DIR/sbom/cyclonedx.log" >&2
      rm -rf "$SBOM_WORK"
      return
    fi
    sbom_timestamp=$(git show -s --format=%cI HEAD 2>/dev/null || true)
    [ -n "$sbom_timestamp" ] || sbom_timestamp="1970-01-01T00:00:00Z"
    sbom_seed=$(git rev-parse HEAD 2>/dev/null || true)
    [ -n "$sbom_seed" ] || sbom_seed="unknown"
    for old in "$RUN_DIR/sbom"/*.cdx.json; do
      [ -f "$old" ] || continue
      rm -f "$old"
    done
    normalized=0
    while IFS= read -r crate; do
      [ -n "$crate" ] || continue
      manifest="$SBOM_WORK/src/$crate/desktop-settings.json"
      if [ ! -f "$manifest" ]; then
        echo "static-check: SBOM missing for workspace crate: $crate" >&2
        STATUS=1
        continue
      fi
      out="$RUN_DIR/sbom/${crate}.cdx.json"
      if ! node "$ROOT/scripts/normalize-sbom.js" "$manifest" "$out" \
        "$SBOM_WORK" "$sbom_timestamp" "$sbom_seed"; then
        STATUS=1
        continue
      fi
      normalized=$((normalized + 1))
    done <"$EXPECTED"
    for manifest in "$SBOM_WORK"/src/*/desktop-settings.json; do
      [ -f "$manifest" ] || continue
      crate=$(basename "$(dirname "$manifest")")
      if ! grep -qxF "$crate" "$EXPECTED"; then
        echo "static-check: unexpected SBOM for non-workspace crate: $crate" >&2
        STATUS=1
      fi
    done
    rm -rf "$SBOM_WORK"
    if [ "$normalized" -ne "$expected_count" ]; then
      step "SBOM incomplete: normalized $normalized of $expected_count workspace crates"
      STATUS=1
    fi
  fi
}

case "$GROUP" in
rust) rust_group ;;
repo) repo_group ;;
sast) sast_group ;;
deps) deps_group ;;
duplicates) duplicates_group ;;
sbom) sbom_group ;;
all)
  rust_group
  repo_group
  sast_group
  deps_group
  duplicates_group
  sbom_group
  ;;
*)
  echo "unknown group: $GROUP" >&2
  exit 2
  ;;
esac

printf '\n==> static-check %s: %s\n' "$GROUP" "$([ "$STATUS" -eq 0 ] && echo PASS || echo FAIL)"
exit "$STATUS"
