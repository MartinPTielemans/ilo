#!/bin/bash
set -uo pipefail

tmp=${RUNNER_TEMP:-}
cleanup=
if [ -z "$tmp" ]; then
  tmp=$(mktemp -d)
  cleanup=$tmp
  trap 'rm -rf "$cleanup"' EXIT
fi
main_ref=${MAIN_REF:-origin/main}

emit() {
  printf '%s\n' "$1"
  [ -z "${GITHUB_OUTPUT:-}" ] || printf '%s\n' "$1" >> "$GITHUB_OUTPUT"
}

decide() {
  local result status=0
  result=$(node .github/scripts/ci-changes.cjs "$@") || status=$?
  printf '%s\n' "$result"
  [ -z "${GITHUB_OUTPUT:-}" ] || printf '%s\n' "$result" >> "$GITHUB_OUTPUT"
  exit "$status"
}

fail_open() {
  echo "$* Running every job." >&2
  emit "abi_breaking=true"
  decide
}

if [[ "${EVENT_NAME:-}" == pull_request ]]; then
  base=HEAD^1
  git diff --name-only --no-renames "$base" HEAD > "$tmp/changed-paths" \
    || fail_open "Could not diff against ${base}."
elif [[ "${EVENT_NAME:-}" == merge_group ]]; then
  base=${MERGE_GROUP_BASE_SHA:-}
  [ -n "$base" ] || fail_open "The merge group has no base."
  git cat-file -e "$base^{commit}" 2>/dev/null \
    || git fetch --quiet --no-tags --filter=blob:none origin "$base" \
    || fail_open "Could not fetch ${base}."
  git diff --name-only --no-renames "$base" HEAD > "$tmp/changed-paths" \
    || fail_open "Could not diff against ${base}."
  queued= abi_heads=
  for merge in $(git rev-list --first-parent --merges "$base..HEAD"); do
    queued="$queued $(git rev-parse "$merge^2")"
    tools/core-same.sh --abi "$merge^1" "$merge" core/public/browser_core.h \
      || abi_heads="$abi_heads $(git rev-parse "$merge^2")"
  done
  emit "queued_heads=${queued# }"
  emit "abi_heads=${abi_heads# }"
elif [[ -z "${BEFORE_SHA:-}" || "$BEFORE_SHA" =~ ^0+$ ]]; then
  base=$(git merge-base "$main_ref" HEAD) || fail_open "No merge base with main."
  git diff --name-only --no-renames "$base" HEAD > "$tmp/changed-paths" \
    || fail_open "Could not diff against ${base}."
elif [[ "${GITHUB_REF:-}" == refs/heads/main ]]; then
  git cat-file -e "$BEFORE_SHA^{commit}" 2>/dev/null \
    || git fetch --quiet --no-tags --filter=blob:none origin "$BEFORE_SHA" \
    || fail_open "Could not fetch ${BEFORE_SHA}."
  base=$BEFORE_SHA
  git diff --name-only --no-renames "$base" HEAD > "$tmp/changed-paths" \
    || fail_open "Could not diff against ${base}."
else
  git cat-file -e "$BEFORE_SHA^{commit}" 2>/dev/null \
    || git fetch --quiet --no-tags --filter=blob:none origin "$BEFORE_SHA" \
    || fail_open "Could not fetch ${BEFORE_SHA}."
  base=$(git merge-base "$main_ref" HEAD) || fail_open "No merge base with main."
  git diff --name-only --no-renames "$BEFORE_SHA" HEAD > "$tmp/push-paths" \
    || fail_open "Could not diff against ${BEFORE_SHA}."
  git diff --name-only --no-renames "$base" HEAD > "$tmp/branch-paths" \
    || fail_open "Could not diff against ${base}."
  LC_ALL=C comm -12 <(LC_ALL=C sort -u "$tmp/push-paths") <(LC_ALL=C sort -u "$tmp/branch-paths") \
    > "$tmp/changed-paths"
fi

if tools/core-same.sh --abi "$base" HEAD core/public/browser_core.h; then
  emit "abi_breaking=false"
else
  emit "abi_breaking=true"
fi
while IFS= read -r path; do
  case $path in
    core/*) tools/core-same.sh "$base" HEAD "$path" && continue ;;
  esac
  echo "$path"
done < "$tmp/changed-paths" > "$tmp/compiled-paths"
windows_code=
grep -E '^app/.*\.rs$' "$tmp/compiled-paths" > "$tmp/app-rust" || true
if [ -s "$tmp/app-rust" ]; then
  tr '\n' '\0' < "$tmp/app-rust" | xargs -0 git diff -U0 --no-renames "$base" HEAD -- > "$tmp/app-rust.diff" \
    || fail_open "Could not diff the app's Rust against ${base}."
  if grep -E '^[-+]' "$tmp/app-rust.diff" | grep -vE '^(\+\+\+|---) ' | grep -qE 'cfg!?\([^)]*windows'; then
    windows_code=--windows-code
  fi
fi
decide --paths "$tmp/compiled-paths" $windows_code
