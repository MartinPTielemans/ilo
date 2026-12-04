#!/bin/bash
set -euo pipefail

here=$(cd "$(dirname "$0")/../.." && pwd)
bash=${BASH_UNDER_TEST:-$BASH}
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

mkdir -p "$scratch/bin"
cat > "$scratch/bin/gh" << 'EOF'
#!/bin/bash
set -euo pipefail
filter=.
for arg in "$@"; do
  [ "${next:-}" != jq ] || filter=$arg
  next=
  [ "$arg" != --jq ] || next=jq
done
case "$1 $2" in
api*)
  path=${2%%\?*}
  case $path in
  */actions/runs/*/jobs) id=${path%/jobs} && file=jobs-${id##*/}.json ;;
  */actions/workflows/*) file=runs.json ;;
  */actions/runs/*) file=run-${path##*/}.json ;;
  *) echo "gh stub: no $path" >&2 && exit 1 ;;
  esac
  jq -r "$filter" "$FIXTURES/$file"
  ;;
"issue list") jq -r "$filter" "$FIXTURES/issues.json" ;;
*) echo "gh stub: no $1 $2" >&2 && exit 1 ;;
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

fixture() {
  fx=$scratch/$1
  rm -rf "$fx"
  mkdir -p "$fx"
  echo '{"workflow_id":7}' > "$fx/run-2.json"
  printf '{"workflow_runs":[{"id":2,"conclusion":null},{"id":1,"conclusion":"%s"}]}\n' "$2" > "$fx/runs.json"
  echo "{\"jobs\":[$3]}" > "$fx/jobs-1.json"
  echo '[{"number":9,"title":"Check on macOS fails on main"}]' > "$fx/issues.json"
}

main_check() {
  local event=$1 out code=0
  shift
  : > "$fx/output"
  out=$(cd "$here" && PATH=$scratch/bin:$PATH FIXTURES=$fx MAIN_CHECK_DRY=1 GITHUB_REPOSITORY=o/r \
    GITHUB_SERVER_URL=https://github.com GITHUB_RUN_ID=2 GITHUB_WORKFLOW="${TEST_WORKFLOW:-Check on macOS}" GITHUB_SHA=abc \
    GITHUB_REF_NAME=main GITHUB_EVENT_NAME=$event GITHUB_OUTPUT=$fx/output GITHUB_STEP_SUMMARY=$fx/summary \
    "$bash" .github/scripts/main-check.sh "$@" 2>&1) || code=$?
  printf '%s\n%s\nexit=%s\n' "$out" "$(cat "$fx/output")" "$code"
}

ran='{"name":"check","conclusion":"success","steps":[{"name":"Runs","conclusion":"success"}]}'
red='{"name":"check","conclusion":"failure","steps":[{"name":"Runs","conclusion":"failure"}]}'
idle='{"name":"build","conclusion":"skipped","steps":[]},{"name":"check","conclusion":"skipped","steps":[]}'
engineless='{"name":"build","conclusion":"failure","steps":[{"name":"Engine","conclusion":"failure"}]}'

fixture passed success "$ran"
out=$(main_check schedule seen)
expect "a run that passed on the commit is seen" "$out" '^seen=true$'
expect "and the scheduled run skips as a pass" "$out" '^exit=0$'

fixture failed failure "$red"
out=$(main_check schedule seen)
expect "a run that failed on the commit is seen" "$out" '^seen=true$'
expect "and the scheduled run that skips fails, not passes" "$out" '^exit=1$'
expect "naming the run that failed" "$out" '::error::https://github.com/o/r/actions/runs/1 ended in failure'

out=$(main_check workflow_dispatch seen)
expect "a run started by hand after a failure isn't failed by its gate" "$out" '^exit=0$'

fixture skipped success "$idle"
out=$(main_check schedule seen)
expect "a green run that checked nothing isn't seen" "$out" '^seen=false$'

fixture engineless failure "$engineless"
out=$(main_check schedule seen)
expect "a run with no engine isn't seen" "$out" '^seen=false$'
expect "so the commit is checked" "$out" '^exit=0$'

fixture report success "$ran"
out=$(main_check schedule report skipped false)
reject "a run whose checks were skipped closes no issue" "$out" 'gh issue close'
out=$(main_check schedule report success false)
reject "a pass with no engine found closes no issue" "$out" 'gh issue close'
out=$(main_check schedule report success true)
expect "a pass that checked closes the issue" "$out" 'gh issue close 9 '

linux_ran='{"name":"check on linux","conclusion":"success","steps":[{"name":"Runs","conclusion":"success"}]}'
mac_idle='{"name":"build on mac","conclusion":"skipped","steps":[]},{"name":"check on mac","conclusion":"skipped","steps":[]}'
fixture nightly success "$linux_ran,$mac_idle"
out=$(CHECK_ON=' on linux' main_check schedule seen)
expect "in a run that checks each OS, an OS that checked the commit is seen" "$out" '^seen=true$'
out=$(CHECK_ON=' on mac' main_check schedule seen)
expect "and another OS of that run, which checked nothing, isn't" "$out" '^seen=false$'
out=$(CHECK_ON=' on mac' CHECK_TITLE='Check on macOS' TEST_WORKFLOW=Nightly main_check schedule report success true)
expect "an OS's issue keeps its own title in a run that checks each OS" "$out" 'gh issue close 9 '

exit $status
