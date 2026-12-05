# check.sh runs this at 120.

page='data:text/html;charset=utf-8,<title>loading</title>
<p style="font:24px system-ui">apple banana apple cherry apple 日本語</p>
<p style="font:24px system-ui;margin-top:3000px">far</p>
<script>
requestAnimationFrame(() => setTimeout(() => document.title = "ready"));
let unzoomed = devicePixelRatio;
onclick = () => { unzoomed = devicePixelRatio; };
onresize = () => document.title = "zoom " + Math.round(100 * devicePixelRatio / unzoomed);
onscroll = () => document.title = "scrolled " + Math.round(scrollY);
onkeydown = e => { if (e.key.length == 1 && !e.metaKey && !e.ctrlKey) document.title = "typed " + e.key; };
</script>'
serve
log="$out/find.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the find test page didn't draw"
first=$(today)
send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: find in page. Browser wasn't the active app, so the page ignored the click."
  exit 0
fi
expect_find() {
  expect "^browser: find $1 $2\$" "$3: $(grep "^browser: find $1 " "$log" | tail -1)"
}
in_find() {
  for _ in $(seq 20); do
    send state
    [ "$key" = GPUIPanel ] && return 0
    sleep 0.1
  done
  fail "$1: the keyboard is in $key, on $focus, not the Top Pill's find"
}
in_page() {
  send state
  [ "$key" = BrowserCoreNSWindow ] && [ "$focus" = RenderWidgetHostViewCocoa ] ||
    fail "$1: the keyboard is in $key, on $focus, not the page"
}

post key f cmd
shortcut=$step
send type apple
expect '^browser: command find via page$' "⌘F with the page focused didn't reach the UI" "$shortcut"
expect "^browser: ui2 find $first\$" "⌘F didn't open find in the Top Pill" "$shortcut"
expect '^browser: field Find on page has the keyboard$' "⌘F didn't give the Top Pill's find the keyboard" \
  "$shortcut"
expect_find "$first" "open 1 of 3 apple" "typing right after ⌘F didn't find in the page"
../tools/window-screenshot.sh "$pid" "$out/find.png" || fail "no window to capture"
send key return
expect_find "$first" "open 2 of 3 apple" "return didn't go to the next match"
send key return shift
expect_find "$first" "open 1 of 3 apple" "shift-return didn't go back a match"
send key g cmd shift
expect_find "$first" "open 3 of 3 apple" "⇧⌘G in the find didn't go back, round to the last"
send key g cmd
expect_find "$first" "open 1 of 3 apple" "⌘G in the find didn't go on, round to the first"
send type z
expect_find "$first" "open -\{0,1\}[0-9]* of 0 applez" "a text the page doesn't have didn't find nothing"
send key backspace
expect_find "$first" "open [1-3] of 3 apple" "the find didn't find the text again"

send click $page_point
in_page "after a click on the page under the find"
send type x
expect '^browser: title [0-9]* typed x$' "x typed after a click on the page didn't reach it"
send key g cmd
expect '^browser: command find-next via page$' "⌘G with the page focused didn't reach the UI"
expect_find "$first" "open [1-3] of 3 apple" "⌘G with the page focused didn't find the text as it was"
grep -q "^browser: find $first open [0-9-]* of [0-9-]* applex" "$log" &&
  fail "x typed with the page focused went to the find"

send key f cmd
in_find "⌘F with the find open"
send key escape
expect_find "$first" "closed" "escape didn't close the find"
in_page "after escape closed the find"
send type k
expect '^browser: title [0-9]* typed k$' "the page didn't get a key typed after escape closed the find"

top="key up cmd"
[ "$(uname)" = Darwin ] || top="key home"
send key f cmd
in_find "⌘F after escape"
for _ in 1 2 3 4 5; do send key backspace; done
send type far
expect_find "$first" "open 1 of 1 far" "the find didn't find the text below the fold"
expect '^browser: title [0-9]* scrolled [1-9][0-9]*$' "the find didn't scroll the page to the match"
send key escape
expect_find "$first" "closed" "escape didn't close the find"
send $top
expect '^browser: title [0-9]* scrolled 0$' "$top didn't scroll the page to its top"
send key j cmd
expect '^browser: command jump-to-selection via \(page\|ui\)$' "⌘J didn't reach the UI"
expect '^browser: title [0-9]* scrolled [1-9][0-9]*$' "⌘J didn't scroll the page to its selection"

send click $page_point
send key - cmd
expect '^browser: command zoom-out via page$' "⌘- with the page focused didn't reach the UI"
expect "^browser: zoom $first 90%\$" "⌘- didn't zoom the page out to 90 %"
expect '^browser: title [0-9]* zoom 90$' "⌘- didn't zoom the page out"
send key 0 cmd
expect '^browser: command actual-size via page$' "⌘0 with the page focused didn't reach the UI"
expect "^browser: zoom $first 100%\$" "⌘0 didn't zoom the page back to 100 %"

open_from_bar "http://localhost:$port/one.html"
second=$tab
send key f cmd
expect "^browser: ui2 find $second\$" "⌘F in a new tab didn't open its find"
send type One
expect_find "$second" "open 1 of [1-9][0-9]* One" "the new tab's find didn't find"
send key escape
expect_find "$second" "closed" "escape didn't close the new tab's find"
exec 3>&-
quit
echo "ok: ⌘F opens find in the Top Pill from the page with the keyboard, what's typed right after it" \
  "lands there and finds \"n of m\"; return, shift-return, ⌘G and ⇧⌘G go through the matches from" \
  "the find and the page; a text the page doesn't have finds nothing; escape closes it and gives" \
  "the page the keyboard; a find below the fold scrolls to it and ⌘J jumps back; ⌘- and ⌘0 zoom;" \
  "a new tab finds on its own. Window: $out/find.png"
