#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
repo_url=$(cat "$here/app/branding/repository")
repo=${repo_url#https://github.com/}
branch=${REWORK_BRANCH:-dev/rework}
to=${REWORK_APPS:-/Applications}
work=${REWORK_WORK:-$HOME/.cache/woven-rework}
locks=${REWORK_VM_LOCKS:-$HOME/.cache/tart/locks}
name=$(cat "$here/app/branding/rework/name")
id=$(cat "$here/app/branding/rework/id")
dry=
[ "${1:-}" != --dry-run ] || dry=1

say() { echo "rework-refresh: $(date -u +%FT%RZ) $*"; }
skip() {
  say "skipped: $*"
  exit 0
}

! pgrep -f "$to/$name.app/Contents" >/dev/null || skip "$name is running"

held() {
  local lock pattern level free
  for lock in "$locks"/*/; do
    [ -d "$lock" ] || continue
    echo "the check VM's lock $(basename "$lock") is held ($(cat "$lock/who" 2>/dev/null || echo "by no one named"))"
    return
  done
  for pattern in "tart run" "engine/build.sh" "autoninja" "ninja -C" "mind2web" "ilo-bench" \
    "cargo build" "cargo test" "cargo run" "rustc"; do
    if pgrep -f "$pattern" >/dev/null; then
      echo "a heavy job runs ($pattern)"
      return
    fi
  done
  if [ "$(uname -s)" = Darwin ]; then
    level=$(sysctl -n kern.memorystatus_vm_pressure_level)
    [ "$level" = 1 ] || { echo "memory is under pressure (level $level)"; return; }
  fi
  free=$(df -Pk "$HOME" | awk 'NR == 2 { print int($4 / 1048576) }')
  [ "$free" -ge 60 ] || echo "the disk has $free GB free, under 60"
}
swap() {
  [ "$(uname -s)" = Darwin ] || { echo 0; return; }
  sysctl -n vm.swapusage | sed -n 's/.*used = \([0-9]*\).*/\1/p'
}
between() {
  [ "$(uname -s)" = Darwin ] || return 0
  local level
  level=$(sysctl -n kern.memorystatus_vm_pressure_level)
  [ "$level" != 4 ] || skip "stopped before $1: memory is critical; nothing was installed"
  [ "$(swap)" -le $((swap0 + 1536)) ] || skip "stopped before $1: swap grew past 1.5 GB; nothing was installed"
}

look_green() {
  gh api graphql -F owner="${repo%%/*}" -F name="${repo#*/}" -F ref="refs/heads/$branch" -f query='
    query($owner: String!, $name: String!, $ref: String!) {
      repository(owner: $owner, name: $name) { ref(qualifiedName: $ref) { target { ... on Commit {
        history(first: 50) { nodes { oid status { context(name: "look-build") { state } } } }
      } } } }
    }' --jq '[.data.repository.ref.target.history.nodes[] |
      select(.status.context.state == "SUCCESS") | .oid][0] // empty'
}
green() {
  gh run list --repo "$repo" --branch "$branch" --workflow "$1" --status success --limit 30 \
    --json headSha --jq '.[].headSha'
}
commit=$(look_green) source="look-build marked it green"
if [ -z "$commit" ]; then
  source="CI and UI on Linux passed on it, as no commit has a look-build mark"
  ui=$(green app-linux.yml)
  for sha in $(green ci.yml); do
    if grep -qx "$sha" <<<"$ui"; then
      commit=$sha
      break
    fi
  done
fi
[ -n "$commit" ] || skip "no commit on $branch is marked look-build green or has CI and UI on Linux green"
installed=$(cat "$work/installed" 2>/dev/null || true)
if [ "$installed" = "$commit" ] && [ -d "$to/$name.app" ]; then
  skip "$to/$name.app is $commit already"
fi
holder=$(held)

if [ -n "$dry" ]; then
  say "would build $branch at $commit ($source) in $work/tree with app/setup.sh prebuilt, app/build.sh rework"
  say "would install it ($id) as $to/$name.app, replacing ${installed:-nothing}"
  say "its profile: ~/Library/Application Support/$name, its Keychain item: $name Safe Storage, both kept"
  [ -z "$holder" ] || say "would skip now: $holder"
  exit 0
fi
[ -z "$holder" ] || skip "$holder"

[ "$(uname -sm)" = "Darwin arm64" ] || { echo "rework-refresh: the copy is built on a Mac with Apple silicon." >&2; exit 1; }
[ "$here" != "$(cd "$work/tree" 2>/dev/null && pwd)" ] ||
  { echo "rework-refresh: run it from a checkout other than $work/tree." >&2; exit 1; }
swap0=$(swap)
say "building $branch at $commit ($source)"
git -C "$here" fetch -q "$repo_url.git" "+refs/heads/$branch:refs/woven-rework/head"
git -C "$here" merge-base --is-ancestor "$commit" refs/woven-rework/head ||
  { echo "rework-refresh: $commit isn't on $branch." >&2; exit 1; }
mkdir -p "$work"
[ -d "$work/tree" ] || git -C "$here" worktree add -q --detach "$work/tree" "$commit"
git -C "$work/tree" checkout -q --detach "$commit"
(cd "$work/tree/app" && ./setup.sh prebuilt)
between "the build"
(cd "$work/tree/app" && CARGO_BUILD_JOBS=4 nice -n 10 ./build.sh rework)
between "the install"
identity=${SIGN_IDENTITY:-$(security find-identity -v -p codesigning |
  sed -n 's/^ *1) [0-9A-F]* "\(.*\)"$/\1/p')}
if [ -n "$identity" ] && [ "$identity" != - ]; then
  cp /usr/bin/true "$work/sign-probe"
  perl -e 'alarm 60; exec @ARGV' codesign --force -s "$identity" --timestamp=none "$work/sign-probe" ||
    { echo "rework-refresh: signing with $identity asked, hung or failed; nothing was installed." >&2; exit 1; }
  rm -f "$work/sign-probe"
fi
SIGN_IDENTITY=$identity "$work/tree/tools/install.sh" --rework "$to"
echo "$commit" >"$work/installed"
say "installed $commit as $to/$name.app"
