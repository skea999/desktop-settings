#!/usr/bin/env bash
# PII scan: email addresses and phone-like numbers in tracked files and staged
# blobs.
# Scope: email and phone only. Names, postal addresses, and cities are not
# detected; do not claim otherwise. Tracked files and staged blobs, including
# `.agents/` and `.opencode/`, are scanned. Local `references/`, generated
# `artifacts/`, and `target/` are skipped. Binary/NUL content is scanned as
# text with grep -a; it is never skipped or treated as clean.
# Findings report only file:line:category; raw matched tokens are never
# printed or stored in findings.
# Known false positives go in .info-scan-allow as exact path:line entries.
# PII entries require a token hash so allowlisting one placeholder cannot mask
# another token on the same line:
#   path:line <category>:<sha256-of-token>  # reason
set -u

ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT" || exit 2

EMAIL='[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}'
PHONE='(\+[1-9][0-9 .()_-]{7,}[0-9]|\([0-9]{2,4}\)[ .-]?[0-9]{3,4}[ .-][0-9]{3,4}|[0-9]{3}[ .-][0-9]{3}[ .-][0-9]{4})'
WORK_DIR="$ROOT/artifacts/info-scan"
GIT_EMAIL=$(git config user.email 2>/dev/null || true)
mkdir -p "$WORK_DIR" || exit 2
chmod 700 "$WORK_DIR" 2>/dev/null || true
FINDINGS=$(mktemp "$WORK_DIR/findings.XXXXXX") || exit 2
ERRORS=$(mktemp "$WORK_DIR/errors.XXXXXX") || exit 2
BLOB_TMP=$(mktemp "$WORK_DIR/blob.XXXXXX") || exit 2
trap 'rm -f "$FINDINGS" "$ERRORS" "$BLOB_TMP"' EXIT

if [ -n "${GIT_WORK_TREE:-}" ]; then
  REPO_ROOT=$(CDPATH='' cd -- "$GIT_WORK_TREE" && pwd) || exit 2
else
  REPO_ROOT=$ROOT
fi
ALLOW_FILE="$REPO_ROOT/.info-scan-allow"

if ! command -v sha256sum >/dev/null 2>&1; then
  echo "pii-scan: sha256sum missing; cannot verify token allowlist" >&2
  exit 2
fi

allowed_token() {
  file=$1
  line=$2
  category=$3
  token=$4
  [ -f "$ALLOW_FILE" ] || return 1
  hash=$(printf '%s' "$token" | sha256sum | cut -d' ' -f1) || return 2
  [ -n "$hash" ] || return 2
  awk -v key="${file}:${line} ${category}:${hash}" '
    index($0, key) == 1 {
      rest = substr($0, length(key) + 1)
      if (rest == "" || rest ~ /^[[:space:]]/) found = 1
    }
    END { exit(found ? 0 : 1) }
  ' "$ALLOW_FILE"
}

excluded() {
  case "$1" in
  references/* | artifacts/* | target/*)
    return 0
    ;;
  esac
  return 1
}

record_token() {
  file=$1
  line=$2
  token=$3
  [ -n "$token" ] || return 0
  # Skip only the repository's own git identity token; other tokens on the
  # same line remain visible.
  if [ -n "$GIT_EMAIL" ] && [ "$token" = "$GIT_EMAIL" ]; then
    return 0
  fi
  if [[ "$token" =~ ^($EMAIL)$ ]]; then
    category=email
  else
    category=phone
  fi
  allowed_token "$file" "$line" "$category" "$token"
  rc=$?
  if [ "$rc" -eq 0 ]; then
    return 0
  fi
  if [ "$rc" -eq 2 ]; then
    printf '%s:%s: allowlist hash failure\n' "$file" "$line" >>"$ERRORS"
    return 0
  fi
  printf '%s:%s:%s\n' "$file" "$line" "$category" >>"$FINDINGS"
}

scan_matches() {
  file=$1
  matches=$2
  [ -n "$matches" ] || return 0
  while IFS= read -r match; do
    [ -n "$match" ] || continue
    line=${match%%:*}
    token=${match#*:}
    record_token "$file" "$line" "$token"
  done <<EOF_MATCHES
$matches
EOF_MATCHES
}

scan_file() {
  path=$1
  file=${2:-$1}
  [ -f "$path" ] || return 0
  if [ ! -r "$path" ]; then
    printf '%s: unreadable file\n' "$file" >>"$ERRORS"
    return 0
  fi
  matches=$(grep -a -nEo -- "$EMAIL|$PHONE" "$path" 2>/dev/null)
  rc=$?
  if [ "$rc" -gt 1 ]; then
    printf '%s: grep error %s\n' "$file" "$rc" >>"$ERRORS"
    return 0
  fi
  scan_matches "$file" "$matches"
}

scan_blob() {
  file=$1
  excluded "$file" && return 0
  if ! git -C "$REPO_ROOT" cat-file blob ":$file" >"$BLOB_TMP" 2>/dev/null; then
    printf '%s: staged blob cannot be read\n' "$file" >>"$ERRORS"
    return 0
  fi
  scan_file "$BLOB_TMP" "$file"
}

run_scan() {
  while IFS= read -r -d '' file; do
    excluded "$file" && continue
    if [ -f "$REPO_ROOT/$file" ]; then
      scan_file "$REPO_ROOT/$file" "$file"
    else
      # A tracked file deleted from the worktree still exists in the index;
      # fail closed by scanning the indexed blob rather than skipping it.
      scan_blob "$file"
    fi
  done < <(git -C "$REPO_ROOT" ls-files -z)
}

run_staged() {
  while IFS= read -r -d '' file; do
    scan_blob "$file"
  done < <(git -C "$REPO_ROOT" diff --cached --name-only --diff-filter=ACMR -z)
}

self_test() {
  local tmp repo name i status=0 out email other placeholder hash git_email
  tmp=$(mktemp -d "$WORK_DIR/self-test.XXXXXX") || {
    echo "pii-scan self-test: cannot create temp directory" >&2
    return 1
  }
  email="alice@$(printf 'example.net')"
  other="bob@$(printf 'example.org')"
  placeholder="placeholder@$(printf 'example.com')"
  git_email="tester@$(printf 'localhost')"
  printf 'contact: %s\nphone: 555-%s\n' "$email" '123-4567' >"$tmp/dirty.txt"
  printf 'version 1.2.3\n' >"$tmp/clean.txt"
  if bash "$0" --scan-root "$tmp" >/dev/null 2>&1; then
    echo "pii-scan self-test: dirty sample was not detected" >&2
    status=1
  fi
  if ! bash "$0" --scan-root "$tmp" --only clean.txt >/dev/null 2>&1; then
    echo "pii-scan self-test: clean sample was rejected" >&2
    status=1
  fi

  # Binary/NUL content must be scanned, not skipped. Findings must not echo the
  # matched PII token.
  mkdir -p "$tmp/binroot"
  printf 'header\0binary\n%s\n' "$email" >"$tmp/binroot/blob.bin"
  out=$(bash "$0" --scan-root "$tmp/binroot" --only blob.bin 2>&1)
  rc=$?
  if [ "$rc" -eq 0 ]; then
    echo "pii-scan self-test: NUL binary PII was not detected" >&2
    status=1
  fi
  case "$out" in
  *"$email"* | *"$other"* | *"$placeholder"*)
    echo "pii-scan self-test: raw matched PII was printed" >&2
    status=1
    ;;
  esac
  printf 'header\0binary\nplain\n' >"$tmp/binroot/clean.bin"
  if ! bash "$0" --scan-root "$tmp/binroot" --only clean.bin >/dev/null 2>&1; then
    echo "pii-scan self-test: clean NUL binary was rejected" >&2
    status=1
  fi

  i=0
  for name in "dirty file.txt" $'dirty\nfile.txt'; do
    i=$((i + 1))
    repo="$tmp/repo-$i"
    mkdir -p "$repo"
    git init -q "$repo"
    git -C "$repo" -c user.name=Tester -c user.email="$git_email" \
      -c commit.gpgsign=false commit --allow-empty --no-verify -q -m init
    printf 'contact: %s\n' "$email" >"$repo/$name"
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
  git -C "$repo" -c user.name=Tester -c user.email="$git_email" \
    -c commit.gpgsign=false commit --allow-empty --no-verify -q -m init
  printf 'version 1.2.3\n' >"$repo/clean file.txt"
  git -C "$repo" add -- "clean file.txt"
  if ! GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" --staged \
    >/dev/null 2>&1; then
    echo "pii-scan self-test: clean staged blob was rejected" >&2
    status=1
  fi

  # Multi-token line: allowlisting the placeholder token must not hide the
  # second token on the same line.
  repo="$tmp/multi-token"
  mkdir -p "$repo"
  git init -q "$repo"
  git -C "$repo" -c user.name=Tester -c user.email="$git_email" \
    -c commit.gpgsign=false commit --allow-empty --no-verify -q -m init
  printf 'contact: %s and %s\n' "$placeholder" "$other" >"$repo/multi.txt"
  hash=$(printf '%s' "$placeholder" | sha256sum | cut -d' ' -f1)
  printf 'multi.txt:1 email:%s  # benign placeholder\n' "$hash" \
    >"$repo/.info-scan-allow"
  git -C "$repo" add -- multi.txt
  if GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" --staged \
    >/dev/null 2>&1; then
    echo "pii-scan self-test: second token on allowlisted line was masked" >&2
    status=1
  fi
  printf 'contact: %s\n' "$placeholder" >"$repo/multi.txt"
  git -C "$repo" add -- multi.txt
  if ! GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" --staged \
    >/dev/null 2>&1; then
    echo "pii-scan self-test: token-hash allowlist entry did not pass" >&2
    status=1
  fi

  # `.opencode` and `.agents` are scanned, not excluded.
  i=0
  for name in .opencode/leak.md .agents/leak.md; do
    i=$((i + 1))
    repo="$tmp/agent-repo-$i"
    mkdir -p "$repo/$(dirname "$name")"
    git -C "$repo" init -q
    git -C "$repo" -c user.name=Tester -c user.email="$git_email" \
      -c commit.gpgsign=false commit --allow-empty --no-verify -q -m init
    printf 'contact: %s\n' "$email" >"$repo/$name"
    git -C "$repo" add -- "$name"
    if GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" --staged \
      >/dev/null 2>&1; then
      echo "pii-scan self-test: staged PII under $name was skipped" >&2
      status=1
    fi
  done

  # Deleted worktree file: scan the index blob rather than skipping it.
  repo="$tmp/deleted-worktree"
  mkdir -p "$repo"
  git init -q "$repo"
  git -C "$repo" -c user.name=Tester -c user.email="$git_email" \
    -c commit.gpgsign=false commit --allow-empty --no-verify -q -m init
  printf 'contact: %s\n' "$email" >"$repo/deleted.txt"
  git -C "$repo" add -- deleted.txt
  git -C "$repo" -c user.name=Tester -c user.email="$git_email" \
    -c commit.gpgsign=false commit --no-verify -q -m add
  rm -f "$repo/deleted.txt"
  if GIT_DIR="$repo/.git" GIT_WORK_TREE="$repo" bash "$0" \
    >/dev/null 2>&1; then
    echo "pii-scan self-test: deleted worktree PII was skipped" >&2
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
  run_scan
fi

if [ -s "$ERRORS" ]; then
  echo "pii-scan: scan errors:" >&2
  cat "$ERRORS" >&2
  echo "pii-scan: refusing to pass with scan errors" >&2
  exit 2
fi

if [ -s "$FINDINGS" ]; then
  echo "pii-scan: findings:" >&2
  sort -u "$FINDINGS" >&2
  echo "pii-scan: remove PII or allowlist an exact path:line token hash" >&2
  exit 1
fi
echo "pii-scan: PASS"
