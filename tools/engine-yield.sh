#!/bin/bash
set -u
repo=$GITHUB_REPOSITORY

waiting() {
  runs=$(for workflow in engine-linux.yml engine-windows-cross.yml; do
    gh api "repos/$repo/actions/workflows/$workflow/runs?per_page=50" --jq '.workflow_runs[]
      | select(.status != "completed" and (.head_branch | startswith("engine-build/batch-"))) | .id'
  done)
  for run in $runs; do
    building=$(gh api "repos/$repo/actions/runs/$run/jobs" --jq '[.jobs[]
      | select(.name == "build" and (.status == "in_progress" or .status == "completed"))] | length')
    [ "$building" = 0 ] && echo "$run" && return
  done
}

case ${1:-} in
yield)
  release=$(waiting)
  [ -n "$release" ] || { echo "engine-yield: no release waits for the runner"; exit 0; }
  workflow=${GITHUB_WORKFLOW_REF%@*}
  workflow=${workflow##*/}
  inputs=(-f yielded=true)
  while IFS= read -r input; do
    [ -z "$input" ] || inputs+=(-f "$input")
  done <<EOF
${ENGINE_YIELD_INPUTS:-}
EOF
  gh workflow run "$workflow" -R "$repo" --ref "$GITHUB_REF_NAME" "${inputs[@]}" || exit 0
  echo "Gave the engine runner to release run [$release]($GITHUB_SERVER_URL/$repo/actions/runs/$release), and dispatched $workflow on $GITHUB_REF_NAME again, which builds once the release has the runner." |
    tee -a "$GITHUB_STEP_SUMMARY"
  gh run cancel "$GITHUB_RUN_ID" -R "$repo"
  sleep 120
  exit 1
  ;;
wait)
  for _ in $(seq 300); do
    release=$(waiting)
    [ -n "$release" ] || { echo "engine-yield: no release waits for the runner"; exit 0; }
    echo "engine-yield: release run $release waits for the runner"
    sleep 60
  done
  echo "::notice::Release run $release still waits for the engine runner after 5 hours, so this build joins the runner's queue anyway."
  ;;
*)
  echo "usage: engine-yield.sh yield|wait" >&2
  exit 2
  ;;
esac
