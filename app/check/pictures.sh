# check.sh runs this at 640.

seconds="${PICTURES_SECONDS:-20}"
rounds="${PICTURES_ROUNDS:-3}"
serve
cat > "$out/site/pictures.html" << 'HTML'
<title>one</title>
<body style="margin:0;height:100vh;background:#285ac8"
  onclick="history.pushState(null, '', '?two'); document.body.style.background = '#dc6e28'; document.title = 'two'">
HTML
page="${site}pictures.html"
log="$out/pictures.log"
results="$out/pictures.txt"
: > "$results"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: window opened [0-9]' || fail "the app didn't say which window opened"
first=$(grep '^browser: window opened ' "$log" | head -1 | cut -d' ' -f4)
a=$(today)
send click $sidebar_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: pictures. Browser wasn't the active app."
  exit 0
fi
case $(uname) in
Linux) left=10 right=640 wide=620 ;;
*) left=0 right=920 wide=900 ;;
esac
send place $left 40 $wide 500
send key n cmd
expect '^browser: window opened [0-9]' "⌘N didn't open a second window"
new_window_bar
second=$(grep '^browser: window opened ' "$log" | sed -n 2p | cut -d' ' -f4)
send window 2
send place $right 40 $wide 500
send click $(row 0)
expect "^browser: window $second shows $a\$" "the page didn't move into the second window"
expect "^browser: window $first pictures tab $a\$" "the first window got no picture of the page"
expect "^browser: window $first picture rests\$" "the first window's picture didn't step back"

taken() {
  grep -c "^browser: window $first pictures tab $a\$" "$log"
}
taken_by() {
  for _ in $(seq 100); do
    [ "$(taken)" -ge "$1" ] && return 0
    kill -0 "$pid" 2> /dev/null || gone
    sleep 0.1
  done
  fail "$2 didn't take the first window's picture again"
}
idle() {
  local r before
  before=$(taken)
  for r in $(seq "$rounds"); do
    python3 -I check/usage.py snap "$procs" "$out/pictures-a.json"
    end=$(($(date +%s) + seconds))
    while [ "$(date +%s)" -lt "$end" ]; do
      kill -0 "$pid" 2> /dev/null || gone
      sleep 1
    done
    python3 -I check/usage.py snap "$procs" "$out/pictures-b.json"
    echo "pictures: $1: $(python3 -I check/usage.py idle "$out/pictures-a.json" "$out/pictures-b.json")" |
      tee -a "$results"
  done
  [ "$(taken)" = "$before" ] ||
    fail "the first window took $(($(taken) - before)) pictures with the browser idle ($1)"
}

capture() {
  ../tools/window-screenshot.sh "$pid" "$out/pictures-$1.png" all > /dev/null 2>&1 ||
    echo "pictures: no capture of the $1 picture: the system refused it" | tee -a "$results"
}
# The picture as it first came, idle, after the move has settled.
sleep 10
capture first
idle "first picture"

n=$(taken)
send click $page_point
expect "^browser: title $a two\$" "a click on the page didn't change it"
taken_by $((n + 1)) "a same-page navigation"
n=$(taken)
go_from_bar "${page}?three"
expect "^browser: loaded $a ${page}?three\$" "the page didn't load again from the command bar"
taken_by $((n + 1)) "a page that loaded"
sleep 10 # settled 10 s, past the load's asks again, as the first picture was
capture refreshed
idle "refreshed picture"
exec 3>&-
quit

summary=$(awk -F': ' '/^pictures: (first|refreshed) picture: / {
    split($3, v, " "); k = ($2 ~ /^first/) ? "first" : "refreshed"
    n[k]++; c[k] += v[1]; w[k] += v[2]; if (v[2] > top[k]) top[k] = v[2]
  }
  END {
    printf "%.2f %.1f %.1f %.2f %.1f %.1f\n", c["first"] / n["first"], w["first"] / n["first"],
      top["first"], c["refreshed"] / n["refreshed"], w["refreshed"] / n["refreshed"], top["refreshed"]
  }' "$results")
read -r first_cpu first_wakes first_top refreshed_cpu refreshed_wakes refreshed_top << SUMMARY
$summary
SUMMARY
echo "pictures: mean first picture: ${first_cpu} percent, ${first_wakes} wakeups/s (most $first_top);" \
  "refreshed picture: ${refreshed_cpu} percent, ${refreshed_wakes} wakeups/s (most $refreshed_top)" |
  tee -a "$results"
awk -v r="$refreshed_wakes" -v t="$first_top" 'BEGIN { exit !(r <= t * 1.25 + 2) }' ||
  fail "idle with the refreshed picture, the browser woke $refreshed_wakes times a second, against at most $first_top with the first"
echo "ok: pictures, a same-page navigation and a load each took the first window's picture of the" \
  "page again, none was taken idle, and idle the browser woke $refreshed_wakes times a second" \
  "with the refreshed picture against $first_wakes with the first ($results)." \
  "Windows: $out/pictures-first.png, $out/pictures-refreshed.png"
