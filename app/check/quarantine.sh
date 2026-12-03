#!/bin/sh
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
repo=${GITHUB_REPOSITORY:-MartinPTielemans/woven}
days=14

lines() {
  strip < "$dir/quarantine.$1"
}

strip() {
  sed -e '/^[[:space:]]*#/d' -e '/^[[:space:]]*$/d'
}

squeeze() {
  printf '%s\n' "$1" | sed -e 's/[[:space:]][[:space:]]*/ /g' -e 's/^ //' -e 's/ $//'
}

day() {
  date -u -d "$1" +%s 2> /dev/null || date -u -j -f '%Y-%m-%d %H:%M:%S' "$1 00:00:00" +%s 2> /dev/null
}

stamp() {
  date -u -d "$1" +%s 2> /dev/null || date -u -j -f %Y-%m-%dT%H:%M:%SZ "$1" +%s 2> /dev/null
}

known='' gave_up=''
state_of() {
  case $known in
  *" $1:"*)
    state=${known#*" $1:"}
    state=${state%% *}
    return
    ;;
  esac
  tries=0
  for wait in 5 15 30 ''; do
    tries=$((tries + 1))
    if state=$(gh issue view "$1" --repo "$repo" --json state -q .state 2>&1); then
      known="$known $1:$state "
      return
    fi
    case $state in *"Could not resolve to an issue"*) return ;; esac
    [ -z "$gave_up" ] && [ -n "$wait" ] || break
    sleep "$wait"
  done
  gave_up=1
  if [ "$tries" = 1 ]; then times=once; else times="$tries times"; fi
  state="unread, asked $times: $state"
}

case ${1:-} in
match)
  [ $# = 5 ] || { echo "usage: quarantine.sh match <os> <run> <session> <FAIL line>" >&2; exit 2; }
  os=$2 run=$3 session=$4
  said=$(squeeze "$5")
  [ -f "$dir/quarantine.$os" ] || { echo "quarantine.sh: no check/quarantine.$os" >&2; exit 2; }
  lines "$os" | {
    while read -r name issue added step; do
      case $name in
      "$run") ;;
      "$run@$session") ;;
      *) continue ;;
      esac
      step=$(squeeze "$step")
      case $said in
      "$step"*)
        echo "$issue"
        exit 0
        ;;
      esac
    done
    exit 1
  }
  ;;
list)
  [ $# = 2 ] || { echo "usage: quarantine.sh list <os>" >&2; exit 2; }
  file=app/check/quarantine.$2
  [ -f "$dir/quarantine.$2" ] || { echo "quarantine.sh: no $file" >&2; exit 2; }
  if [ -z "$(lines "$2")" ]; then
    echo "Nothing is quarantined in $file."
    exit 0
  fi
  echo "Quarantined in $file: these run and show above, but their failures don't fail the check."
  echo
  echo "| Run | Step | Issue | Since |"
  echo "|---|---|---|---|"
  lines "$2" | while read -r name issue added step; do
    step=$(squeeze "$step" | tr '|' '/')
    echo "| $name | ${step:-any} | [$issue](https://github.com/$repo/issues/${issue#\#}) | $added |"
  done
  ;;
lint)
  format_only=
  case ${2:-} in
  '') ;;
  --format) format_only=1 ;;
  *) echo "usage: quarantine.sh lint [--format]" >&2; exit 2 ;;
  esac
  status=0
  [ -n "$format_only" ] || now=$(day "$(date -u +%Y-%m-%d)")
  all=" $(sh "$dir/../check.sh" --runs) "
  named='' held=''
  bad() {
    status=1
    if [ -n "${GITHUB_ACTIONS:-}" ]; then
      echo "::error file=app/check/$1,line=$2::$3"
    else
      echo "app/check/$1:$2: $3" >&2
    fi
  }
  for os in mac windows linux; do
    file=quarantine.$os
    [ -f "$dir/$file" ] || { bad "$file" 1 "there's no $file"; continue; }
    n=0
    while IFS= read -r line || [ -n "$line" ]; do
      n=$((n + 1))
      case $(squeeze "$line") in '' | '#'*) continue ;; esac
      set -f
      # shellcheck disable=SC2086
      set -- $line
      set +f
      name=${1:-} issue=${2:-} added=${3:-}
      run=${name%%@*} session=
      case $name in *@*) session=${name#*@} ;; esac
      case "$os $run" in
      "linux drops" | "linux ime") [ -z "$session" ] || bad "$file" "$n" "$run takes no session" ;;
      *)
        case $all in *" $run "*) ;; *) bad "$file" "$n" "check.sh has no run $run" ;; esac
        case "$os:$session" in
        *: | linux:xvfb | linux:sway | linux:kwin | linux:wayland) ;;
        linux:*) bad "$file" "$n" "Linux has no session $session: xvfb, sway, kwin or wayland" ;;
        *) bad "$file" "$n" "only Linux names a session" ;;
        esac
        ;;
      esac
      number=${issue#\#}
      case "$issue:$number" in
      '#'*:*[!0-9]* | *: | [!#]*) bad "$file" "$n" "the second field is the issue that owns it, such as #2197, not \"$issue\"" ;;
      *)
        named="$named $number"
        held="$held $os:$name#$number "
        if [ -z "$format_only" ]; then
          state_of "$number"
          [ "$state" = OPEN ] || bad "$file" "$n" "its issue $issue isn't open ($state): a fixed run leaves the list"
        fi
        ;;
      esac
      case $added in
      [0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]) since=$(day "$added") || since= ;;
      *) since= ;;
      esac
      if [ -z "$since" ]; then
        bad "$file" "$n" "the third field is the day it went in, YYYY-MM-DD, not \"$added\""
      elif [ -z "$format_only" ] && [ "$since" -gt "$now" ]; then
        bad "$file" "$n" "it went in on $added, after today"
      elif [ -z "$format_only" ] && [ $(((now - since) / 86400)) -gt "$days" ]; then
        bad "$file" "$n" "it has been listed $(((now - since) / 86400)) days, over $days: fix $run, or renew the line with a new day if $issue says why it waits"
      fi
    done < "$dir/$file"
  done
  if [ -z "$format_only" ]; then
    clock=$(date -u +%s)
    # shellcheck disable=SC2016
    gh issue list --repo "$repo" --state open --search 'in:title "fails on main twice running"' --json number,title,createdAt,body \
      -q '.[] | . as $i | ($i.title | gsub("[\r\n\t]"; " ")) as $title
        | if ($title | test(": the .+ run .*fails on main twice running$")) then "\($i.number) \($i.createdAt) - \($title)"
          else ((.body // "") | gsub("\r"; "") | split("\n")) as $lines
            | [$lines[] | select(startswith("- `"))] as $bullets
            | [$bullets[] | capture("^- `(?<run>[^`\\s]+)` since (?<since>[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z): ")] as $runs
            | if ($runs | length) == 0 or ($runs | length) != ($bullets | length) then "\($i.number) ! ! \($title)"
              else $runs[] | "\($i.number) \(.since) \(.run) \($title)" end end' > "${TMPDIR:-/tmp}/twice.$$" ||
      { echo "quarantine.sh: couldn't list the issues of runs red twice running" >&2; status=1; }
    while read -r number opened run title; do
      if [ "$opened" = ! ]; then
        bad quarantine.sh 1 "#$number, $title: its list of runs can't be read, so whether each is fixed or quarantined within the hour can't be told"
        continue
      fi
      since=$(stamp "$opened") ||
        { bad quarantine.sh 1 "#$number, $title: can't read the time \"$opened\""; continue; }
      [ $((clock - since)) -ge 3600 ] || continue
      if [ "$run" = - ]; then
        case " $named " in *" $number "*) continue ;; esac
        bad quarantine.sh 1 "#$number, $title, is open an hour on and no quarantine line names it: fix the run or quarantine it"
      else
        case $title in
        *macOS*) os=mac ;;
        *Windows*) os=windows ;;
        *) os=linux ;;
        esac
        case $held in *" $os:$run#$number "* | *" $os:${run%@*}#$number "*) continue ;; esac
        bad quarantine.sh 1 "#$number, $title, lists the $run run an hour on and no line in quarantine.$os names it under #$number: fix the run or quarantine it"
      fi
    done < "${TMPDIR:-/tmp}/twice.$$"
    rm -f "${TMPDIR:-/tmp}/twice.$$"
  fi
  exit "$status"
  ;;
weeks)
  [ $# -le 2 ] || { echo "usage: quarantine.sh weeks [<n>]" >&2; exit 2; }
  n=${2:-8}
  case $n in '' | *[!0-9]* | 0*) echo "quarantine.sh: weeks takes a number of weeks, such as 8" >&2; exit 2 ;; esac
  at=$(git -C "$dir" rev-parse --show-prefix 2> /dev/null) &&
    [ "$(git -C "$dir" rev-parse --is-shallow-repository)" = false ] ||
    { echo "quarantine.sh: weeks reads the lists' history in git, which a shallow clone lacks" >&2; exit 2; }
  row() {
    all=0 cells=
    for os in mac windows linux; do
      if [ -z "$2" ]; then
        count=$(lines "$os" | wc -l)
      elif git -C "$dir" cat-file -e "$2:${at}quarantine.$os" 2> /dev/null; then
        count=$(git -C "$dir" show "$2:${at}quarantine.$os" | strip | wc -l)
      else
        cells="$cells – |"
        continue
      fi
      count=$((count + 0))
      all=$((all + count))
      cells="$cells $count |"
    done
    echo "| $1 |$cells $all |"
  }
  today=$(day "$(date -u +%Y-%m-%d)")
  monday=$((today - ($(date -u +%u) - 1) * 86400))
  echo "Quarantine lines as each week began (Monday 00:00 UTC), and now:"
  echo
  echo "| Week of | Mac | Windows | Linux | All |"
  echo "|---|---|---|---|---|"
  i=$((n - 1))
  while [ "$i" -ge 0 ]; do
    start=$((monday - i * 604800))
    commit=$(git -C "$dir" rev-list -1 --first-parent --before="@$start" HEAD)
    [ -n "$commit" ] && row "$(date -u -d "@$start" +%Y-%m-%d 2> /dev/null || date -u -r "$start" +%Y-%m-%d)" "$commit"
    i=$((i - 1))
  done
  row now ""
  ;;
*)
  echo "usage: quarantine.sh match <os> <run> <session> <FAIL line> | list <os> | lint | weeks [<n>]" >&2
  exit 2
  ;;
esac
