#!/bin/bash
# shellcheck disable=SC2016
set -euo pipefail
repo=$GITHUB_REPOSITORY
runs=$GITHUB_SERVER_URL/$repo/actions/runs
run=$runs/$GITHUB_RUN_ID
gh() {
  if [ -n "${MAIN_CHECK_DRY:-}" ] && { [ "$1" = label ] || { [ "$1" = issue ] && [ "$2" != list ] && [ "$2" != view ]; }; }; then
    printf 'would run: gh'
    printf ' %q' "$@"
    echo
  else
    command gh "$@"
  fi
}

defaults='[.jobs[] | select(.name == "check'"${CHECK_ON:-}"'" or (.name | test("^check [0-9]+/[0-9]+'"${CHECK_ON:-}"'$")))]'
built='[.jobs[] | select(.name == "build'"${CHECK_ON:-}"'")]'
# One workflow can check several OSes: CHECK_ON is the suffix of this OS's job names, such as " on mac",
# and CHECK_TITLE names its issues, as its own workflow once did.
mine='(.name | endswith("'"${CHECK_ON:-}"'"))'
name=${CHECK_TITLE:-$GITHUB_WORKFLOW}

checked() {
  gh api "repos/$repo/actions/runs/$1/jobs" --jq "$defaults"' as $jobs | '"$built"' as $built |
    any(($jobs + $built)[]; .conclusion == "failure"
        and (any((.steps // [])[]; .name == "Engine" and .conclusion == "failure") | not))
      or (($jobs | length > 0)
        and all($jobs[]; .conclusion == "success" and any((.steps // [])[]; .name == "Runs" and .conclusion == "success")))'
}

failed_runs() {
  local jobs job said='' one
  jobs=$(gh api "repos/$repo/actions/runs/$1/jobs" --jq "$defaults"' | .[].id') || return 1
  for job in $jobs; do
    one=$(gh api "repos/$repo/check-runs/$job/annotations" --jq '.[] | select(.annotation_level == "failure") | .message') || return 1
    said+=$one$'\n'
  done
  printf '%s' "$said" |
    sed -n -e 's/^The \([a-z0-9-]*\) run failed on \([a-z]*\)\..*/\1@\2/p' \
      -e 's/^The \([a-z0-9-]*\) run failed\..*/\1/p' \
      -e 's/^Drops under Wayland failed\..*/drops/p' -e 's/^Input methods failed\..*/ime/p' | sort -u
}

finished() {
  local all failed job said
  all=$(gh api "repos/$repo/actions/runs/$1/jobs?per_page=100" --jq '.jobs as $all
    | [$all[] | select('"$mine"')] as $all
    | [$all[] | select(.name | test("^check( |$)"))] as $checks
    | ($checks | length > 0)
      and all($checks[]; if (.name | test("^check ime( |$)")) then .conclusion == "success"
        else any((.steps // [])[]; .name == "Runs" and (.conclusion == "success" or .conclusion == "failure")) end)
      and (any($all[]; any((.steps // [])[]; .name == "Cut run" and .conclusion == "failure")) | not)
      and all($all[] | select(.name | test("^complete( |$)")); .conclusion == "success")') || { echo false; return; }
  [ "$all" = true ] || { echo false; return; }
  failed=$(gh api "repos/$repo/actions/runs/$1/jobs?per_page=100" --jq '.jobs[] | select((.name | test("^check( |$)")) and '"$mine"' and .conclusion == "failure") | .id') ||
    { echo false; return; }
  for job in $failed; do
    said=$(gh api "repos/$repo/check-runs/$job/annotations" --jq 'any(.[]; .annotation_level == "failure" and (.message | test("didn.t finish")))') ||
      { echo false; return; }
    [ "$said" = false ] || { echo false; return; }
  done
  echo true
}

stamp='[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z'
bullet='^- `[^`[:space:]]+` since '$stamp': '

has() {
  printf '%s\n' "$1" | grep -qxF -- "$2"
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
      (.name | sub("^.* / "; "") | startswith("check") or startswith("build")) and '"$mine"' and .conclusion == "failure"
        and (any((.steps // [])[]; .name == "Engine" and .conclusion == "failure") | not))')
    for job in $(gh api "$jobs" --jq '.jobs[] | select((.name | sub("^.* / "; "") | startswith("check")) and '"$mine"' and .conclusion == "success") | .id'); do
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
  title="$name fails on main"
  issue=$(gh issue list --repo "$repo" --state open --search "in:title \"$title\"" --json number,title \
    --jq "map(select(.title == \"$title\"))[0].number // empty")
  case $result in
  failure)
    failed=
    for job in $(gh api "repos/$repo/actions/runs/$GITHUB_RUN_ID/jobs" --jq '.jobs[] | select((.conclusion == "failure" or .conclusion == "cancelled") and '"$mine"') | .id'); do
      said=$(gh api "repos/$repo/check-runs/$job/annotations" --jq '.[] | select(.annotation_level == "failure"
        and (.message | startswith("Process completed with exit code") | not)) | "- " + .message')
      [ -n "$said" ] || said=$(gh api "repos/$repo/actions/jobs/$job" --jq '.name as $job | (.steps // [])[]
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
The next run of $name on main that passes closes this issue (.github/scripts/main-check.sh)."
    fi
    ;;
  success)
    if [ "$found" = true ] && [ -n "$issue" ]; then
      gh issue close "$issue" --repo "$repo" --comment "[It passes]($run) on main at $GITHUB_SHA."
    fi
    ;;
  esac
  case $name in
  *macOS) os=mac ;;
  *Windows) os=windows ;;
  *) os=linux ;;
  esac
  title="$name fails on main twice running"
  label="red twice on main"
  twice='' current='' complete=false before=''
  case $result in
  failure)
    current=$(failed_runs "$GITHUB_RUN_ID")
    complete=$(finished "$GITHUB_RUN_ID")
    info=$(gh api "repos/$repo/actions/runs/$GITHUB_RUN_ID" --jq '"\(.workflow_id) \(.created_at)"')
    read -r workflow created <<< "$info"
    ids=$(gh api "repos/$repo/actions/workflows/$workflow/runs?branch=$GITHUB_REF_NAME&status=completed&created=<$created&per_page=30" \
      --jq '.workflow_runs[].id')
    for id in $ids; do
      seen=$(checked "$id")
      if [ "$seen" = true ]; then
        before=$id
        break
      fi
    done
    if [ -n "$before" ]; then
      prior=$(failed_runs "$before")
      twice=$(comm -12 <(printf '%s\n' "$current" | sed '/^$/d') <(printf '%s\n' "$prior" | sed '/^$/d'))
    fi
    ;;
  success)
    [ "$found" = true ] || exit 0
    complete=true
    ;;
  *) exit 0 ;;
  esac
  now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  tries=0
  while :; do
    tries=$((tries + 1))
    number=$(gh issue list --repo "$repo" --state open --label "$label" --json number,title \
      --jq "map(select(.title == \"$title\"))[0].number // empty")
    listed='' held='' updated=''
    if [ -n "$number" ]; then
      updated=$(gh issue view "$number" --repo "$repo" --json updatedAt --jq .updatedAt)
      text=$(gh issue view "$number" --repo "$repo" --json body --jq .body)
      text=$(printf '%s\n' "$text" | tr -d '\r')
      listed=$(printf '%s\n' "$text" | grep -E "$bullet" || true)
      unread=$(printf '%s\n' "$text" | grep '^- `' | grep -vE "$bullet" || true)
      if [ -n "$unread" ] || [ -z "$listed" ]; then
        echo "::error::#$number's list of runs can't be read, so this run leaves it as it is: each run is a line \`- \`<run>\` since <time>: ...\`."
        exit 1
      fi
      [ ! -f "app/check/quarantine.$os" ] ||
        held=$(awk -v n="#$number" '$1 !~ /^#/ && $2 == n { print $1 }' "app/check/quarantine.$os" | sort -u)
    fi
    names=$(printf '%s\n' "$listed" | sed -n 's/^- `\([^`]*\)`.*/\1/p')
    every=$(printf '%s\n%s\n%s\n' "$names" "$twice" "$held" | sed '/^$/d' | sort -u)
    lines=''
    for what in $every; do
      old=$(printf '%s\n' "$listed" | awk -v w="- \`$what\` " 'index($0, w) == 1 { print; exit }' | sed 's/ Quarantined under this issue\.$//')
      since=$(printf '%s\n' "$old" | sed -nE "s/^- \`[^\`]*\` since ($stamp): .*/\\1/p")
      quarantined=''
      if has "$held" "$what" || has "$held" "${what%@*}"; then quarantined=1; fi
      on=''
      [ "${what#*@}" = "$what" ] || on=" on ${what#*@}"
      if has "$twice" "$what"; then
        line="- \`$what\` since ${since:-$now}: [this run]($run) and [the one before it]($runs/$before) both failed the ${what%@*} run$on, at $GITHUB_SHA."
      elif [ -n "$old" ] && { [ -n "$quarantined" ] || [ "$complete" != true ] || has "$current" "$what"; }; then
        line=$old
      elif [ -n "$quarantined" ] && ! printf '%s\n' "$every" | awk -v p="$what@" 'index($0, p) == 1 { found = 1 } END { exit !found }'; then
        line="- \`$what\` since $now: quarantined, with no failure here yet."
      else
        continue
      fi
      [ -z "$quarantined" ] || line="$line Quarantined under this issue."
      lines+=$line$'\n'
    done
    if [ -z "$lines" ]; then
      [ -n "$number" ] && [ "$complete" = true ] || exit 0
      if [ "$result" = success ]; then
        said="[It passes]($run) on main at $GITHUB_SHA, and no run is left failing twice running or quarantined."
      else
        said="[This run]($run) on main at $GITHUB_SHA finished every run, and none of those listed failed in it or is quarantined."
      fi
      action=(close "$number" --repo "$repo" --comment "$said")
    else
      [ "$lines" != "$listed"$'\n' ] || exit 0
      body="These runs of $name failed on main twice running:

$lines
Fix each now: a run that passes on main leaves this list, and the issue closes when none is left. Or quarantine one under this issue, with a line in app/check/quarantine.$os that starts \`<run> #${number:-<this issue>} <today>\` (app/check/quarantine.sh says how). From an hour after a run joins this list, while it's neither fixed nor quarantined, Check scripts fails (#2197)."
      if [ -z "$number" ]; then
        gh label create "$label" --repo "$repo" --force --color B60205 \
          --description "A run of a check workflow failed on main twice running (.github/scripts/main-check.sh)"
        gh issue create --repo "$repo" --title "$title" --label "$label" --body "$body"
        exit 0
      fi
      action=(edit "$number" --repo "$repo" --body "$body")
    fi
    again=$(gh issue view "$number" --repo "$repo" --json updatedAt --jq .updatedAt)
    if [ "$again" = "$updated" ]; then
      gh issue "${action[@]}"
      exit 0
    fi
    if [ "$tries" -ge 3 ]; then
      echo "::error::#$number changed while this run was editing it, $tries times: it's left as it is."
      exit 1
    fi
  done
  ;;
*) echo "usage: main-check.sh seen | rerun | report <result> <found>" >&2 && exit 2 ;;
esac
