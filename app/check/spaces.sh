# check.sh runs this at 70.

page='data:text/html,<title>loading</title>
<script>
requestAnimationFrame(() => setTimeout(() => document.title = "ready"));
let frames = 0, ticks = 0, first = 0, last = 0, ticking = 0;
const say = () => document.title = "hidden f" + frames + " t" + ticks;
const count = (now) => {
  if (document.hidden) {
    if (!frames) first = now;
    frames++;
    last = now;
    say();
    requestAnimationFrame(count);
  }
};
document.onvisibilitychange = () => {
  clearInterval(ticking);
  document.title = document.hidden ? "hidden"
    : "visible " + frames + (frames ? " in " + Math.round(last - first) : "");
  if (document.hidden) {
    frames = ticks = 0;
    ticking = setInterval(() => (ticks++, say()), 1000);
    requestAnimationFrame(count);
  }
};
</script>'
serve
log="$out/spaces.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the Spaces test page didn't draw"
first=$(space)
await "^browser: spaces $first\$" || fail "the app didn't start with one Space"
a=$(today)
send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: Spaces. Browser wasn't the active app, so the page ignored the click."
  exit 0
fi

send menu New Space…
expect '^browser: command new-space via ui$' "New Space… didn't run New Space"
expect "^browser: spaces $first [0-9]*\$" "New Space didn't make a second Space"
second=$(grep '^browser: spaces' "$log" | tail -1 | cut -d' ' -f4)
expect "^browser: space $second in " "New Space didn't show the new Space"
expect "^browser: title $a hidden\$" "the first Space's page didn't go hidden as the new Space showed"
expect '^browser: today *$' "the new Space didn't start with no tabs: Today is \"$(today)\""
sleep 2 # the hidden page would draw frames in this window if it rendered off screen
send key t cmd
expect '^browser: ui2 field shown EmptySpace$' "⌘T in the new, empty Space didn't open its One Field"
field_keyboard "⌘T in the new Space didn't give One Field the keyboard"
send type "http://localhost:$port/one.html"
send key return
expect "^browser: loaded [0-9]* http://localhost:$port/one.html\$" "the new Space's One Field didn't open one.html"
b=$(today)
[ "$b" != "$a" ] && [ "${b#* }" = "$b" ] ||
  fail "the new Space's Today is \"$b\", not one tab of its own"

send key 1 ctrl
expect '^browser: command select-space via \(page\|ui\)$' "⌃1 didn't run Go to Space 1"
expect "^browser: space $first in " "⌃1 didn't show the first Space"
expect "^browser: title $a visible 0\$" \
  "the first Space's page drew frames while hidden, or didn't come back: $(grep "^browser: title $a " "$log" | tail -1)"
expect "^browser: today $a\$" "the first Space's Today isn't its own: \"$(today)\""
for _ in 1 2 3; do
  send key 2 ctrl
  expect "^browser: space $second in " "⌃2 didn't show the second Space"
  sleep 0.3
  send key 1 ctrl
  expect "^browser: space $first in " "⌃1 didn't show the first Space"
  sleep 0.3
done
send key right alt cmd
expect "^browser: space $second in " "⌥⌘→ didn't show the next Space"
send key left alt cmd
expect "^browser: space $first in " "⌥⌘← didn't show the previous Space"
exec 3>&-
quit
times=$(sed -n 's/^browser: space [0-9]* in \([0-9.]*\) ms$/\1/p' "$log" | sort -n | paste -sd' ' -)
echo "ok: New Space makes and shows an empty Space whose ⌘T opens One Field; each Space keeps its" \
  "own tabs; ⌃1, ⌃2, ⌥⌘→ and ⌥⌘← switch Spaces (${times:-no timing} ms); a hidden Space's page" \
  "drew no frames."
