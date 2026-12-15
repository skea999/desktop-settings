#!/usr/bin/env bash
# PII scan: email addresses and phone-like numbers in tracked files and staged
# blobs.
# Scope: email and phone only. Names, postal addresses, and cities are not
# detected; do not claim otherwise.
# Known false positives go in .info-scan-allow as exact path:line entries.
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

EMAIL='[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'
PHONE='(\+[1-9][0-9 .()_-]{7,}[0-9]|\([0-9]{2,4}\)[ .-]?[0-9]{3,4}[ .-][0-9]{3,4}|[0-9]{3}[ .-][0-9]{3}[ .-][0-9]{4})'
ALLOW_FILE=.info-scan-allow
WORK_DIR="$ROOT/artifacts/info-scan"
GIT_EMAIL=$(git config user.email 2>/dev/null || true)
mkdir -p "$WORK_DIR" || exit 2
FINDINGS=$(mktemp "$WORK_DIR/findings.XXXXXX") || exit 2
trap 'rm -f "$FINDINGS"' EXIT

if [ -n "${GIT_WORK_TREE:-}" ]; then
  REPO_ROOT=$(CDPATH='' cd -- "$GIT_WORK_TREE" && pwd) || exit 2
else
  REPO_ROOT=$ROOT
fi

allowed() {
  file=$1
  line=$2
  [ -f "$ALLOW_FILE" ] || return 1
  awk -v entry="${file}:${line}" '
    index($0, entry) == 1 {
      rest = substr($0, length(entry) + 1)
      if (rest == "" || rest ~ /^[[:space:]]/) found = 1
    }
    END { exit(found ? 0 : 1) }
  ' "$ALLOW_FILE"
}

excluded() {
  case "$1" in
  .agents/* | .opencode/* | references/* | artifacts/* | target/* | \
    Cargo.lock | *.lock | *.min.js)
    return 0
    ;;
  esac
  return 1
}

record_matches() {
  file=$1
  matches=$2
  [ -n "$matches" ] || return 0
  while IFS= read -r match; do
    [ -n "$match" ] || continue
    if [ -n "$GIT_EMAIL" ]; then
      case "$match" in
      *"$GIT_EMAIL"*) continue ;;
      esac
    fi
    case "$match" in
    *"@users.noreply.github.com"* | *"@example.com"* | *"@example.org"*)
      continue
      ;;
    esac
    line=${match%%:*}
    allowed "$file" "$line" && continue
    printf '%s:%s\n' "$file" "$match" >>"$FINDINGS"
  done <<EOF_MATCHES
$matches
EOF_MATCHES
}

scan_file() {
  path=$1
  file=${2:-$1}
  [ -f "$path" ] || return 0
  grep -Iq . "$path" 2>/dev/null || return 0
  matches=$(grep -nE -- "$EMAIL|$PHONE" "$path" 2>/dev/null || true)
  record_matches "$file" "$matches"
}

scan_blob() {
  file=$1
  excluded "$file" && return 0
  if ! git show ":$file" 2>/dev/null | grep -Iq .; then
    return 0
  fi
  matches=$(git show ":$file" 2>/dev/null |
    grep -nE -- "$EMAIL|$PHONE" || true)
  record_matches "$file" "$matches"
}

run_scan() {
  scan_root=$1
  only=$2
  if [ -n "$only" ]; then
    scan_file "$scan_root/$only" "$only"
    return
  fi
  while IFS= read -r -d '' file; do
    excluded "$file" && continue
    scan_file "$scan_root/$file" "$file"
  done < <(git ls-files -z)
}

run_staged() {
  while IFS= read -r -d '' file; do
    scan_blob "$file"
  done < <(git diff --cached --name-only --diff-filter=ACMR -z)
}

self_test() {
  local tmp repo name i status=0
  tmp=$(mktemp -d "$WORK_DIR/self-test.XXXXXX") || {
    echo "pii-scan self-test: cannot create temp directory" >&2
    return 1
  }
  printf 'contact: alice@%s\nphone: 555-%s\n' 'example.net' '123-4567' \
    >"$tmp/dirty.txt"
  printf 'contact: test@example.com\nversion 1.2.3\n' >"$tmp/clean.txt"
  if bash "$0" --scan-root "$tmp" >/dev/null 2>&1; then
    echo "pii-scan self-test: dirty sample was not detected" >&2
    status=1
  fi
  if ! bash "$0" --scan-root "$tmp" --only clean.txt >/dev/null 2>&1; then
    echo "pii-scan self-test: clean sample was rejected" >&2
    status=1
  fi

  i=0
  for name in "dirty file.txt" $'dirty\nfile.txt'; do
    i=$((i + 1))
    repo="$tmp/repo-$i"
    mkdir -p "$repo"
    git init -q "$repo"
    git -C "$repo" -c user.name=Tester -c user.email=tester@example.com \
      -c commit.gpgsign=false commit --allow-empty -q -m init
    printf 'contact: alice@%s\n' 'example.net' >"$repo/$name"
    git -C "$repo" add -- "$name"
    if GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" \
      >/dev/null 2>&1; then
      echo "pii-scan self-test: tracked filename missed: $name" >&2
      status=1
    fi
    if GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" --staged \
      >/dev/null 2>&1; then
      echo "pii-scan self-test: staged filename missed: $name" >&2
      status=1
    fi
  done

  repo="$tmp/clean-repo"
  mkdir -p "$repo"
  git init -q "$repo"
  git -C "$repo" -c user.name=Tester -c user.email=tester@example.com \
    -c commit.gpgsign=false commit --allow-empty -q -m init
  printf 'version 1.2.3\n' >"$repo/clean file.txt"
  git -C "$repo" add -- "clean file.txt"
  if ! GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" --staged \
    >/dev/null 2>&1; then
    echo "pii-scan self-test: clean staged blob was rejected" >&2
    status=1
  fi
  rm -rf "$tmp"
  if [ "$status" -ne 0 ]; then
    echo "pii-scan self-test: FAIL" >&2
    return 1
  fi
  echo "pii-scan self-test: PASS"
}

case "${1:-}" in
--self-test)
  self_test
  exit $?
  ;;
esac

CLI_ROOT=""
ONLY=""
STAGED=0
while [ "$#" -gt 0 ]; do
  case "$1" in
  --scan-root)
    CLI_ROOT=$2
    shift 2
    ;;
  --only)
    ONLY=$2
    shift 2
    ;;
  --staged)
    STAGED=1
    shift
    ;;
  *)
    echo "pii-scan: unknown argument $1" >&2
    exit 2
    ;;
  esac
done

if [ -n "$CLI_ROOT" ]; then
  while IFS= read -r -d '' file; do
    [ -f "$file" ] || continue
    if [ -n "$ONLY" ] && [ "${file##*/}" != "$ONLY" ]; then
      continue
    fi
    scan_file "$file" "$file"
  done < <(find "$CLI_ROOT" -maxdepth 1 -type f -print0)
elif [ "$STAGED" -eq 1 ]; then
  run_staged
else
  run_scan "$REPO_ROOT" ""
fi

if [ -s "$FINDINGS" ]; then
  echo "pii-scan: findings:" >&2
  cat "$FINDINGS" >&2
  echo "pii-scan: remove PII or allowlist an exact path:line" >&2
  exit 1
fi
echo "pii-scan: PASS"
