#!/bin/bash
set -euo pipefail
repo=$GITHUB_REPOSITORY
runs=$GITHUB_SERVER_URL/$repo/actions/runs
run=$runs/$GITHUB_RUN_ID
gh() {
  if [ -n "${MAIN_CHECK_DRY:-}" ] && [ "$1" = issue ] && [ "$2" != list ]; then
    printf 'would run: gh'
    printf ' %q' "$@"
    echo
  else
    command gh "$@"
  fi
}

defaults='[.jobs[] | select(.name == "check'"${CHECK_ON:-}"'" or (.name | test("^check [0-9]+/[0-9]+'"${CHECK_ON:-}"'$")))]'
built='[.jobs[] | select(.name == "build'"${CHECK_ON:-}"'")]'

checked() {
  gh api "repos/$repo/actions/runs/$1/jobs" --jq "$defaults"' as $jobs | '"$built"' as $built |
    any(($jobs + $built)[]; .conclusion == "failure"
        and (any(.steps[]; .name == "Engine" and .conclusion == "failure") | not))
      or (($jobs | length > 0)
        and all($jobs[]; .conclusion == "success" and any(.steps[]; .name == "Runs" and .conclusion == "success")))'
}

failed_runs() {
  local job
  for job in $(gh api "repos/$repo/actions/runs/$1/jobs" --jq "$defaults"' | .[].id'); do
    gh api "repos/$repo/check-runs/$job/annotations" --jq '.[] | select(.annotation_level == "failure") | .message'
  done |
    sed -n -e 's/^The \([a-z0-9-]*\) run failed on \([a-z]*\)\..*/\1@\2/p' \
      -e 's/^The \([a-z0-9-]*\) run failed\..*/\1/p' \
      -e 's/^Drops under Wayland failed\..*/drops/p' -e 's/^Input methods failed\..*/ime/p' | sort -u
}

case ${1:-} in
seen)
  workflow=$(gh api "repos/$repo/actions/runs/$GITHUB_RUN_ID" --jq .workflow_id)
  for id in $(gh api "repos/$repo/actions/workflows/$workflow/runs?head_sha=$GITHUB_SHA&branch=$GITHUB_REF_NAME&status=completed&per_page=100" \
    --jq ".workflow_runs[] | select(.id != $GITHUB_RUN_ID) | \"\(.id):\(.conclusion)\""); do
    conclusion=${id#*:} id=${id%%:*}
    if [ "$(checked "$id")" = true ]; then
      echo "$runs/$id already checked ${GITHUB_SHA:0:12} on $GITHUB_REF_NAME." | tee -a "$GITHUB_STEP_SUMMARY"
      echo "seen=true" >> "$GITHUB_OUTPUT"
      [ "$conclusion" != success ] && [ "${GITHUB_EVENT_NAME:-}" = schedule ] || exit 0
      echo "::error::$runs/$id ended in $conclusion on ${GITHUB_SHA:0:12}, and this run checks nothing, so it doesn't pass either. Start $GITHUB_WORKFLOW by hand to check the commit again."
      printf 'Failed: [the run that checked it](%s) ended in %s, and this run checks nothing. Start it by hand to check again.\n' \
        "$runs/$id" "$conclusion" >> "$GITHUB_STEP_SUMMARY"
      exit 1
    fi
  done
  echo "No run has checked ${GITHUB_SHA:0:12} on $GITHUB_REF_NAME yet."
  echo "seen=false" >> "$GITHUB_OUTPUT"
  ;;
rerun)
  attempt=1
  while [ "$attempt" -lt "$GITHUB_RUN_ATTEMPT" ]; do
    jobs="repos/$repo/actions/runs/$GITHUB_RUN_ID/attempts/$attempt/jobs"
    failed=$(gh api "$jobs" --jq 'any(.jobs[];
      (.name | sub("^.* / "; "") | startswith("check") or startswith("build")) and .conclusion == "failure"
        and (any(.steps[]; .name == "Engine" and .conclusion == "failure") | not))')
    for job in $(gh api "$jobs" --jq '.jobs[] | select((.name | sub("^.* / "; "") | startswith("check")) and .conclusion == "success") | .id'); do
      [ "$failed" != true ] || break
      failed=$(gh api "repos/$repo/check-runs/$job/annotations" --jq 'any(.[]; .annotation_level == "failure")')
    done
    if [ "$failed" = true ]; then
      echo "::error::Attempt $attempt of this run failed, so a pass here would show over it: start a new run to check again. $run/attempts/$attempt"
      printf 'Failed: [attempt %s](%s) of this run failed, so a pass here would show over it. Start a new run to check again.\n' \
        "$attempt" "$run/attempts/$attempt" >> "$GITHUB_STEP_SUMMARY"
      exit 1
    fi
    attempt=$((attempt + 1))
  done
  ;;
report)
  result=$2 found=$3
  title="$GITHUB_WORKFLOW fails on main"
  issue=$(gh issue list --repo "$repo" --state open --search "in:title \"$title\"" --json number,title \
    --jq "map(select(.title == \"$title\"))[0].number // empty")
  case $result in
  failure)
    failed=
    for job in $(gh api "repos/$repo/actions/runs/$GITHUB_RUN_ID/jobs" --jq '.jobs[] | select(.conclusion == "failure" or .conclusion == "cancelled") | .id'); do
      said=$(gh api "repos/$repo/check-runs/$job/annotations" --jq '.[] | select(.annotation_level == "failure"
        and (.message | startswith("Process completed with exit code") | not)) | "- " + .message')
      # shellcheck disable=SC2016
      [ -n "$said" ] || said=$(gh api "repos/$repo/actions/jobs/$job" --jq '.name as $job | .steps[]
        | select(.conclusion == "failure" or .conclusion == "cancelled")
        | "- \($job): the \(.name) step \(if .conclusion == "failure" then "failed" else "was cancelled" end)"')
      failed+=$said$'\n'
    done
    body="[A run]($run) ($GITHUB_EVENT_NAME) failed on main at $GITHUB_SHA.

$failed"
    if [ -n "$issue" ]; then
      gh issue comment "$issue" --repo "$repo" --body "$body"
    else
      gh issue create --repo "$repo" --title "$title" --body "$body
The next run of $GITHUB_WORKFLOW on main that passes closes this issue (.github/scripts/main-check.sh)."
    fi
    ;;
  success)
    if [ "$found" = true ] && [ -n "$issue" ]; then
      gh issue close "$issue" --repo "$repo" --comment "[It passes]($run) on main at $GITHUB_SHA."
    fi
    ;;
  esac
  case $GITHUB_WORKFLOW in
  *macOS) os=mac ;;
  *Windows) os=windows ;;
  *) os=linux ;;
  esac
  twice=" fails on main twice running"
  open=$(gh issue list --repo "$repo" --state open --search "in:title \"$GITHUB_WORKFLOW: the\" in:title \"$twice\"" \
    --json number,title --jq ".[] | select(.title | startswith(\"$GITHUB_WORKFLOW: the \")) | \"\(.number)\t\(.title)\"")
  case $result in
  failure)
    read -r workflow created < <(gh api "repos/$repo/actions/runs/$GITHUB_RUN_ID" --jq '"\(.workflow_id) \(.created_at)"')
    before=
    for id in $(gh api "repos/$repo/actions/workflows/$workflow/runs?branch=$GITHUB_REF_NAME&status=completed&created=<$created&per_page=30" \
      --jq '.workflow_runs[].id'); do
      if [ "$(checked "$id")" = true ]; then
        before=$id
        break
      fi
    done
    [ -n "$before" ] || exit 0
    comm -12 <(failed_runs "$GITHUB_RUN_ID") <(failed_runs "$before") | while read -r what; do
      on=
      [ "${what#*@}" = "$what" ] || on=" on ${what#*@}"
      title="$GITHUB_WORKFLOW: the ${what%@*} run$on$twice"
      body="[This run]($run) and [the one before it]($runs/$before) on main both failed the ${what%@*} run$on, at $GITHUB_SHA."
      number=$(printf '%s\n' "$open" | awk -F '\t' -v t="$title" '$2 == t { print $1 }')
      if [ -n "$number" ]; then
        gh issue comment "$number" --repo "$repo" --body "$body"
      else
        gh issue create --repo "$repo" --title "$title" --body "$body

Fix it now: the next run of $GITHUB_WORKFLOW on main that passes closes this issue. Or quarantine it under this issue, with a line in app/check/quarantine.$os that starts \`$what #<this issue> <today>\` (app/check/quarantine.sh says how). From an hour after this issue opens, while neither is done, Check scripts fails (#2197)."
      fi
    done
    ;;
  success)
    [ "$found" = true ] || exit 0
    printf '%s\n' "$open" | while IFS=$'\t' read -r number title; do
      [ -n "$number" ] || continue
      ! grep -q "[[:space:]]#$number[[:space:]]" app/check/quarantine.$os 2> /dev/null || continue
      gh issue close "$number" --repo "$repo" --comment "[It passes]($run) on main at $GITHUB_SHA."
    done
    ;;
  esac
  ;;
*) echo "usage: main-check.sh seen | rerun | report <result> <found>" >&2 && exit 2 ;;
esac
