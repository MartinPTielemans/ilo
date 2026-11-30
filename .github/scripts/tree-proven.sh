#!/bin/bash
set -uo pipefail
job=${1:-} tree=${2:-}
say() {
  echo "tree-proven: $*" >&2
  [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "$*" >> "$GITHUB_STEP_SUMMARY"
}
[ -n "$job" ] && [ -n "$tree" ] || { say "no job or tree was given, so the job runs."; exit 0; }
run=$(gh api -X GET "repos/$GITHUB_REPOSITORY/actions/artifacts" -f name="proven-$job-$tree" \
  -f per_page=100 --jq "[.artifacts[] | .workflow_run
    | select(.head_repository_id == $GITHUB_REPOSITORY_ID)][0].id // empty") || {
  say "$job runs, as the artifacts' list couldn't be read."
  exit 0
}
if [ -n "$run" ]; then
  say "$job is skipped: it passed on this tree, ${tree:0:12}, in" \
    "${GITHUB_SERVER_URL:-https://github.com}/$GITHUB_REPOSITORY/actions/runs/$run."
  echo "$run"
else
  say "$job runs: no run has passed it on this tree, ${tree:0:12}."
fi
