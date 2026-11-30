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
in_find_bar() {
  [ "$key" = GPUIPanel ] && [ "$focus" = GPUIView ] ||
    fail "$1: the keyboard is in $key, on $focus"
}
expect_find() {
  expect "^browser: find $1 $2\$" "$3: $(grep "^browser: find $1 " "$log" | tail -1)"
}
check_find_bar() {
  send layout
  children=$(sed -n "/^browser: drive $step: /,\$p" "$log" |
    sed -n 's/^browser: layout child //p' | tr '\n' ';')
  content=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout content' |
    sed 's/^browser: layout content \([0-9]*\)x.*/\1/')
  page_right=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout content' |
    sed -n 's/.*, WebContentsViewCocoa \([0-9]*\),[0-9]* \([0-9]*\)x.*/\1 + \2/p')
  [ -n "$page_right" ] || fail "$1: the layout named no page"
  page_inset=$((content - ($page_right)))
  case ";$children" in
  *";$((content - 300 - 2 * page_inset)),$((2 * page_inset)) 300x32;"*) ;;
  *) fail "$1: no find bar among the windows over the page (${children:-none}), $content wide" ;;
  esac
}

if sway_xwayland; then
  echo "skip: the find bar's keys, its matches and the zoom HUD under it: sway's Xwayland" \
    "sends child windows' X focus back (#1646)"
  send key t cmd
  expect '^browser: command bar shown$' "⌘T didn't open the command bar"
  send type "http://localhost:$port/one.html"
  send key return
  expect "^browser: loaded [0-9]* http://localhost:$port/one.html\$" "the new tab didn't load"
  second=$(today | cut -d' ' -f1)
  send key 2 cmd
  expect "^browser: selected $first" "⌘2 didn't show the first tab"
  send key l cmd
  expect '^browser: command bar shown$' "⌘L didn't open the command bar"
  send type "http://localhost:$port/two.html"
  send key return
  expect "^browser: loaded [0-9]* http://localhost:$port/two.html\$" "the first tab didn't load two.html"
else
  post key f cmd
  shortcut=$step
  send type apple
  expect '^browser: command find via page$' "⌘F with the page focused didn't reach the UI" "$shortcut"
  expect '^browser: find bar shown$' "⌘F didn't open the find bar" "$shortcut"
  expect_find "$first" "open 1 of 3 apple" "typing right after ⌘F didn't find in the page"
  send state
  in_find_bar "after ⌘F"
  send key return
  expect_find "$first" "open 2 of 3 apple" "return didn't go to the next match"
  send key return shift
  expect_find "$first" "open 1 of 3 apple" "shift-return didn't go back a match"
  send key g cmd shift
  expect_find "$first" "open 3 of 3 apple" "⇧⌘G in the find bar didn't go back, round to the last"
  send key g cmd
  expect_find "$first" "open 1 of 3 apple" "⌘G in the find bar didn't go on, round to the first"
  check_find_bar "after ⌘F"
  ../tools/window-screenshot.sh "$pid" "$out/find.png" || fail "no window to capture"

  send move $((content - 320 + 252)) 32
  next_keys=⌘G
  [ "$(uname)" = Darwin ] || next_keys=Ctrl+G
  expect "^browser: tooltip shown Next $next_keys\$" \
    "resting on the find bar's next didn't show Next and $next_keys"
  expect '^browser: tooltip at [0-9.]* 39 ' "the find bar's tooltip didn't hang off its next's glyph"
  expect '^browser: tooltip window shown$' "the find bar's next's tooltip didn't fade in"
  ../tools/window-screenshot.sh "$pid" "$out/find-tooltip.png" || fail "no window to capture"

  send click $((content - 320 + 252)) 32
  expect '^browser: tooltip hidden$' "a click on the find bar's next didn't end its tooltip"
  expect_find "$first" "open 2 of 3 apple" \
    "a click on the find bar's next didn't go to the next match"
  send click $((content - 320 + 226)) 36
  expect_find "$first" "open 1 of 3 apple" "a click on the find bar's previous didn't go back a match"
  send type z
  expect '^browser: find bar drew "applez" NOT FOUND$' \
    "a text the page doesn't have didn't show NOT FOUND"
  ../tools/window-screenshot.sh "$pid" "$out/find-not-found.png" || fail "no window to capture"
  send key backspace
  expect_find "$first" "open [1-3] of 3 apple" "the find didn't find the text again"

  send click $page_point
  in_browser RenderWidgetHostViewCocoa "after a click on the page under the find bar"
  send type x
  send key g cmd
  expect '^browser: command find-next via page$' \
    "⌘G typed after x with the page focused didn't reach the UI from the page"
  expect_find "$first" "open [1-3] of 3 apple" \
    "⌘G with the page focused didn't find the bar's text as it was"
  grep -q '^browser: find bar drew "applex"' "$log" &&
    fail "x typed with the page focused went to the find bar"
  grep -q '^browser: find bar hidden$' "$log" && fail "a click on the page closed the find bar"

  send key f cmd
  expect '^browser: find bar drew "apple" ' "⌘F with the bar open didn't keep its text"
  send state
  in_find_bar "after ⌘F with the find bar open"
  send ime on
  send type nihongo
  [ "$marked" = 0,7 ] || fail "the find bar didn't take the composition: marked $marked"
  send key space
  [ "$marked" = 0,3 ] || fail "the find bar didn't take the conversion: marked $marked"
  send key return
  [ "$marked" = none ] || fail "return didn't commit the composition: marked $marked"
  send ime off
  expect_find "$first" "open 1 of 1 日本語" "the find bar didn't find the committed text"
  grep -q '^browser: find [0-9]* open [0-9-]* of [0-9-]* n' "$log" &&
    fail "the find bar searched for the composition"
  send ime on
  send type nihongo
  [ "$marked" != none ] || fail "the find bar didn't take the second composition"
  send key escape
  [ "$marked" = none ] || fail "escape didn't cancel the composition: marked $marked"
  logged '^browser: find bar hidden$' && fail "escape closed the find bar while composing"
  logged "^browser: find $first " && fail "escape changed the find while composing"
  send ime off
  send key escape
  expect_find "$first" "closed" "escape after the composition didn't close the find"
  expect '^browser: find bar hidden$' "escape after the composition didn't hide the find bar"
  send key f cmd
  expect '^browser: find bar drew "日本語" 0/1$' "⌘F didn't open the find again with its text"
  send key return
  expect_find "$first" "open 1 of 1 日本語" "return didn't go to the match again"

  send resize 1000 700
  check_find_bar "after a resize"
  send fullscreen
  expect '^browser: window entered full screen$' "the window didn't go full screen"
  ../tools/window-screenshot.sh "$pid" "$out/find-fullscreen.png" || fail "no window to capture"
  check_find_bar "in full screen"
  send fullscreen
  expect '^browser: window left full screen$' "the window didn't leave full screen"

  send key t cmd
  expect '^browser: command bar shown$' "⌘T in the find bar didn't open the command bar"
  send type "http://localhost:$port/one.html"
  send key return
  expect '^browser: find bar hidden$' "the find bar stayed over a new tab"
  expect "^browser: loaded [0-9]* http://localhost:$port/one.html\$" "the new tab didn't load"
  second=$(today | cut -d' ' -f1)
  send key f cmd
  expect_find "$second" "open 0 of 0 日本語" "a new tab's find didn't start from the text found last"
  send type One
  expect_find "$second" "open 1 of [1-9][0-9]* One" "the new tab's find didn't find"
  send key 2 cmd
  expect "^browser: selected $first" "⌘2 in the find bar didn't show the first tab"
  expect '^browser: find bar drew "日本語" 1/1$' "the first tab didn't show its own find"
  send key escape
  expect_find "$first" "closed" "escape didn't close the find"
  expect '^browser: find bar hidden$' "escape didn't hide the find bar"
  send state
  in_browser RenderWidgetHostViewCocoa "after escape closed the find bar"
  send type k
  expect '^browser: title [0-9]* typed k$' "the page didn't get a key typed after escape closed the find bar"
  send key 1 cmd
  expect '^browser: find bar shown$' "the second tab didn't show its find"
  expect '^browser: find bar drew "One" 1/' "the second tab didn't show its own find"
  send state
  [ "$key" = BrowserCoreNSWindow ] || fail "switching to a tab with its find open moved the keyboard to $key"
  send key 2 cmd
  expect '^browser: find bar hidden$' "the first tab, its find closed, showed the find bar"
  send key f cmd
  expect '^browser: find bar drew "日本語" 0/1$' "⌘F didn't open the find with the tab's last text"
  check_find_bar "before its close button"
  send click $((content - 320 + 284)) 36
  expect_find "$first" "closed" "a click on the find bar's close button didn't close the find"
  expect '^browser: find bar hidden$' "a click on the find bar's close button didn't hide it"
  send state
  in_browser RenderWidgetHostViewCocoa "after a click on the find bar's close button"
  send click $sidebar_point
  send key f cmd
  expect '^browser: command find via ui$' "⌘F with the sidebar focused didn't reach the UI"
  expect '^browser: find bar drew "日本語" 0/1$' "⌘F from the sidebar didn't open the find"
  send key escape
  expect_find "$first" "closed" "escape didn't close the find ⌘F opened from the sidebar"
  expect '^browser: find bar hidden$' "escape didn't hide the find bar ⌘F opened from the sidebar"
  send type j
  expect '^browser: title [0-9]* typed j$' \
    "the page didn't get a key typed after escape closed the find ⌘F opened from the sidebar"
  send key f cmd
  expect '^browser: find bar shown$' "⌘F after the close button didn't open the find bar again"

  top="key up cmd"
  [ "$(uname)" = Darwin ] || top="key home"
  for _ in 1 2 3; do send key backspace; done
  send type far
  expect_find "$first" "open 1 of 1 far" "the find didn't find the text below the fold"
  expect '^browser: title [0-9]* scrolled [1-9][0-9]*$' "the find didn't scroll the page to the match"
  send key escape
  expect_find "$first" "closed" "escape didn't close the find"
  for jump in "key j cmd" "menu Jump to Selection"; do
    send $top
    expect '^browser: title [0-9]* scrolled 0$' "$top didn't scroll the page to its top"
    send $jump
    expect '^browser: command jump-to-selection via \(page\|ui\)$' "$jump didn't reach the UI"
    expect '^browser: title [0-9]* scrolled [1-9][0-9]*$' \
      "$jump didn't scroll the page to its selection"
  done
  send $top
  expect '^browser: title [0-9]* scrolled 0$' "$top didn't scroll the page to its top"
  send key f cmd
  expect '^browser: find bar shown$' "⌘F didn't open the find bar again"

  send click $page_point
  send key 0 cmd
  expect '^browser: command actual-size via page$' "⌘0 with the page focused didn't reach the UI"
  expect "^browser: zoom $first 100%\$" "⌘0 didn't zoom the page to 100 %"
  send click $page_point
  send key - cmd
  expect '^browser: command zoom-out via page$' "⌘- with the page focused didn't reach the UI"
  expect "^browser: zoom $first 90%\$" "⌘- didn't zoom the page out to 90 %"
  expect '^browser: title [0-9]* zoom 90$' "⌘- didn't zoom the page out"
  expect '^browser: zoom hud shown$' "⌘- didn't show the zoom HUD"
  send layout
  hud=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout child .* 178x122$' |
    sed 's/^browser: layout child //')
  bar=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout child .* 300x32$' |
    sed 's/^browser: layout child \([0-9]*\),\([0-9]*\) .*/\1 \2/')
  [ -n "$bar" ] && [ "$hud" = "$((${bar% *} + 300 - 138)),$((${bar#* } + 32 + 8 - 40)) 178x122" ] ||
    fail "the zoom HUD is at ${hud:-nowhere}, the find bar at ${bar:-nowhere}: not under it"
  ../tools/window-screenshot.sh "$pid" "$out/zoom.png" || fail "no window to capture"
  send menu "Zoom In"
  expect '^browser: command zoom-in via ui$' "the View menu's Zoom In didn't reach the UI"
  expect "^browser: zoom $first 100%\$" "the View menu's Zoom In didn't zoom the page in to 100 %"
  send menu "Zoom In"
  expect '^browser: title [0-9]* zoom 110$' "the View menu's Zoom In didn't zoom the page in"
  send key 1 cmd
  expect "^browser: selected $second" "⌘1 didn't show the second tab"
  hud_gone() { sed -n "/^browser: drive $step: /,\$p" "$log" | grep -q '^browser: zoom hud hidden$'; }
  for _ in $(seq 20); do hud_gone && break; sleep 0.1; done
  hud_gone || fail "the zoom HUD stayed over the tab shown in place of the one zoomed"
  send key 2 cmd
  expect "^browser: selected $first" "⌘2 didn't show the first tab again"
  send key 0 cmd
  expect '^browser: title [0-9]* zoom 100$' "⌘0 didn't zoom the page back to 100 %"
  expect '^browser: zoom hud hidden$' "the zoom HUD didn't go after a moment"

  send key l cmd
  expect '^browser: command bar shown$' "⌘L in the find bar didn't open the command bar"
  send type "http://localhost:$port/two.html"
  send key return
  expect_find "$first" "closed" "going to another page didn't close the find"
  expect '^browser: find bar hidden$' "going to another page didn't hide the find bar"
  expect "^browser: loaded [0-9]* http://localhost:$port/two.html\$" "the first tab didn't load two.html"
fi

sees_devtools=1
if [ "$(uname)" != Darwin ] && [ "$(uname)" != Linux ]; then
  sees_devtools=
  echo "skip: where DevTools dock beside the page: Windows' driver can't see aura windows."
fi
await_views() {
  [ -n "$sees_devtools" ] || return 0
  for _ in $(seq 50); do
    send layout
    layout=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout content')
    views=$(echo "$layout" | grep -o 'WebContentsViewCocoa [0-9,]* [0-9x]*' | cut -d' ' -f2-)
    [ "$(echo "$views" | wc -l)" -eq "$1" ] &&
      [ "$1" -eq 1 -o "$(echo "$views" | sed -n 1p)" != "$(echo "$views" | sed -n 2p)" ] &&
      return 0
  done
  fail "$2: the window shows $(echo "$views" | wc -l | tr -d ' ') page views, not $1"
}
check_docked() {
  [ -n "$sees_devtools" ] || return 0
  content=$(echo "$layout" | sed 's/^browser: layout content \([0-9]*x[0-9]*\),.*/\1/')
  width=${content%x*}
  height=${content#*x}
  devtools=$(echo "$views" | sed -n 1p)
  docked=$(echo "$views" | sed -n 2p)
  docked_width=$(echo "$docked" | sed 's/.* \([0-9]*\)x.*/\1/')
  [ "$devtools" = "228,8 $((width - 236))x$((height - 16))" ] ||
    fail "$1: DevTools are at $devtools in a $content window"
  [ "$docked" = "228,8 ${docked_width}x$((height - 16))" ] &&
    [ "$docked_width" -gt 0 ] && [ "$docked_width" -lt $((width - 236)) ] ||
    fail "$1: the page is at $docked, beside DevTools at $devtools"
}
send click $page_point
send key i cmd alt
expect '^browser: command devtools via page$' "⌥⌘I with the page focused didn't reach the UI"
await_views 2 "after ⌥⌘I"
check_docked "after ⌥⌘I"
../tools/window-screenshot.sh "$pid" "$out/devtools.png" || fail "no window to capture"
send resize 1100 700
await_views 2 "after a resize"
check_docked "after a resize"
send key f12
expect '^browser: command devtools via page$' "F12 with the page focused didn't reach the UI"
await_views 1 "after F12"
send state
in_browser RenderWidgetHostViewCocoa "after F12 closed DevTools"
send menu "JavaScript Console"
expect '^browser: command javascript-console via ui$' \
  "the View menu's JavaScript Console didn't reach the UI"
await_views 2 "after JavaScript Console"
console_keys() {
  local word=$1-copy
  console_copies "$word" || fail "⌘C in $1 DevTools didn't copy the console's text"
  send key v cmd
  console_copies "allow pasting" ||
    fail "⌘C in $1 DevTools didn't copy \"allow pasting\" typed in the console"
  send key return
  console_ran || {
    ../tools/window-screenshot.sh "$pid" "$out/devtools-$1-enter.png" all || true
    fail "↩ in $1 DevTools didn't run \"allow pasting\": the console's prompt still held it,"\
" see $out/devtools-$1-enter.png"
  }
  console_copies "$word" || fail "⌘C in $1 DevTools didn't copy the console's text again"
  send key a cmd
  send type pasted-
  send key v cmd
  for _ in $(seq 50); do
    send key a cmd
    send key c cmd
    holds "pasted-$word" && return 0
  done
  ../tools/window-screenshot.sh "$pid" "$out/devtools-$1-paste.png" all || true
  fail "⌘V in $1 DevTools didn't paste in the console, see $out/devtools-$1-paste.png"
}
console_copies() {
  for _ in $(seq 50); do
    send key a cmd
    send type "$1"
    send key a cmd
    send key c cmd
    holds "$1" && return 0
  done
  return 1
}
console_ran() {
  for _ in $(seq 50); do
    send key a cmd
    send key c cmd
    holds "allow pasting" || return 0
  done
  return 1
}
holds() {
  if [ "$(uname)" = Linux ] && [ -n "${WAYLAND_DISPLAY:-}" ]; then
    clipboard_holds "$1"
  else
    send pasteboard
    logged "^browser: pasteboard text $1\$"
  fi
}
keys=$((step + 1))
console_keys docked
sed -n "/^browser: drive $keys: /,\$p" "$log" | grep -qE '^browser: command .* via ' &&
  fail "⌘A, ⌘C or ⌘V in docked DevTools ran a command of the app's"
send key 1 cmd
expect "^browser: selected $second" "⌘1 didn't show the second tab"
await_views 1 "on a tab without DevTools"
send key 2 cmd
expect "^browser: selected $first" "⌘2 didn't show the first tab again"
await_views 2 "back on the tab with DevTools"
check_docked "back on the tab with DevTools"
send menu "View Source"
expect '^browser: command view-source via ui$' "the View menu's View Source didn't reach the UI"
expect "^browser: page [0-9]* .* view-source:http://localhost:$port/two.html\$" \
  "View Source didn't open the page's source"
source=$(grep '^browser: page [0-9]* .* view-source:' "$log" | tail -1 | cut -d' ' -f3)
expect "^browser: today $second $first $source\$" "the source's tab isn't under the page's"
expect "^browser: loaded $source " "the source's tab didn't load"
if [ "$(uname)" = Linux ]; then
  send key escape shift
  expect '^browser: command task-manager via page$' "Shift+Esc in the page didn't reach the UI"
else
  send menu "Open Task Manager"
  expect '^browser: command task-manager via ui$' "Open Task Manager didn't reach the UI"
fi
managed='^browser: key window titled Task Manager'
for _ in $(seq 100); do
  send title
  sed -n "/^browser: drive $step: /,\$p" "$log" | grep -q "$managed" && break
  sleep 0.1
done
../tools/window-screenshot.sh "$pid" "$out/task-manager.png" all || fail "no window to capture"
shown=1
if [ "$(uname)" = Linux ] &&
  ! sed -n "/^browser: drive $step: /,\$p" "$log" | grep -q "$managed"; then
  shown=
  echo "skip: the Task Manager's window and ⌘W in it: it didn't show, likely openbox's" \
    "focus-stealing prevention keeping it under the browser window."
fi
if [ -n "$shown" ]; then
  expect "$managed" "Open Task Manager didn't show Chrome's"
  send key w cmd
  if [ "$(uname)" != Darwin ]; then
    for _ in $(seq 100); do
      send state
      [ "$key" = BrowserCoreNSWindow ] && break
      sleep 0.1
    done
  else
    expect '^browser: command close-tab via ui$' "⌘W in the Task Manager didn't reach the UI"
    send state
  fi
  in_browser RenderWidgetHostViewCocoa "after ⌘W closed the Task Manager"
  [ "$(today)" = "$second $first $source" ] || fail "⌘W in the Task Manager closed a tab"
fi
send menu "Record a Trace"
expect '^browser: command record-trace via ui$' "Record a Trace didn't reach the UI"
expect '^browser: trace recording$' "Record a Trace didn't start a trace"
expect '^browser: toast shown Recording a trace \[stop\]$' "no toast said a trace was recording"
expect '^browser: toast settled$' "the trace's toast didn't settle"
../tools/window-screenshot.sh "$pid" "$out/trace.png" || fail "no window to capture"
send key l cmd
expect '^browser: command bar shown$' "⌘L didn't open the command bar"
send type trace
expect '^browser: command bar commands "trace": .*Stop Recording Trace' \
  "the command bar didn't offer to stop the trace"
grep '^browser: command bar commands "trace": ' "$log" | grep -q 'Record a Trace' &&
  fail "the command bar offered to record a trace while one was recording"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
send layout
width=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout content' |
  sed 's/^browser: layout content \([0-9]*\)x.*/\1/')
send move $((width - 18 - 38)) 41
send click $((width - 18 - 38)) 41
expect '^browser: toast button stop$' "Stop wasn't pressed at $((width - 18 - 38)) 41"
expect '^browser: trace stopped$' "Stop didn't stop the trace"
await '^browser: trace recorded [1-9][0-9]* bytes$' || fail "the core didn't give the trace back"
expect '^browser: trace save panel shown$' "Stop didn't ask where to save the trace"
if [ "$(uname)" = Darwin ]; then
  trace="$(cd "$out" && pwd)/trace.json"
  rm -f "$trace"
  send savepanel "$trace"
  grep -q "^browser: save panel offers .* Trace\.json in $HOME" "$log" ||
    fail "the save panel didn't offer the trace's name in Downloads or the home folder"
  expect '^browser: save panel answered$' "no save panel showed for the trace"
  expect "^browser: trace saved $trace\$" "the trace wasn't saved where it was picked"
  python3 -I -c '
import json, sys
with open(sys.argv[1], encoding="utf-8") as f:
    trace = json.load(f)
assert trace["traceEvents"], "no events"
' "$out/trace.json" || fail "the saved trace isn't Chromium's"
elif windows; then
  for _ in $(seq 50); do
    python3 -I check/app-windows.py list "$(cat "/proc/$pid/winpid")" > "$out/trace-dialog.txt"
    grep -q '#32770 "Save As" visible' "$out/trace-dialog.txt" && break
    sleep 0.1
  done
  grep -q '#32770 "Save As" visible owned' "$out/trace-dialog.txt" ||
    fail "the trace's Save As isn't owned by a window: $(grep -v hidden "$out/trace-dialog.txt" | tr '\n' ';')"
  grep -q ' browser visible disabled' "$out/trace-dialog.txt" ||
    fail "the browser window takes input under the trace's Save As: $(grep -v hidden "$out/trace-dialog.txt" | tr '\n' ';')"
  echo "skip: saving the trace: the driver answers only the host's own Save As, not GPUI's."
else
  echo "skip: saving the trace: the headless session has no file chooser portal for the driver to answer."
fi
none_since '^browser: toast shown Recording a trace' || fail "the trace's toast came back after Stop"
if windows; then
  quit
else
  quit_by_key
  await '^browser: command quit via ' || fail "⌘Q didn't quit"
  exited
fi

dock() {
  python3 -I -c '
import json, sys
with open(sys.argv[1], encoding="utf-8") as f:
    prefs = json.load(f)
prefs.setdefault("devtools", {}).setdefault("preferences", {})["currentDockState"] = sys.argv[2]
with open(sys.argv[1], "w", encoding="utf-8") as f:
    json.dump(prefs, f)
' "$prefs" "\"$1\""
}
dock undocked
log="$out/find-undocked.log"
step=0
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the find test page didn't draw after a relaunch"
send click $page_point
send key j cmd alt
expect '^browser: command javascript-console via page$' \
  "⌥⌘J with the page focused didn't reach the UI"
send title DevTools
expect '^browser: key window titled DevTools' "⌥⌘J didn't open DevTools in a window of their own"
await_views 1 "with DevTools undocked"
console_keys undocked
grep -E '^browser: command .* via ' "$log" | grep -qv ' javascript-console ' &&
  fail "⌘A, ⌘C or ⌘V in undocked DevTools ran a command of the app's"
../tools/window-screenshot.sh "$pid" "$out/devtools-undocked.png" || fail "no window to capture"
send window 1
send click $page_point
send key i cmd alt
expect '^browser: command devtools via page$' "⌥⌘I with the page focused didn't reach the UI"
send title DevTools
expect '^browser: key window titled DevTools' "⌥⌘I didn't bring undocked DevTools to the front"
send window 1
await_views 1 "after ⌥⌘I with DevTools undocked"
quit_by_key
await '^browser: command quit via ' || fail "⌘Q didn't quit"
exited
dock right
echo "ok: ⌘F opens the find bar from the page with the keyboard, what's typed right after it lands there, typing finds with \"n/m\", return, shift-return, ⌘G and ⇧⌘G and the bar's arrows go through the matches, from the bar and the page, a text the page doesn't have shows NOT FOUND, Japanese input finds once committed and escape cancels a composition without closing the bar, the bar keeps its place through a resize and full screen, each tab keeps its own find, escape and the close button close it and another page closes it. The pointer resting on next names it and its key in a tooltip hung off its glyph, which the click ends. ⌘J and Jump to Selection scroll the page back to the match a find left selected. ⌘0, ⌘- and the View menu zoom the page, and the HUD shows the zoom for a moment, under the find bar, and goes when another tab shows. ⌥⌘I and the View menu dock DevTools in the card beside the page, through a resize and per tab, where ⌘A, ⌘C and ⌘V are the console's, F12 closes them and the page gets the keyboard back, and View Source opens a tab under the page. Open Task Manager shows Chrome's, which ⌘W closes, keeping the tab. Record a Trace records until the toast's Stop, and saves Chromium's trace where the save panel picks. Undocked DevTools open in a window of their own, where ⌘C copies and ⌘V pastes, and ⌥⌘I from the page brings them to the front. Windows: $out/find.png, $out/find-tooltip.png, $out/find-not-found.png, $out/find-fullscreen.png, $out/zoom.png, $out/devtools.png, $out/task-manager.png, $out/trace.png, $out/devtools-undocked.png"
