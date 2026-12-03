#!/bin/bash
# shellcheck disable=SC2016
set -euo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
bash=${BASH_UNDER_TEST:-bash}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

mkdir -p "$scratch/bin" "$scratch/app/check"
cat > "$scratch/bin/gh" << 'EOF'
#!/bin/bash
set -euo pipefail
fx=$FIXTURES
filter=. what=$1 sub=$2
shift 2
args=("$@")
for ((i = 0; i < ${#args[@]}; i++)); do
  case ${args[i]} in --jq | -q) filter=${args[i + 1]} ;; esac
done
case "$what $sub" in
api*)
  case $sub in
  */actions/runs/*/jobs) id=${sub%/jobs} && file=jobs-${id##*/}.json ;;
  */check-runs/*/annotations) id=${sub%/annotations} && file=ann-${id##*/}.json ;;
  */actions/jobs/*) file=job-${sub##*/}.json ;;
  */actions/workflows/*) file=runs.json ;;
  */actions/runs/*) file=run-${sub##*/}.json ;;
  esac
  [ -f "$fx/$file" ] || echo '[]' > "$fx/$file"
  jq -r "$filter" "$fx/$file"
  ;;
"issue list") jq -r "$filter" "$fx/issues.json" ;;
"issue view")
  [ "$filter" != .state ] || { echo OPEN; exit 0; }
  jq -r --argjson n "${1#\#}" ".[] | select(.number == \$n) | $filter" "$fx/issues.json"
  ;;
*) echo "gh stub: no $what $sub" >&2 && exit 1 ;;
esac
EOF
chmod +x "$scratch/bin/gh"

job() {
  printf '{"id":%s,"name":"%s","conclusion":"%s","steps":[{"name":"Runs","conclusion":"%s"}]}' "$1" "$2" "$3" "$4"
}

failures() {
  local run sep=''
  printf '['
  for run in "$@"; do
    printf '%s{"annotation_level":"failure","message":"The %s run failed. Its log: %s.log in the artifact."}' "$sep" "$run" "$run"
    sep=,
  done
  echo ']'
}

case_dir() {
  fx=$scratch/$1
  rm -rf "$fx"
  mkdir -p "$fx"
  echo "{\"workflow_id\":7,\"created_at\":\"2026-12-03T10:00:00Z\"}" > "$fx/run-2.json"
  echo '{"workflow_runs":[{"id":1}]}' > "$fx/runs.json"
  echo '[]' > "$fx/issues.json"
  : > "$scratch/app/check/quarantine.mac"
}

run_job() {
  local id=$1 conclusion=$2 runs_step=$3
  shift 3
  echo "{\"jobs\":[$(job "$id"1 check "$conclusion" "$runs_step")]}" > "$fx/jobs-$id.json"
  failures "$@" > "$fx/ann-${id}1.json"
}

issue() {
  jq -n --argjson n "$1" --arg body "$2" \
    '[{number: $n, title: "Check on macOS fails on main twice running", createdAt: "2026-12-01T00:00:00Z", body: $body}]' > "$fx/issues.json"
}

report() {
  (cd "$scratch" && PATH=$scratch/bin:$PATH FIXTURES=$fx MAIN_CHECK_DRY=1 GITHUB_REPOSITORY=o/r GITHUB_SERVER_URL=https://github.com \
    GITHUB_RUN_ID=2 GITHUB_WORKFLOW="Check on macOS" GITHUB_SHA=abc GITHUB_REF_NAME=main GITHUB_EVENT_NAME=schedule \
    "$bash" "$here/.github/scripts/main-check.sh" report "$@" 2>&1) | grep -vF -e 'fails\ on\ main --body' -e 'gh issue comment' || true
}

status=0
expect() {
  local name=$1 out=$2 pattern=$3
  if printf '%s\n' "$out" | grep -qE -- "$pattern"; then
    echo "ok: $name"
  else
    echo "FAIL: $name: no match for $pattern in:"
    printf '%s\n' "$out" | sed 's/^/  /'
    status=1
  fi
}
reject() {
  local name=$1 out=$2 pattern=$3
  if printf '%s\n' "$out" | grep -qE -- "$pattern"; then
    echo "FAIL: $name: matched $pattern in:"
    printf '%s\n' "$out" | sed 's/^/  /'
    status=1
  else
    echo "ok: $name"
  fi
}

case_dir new
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces tabs load
out=$(report failure true)
expect "two runs red twice open one issue" "$out" "issue create .*Check\\\\ on\\\\ macOS\\\\ fails\\\\ on\\\\ main\\\\ twice\\\\ running"
expect "it lists spaces" "$out" '`spaces` since '
expect "it lists tabs" "$out" '`tabs` since '
reject "it leaves out a run red once" "$out" '`load`'
expect "one issue, not one per run" "$(printf '%s\n' "$out" | grep -c '^would run: gh issue create')" '^1$'

listed='These runs:

- `spaces` since 2026-12-01T00:00:00Z: old links.
- `tabs` since 2026-12-01T00:00:00Z: old links.
'
case_dir drop
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
out=$(report failure true)
expect "a run that passes leaves the list" "$out" "issue edit 9 "
reject "tabs is gone" "$out" '`tabs`'
expect "spaces keeps the day it joined" "$out" '`spaces` since 2026-12-01T00:00:00Z: \[this run\]'

case_dir unfinished
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure cancelled
out=$(report failure true)
reject "a run cut short drops nothing" "$out" "gh issue (edit|close)"

case_dir quarantined
issue 9 "$listed"
echo 'spaces #9 2026-12-02 a step' > "$scratch/app/check/quarantine.mac"
run_job 2 success success
out=$(report success true)
expect "a pass keeps a quarantined run" "$out" '`spaces` since 2026-12-01T00:00:00Z: old links. Quarantined under this issue.'
reject "and drops the rest" "$out" '`tabs`|gh issue close'

case_dir pass
issue 9 "$listed"
run_job 2 success success
out=$(report success true)
expect "a pass with nothing quarantined closes it" "$out" "issue close 9 "

case_dir same
issue 9 "$listed"
echo 'tabs #9 2026-12-02 a step' > "$scratch/app/check/quarantine.mac"
issue 9 "These runs:

- \`spaces\` since 2026-12-01T00:00:00Z: old links.
- \`tabs\` since 2026-12-01T00:00:00Z: old links. Quarantined under this issue.
"
run_job 2 failure failure spaces
echo '{"workflow_runs":[]}' > "$fx/runs.json"
out=$(report failure true)
reject "nothing changed edits nothing" "$out" "gh issue (edit|close|create)"

case_dir lint
issue 9 "These runs:

- \`spaces\` since 2026-12-01T00:00:00Z: old links.
- \`tabs\` since 2026-12-01T00:00:00Z: old links.
- \`load\` since $(date -u +%Y-%m-%dT%H:%M:%SZ): new.
"
jq '. + [{number: 8, title: "Check on macOS: the find run fails on main twice running", createdAt: "2026-12-01T00:00:00Z", body: "old"}]' \
  "$fx/issues.json" > "$fx/i" && mv "$fx/i" "$fx/issues.json"
mkdir -p "$scratch/lint/check"
cp "$here/app/check.sh" "$scratch/lint/"
cp "$here/app/check/quarantine.sh" "$scratch/lint/check/"
today=$(date -u +%Y-%m-%d)
echo "tabs #9 $today a step" > "$scratch/lint/check/quarantine.mac"
: > "$scratch/lint/check/quarantine.windows"
: > "$scratch/lint/check/quarantine.linux"
out=$(cd "$scratch/lint" && PATH=$scratch/bin:$PATH FIXTURES=$fx sh check/quarantine.sh lint 2>&1 || true)
expect "lint fails a listed run an hour on, unquarantined" "$out" "#9, .* lists the spaces run an hour on"
reject "lint passes a quarantined run" "$out" "lists the tabs run"
reject "lint gives a run that just joined its hour" "$out" "lists the load run"
expect "lint still reads a per-run issue" "$out" "#8, .* is open an hour on"

exit "$status"
