#!/bin/bash
# shellcheck disable=SC2016
set -euo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
bash=${BASH_UNDER_TEST:-$BASH}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

mkdir -p "$scratch/bin" "$scratch/report/app/check"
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
  *per_page=100*)
    if [ -f "$fx/fail-paged-jobs-call" ]; then
      calls=$(($(cat "$fx/paged-jobs-calls" 2> /dev/null || echo 0) + 1))
      echo "$calls" > "$fx/paged-jobs-calls"
      [ "$calls" != "$(cat "$fx/fail-paged-jobs-call")" ] || { echo "HTTP 502: Bad Gateway" >&2; exit 1; }
    fi
    ;;
  */runs/*/jobs) [ ! -e "$fx/fail-jobs-$(basename "${sub%/jobs}")" ] || { echo "HTTP 502: Bad Gateway" >&2; exit 1; } ;;
  esac
  sub=${sub%%\?*}
  case $sub in
  */actions/runs/*/jobs) id=${sub%/jobs} && file=jobs-${id##*/}.json ;;
  */check-runs/*/annotations) id=${sub%/annotations} && file=ann-${id##*/}.json ;;
  */actions/jobs/*)
    cat "$fx"/jobs-*.json | jq -s -r --argjson n "${sub##*/}" "[.[].jobs[] | select(.id == \$n)][0] | $filter"
    exit 0
    ;;
  */actions/workflows/*) file=runs.json ;;
  */actions/runs/*) file=run-${sub##*/}.json ;;
  esac
  [ -f "$fx/$file" ] || echo '[]' > "$fx/$file"
  jq -r "$filter" "$fx/$file"
  ;;
"issue list") jq -r "map(select((.state // \"OPEN\") == \"OPEN\")) | $filter" "$fx/issues.json" ;;
"issue view")
  [ ! -e "$fx/view-fails" ] || { echo "HTTP 502: Bad Gateway" >&2; exit 1; }
  n=${1#\#}
  jq -e --argjson n "$n" 'any(.[]; .number == $n)' "$fx/issues.json" > /dev/null ||
    { echo "GraphQL: Could not resolve to an issue or pull request with the number of $n." >&2; exit 1; }
  if [ "$filter" = .updatedAt ] && [ -s "$fx/updated" ]; then
    read -r stamp swap < "$fx/updated" || true
    echo "$stamp"
    [ "${swap:-}" != swap ] || mv "$fx/issues-next.json" "$fx/issues.json"
    [ "$(wc -l < "$fx/updated")" -le 1 ] || { tail -n +2 "$fx/updated" > "$fx/u" && mv "$fx/u" "$fx/updated"; }
    exit 0
  fi
  jq -r --argjson n "$n" ".[] | select(.number == \$n) | {state: (.state // \"OPEN\"), updatedAt: (.updatedAt // \"t0\"), body} | $filter" "$fx/issues.json"
  ;;
*) echo "gh stub: no $what $sub" >&2 && exit 1 ;;
esac
EOF
chmod +x "$scratch/bin/gh"

status=0
expect() {
  if printf '%s\n' "$2" | grep -qE -- "$3"; then
    echo "ok: $1"
  else
    echo "FAIL: $1: no match for $3 in:"
    printf '%s\n' "$2" | sed 's/^/  /'
    status=1
  fi
}
reject() {
  if printf '%s\n' "$2" | grep -qE -- "$3"; then
    echo "FAIL: $1: matched $3 in:"
    printf '%s\n' "$2" | sed 's/^/  /'
    status=1
  else
    echo "ok: $1"
  fi
}

workflow="Check on macOS" os=mac
case_dir() {
  fx=$scratch/$1
  workflow=${2:-Check on macOS}
  case $workflow in *macOS) os=mac ;; *Windows) os=windows ;; *) os=linux ;; esac
  rm -rf "$fx"
  mkdir -p "$fx"
  echo '{"workflow_id":7,"created_at":"2026-12-03T10:00:00Z"}' > "$fx/run-2.json"
  echo '{"workflow_runs":[{"id":1}]}' > "$fx/runs.json"
  echo '[]' > "$fx/issues.json"
  : > "$scratch/report/app/check/quarantine.$os"
}

failures() {
  local run sep=''
  printf '['
  for run in "$@"; do
    case $run in
    *@*) printf '%s{"annotation_level":"failure","message":"The %s run failed on %s. Its log."}' "$sep" "${run%@*}" "${run#*@}" ;;
    *) printf '%s{"annotation_level":"failure","message":"The %s run failed. Its log: %s.log in the artifact."}' "$sep" "$run" "$run" ;;
    esac
    sep=,
  done
  echo ']'
}

job() {
  printf '{"id":%s,"name":"%s","conclusion":"%s","steps":[{"name":"Runs","conclusion":"%s"}%s]}' "$1" "$2" "$3" "$4" "${5:-}"
}

run_job() {
  local id=$1 conclusion=$2 runs_step=$3
  shift 3
  echo "{\"jobs\":[$(job "$id"1 check "$conclusion" "$runs_step"),$(job "$id"9 complete success success)]}" > "$fx/jobs-$id.json"
  failures "$@" > "$fx/ann-${id}1.json"
}

issue() {
  jq -n --argjson n "$1" --arg body "$2" --arg title "$workflow fails on main twice running" --arg state "${3:-OPEN}" \
    '[{number: $n, title: $title, createdAt: "2026-12-01T00:00:00Z", state: $state, body: $body}]' > "$fx/issues.json"
}

report() {
  local out code=0
  out=$(cd "$scratch/report" && PATH=$scratch/bin:$PATH FIXTURES=$fx MAIN_CHECK_DRY=1 GITHUB_REPOSITORY=o/r GITHUB_SERVER_URL=https://github.com \
    GITHUB_RUN_ID=2 GITHUB_WORKFLOW="$workflow" GITHUB_SHA=abc GITHUB_REF_NAME=main GITHUB_EVENT_NAME=schedule \
    "$bash" "$here/.github/scripts/main-check.sh" report "$@" 2>&1) || code=$?
  printf '%s\n' "$out" | grep -vF -e 'fails\ on\ main --body' -e 'gh issue comment' || true
  echo "exit=$code"
}

listed='These runs:

- `spaces` since 2026-12-01T00:00:00Z: old links.
- `tabs` since 2026-12-01T00:00:00Z: old links.
'

case_dir new
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces tabs load
out=$(report failure true)
expect "two runs red twice open one issue" "$out" 'issue create .*fails\\ on\\ main\\ twice\\ running --label red\\ twice\\ on\\ main'
expect "it lists spaces" "$out" '`spaces` since '
expect "it lists tabs" "$out" '`tabs` since '
reject "it leaves out a run red once" "$out" '`load`'
expect "one issue, not one per run" "$(printf '%s\n' "$out" | grep -c '^would run: gh issue create')" '^1$'
expect "it makes sure the label is there" "$out" 'gh label create red\\ twice\\ on\\ main'
expect "it exits 0" "$out" '^exit=0$'

case_dir drop
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
out=$(report failure true)
expect "a run that passes leaves the list" "$out" "gh issue edit 9 "
reject "tabs is gone" "$out" '`tabs`'
expect "spaces keeps the day it joined" "$out" '`spaces` since 2026-12-01T00:00:00Z: \[this run\]'

case_dir unfinished
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure cancelled
out=$(report failure true)
reject "a Runs step cut short drops nothing" "$out" "gh issue (edit|close)"

case_dir cut
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
echo "{\"jobs\":[$(job 21 check failure failure ',{"name":"Cut run","conclusion":"failure"}'),$(job 29 complete success success)]}" > "$fx/jobs-2.json"
out=$(report failure true)
expect "a run cut at its step's limit drops nothing" "$out" 'gh issue edit 9 .*`tabs` since 2026-12-01T00:00:00Z: old links'

case_dir incomplete
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
echo "{\"jobs\":[$(job 21 check failure failure),$(job 29 complete failure failure)]}" > "$fx/jobs-2.json"
out=$(report failure true)
expect "a failed complete job drops nothing" "$out" 'gh issue edit 9 .*`tabs` since 2026-12-01T00:00:00Z: old links'

case_dir shard "Check on Linux"
issue 9 'These runs:

- `spaces@xvfb` since 2026-12-01T00:00:00Z: old links.
- `tabs@xvfb` since 2026-12-01T00:00:00Z: old links.
'
echo "{\"jobs\":[$(job 11 check failure failure)]}" > "$fx/jobs-1.json"
failures spaces@xvfb tabs@xvfb > "$fx/ann-11.json"
echo "{\"jobs\":[$(job 21 check failure failure),$(job 22 'check xvfb 1/2' success success),$(job 23 'check xvfb 2/2' cancelled cancelled)]}" > "$fx/jobs-2.json"
failures spaces@xvfb > "$fx/ann-21.json"
out=$(report failure true)
expect "a Linux shard that didn't finish drops nothing" "$out" 'gh issue edit 9 .*`tabs@xvfb` since 2026-12-01T00:00:00Z: old links'

case_dir ime "Check on Linux"
issue 9 'These runs:

- `spaces@xvfb` since 2026-12-01T00:00:00Z: old links.
- `tabs@xvfb` since 2026-12-01T00:00:00Z: old links.
'
echo "{\"jobs\":[$(job 11 check failure failure)]}" > "$fx/jobs-1.json"
failures spaces@xvfb tabs@xvfb > "$fx/ann-11.json"
ime='{"id":24,"name":"check ime","conclusion":"success","steps":[{"name":"Runs","conclusion":"skipped"},{"name":"Run out=$RUNNER_TEMP/check","conclusion":"success"}]}'
echo "{\"jobs\":[$(job 21 check failure failure),$(job 22 'check xvfb 1/2' success success),$(job 23 'check xvfb 2/2' success success),$ime]}" > "$fx/jobs-2.json"
failures spaces@xvfb > "$fx/ann-21.json"
out=$(report failure true)
expect "a finished Linux run, with check ime, drops a run that passed" "$out" "gh issue edit 9 "
reject "so tabs@xvfb is gone" "$out" '`tabs@xvfb`'

case_dir imeunfinished "Check on Linux"
cp "$scratch/ime/issues.json" "$scratch/ime/jobs-1.json" "$scratch/ime/ann-11.json" "$scratch/ime/ann-21.json" "$fx/"
echo "{\"jobs\":[$(job 21 check failure failure),$(job 22 'check xvfb 1/2' success success),$(job 23 'check xvfb 2/2' success success),${ime/\"conclusion\":\"success\",\"steps/\"conclusion\":\"cancelled\",\"steps}]}" > "$fx/jobs-2.json"
out=$(report failure true)
expect "a check ime that didn't finish drops nothing" "$out" 'gh issue edit 9 .*`tabs@xvfb` since 2026-12-01T00:00:00Z: old links'

case_dir jobsfail
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
touch "$fx/fail-jobs-2"
out=$(report failure true)
reject "a failed read of the run's jobs drops nothing" "$out" "gh issue (edit|close|create)"
reject "and the report fails" "$out" '^exit=0$'

case_dir finishfails
issue 9 "$listed"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
echo 2 > "$fx/fail-paged-jobs-call"
out=$(report failure true)
expect "a failed read in finished() counts the run as unfinished" "$out" 'gh issue edit 9 .*`tabs` since 2026-12-01T00:00:00Z: old links'

case_dir closerace
issue 9 "$listed"
cp "$fx/issues.json" "$fx/issues-old.json"
issue 9 "$listed- \`media\` since 2026-12-01T00:00:00Z: folded in meanwhile.
"
mv "$fx/issues.json" "$fx/issues-next.json"
mv "$fx/issues-old.json" "$fx/issues.json"
printf 't1\nt2 swap\nt2\nt2\n' > "$fx/updated"
run_job 2 failure failure media
echo '{"workflow_runs":[]}' > "$fx/runs.json"
out=$(report failure true)
reject "an issue a run joined meanwhile isn't closed" "$out" "gh issue close"
expect "and the run that joined stays" "$out" 'gh issue edit 9 .*`media` since 2026-12-01T00:00:00Z: folded in meanwhile'

case_dir exhausted
issue 9 "$listed"
printf 't1\nt2\nt3\nt4\nt5\nt6\nt7\n' > "$fx/updated"
run_job 1 failure failure spaces tabs
run_job 2 failure failure spaces
out=$(report failure true)
reject "an issue that keeps changing isn't edited" "$out" "gh issue (edit|close)"
reject "and the report fails" "$out" '^exit=0$'

case_dir noquarantine
issue 9 "$listed"
rm -f "$scratch/report/app/check/quarantine.mac"
run_job 2 success success
out=$(report success true)
expect "a missing quarantine file reads as none" "$out" "gh issue close 9 "

case_dir spaced
issue 9 'These runs:

- `spa ces` since 2026-12-01T00:00:00Z: old links.
'
run_job 2 success success
out=$(report success true)
reject "a run name with a space is a line it can't read" "$out" "gh issue (edit|close|create)"

case_dir leg "Check on Linux"
issue 9 'These runs:

- `tabs@xvfb` since 2026-12-01T00:00:00Z: old links.
'
echo "{\"jobs\":[$(job 21 check failure failure),$(job 22 'check xvfb' success success)]}" > "$fx/jobs-2.json"
echo '[{"annotation_level":"failure","message":"xvfb didn'\''t finish, so some of its runs weren'\''t checked. Its job says why."}]' > "$fx/ann-21.json"
out=$(report failure true)
reject "a leg that didn't finish drops nothing" "$out" "gh issue (edit|close)"

case_dir engine
issue 9 "$listed"
echo '{"jobs":[{"id":20,"name":"build","conclusion":"failure","steps":null},{"id":21,"name":"check","conclusion":"skipped","steps":[]},{"id":29,"name":"complete","conclusion":"skipped","steps":[]}]}' > "$fx/jobs-2.json"
echo '{"workflow_runs":[]}' > "$fx/runs.json"
out=$(report failure true)
reject "a build failure with no steps drops nothing" "$out" "gh issue (edit|close)"
expect "and reads null steps" "$out" '^exit=0$'

case_dir viewfails
issue 9 "$listed"
touch "$fx/view-fails"
run_job 2 success success
out=$(report success true)
reject "an issue that can't be read is left alone" "$out" "gh issue (edit|close|create)"
reject "and the report fails" "$out" '^exit=0$'

case_dir human
issue 9 "Fixed by hand, see the PR."
run_job 2 success success
out=$(report success true)
reject "a body with no list is left alone" "$out" "gh issue (edit|close|create)"
reject "and the report says so" "$out" '^exit=0$'

case_dir mangled
issue 9 '- `spaces` since yesterday: old links.
- `tabs` since 2026-12-01T00:00:00Z: old links.'
run_job 2 success success
out=$(report success true)
reject "a list with a line it can't read is left alone" "$out" "gh issue (edit|close|create)"

case_dir sessionless "Check on Linux"
issue 9 'These runs:

- `arrange-order@xvfb` since 2026-12-01T00:00:00Z: old links.
'
echo 'arrange-order #9 2026-12-02 a step' > "$scratch/report/app/check/quarantine.linux"
echo "{\"jobs\":[$(job 21 check success success)]}" > "$fx/jobs-2.json"
out=$(report success true)
expect "a quarantine line with no session holds its session's run" "$out" '`arrange-order@xvfb` since 2026-12-01T00:00:00Z: old links. Quarantined under this issue.'
reject "and adds no line of its own" "$out" '`arrange-order` since'

case_dir crlf
issue 9 "$(printf 'These runs:\r\n\r\n- `spaces` since 2026-12-01T00:00:00Z: old links.\r\n- `tabs` since 2026-12-01T00:00:00Z: old links.\r\n')"
echo 'spaces #9 2026-12-02 a step' > "$scratch/report/app/check/quarantine.mac"
run_job 2 success success
out=$(report success true)
expect "a CRLF body reads, and a pass keeps a quarantined run" "$out" '`spaces` since 2026-12-01T00:00:00Z: old links. Quarantined under this issue.'
reject "and drops the rest" "$out" '`tabs`|gh issue close'

case_dir pass
issue 9 "$listed"
run_job 2 success success
out=$(report success true)
expect "a pass with nothing quarantined closes it" "$out" "gh issue close 9 .*It\\\\ passes"

case_dir redonce
issue 9 "$listed"
run_job 2 failure failure load
echo '{"workflow_runs":[]}' > "$fx/runs.json"
out=$(report failure true)
expect "a finished red run with none listed failing closes it" "$out" "gh issue close 9 "
reject "without saying it passes" "$out" "It\\\\ passes"

case_dir same
echo 'tabs #9 2026-12-02 a step' > "$scratch/report/app/check/quarantine.mac"
issue 9 'These runs:

- `spaces` since 2026-12-01T00:00:00Z: old links.
- `tabs` since 2026-12-01T00:00:00Z: old links. Quarantined under this issue.
'
run_job 2 failure failure spaces
echo '{"workflow_runs":[]}' > "$fx/runs.json"
out=$(report failure true)
reject "nothing changed edits nothing" "$out" "gh issue (edit|close|create)"

case_dir race
issue 9 "$listed"
cp "$fx/issues.json" "$fx/issues-old.json"
issue 9 "$(printf '%s' "$listed" | sed 's/^\(- `tabs`.*\)old links\./\1old links, edited meanwhile./')"
mv "$fx/issues.json" "$fx/issues-next.json"
mv "$fx/issues-old.json" "$fx/issues.json"
printf 't1\nt2 swap\nt2\nt2\n' > "$fx/updated"
run_job 1 failure failure spaces tabs
run_job 2 failure cancelled spaces
out=$(report failure true)
expect "an issue edited meanwhile is read again, then edited once" "$(printf '%s\n' "$out" | grep -c '^would run: gh issue edit 9 ')" '^1$'
expect "and the edit keeps the change made meanwhile" "$out" 'gh issue edit 9 .*old links, edited meanwhile'
expect "and the report passes" "$out" '^exit=0$'

case_dir lint
issue 9 "$(printf 'These runs:\r\n\r\n- `spaces` since 2026-12-01T00:00:00Z: old links.\r\n- `tabs` since 2026-12-01T00:00:00Z: old links.\r\n- `find` since 2026-12-01T00:00:00Z: old links.\r\n- `load` since %s: new.\r\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)")"
jq '. + [
  {number: 8, title: "Check on macOS: the find run fails on main twice running", createdAt: "2026-12-01T00:00:00Z", body: "old"},
  {number: 7, title: "Check on Windows fails on main twice running", createdAt: "2026-12-01T00:00:00Z", body: "Fixed by hand."},
  {number: 6, title: "Check on Linux: the media run fails on main twice running", createdAt: "2026-12-01T00:00:00Z", state: "CLOSED", body: "old"},
  {number: 5, title: "Check on Linux fails on main twice running", createdAt: "2026-12-01T00:00:00Z", body: "- `pinned@xvfb` since 2026-99-99T00:00:00Z: bad day."},
  {number: 4, title: "Check on macOS fails on main twice running", createdAt: "2026-12-01T00:00:00Z", body: "- `spa ces` since 2026-12-01T00:00:00Z: a space."}
]' "$fx/issues.json" > "$fx/i" && mv "$fx/i" "$fx/issues.json"
rm -rf "$scratch/quarantine"
mkdir -p "$scratch/quarantine"
cp "$here/app/check.sh" "$scratch/quarantine/"
cp -R "$here/app/check" "$scratch/quarantine/check"
today=$(date -u +%Y-%m-%d)
echo "tabs #9 $today a step" > "$scratch/quarantine/check/quarantine.mac"
: > "$scratch/quarantine/check/quarantine.windows"
printf 'find #9 %s a step\nmedia #6 %s a step\n' "$today" "$today" > "$scratch/quarantine/check/quarantine.linux"
out=$(cd "$scratch/quarantine" && env -u GITHUB_ACTIONS PATH="$scratch/bin:$PATH" FIXTURES="$fx" sh check/quarantine.sh lint 2>&1 || true)
expect "lint fails a listed run an hour on, unquarantined" "$out" "#9, .* lists the spaces run an hour on"
reject "lint passes a quarantined run" "$out" "lists the tabs run"
expect "lint takes only the workflow's own list's quarantine" "$out" "#9, .* lists the find run an hour on"
reject "lint gives a run that just joined its hour" "$out" "lists the load run"
expect "lint still reads a per-run issue" "$out" "#8, .* is open an hour on"
expect "lint fails a grouped issue whose list it can't read" "$out" "#7, .*its list of runs can't be read"
expect "lint fails a quarantine line under a closed issue" "$out" "its issue #6 isn't open"
expect "lint fails a time it can't read" "$out" "#5, .*can't read the time \"2026-99-99T00:00:00Z\""
expect "lint can't read a run name with a space" "$out" "#4, .*its list of runs can't be read"
reject "lint reads every other time it lists" "$out" "#9, .*can't read the time|check.sh has no run"

exit "$status"
