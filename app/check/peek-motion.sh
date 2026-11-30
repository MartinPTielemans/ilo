# check.sh runs this at 580.

if [ "$(uname)" = Darwin ]; then
  echo "skip: peek-motion. The Mac's Peek page is in its own window, scaling with the card."
  exit 0
fi
if [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ] && [ "${BROWSER_HEADLESS:-xvfb}" = xvfb ] &&
  [ "${BROWSER_XVFB:-}" != kwin ]; then
  echo "skip: peek-motion. Under Xvfb with no compositor, Peek's dim is drawn opaque."
  exit 0
fi
if [ "${BROWSER_XVFB:-}" = kwin ]; then
  echo "skip: peek-motion, under KWin: a frame shows Peek's resting frame outside its card (#2640)."
  exit 0
fi
serve
target="http://localhost:$port/peek-motion-target.html"
printf '%s' "<title>loading</title>
<body style=\"margin:0;height:100vh;background:rgb(0,176,0)\">
<a href=\"$target\" style=\"position:fixed;left:0;top:0;width:100%;height:40%;font:24px system-ui;color:rgb(0,90,0)\">
A link to another site</a>
<script>requestAnimationFrame(() => requestAnimationFrame(() => document.title = \"ready\"));</script>" \
  > "$out/site/peek-motion.html"
printf '%s' "<title>loading</title><body style=\"margin:0;height:100vh;background:rgb(224,0,224)\">
<script>
const first = innerWidth + 'x' + innerHeight;
let painted = '', before = 0, after = 0;
const say = () => document.title = 'peek ready ' + first + ' ' + painted + ' ' + innerWidth + 'x' +
  innerHeight + ' ' + before + ' ' + after;
addEventListener('resize', () => { painted ? (after++, say()) : before++; });
requestAnimationFrame(() => requestAnimationFrame(() => { painted = innerWidth + 'x' + innerHeight; say(); }));
</script>" > "$out/site/peek-motion-target.html"
log="$out/peek-motion.log"
frames="$out/peek-frames"
step=0
rm -f "$saved"
rm -rf "$frames"
BROWSER_DRIVE=1 BROWSER_URL="${site}peek-motion.html" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the green page didn't draw"
a=$(today)
send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: peek-motion. Browser wasn't the active app, so the page ignored the click."
  exit 0
fi
animations=
if windows && [ -n "${GITHUB_ACTIONS:-}" ] && [ "$(last 'reduce motion')" = on ]; then
  windows_animations 1 || fail "PowerShell didn't turn Windows' animations on"
  animations=off
  expect '^browser: reduce motion off$' "Windows' animations turned on didn't bring the app's motion back"
fi
if [ "$(last 'reduce motion')" = on ]; then
  exec 3>&-
  quit
  echo "skip: peek-motion. The system's animations are off, so the app keeps still and Peek doesn't move."
  exit 0
fi
send layout
content=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout' |
  sed 's/^browser: layout content \([0-9]*x[0-9]*\),.*/\1/')
width=${content%x*}
height=${content#*x}

film() {
  stop="$frames/$1.stop"
  ../tools/window-frames.sh "$pid" 60 "$stop" 0 0 "$width" "$height" "$frames/$1-flat" \
    "$frames/$1" > "$frames/$1.txt" 2> "$frames/$1-capture.log" &
  capture=$!
  capturing "$capture" "$stop"
  for _ in $(seq 600); do
    grep -q '^capturing' "$frames/$1.txt" 2> /dev/null && return 0
    kill -0 "$capture" 2> /dev/null || break
    sleep 0.1
  done
  why=$(tail -1 "$frames/$1-capture.log")
  case "$why" in
  "Reads only"* | "Copies the screen only"*)
    exec 3>&-
    quit
    echo "skip: peek-motion, which can't film the window here: $why"
    exit 0
    ;;
  esac
  fail "the window's filming didn't start: $why"
}
stop_film() {
  touch "$stop"
  wait "$capture" || fail "the window's filming failed: $(tail -1 "${stop%.stop}-capture.log")"
}
mkdir -p "$frames"

round() {
  film "open-$1"
  send click 600 200 shift
  expect "^browser: link preview [1-9][0-9]* $target\$" "⇧-click on the link didn't open Peek"
  p=$(grep "^browser: link preview [1-9][0-9]* $target\$" "$log" | tail -1 | cut -d' ' -f4)
  expect '^browser: link preview shown$' "Peek's window didn't show"
  expect '^browser: link preview settled$' "Peek didn't settle"
  stop_film
  expect "^browser: title $p peek ready " "Peek's page didn't draw"
  rest=$(grep '^browser: link preview page at ' "$log" | tail -1 | sed 's/^browser: link preview page at //')
  [ -n "$rest" ] || fail "Peek didn't say where its page rests"
  whole=$(echo "$rest" | awk '{ printf "\\(%d\\|%d\\)x\\(%d\\|%d\\)", $3, $3 + 0.999, $4, $4 + 0.999 }')
  await "^browser: title $p peek ready [0-9x]* [0-9x]* $whole " || true
  said=$(grep "^browser: title $p peek ready " "$log" | tail -1 | sed 's/.*peek ready //')
  sizes=$(echo "$said" | awk -v rest="$(echo "$rest" | cut -d' ' -f3,4)" '{ printf "read %s at its first script, %s at its first frame and %s at last, resized %d times before that frame and %d after, against its resting %s", $1, $2, $3, $4, $5, rest }')
  echo "Peek's page $sizes" >> "$frames/sizes.txt"
  echo "$rest $said" | awk '{ split($10, size, "x");
      exit !(size[1] - $3 <= 1 && $3 - size[1] <= 1 && size[2] - $4 <= 1 && $4 - size[2] <= 1 && $11 + $12 <= 1) }' ||
    resized=$sizes
  film "close-$1"
  send key escape
  expect '^browser: link preview hidden$' "Esc didn't close Peek"
  expect "^browser: tab $p closed\$" "Esc didn't close Peek's page"
  stop_film
}

resized=
rounds=8
[ -z "${WAYLAND_DISPLAY:-}" ] || rounds=24
for n in $(seq $rounds); do
  round $n
  # shellcheck disable=SC2086
  python3 -I check/peek_motion.py "$frames" "$width" $(echo "$rest" | sed 's/ from / /') \
    > "$out/peek-motion.txt" 2>&1 && status=0 || status=$?
  case $status in
  0) [ -n "${WAYLAND_DISPLAY:-}" ] || break ;;
  2) ! grep -q "isn't drawn blended" "$out/peek-motion.txt" || break ;;
  *) break ;;
  esac
done
[ "$(today)" = "$a" ] || fail "Peek opened a tab: Today is \"$(today)\""
exec 3>&-
quit
[ -z "$animations" ] || windows_animations 0 || fail "PowerShell didn't turn Windows' animations off again"
case $status in
0) ;;
2) if windows; then
     fail "the frames can't say where Peek's card is: $(grep -v '^open-\|^close-' "$out/peek-motion.txt" | tail -1)"
   fi
   echo "skip: peek-motion, as the frames can't say where the card is here: $(grep -v '^open-\|^close-' "$out/peek-motion.txt" | tail -1)"
   exit 0 ;;
*)
   wrong=$(grep 'FAIL' "$out/peek-motion.txt" | tr '\n' ' ')
   if grep -q "WRONG: the window's page shows undimmed inside the card" "$out/peek-motion.txt"; then
     fail "a frame shows the window's page undimmed inside Peek's card: $wrong"
   fi
   fail "a frame shows Peek's resting frame outside its card: $wrong" ;;
esac
[ -z "$resized" ] || fail "Peek's page was resized more than once, or not to its resting size: it $resized"
covers=$(sed -n 's/^browser: link preview cover shown in \([0-9.]*\) ms$/\1/p' "$log" | sort -n)
late=$(grep -c '^browser: link preview cover not shown in ' "$log" || true)
if [ -n "$covers" ] || [ "$late" != 0 ]; then
  echo "note: $(echo "$covers" | grep -c .) closes held Peek's page for their covering frame, \
$(echo "$covers" | awk '{ a[NR] = $1 } END { if (NR) printf "%s ms at the median and %s ms at most", a[int((NR + 1) / 2)], a[NR] }'); \
the wait ran out $late times"
fi
echo "ok: Peek grows from the link and shrinks back into it with only its card on screen: each frame shows the window's page at a point of Peek's resting frame until the card reaches it and once it has left, never undimmed inside the card, and its page was resized once at most, to its resting size. Its sizes: $(tail -1 "$frames/sizes.txt"). Frames: build/check/peek-frames, read in build/check/peek-motion.txt; $(grep '^left out: ' "$out/peek-motion.txt" | tail -1)"
