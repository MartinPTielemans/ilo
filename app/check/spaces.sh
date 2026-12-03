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
x11=
fingers=1
if [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
  x11=1
  fingers=
  echo "skip: two fingers across the sidebar, on X11, which sends no touch phases (#554)."
fi
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the Spaces test page didn't draw"
first=$(space)
await "^browser: spaces $first\$" || fail "the app didn't start with one Space"
await '^browser: window opened [0-9]' || fail "the app didn't say which window opened"
dots_window=$(grep -m1 '^browser: window opened ' "$log" | cut -d' ' -f4)
a=$(today)
send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: Spaces. Browser wasn't the active app, so the page ignored the click."
  exit 0
fi
send layout
content=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout' |
  sed 's/^browser: layout content \([0-9]*x[0-9]*\),.*/\1/')

post rightclick $(row 3)
expect "^browser: menu shown $(cased 'New Tab, New Folder…, Change Space Icon…, Rename Space…, Edit Theme Color…, Hide Space Header'), " \
  "the lone unnamed Space's menu didn't offer Hide Space Header after Edit Theme Color…"
send choose "$(cased 'Hide Space Header')"
expect '^browser: space header hidden$' "Hide Space Header didn't hide the name row"
expect '^browser: outline ' "the rows weren't drawn again without the name row"
../tools/window-screenshot.sh "$pid" "$out/space-header-hidden.png" || fail "no window to capture"
send click 100 $((86 + 4 + 6 + 17))
expect '^browser: command new-tab via sidebar$' "New Tab didn't rise into the hidden name row's place"
expect '^browser: command bar shown$' "a click on the risen New Tab didn't open the command bar"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
post rightclick $(row 3)
expect "^browser: menu shown .*$(cased 'Edit Theme Color…, Show Space Header'), " \
  "the hidden name row's Space's menu didn't offer Show Space Header"
send choose "$(cased 'Show Space Header')"
expect '^browser: space header kept$' "Show Space Header didn't bring the name row back"
expect '^browser: outline ' "the rows weren't drawn again with the name row"

send menu New Space…
expect '^browser: command new-space via ui$' "New Space in the menu didn't run new-space"
expect "^browser: spaces $first [0-9]*\$" "New Space didn't make a second Space"
second=$(grep '^browser: spaces' "$log" | tail -1 | cut -d' ' -f4)
expect "^browser: space $second in " "the window didn't show the new Space"
expect_tabs " *" 0 "in the new Space"
send layout
sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout' | grep -q WebContentsViewCocoa &&
  fail "the new Space shows the first Space's page"
in_browser AccessKitSubclassOfGPUIView "in the new Space's form"
../tools/window-screenshot.sh "$pid" "$out/space-form.png" || fail "no window to capture"
send type reading
send key space
send ime on
send type nihongo
send key space
[ "$marked" = 8,3 ] || fail "the form's field didn't take the conversion: marked $marked"
../tools/window-screenshot.sh "$pid" "$out/space-form-ime.png" || fail "no window to capture"
committed=$((step + 1))
send key return
[ "$marked" = none ] || fail "return didn't commit the composition: marked $marked"
send ime off
send click 100 299
expect "^browser: theme picker for $second\$" "the form's Choose a Theme row didn't open the picker"
expect '^browser: theme picker shown$' "the theme picker didn't show"
expect '^browser: theme picker drawn$' "the theme picker didn't draw itself on screen"
none_since '^browser: create space' "$committed" || fail "return while composing named the Space"
at=$(grep '^browser: theme picker at' "$log" | tail -1 | cut -d' ' -f5-)
[ "$(echo "$at" | awk '{ print $3, $4 }')" = "$(panel_at size)" ] ||
  fail "the theme picker opened at $at, not $(panel_at size | sed 's/ / by /')"
rest="intensity=0.810 grain=0.000 appearance=automatic"
send clickkey $(panel_at field 0.5 0)
expect "^browser: theme picker set $second x=[-0-9.]* y=[-0-9.]* colors=1 $rest\$" \
  "a click in the pad didn't give a colour"
red=$(grep "^browser: theme picker set $second " "$log" | tail -1 | cut -d' ' -f6-)
red_at=${red%% colors=*}
echo "$red_at" | awk '{ x = substr($1, 3) - 0.5; y = substr($2, 3) + 0; exit !(x * x <= 0.0001 && y * y <= 0.0001) }' ||
  fail "a click at the pad's red gave $red_at, not x=0.5 y=0"
expect "^browser: colored space $second [0-9a-f]*\$" "the pad's colour wasn't the Space's colour"
red_color=$(grep "^browser: colored space $second " "$log" | tail -1 | cut -d' ' -f5)
[ "$(channel "$red_color" 1)" -ge 240 ] && [ "$(channel "$red_color" 2)" -le 16 ] && [ "$(channel "$red_color" 3)" -le 16 ] ||
  fail "a click at the pad's red gave the Space $red_color"
expect "^browser: themed space $second $red\$" "the core didn't keep the Space's theme"
send clickkey $(panel_at plus 1)
expect "^browser: themed space $second $red_at colors=2 $rest\$" "+ didn't add a second colour"
../tools/window-screenshot.sh "$pid" "$out/theme-picker.png" || fail "no window to capture"
if [ "$(uname)" = Darwin ]; then
  send makekey theme picker
fi
send key escape
expect '^browser: theme picker dismissed$' "escape didn't close the theme picker"
expect '^browser: theme picker hidden$' "escape didn't hide the theme picker"
if [ "$(uname)" = Darwin ]; then
  expect '^browser: made theme picker key$' "the theme picker wasn't made key as its shrink started"
  expect '^browser: theme picker hidden, its browser window takes the keyboard$' \
    "the theme picker, made key as it shrank, kept the keyboard"
else
  echo "skip: the theme picker made key as it shrinks away: AppKit making a shrinking panel key is the Mac's (#2594)."
fi
send state
in_browser AccessKitSubclassOfGPUIView "after the theme picker, in the new Space's form"
send key return
expect "^browser: create space $second reading 日本語\$" "return didn't name the Space: $(grep '^browser: create space' "$log" | tail -1)"
expect "^browser: renamed space $second reading 日本語\$" "the core didn't rename the Space"
expect '^browser: space form gone$' "the form didn't leave after Create"
../tools/window-screenshot.sh "$pid" "$out/new-space.png" || fail "no window to capture"
resting_key t "new Space"
expect '^browser: command new-tab via ui$' "⌘T in the new Space didn't reach the UI"
send type "http://localhost:$port/one.html"
send key return
expect '^browser: today [0-9][0-9]*$' "the tab for one.html didn't open in the new Space"
b=$(today)
expect "^browser: selected $b\$" "the new Space's tab wasn't shown"
expect "^browser: loaded $b http://localhost:$port/one.html\$" "one.html didn't load in the new Space's tab"

by_name() {
  send key t cmd
  expect '^browser: command bar shown$' "⌘T didn't open the command bar"
  send type "$1"
  expect "^browser: command bar lists \"$1\": .*https://duckduckgo.com/" "the core's rows for \"$1\" never came"
  index=$(grep "^browser: command bar lists \"$1\": " "$log" | tail -1 |
    sed 's/^browser: command bar lists "[^"]*": //' |
    awk -v want="$2" '{ n = split($0, rows, ", "); for (i = 1; i <= n; i++) if (rows[i] == want) { print i - 1; exit } }')
  [ -n "$index" ] || fail "the command bar didn't list $2 for \"$1\": $(grep "^browser: command bar lists \"$1\": " "$log" | tail -1)"
  if [ -n "$3" ]; then
    ../tools/window-screenshot.sh "$pid" "$out/$3" || fail "no window to capture"
  fi
  down=0
  while [ "$down" -lt "$index" ]; do
    send key down
    down=$((down + 1))
  done
  send key return
  expect "^browser: command bar runs $2\$" "↩ on $2 ran another row"
}

lost_keyboard() {
  grep '^browser: field lost the keyboard' "$log" | tail -1 | grep . || echo "it never lost it"
}

space_button() {
  for _ in $(seq 100); do
    sed -n "s/^browser: space button in window $dots_window at //p" "$log" | tail -1 | grep . &&
      return 0
    sleep 0.1
  done
  fail "the footer didn't draw the Space button"
}
first_name='Space 1'
second_name='reading 日本語'

show_space() {
  send $1
  expect "^browser: command $2 via $3\$" "$1 with the $3 focused didn't run $2"
  expect "^browser: space $4 in " "$1 with the $3 focused didn't show Space $4"
  [ "$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -c '^browser: command ')" = 1 ] ||
    fail "$1 with the $3 focused ran more than one command"
  expect_tabs "$5" "$5" "after $1 showed Space $4"
}
choose_space() {
  post click "$(space_button)"
  expect "^browser: menu shown \(.*, \)\{0,1\}$1\( (checked)\)\{0,1\}, \(.*, \)\{0,1\}$(cased 'New Space…')" \
    "a click on the Space button didn't open its menu with $1 in it"
  send choose "$1"
  expect '^browser: command select-space via footer$' "$1 in the Space button's menu didn't run select-space"
  expect "^browser: space $2 in " "$1 in the Space button's menu didn't show Space $2"
  [ "$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -c '^browser: command ')" = 1 ] ||
    fail "$1 in the Space button's menu ran more than one command"
  [ -n "${3:-}" ] ||
    expect '^browser: space button settled$' "the Space button's mark didn't settle after showing $1"
}
send click $page_point
show_space "key 1 ctrl" select-space page "$first" "$a"
send click $page_point
show_space "key 2 ctrl" select-space page "$second" "$b"
send click $page_point
show_space "key left alt cmd" previous-space page "$first" "$a"
send click $page_point
show_space "key right alt cmd" next-space page "$second" "$b"
send key right alt cmd
expect '^browser: command next-space via page$' "⌥⌘→ at the last Space didn't reach the UI"
send state
none_since '^browser: space [0-9]' || fail "⌥⌘→ at the last Space showed another"
send click $sidebar_point
show_space "key 1 ctrl" select-space ui "$first" "$a"
show_space "key right alt cmd" next-space ui "$second" "$b"
show_space "key left alt cmd" previous-space ui "$first" "$a"
expect '^browser: space button settled$' "the Space button's mark didn't settle after ⌥⌘← showed the first Space"
choose_space "$second_name" "$second"
expect_tabs "$b" "$b" "after the Space button's menu showed Space $second"
choose_space "$first_name" "$first"
expect_tabs "$a" "$a" "after the Space button's menu showed Space $first"
post click "$(space_button)"
expect "^browser: menu row $first_name at " "the Space button's menu didn't log where its rows are"
menu_row() {
  grep "^browser: menu row $1 at " "$log" | tail -1 | sed "s/^browser: menu row $1 at //"
}
first_row=$(menu_row "$first_name")
second_row=$(menu_row "$second_name")
[ -n "$first_row" ] && [ -n "$second_row" ] || fail "the Space button's menu didn't log its Spaces' rows"
send move $first_row
send press $first_row
send dragto ${first_row% *} $((${second_row#* } + 6))
send release ${first_row% *} $((${second_row#* } + 6))
expect '^browser: menu reordered a row$' "a row held past the next row's middle didn't reorder the menu"
expect "^browser: spaces $second $first\$" "the menu's row moved past the next didn't move its Space in the core"
none_since '^browser: menu closed$' || fail "a row's drop closed the menu"
send key z cmd
expect '^browser: menu undid a reorder$' "⌘Z in the open menu didn't undo the reorder"
expect "^browser: spaces $first $second\$" "⌘Z in the menu didn't put the Spaces back in the core"
send key escape
expect '^browser: menu closed$' "escape didn't close the Space button's menu"
../tools/window-screenshot.sh "$pid" "$out/spaces.png" || fail "no window to capture"

printf '%s' '<title>slow close</title><script>
onbeforeunload = () => {
  const end = performance.now() + 300;
  while (performance.now() < end) {}
  document.title = "let go";
};
requestAnimationFrame(() => setTimeout(() => document.title = "ready"));
</script>' > "$out/site/slow-close.html"
send key t cmd
expect '^browser: command bar shown$' "⌘T in the first Space didn't open the command bar"
send type "http://localhost:$port/two.html"
send key return
expect "^browser: today [0-9][0-9]* $a\$" "the tab for two.html didn't open above $a"
above=$(today | cut -d' ' -f1)
send click $(row 1)
expect "^browser: selected $a\( in .*\)\{0,1\}\$" "a click on its row didn't show $a again"
send key t cmd
expect '^browser: command bar shown$' "⌘T over $a didn't open the command bar"
send type "http://localhost:$port/slow-close.html"
send key return
expect "^browser: today [0-9][0-9]* $above $a\$" "slow-close.html didn't open at the top of Today"
closing=$(today | cut -d' ' -f1)
expect "^browser: title $closing ready\$" "slow-close.html didn't draw"
post key w cmd
closed_from=$step
send key right alt cmd
expect "^browser: space $second in " "⌥⌘→ straight after ⌘W didn't show the second Space"
expect "^browser: tab $closing closed\$" "⌘W didn't close slow-close.html's tab" "$closed_from"
since "$closed_from" | grep -q "^browser: title $closing let go\$" ||
  fail "slow-close.html's tab closed without its page saying it let go"
since "$closed_from" | sed -n "/^browser: space $second in /,\$p" |
  grep -q "^browser: title $closing let go\$" ||
  fail "slow-close.html let go of its tab before ⌥⌘→ showed the second Space, so nothing waited on its page"
send key 1 ctrl
expect "^browser: space $first in " "⌃1 didn't show the first Space again"
expect_tabs "$above $a" "$a" "the first Space, its tab closed after ⌥⌘→"
send click $(row 0)
expect "^browser: selected $above\( in .*\)\{0,1\}\$" "a click on its row didn't show $above"
send key w cmd
expect_tabs "$a" "$a" "the first Space, two.html's tab closed"

hidden_state() {
  awk -v a="$a" '
    function start() { asked = drawing = 0; why = ""; counts() }
    function counts() { quiet = visible = frames = ticks = 0; tick_frames = -1 }
    BEGIN { start() }
    /^browser: selected [0-9]+( in |$)/ { if ($3 == a) shown = 1; else if (shown) { shown = 0; start() } }
    $0 == "browser: title " a " hidden" { if (shown) { shown = 0; start() } else counts() }
    index($0, "browser: title " a " visible ") == 1 { visible = 1; asked = 0 }
    index($0, "browser: tab " a " picturing ") == 1 { asked = drawing = 1; tick_frames = -1 }
    index($0, "browser: tab " a " pictured ") == 1 { drawing = 0; tick_frames = -1 }
    index($0, "browser: title " a " hidden f") == 1 {
      split(substr($0, length("browser: title " a " hidden f") + 1), n, " t")
      if (n[1] > frames && !asked && why == "")
        why = "frame " n[1] " came with no picture asked for, " (quiet ? "after the page had gone quiet" : "since it hid")
      if (n[2] > ticks && !drawing) {
        if (tick_frames == n[1]) { asked = 0; quiet = 1 } else tick_frames = n[1]
      }
      frames = n[1]; ticks = n[2]
    }
    END {
      state = why != "" ? "ran: " why : visible ? "visible" : quiet ? "quiet" : "running"
      print state, "(" frames " frames, " ticks " ticks)"
    }' "$log"
}
hidden_quiet() {
  local state
  for _ in $(seq 300); do
    state=$(hidden_state)
    case $state in
    ran:*) fail "$1: $state" ;;
    quiet* | visible*) return 0 ;;
    esac
    kill -0 "$pid" 2>/dev/null || gone
    sleep 0.1
  done
  fail "$1: it didn't go quiet, $state"
}
ran_hidden() {
  local state
  state=$(hidden_state)
  case $state in
  ran:*) fail "$1: $state" ;;
  esac
}
open_from_bar "http://localhost:$port/two.html"
expect "^browser: title $a hidden\$" "the tab behind the one shown isn't hidden"
hidden_quiet "the tab behind the one shown ran frames while hidden, other than its picture's"
send key w cmd
expect_tabs "$a" "$a" "after closing the tab over the page"
expect "^browser: title $a visible " "the tab shown again isn't visible"
ran_hidden "the tab shown again ran frames while hidden, other than its picture's"
choose_space "$second_name" "$second"
expect_tabs "$b" "$b" "after the Space button's menu showed Space $second"
expect "^browser: title $a hidden\$" "the tab in the Space not shown isn't hidden"
hidden_quiet "the tab in the Space not shown ran frames while hidden, other than its picture's"
choose_space "$first_name" "$first"
expect_tabs "$a" "$a" "after the Space button's menu showed Space $first"
expect "^browser: title $a visible " "the tab in the Space shown again isn't visible"
ran_hidden "the tab in the Space shown again ran frames while hidden, other than its picture's"
open_from_bar "http://localhost:$port/two.html"
c=$tab
send click "$(row 1)"
expect "^browser: selected $a\( in .*\)\{0,1\}\$" "a click on the lower row didn't show tab $a"
choose_space "$second_name" "$second"
expect_tabs "$b" "$b" "after the Space button's menu showed Space $second"
choose_space "$first_name" "$first"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
expect_tabs "$c $a" "$a" "back in the first Space, its last-used tab"
../tools/window-screenshot.sh "$pid" "$out/space-last-used.png" || fail "no window to capture"
at=$(space_button)
button_x=${at% *}
button_y=${at#* }
send press $(row 0)
send dragto 110 $(row 0 | cut -d' ' -f2)
send dragto $at
expect '^browser: drag opened the space menu$' "a row held on the Space button for 0.5 s didn't open its menu"
expect "^browser: menu shown .*$second_name.*$(cased 'New Space…')" \
  "the menu a row held on the Space button opened didn't list $second_name and New Space…"
rise=$((step + 1))
for _ in $(seq 40); do
  button_y=$((button_y - 6))
  send dragto $button_x $button_y
  since | grep -q "^browser: menu highlights $second_name at " && break
done
lit=$(since $rise | grep '^browser: menu highlights ' | tail -1)
case "$lit" in
  "browser: menu highlights $second_name at "*) ;;
  '') fail "the pointer rising from the Space button over the menu's rows lit no row, up to $button_x $button_y" ;;
  *) fail "the pointer rose past $second_name's row before letting go, at $button_x $button_y: the row lit last was \"${lit#browser: menu highlights }\"" ;;
esac
send release $button_x $button_y
expect "^browser: dropped tab $c on the space menu\$" "a row let go on $second_name's row in the Space button's menu didn't drop there"
expect "^browser: today $a\$" "the tab dropped on $second_name's row didn't leave this Space's Today: \"$(today)\""
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the drop on the Space button's menu"
expect "^browser: today $c $a\$" "⌘Z didn't take the tab dropped on the Space button's menu back: \"$(today)\""
send press $(row 0)
send dragto 110 $(row 0 | cut -d' ' -f2)
send dragto 220 $(row 0 | cut -d' ' -f2)
send dragto $page_point
expect "^browser: drop targets for $a\$" "a row dragged over the page didn't bring the targets"
sleep 1 # the row held over the page past a Space edge's paging delay
none_since '^browser: drag paged to space' || fail "a row held over the page paged to the next Space"
send dragto $(row 0)
expect '^browser: drop targets gone$' "the targets stayed with the row back over the sidebar"
send release $(row 0)
send press $(row 0)
send dragto 110 $(row 0 | cut -d' ' -f2)
send dragto 220 $(row 1 | cut -d' ' -f2)
expect "^browser: drag paged to space $second\$" "a row held at the sidebar's edge didn't page"
none_since '^browser: drop onto [0-9]' || fail "a row held at the edge rested on another's row"
send dragto $(row 0)
send release $(row 0)
expect "^browser: dragged $c to space $second today\$" "a row let go in the next Space didn't move"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the drag to the next Space"
expect "^browser: today $b\$" "⌘Z didn't take the dragged tab back: \"$(today)\""
choose_space "$first_name" "$first" sliding
expect_tabs "$c $a" "$a" "after ⌘Z put the dragged tab back"
send click "$(row 0)"
press=$step
expect "^browser: selected $c\( in .*\)\{0,1\}\$" "a click on the top row didn't show tab $c"
if ! sed -n "/^browser: drive $((press - 1)): /,\$p" "$log" |
  awk -v sent="^browser: drive $press: " '/^browser: settled space/ { late = 1 }
    $0 ~ sent { clicked = 1 } clicked && /^browser: selected / { exit late }'; then
  { [ "$(uname)" = Linux ] || windows || [ -n "${GITHUB_ACTIONS:-}" ]; } ||
    fail "the page had settled before the click on the top row, so it didn't click mid-slide"
  echo "skip: a click on a row mid-slide: the page had settled before the app had the click" \
    "(#732, #1437)."
fi
send key w cmd
expect_tabs "$a" "$a" "after closing the last-used check's tab"
open_from_bar "http://localhost:$port/two.html"
c=$tab
send click "$(row 1)"
expect "^browser: selected $a\( in .*\)\{0,1\}\$" "a click on the lower row didn't show tab $a"
open_from_bar "http://localhost:$port/two.html"
d=$tab
choose_space "$second_name" "$second"
expect_tabs "$b" "$b" "after the Space button's menu showed Space $second"
choose_space "$first_name" "$first"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
expect_tabs "$d $c $a" "$d" "back in the first Space, the tab opened over $a"
send key w cmd
expect_tabs "$c $a" "$c" \
  "after a Space switch, closing the tab opened over $a didn't show the tab under it"
send click $page_point
send key w cmd
expect '^browser: command close-tab via page$' "⌘W with the page focused didn't reach the UI"
expect_tabs "$a" "$a" "after closing the tab opened before it"

swipe_point="110 500"
if [ -n "$fingers" ]; then
post swipe $swipe_point -10 0 10 1500
await '^browser: swipe across$' || fail "two fingers across the sidebar didn't page"
../tools/window-screenshot.sh "$pid" "$out/swipe.png" || fail "no window to capture"
await "^browser: drive $step done" || fail "the driver didn't finish the swipe"
none_since '^browser: space [0-9]' || fail "a swipe let go short of halfway showed another Space"
swipe_to() {
  send swipe $swipe_point $1
  expect '^browser: command select-space via swipe$' "a swipe of $1 didn't page"
  expect "^browser: space $2 in " "a swipe of $1 didn't show Space $2"
  expect_tabs "$3" "$3" "after a swipe of $1 showed Space $2"
}
swipe_to "-30 0 10" "$second" "$b"
swipe_to "30 0 10" "$first" "$a"
swipe_to "-30 0 20 200" "$second" "$b"
send swipe $swipe_point -12 0 10
expect '^browser: swipe across$' "two fingers across the sidebar didn't page"
none_since '^browser: space [0-9]' || fail "a flick past the last Space showed another"
send swipe $swipe_point 1 -10 10
expect '^browser: swipe along$' "two fingers along the list didn't read as scrolling"
none_since '^browser: space [0-9]' || fail "two fingers along the list showed another Space"
else
  show_space "key 2 ctrl" select-space page "$second" "$b"
  expect "^browser: settled space $second\$" "the second Space's page didn't settle"
fi
send wheel $swipe_point 1
expect '^browser: command select-space via wheel$' "a wheel's tick across the sidebar didn't page"
expect "^browser: space $first in " "a wheel's tick across the sidebar didn't show the first Space"
expect_tabs "$a" "$a" "after a wheel's tick showed the first Space"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
send sideclick $swipe_point forward
expect '^browser: command select-space via mouse$' "the forward side button over the sidebar didn't page"
expect "^browser: space $second in " "the forward side button over the sidebar didn't show the second Space"
send sideclick $swipe_point back
expect '^browser: command select-space via mouse$' "the back side button over the sidebar didn't page"
expect "^browser: space $first in " "the back side button over the sidebar didn't show the first Space"
expect_tabs "$a" "$a" "after the back side button showed the first Space"
expect "^browser: settled space $first\$" "the first Space's page didn't settle after the side buttons"
send key s cmd
expect '^browser: sidebar hidden$' "⌘S didn't hide the sidebar for the side buttons out over the page"
send move $page_point
send move 0 300
send move 0 306
expect '^browser: reveal shown$' "the pointer at the window's edge didn't bring the sidebar out for the side buttons"
expect '^browser: reveal window shown$' "the sidebar out didn't come on screen for the side buttons"
set -- $swipe_point
reveal_point="$(($1 + 5)) $(($2 + 5))"
send move $reveal_point
reveal_to() {
  send $1
  expect "^browser: command select-space via $2\$" "a $1 on the sidebar out over the page didn't page"
  expect "^browser: space $3 in " "a $1 on the sidebar out over the page didn't show Space $3"
  expect_tabs "$4" "$4" "after a $1 on the sidebar out showed Space $3"
}
presses=$((step + 1))
reveal_to "sideclick $reveal_point forward" mouse "$second" "$b"
reveal_to "wheel $reveal_point 1" wheel "$first" "$a"
reveal_to "sideclick $reveal_point forward" mouse "$second" "$b"
reveal_to "sideclick $reveal_point back" mouse "$first" "$a"
expect "^browser: settled space $first\$" "the first Space's page didn't settle after the side buttons out over the page"
none_since '^browser: loaded ' $presses || fail "a side button on the sidebar out over the page loaded a page"
none_since '^browser: reveal hidden$' $presses || fail "the side buttons sent the sidebar out over the page away"
send move $page_point
expect '^browser: reveal hidden$' "the pointer past the sidebar out didn't send it away after its side buttons"
send key s cmd
expect '^browser: sidebar shown$' "⌘S didn't bring the sidebar back after the side buttons out over the page"
library_to() {
  send $1
  expect "^browser: command view-library via $2\$" "a $1 didn't reach the Library"
  expect "^browser: library $3\$" "a $1 didn't leave the Library $3"
}
if [ -n "$fingers" ]; then
post swipe $swipe_point 30 0 10 1500
expect '^browser: library section ' "two fingers past the first Space didn't bring the Library out"
../tools/window-screenshot.sh "$pid" "$out/library-swipe.png" || fail "no window to capture"
await "^browser: drive $step done" || fail "the driver didn't finish the swipe"
expect '^browser: library hidden$' "a swipe let go short of halfway didn't put the Library back"
none_since '^browser: command view-library' ||
  fail "a swipe let go short of halfway opened the Library"
library_to "swipe $swipe_point 12 0 10" swipe shown
post swipe $swipe_point 60 0 10 1500
expect '^browser: library past its end$' "fingers past the Library's end didn't reach it"
../tools/window-screenshot.sh "$pid" "$out/library-end.png" || fail "no window to capture"
end_at() { pixel "$out/library-end.png" "$(awk "BEGIN { print $1 / ${content%x*} }")" 0.85; }
alike() {
  set -- $1 $2
  for d in $(($1 - $4)) $(($2 - $5)) $(($3 - $6)); do
    [ "${d#-}" -le 4 ] || return 1
  done
}
column=$(end_at 6)
inside=$(end_at 40)
alike "$column" "$inside" || fail "past its end the Library's column left the window's edge: \
$column at it, $inside in it"
await "^browser: drive $step done" || fail "the driver didn't finish the swipe"
none_since '^browser: command view-library' || fail "fingers past the Library's end closed it"
expect '^browser: library shown$' "the Library didn't settle back where it opens"
library_to "swipe $swipe_point -12 0 10" swipe hidden
fi
library_to "wheel $swipe_point 1" wheel shown
read -r bx by bw bh << EOF
$(grep '^browser: library button spaces at ' "$log" | tail -1 | cut -d' ' -f6-)
EOF
[ -n "$bh" ] || fail "the Library's column said nothing of where it drew the Spaces button"
send click $((bx + bw / 2)) $((by + bh / 2))
expect '^browser: library section spaces$' "a click on Spaces didn't show the Library's Spaces"
spaces_full=$(($(token shell.library column-width) + $(token shell.library spaces-left) +
  2 * $(token shell.library card-width) + $(token shell.library card-gap) +
  $(token shell.library plus-gap) + $(token shell.library plus-size) +
  $(token shell.library plus-after)))
spaces_wide=$spaces_full
page_least=$((${content%x*} - $(token shell.library spaces-page)))
[ $spaces_wide -gt $page_least ] && spaces_wide=$page_least
expect "^browser: library spaces 2 wide $spaces_wide\$" \
  "the Library's Spaces section isn't $spaces_wide wide with two Spaces in a $content window"
expect "^browser: library resized $spaces_wide\$" "the Library didn't settle at its Spaces' width"
../tools/window-screenshot.sh "$pid" "$out/library-spaces.png" || fail "no window to capture"
grep -q "^browser: library field $second at rest drawn\$" "$log" ||
  fail "the second card's field wasn't drawn at rest"
part_at() {
  read -r part_left part_top part_w part_h << EOF
$(grep "^browser: library $1 $2 at [0-9]" "$log" | tail -1 | cut -d' ' -f6-)
EOF
  [ -n "$part_h" ] || fail "the Library said nothing of where it drew Space $2's card's $1"
  part_x=$((part_left + part_w / 2))
  part_y=$((part_top + part_h / 2))
}
part_at card "$first"
first_left=$part_left first_x=$part_x first_w=$part_w
part_at card "$second"
second_left=$part_left second_x=$part_x second_w=$part_w
off_field="$second_x $((${content#*x} / 2))"
part_at field "$second"
send move $part_x $part_y
expect "^browser: library field $second shown drawn\$" "the pointer on the second card's field didn't show its plate"
../tools/window-screenshot.sh "$pid" "$out/library-field-hover.png" || fail "no window to capture"
send move $off_field
expect "^browser: library field $second at rest drawn\$" "the pointer leaving the second card's field left its plate"
part_at brush "$second"
brush_point="$part_x $part_y"
part_at slot "$second"
slot_point="$part_x $part_y"
part_at slot "$first"
first_slot_point="$part_x $part_y"
send move $brush_point
expect "^browser: library field $second shown drawn\$" "the pointer on the second card's brush didn't light its field"
send move $off_field
expect "^browser: library field $second at rest drawn\$" "the pointer leaving the second card's brush left its plate"
send move $slot_point
expect "^browser: library field $second shown drawn\$" "the pointer on the second card's icon slot didn't light its field"
send move $off_field
expect "^browser: library field $second at rest drawn\$" "the pointer leaving the second card's icon slot left its plate"
post rightclick $off_field
card_menu="^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$"
expect "$card_menu" "a right-click on the second Space's card didn't show its menu"
none_since '^browser: library space ' || fail "a right-click on a card showed its Space"
send dismiss
part_at more "$second"
more_point="$part_x $part_y"
send move $more_point
../tools/window-screenshot.sh "$pid" "$out/library-card-more.png" || fail "no window to capture"
post click $more_point
expect "$card_menu" "a click on the second card's ••• didn't show its menu"
none_since '^browser: library space ' || fail "a click on a card's ••• showed its Space"
send dismiss
appear() {
  send click $brush_point
  expect "^browser: theme picker for $second\$" "the second card's brush didn't open the theme picker"
  expect '^browser: theme picker drawn$' "the brush's theme picker didn't draw itself on screen"
  none_since '^browser: library hidden$' || fail "the brush's theme picker closed the Library"
  send clickkey $(panel_at look "$1")
  expect "^browser: themed space $second .* appearance=$1\$" "the picker didn't make the Space $1"
  if [ "$1" = dark ]; then
    ../tools/window-screenshot.sh "$pid" "$out/library-theme-picker.png" ||
      fail "no window to capture"
  fi
  [ "${2:-}" != open ] || return 0
  send key escape
  expect '^browser: theme picker hidden$' "escape didn't hide the brush's theme picker"
  none_since '^browser: library hidden$' || fail "escape in the card's theme picker closed the Library"
}
rename_card() {
  send click $name_point
  expect "^browser: rename space $second in library\$" "a click on the card's name didn't edit it"
  none_since '^browser: library space ' || fail "a click on a card's name showed its Space"
  none_since '^browser: library hidden$' || fail "a click on a card's name closed the Library"
  send type play
  ../tools/window-screenshot.sh "$pid" "$out/$1" || fail "no window to capture"
  send key escape
  expect '^browser: rename cancelled$' "escape didn't put the card's name back"
  none_since '^browser: renamed space ' || fail "escape in a card's name renamed the Space"
  none_since '^browser: library hidden$' || fail "escape in a card's name closed the Library"
}
part_at name "$second"
name_point="$part_x $part_y"
appear light
appear dark open
post key escape
appear light
rename_card library-rename.png
appear automatic
send click $slot_point
expect "^browser: icon picker for $second on " "the second card's icon slot didn't open the icon picker"
none_since '^browser: library hidden$' || fail "the card's icon picker closed the Library"
../tools/window-screenshot.sh "$pid" "$out/library-icon-picker.png" || fail "no window to capture"
send click $first_slot_point
expect "^browser: icon picker for $first on " "a click on the first card's slot didn't move the icon picker"
none_since '^browser: library hidden$' || fail "moving the icon picker closed the Library"
send key escape
expect '^browser: icon picker hidden$' "escape didn't close the card's icon picker"
none_since '^browser: library hidden$' || fail "escape in the card's icon picker closed the Library"
part_at handle "$second"
handle_point="$part_x $part_y"
handle_y=$part_y
over_first=$((part_x - 264 - 20))
send move $handle_point
send press $handle_point
send dragto $((part_x - 6)) $handle_y
expect "^browser: drag space $second\$" "the second card's handle didn't drag the card"
send dragto $over_first $handle_y
../tools/window-screenshot.sh "$pid" "$out/library-space-drag.png" || fail "no window to capture"
record library-space-drag 3
send release $over_first $handle_y
expect "^browser: dropped space $second after 0\$" "the second card let go over the first didn't move its Space"
expect "^browser: spaces $second $first\$" "the second Space didn't go first"
recorded
none_since '^browser: library hidden$' || fail "a card's drag closed the Library"
none_since '^browser: library space ' || fail "a card's drag showed its Space"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the card's move"
expect "^browser: spaces $first $second\$" "⌘Z didn't put the cards back in their order"
expect_after '^browser: spaces settled$' "the cards didn't settle after ⌘Z put the Spaces back" \
  "^browser: spaces $first $second\$"
part_at handle "$first"
second_half=$((second_left + second_w * 3 / 4))
send move $part_x $handle_y
send drag $part_x $handle_y $second_half $handle_y
expect "^browser: dropped space $first after $second\$" "the first card's handle flicked past the second card didn't move its Space"
expect "^browser: spaces $second $first\$" "the first Space didn't go last"
send key z cmd
expect "^browser: spaces $first $second\$" "⌘Z didn't put the Spaces back after the flick"
if [ -n "$fingers" ]; then
  cards_room=$((spaces_full - (700 - $(token shell.library spaces-page))))
  [ $cards_room -gt 0 ] || fail "two cards, $spaces_full across, fit a window 700 wide, so nothing scrolls"
  send resize 700 ${content#*x}
  expect "^browser: drawn at 700x${content#*x}\$" "the window didn't draw 700 wide"
  record library-cards 3
  send swipe 500 $((${content#*x} / 2)) -20 0 $(((cards_room + 100) / 20))
  expect '^browser: swipe cards$' "two fingers over the cards that don't fit didn't scroll them"
  expect "^browser: library cards at $cards_room\$" \
    "the cards let go past their last didn't spring back to it, $cards_room along"
  recorded
  none_since '^browser: library hidden$' || fail "two fingers over the cards closed the Library"
  ../tools/window-screenshot.sh "$pid" "$out/library-cards.png" || fail "no window to capture"
  send resize ${content%x*} ${content#*x}
  expect "^browser: drawn at $content\$" "the window didn't draw back at its size"
fi
send key escape
expect '^browser: library hidden$' "escape didn't close the Library once the picker had gone"
shown=$(grep '^browser: space [0-9]* in ' "$log" | tail -1 | cut -d' ' -f3)
[ "$shown" = "$first" ] || fail "the cards' pickers showed Space $shown, not the first"
send key l cmd shift
expect '^browser: library shown$' "⇧⌘L didn't open the Library again"
library_to "wheel $swipe_point -1" wheel hidden

post rightclick $(row 0)
expect "^browser: menu shown $(cased "Copy Link$share, Change Icon…, Rename…, Mute (disabled), Add Split View, Duplicate, Add to Folder › New Folder, Move to › Space 1 (checked), Move to › reading 日本語, Move to › New Space…, Archive Tab, Archive Tabs Below (disabled)")\$" "the tab's menu didn't offer the other Space"
send choose reading 日本語
expect '^browser: command move-to-space via tab menu$' "Move to didn't run"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "Move to didn't show the tab's new Space"
expect_tabs "$a $b" "$a" "after Move to"
expect "^browser: settled space $second\$" "the second Space's page didn't settle"
post rightclick $(row 0)
expect "^browser: menu shown $(cased "Copy Link$share, Change Icon…, Rename…, Mute (disabled), Add Split View, Duplicate, Add to Folder › New Folder, Move to › Space 1, Move to › reading 日本語 (checked), Move to › New Space…, Archive Tab, Archive Tabs Below")\$" "the moved tab's menu didn't offer the first Space"
send choose Space 1
expect "^browser: space $first\( in .*\)\{0,1\}\$" "moving the tab back didn't show the first Space"
expect_tabs "$a" "$a" "after moving the tab back"
expect '^browser: toast shown Tab Moved to Space \[undo\]$' "Move to Space didn't offer Undo"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo Move to Space"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "⌘Z didn't take the tab back to the second Space"
expect_tabs "$a $b" "$a" "after undoing Move to Space"
send key z cmd shift
expect '^browser: command redo via \(ui\|page\)$' "⇧⌘Z didn't redo Move to Space"
expect "^browser: space $first\( in .*\)\{0,1\}\$" "⇧⌘Z didn't move the tab to the first Space"
expect_tabs "$a" "$a" "after redoing Move to Space"
by_name reading "Focus reading 日本語" bar-space-by-name.png
expect '^browser: command select-space via command bar$' "the bar's Focus reading 日本語 didn't run"
expect "^browser: space $second in " "the bar's Focus didn't show the second Space"
expect_tabs "$b" "$b" "after the bar's Focus"
grep '^browser: command bar lists "reading": ' "$log" | tail -1 |
  grep -q ', Pin to reading 日本語, Move to reading 日本語' ||
  fail "the bar didn't list Pin to and Move to the second Space after Focus: $(grep '^browser: command bar lists "reading": ' "$log" | tail -1)"
send key 1 ctrl
expect "^browser: space $first in " "⌃1 didn't show the first Space after the bar's Focus"
expect_tabs "$a" "$a" "back in the first Space after the bar's Focus"
by_name reading "Move to reading 日本語"
expect '^browser: command move-to-space via command bar$' "the bar's Move to reading 日本語 didn't run"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "the bar's Move to didn't show the tab's new Space"
expect_tabs "$a $b" "$a" "after the bar's Move to"
expect '^browser: toast shown Tab Moved to Space \[undo\]$' "the bar's Move to didn't offer Undo"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the bar's Move to"
expect "^browser: space $first\( in .*\)\{0,1\}\$" "⌘Z didn't take the tab back to the first Space"
expect_tabs "$a" "$a" "after undoing the bar's Move to"
send key 2 ctrl
expect "^browser: space $second in " "⌃2 didn't show the second Space"
send menu New Folder…
expect '^browser: rename folder [0-9]*$' "New Folder in the second Space gave no name field"
g=$(grep '^browser: rename folder' "$log" | tail -1 | cut -d' ' -f4)
send type shelf
send key return
expect "^browser: renamed folder $g shelf\$" "the second Space's folder didn't take its name"
by_name shelf "Move to shelf" bar-folder-by-name.png
expect '^browser: command move-to-folder via command bar$' "the bar's Move to shelf didn't run"
expect "^browser: outline $g+\\[$b\\]\$" \
  "the bar's Move to shelf didn't put the tab in the folder: $(grep '^browser: outline' "$log" | tail -1)"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the bar's Move to shelf"
expect "^browser: outline $g+\\[\\]\$" "⌘Z left the tab in shelf: $(grep '^browser: outline' "$log" | tail -1)"
send key 1 ctrl
expect "^browser: space $first in " "⌃1 didn't show the first Space"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
post rightclick $(row 0)
expect "^browser: menu shown .*, $(cased 'Move to') › reading 日本語 › Today, \
$(cased 'Move to') › reading 日本語 › shelf, $(cased 'Move to › New Space…'), " \
  "Move to › didn't list the second Space's Today and its folder: $(grep '^browser: menu shown' "$log" | tail -1)"
expect '^browser: menu window at ' "the tab's menu didn't take the keyboard"
send key m
expect "^browser: menu highlights $(cased 'Move to') at " "typing m didn't select Move to, past Mute dimmed"
send key right
expect "^browser: menu submenu $(cased 'Move to') shown at " "→ didn't open the Move to submenu"
send key down
expect '^browser: menu highlights .*reading 日本語 at ' "↓ didn't select the second Space"
send key right
expect '^browser: menu submenu reading 日本語 shown at ' "→ didn't open the second Space's submenu"
../tools/window-screenshot.sh "$pid" "$out/move-to-folder.png" || fail "no window to capture"
send choose shelf
expect '^browser: command move-to-folder via tab menu$' "Move to › reading 日本語 › shelf didn't run"
expect '^browser: today $' "Move to › shelf left the tab in the first Space's Today"
expect "^browser: space $second\$" "the window didn't show the second Space after Move to › shelf"
expect "^browser: outline $g+\\[$a\\]\$" \
  "Move to › shelf didn't put the tab in the second Space's folder: $(grep '^browser: outline' "$log" | tail -1)"
expect "^browser: settled space $second\$" "the second Space's page didn't settle"
post rightclick $(pinned_row 0)
expect "^browser: menu shown $(cased 'Rename Folder'), .*$(cased 'Move to Space') › Space 1, " \
  "the folder's menu didn't offer the first Space: $(grep '^browser: menu shown' "$log" | tail -1)"
../tools/window-screenshot.sh "$pid" "$out/folder-move-menu.png" || fail "no window to capture"
send choose Space 1
expect '^browser: command move-to-space via tab menu$' "the folder's Move to Space › Space 1 didn't run"
expect "^browser: space $first\( in .*\)\{0,1\}\$" "the window didn't go with the moved folder's tab"
expect "^browser: outline \(.* \)\{0,1\}$g+\\[$a\\]\$" \
  "the folder didn't land whole in the first Space: $(grep '^browser: outline' "$log" | tail -1)"
expect '^browser: toast shown Folder Moved to Space \[undo\]$' "the folder's move didn't offer Undo"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
../tools/window-screenshot.sh "$pid" "$out/folder-moved.png" || fail "no window to capture"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the folder's move"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "⌘Z didn't take the folder back to the second Space"
expect "^browser: outline $g+\\[$a\\]\$" \
  "⌘Z didn't put the folder back whole: $(grep '^browser: outline' "$log" | tail -1)"
undo=$((step + 1))
send key z cmd
send key 1 ctrl
expect "^browser: today $a\$" "⌘Z didn't bring the tab back to the first Space's Today" "$undo"
send key 2 ctrl
expect "^browser: outline $g+\\[\\]\$" "⌘Z left the tab in the folder: $(grep '^browser: outline' "$log" | tail -1)" "$undo"
expect "^browser: settled space $second\$" "the second Space's page didn't settle"
post rightclick $(pinned_row 0)
expect "^browser: menu shown $(cased 'Rename Folder'), " "a right-click on the second Space's folder showed no menu"
send choose "$(cased 'Delete Folder')"
expect '^browser: outline *$' "Delete Folder didn't take the second Space's folder away"
send key 1 ctrl
expect "^browser: space $first in " "⌃1 didn't show the first Space again"
expect_tabs "$a" "$a" "back in the first Space after Move to › shelf"
show_space "key 2 ctrl" select-space ui "$second" "$b"

expect "^browser: settled space $second\$" "the second Space's page didn't settle"

show_space "key 1 ctrl" select-space ui "$first" "$a"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
post key 2 ctrl
slide=$step
expect_soon "^browser: space $second in " "⌃2 didn't show the second Space"
post rightclick 12 $(row 0 | cut -d' ' -f2)
expect "^browser: menu shown $(cased 'Copy Link, ')" "a right-click while the second Space's rows slid in showed no menu"
if ! sed -n "/^browser: drive $slide: /,\$p" "$log" |
  awk '/^browser: settled space/ { late = 1 } /^browser: menu shown/ { exit late }'; then
  { [ "$(uname)" = Linux ] || windows || [ -n "${GITHUB_ACTIONS:-}" ]; } ||
    fail "the rows had settled before the right-click, so it didn't press mid-slide"
  echo "skip: a right-click mid-slide: the rows had settled before the app had the press" \
    "(#732, #1513)."
fi
send choose Rename…
expect "^browser: rename tab $b\$" "the menu a mid-slide right-click showed was another row's"
send key escape
expect '^browser: rename cancelled$' "escape in the tab's field didn't cancel"
now=$step
step=$slide
expect "^browser: settled space $second\$" "the second Space's page didn't settle"
step=$now

if [ -n "$fingers" ]; then
send swipe $swipe_point -10 0 10
expect '^browser: swipe across$' "two fingers across the sidebar didn't page"
none_since '^browser: new space ready$' || fail "a short pull past the last Space readied a Space"
post swipe $swipe_point -40 0 10 1500
expect '^browser: new space ready$' "a long pull past the last Space didn't ready a Space"
../tools/window-screenshot.sh "$pid" "$out/new-space-pull.png" || fail "no window to capture"
await "^browser: drive $step done" || fail "the driver didn't finish the swipe"
expect '^browser: command new-space via swipe$' "letting go of a readied pull didn't make a Space"
expect "^browser: spaces $first $second [0-9]*\$" "the pull didn't make a third Space"
else
  send menu New Space…
  expect '^browser: command new-space via ui$' "New Space in the menu didn't run new-space"
  expect "^browser: spaces $first $second [0-9]*\$" "New Space didn't make a third Space"
fi
third=$(grep '^browser: spaces' "$log" | tail -1 | cut -d' ' -f5)
expect "^browser: space $third in " "the window didn't show the third Space"
unnamed=$((step + 1))
expect '^browser: field Space name has the keyboard$' "New Space's name didn't have the keyboard for the third Space"
send key return
show_space "key 1 ctrl" select-space ui "$first" "$a"
none_since '^browser: create space' "$unnamed" || fail "return with no name named the Space"
expect '^browser: space button settled$' "the Space button's mark didn't settle after ⌃1 showed the first Space"
post click "$(space_button)"
plus="New Space…, New Folder…, New Split View, New Board, New Note, $(plus_adds)"
expect "^browser: menu shown \(.*, \)\{0,1\}$(cased "$plus")\$" \
  "the Space button's menu didn't offer New Space…, New Folder…, New Split View, New Board, New Note and $(plus_adds) after the Spaces"
send choose New Space…
expect '^browser: command new-space via footer$' "New Space… in the Space button's menu didn't run"
expect "^browser: space $third in " "New Space didn't show the form already open"
expect "^browser: settled space $third\$" "the form's page didn't settle"
none_since '^browser: spaces ' || fail "New Space with a form open made another Space"
send state
in_browser AccessKitSubclassOfGPUIView "back in the third Space's form"
send click 114 $((${content#*x} - 74))
expect "^browser: cancel space $third\$" "a click on Cancel didn't cancel"
expect "^browser: space $second in " "Cancel didn't show the second Space again"
expect "^browser: spaces $first $second\$" "Cancel didn't delete the third Space"
expect_tabs "$b" "$b" "after Cancel"
expect "^browser: settled space $second\$" "the second Space's page didn't settle after Cancel"
show_space "key 1 ctrl" select-space ui "$first" "$a"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
send menu New Space…
expect '^browser: command new-space via ui$' "New Space in the menu didn't run new-space"
expect "^browser: spaces $first [0-9]* $second\$" "New Space didn't make a Space after the first"
third=$(grep '^browser: spaces' "$log" | tail -1 | cut -d' ' -f4)
expect "^browser: settled space $third\$" "the form's page didn't settle"
if [ -n "$fingers" ]; then
send swipe $swipe_point -40 0 10
expect '^browser: swipe across$' "two fingers across the form didn't page"
expect "^browser: settled space $third\$" "the form's page didn't settle back"
none_since '^browser: new space ready$' || fail "fingers past the form readied a Space"
none_since '^browser: cancel space' || fail "fingers going on past the form cancelled it"
send state
in_browser AccessKitSubclassOfGPUIView "in the form after a swipe"
post swipe $swipe_point 12 0 18 1500
expect '^browser: swipe across$' "two fingers back off the form didn't page"
../tools/window-screenshot.sh "$pid" "$out/space-form-back.png" || fail "no window to capture"
await "^browser: drive $step done" || fail "the driver didn't finish the swipe"
expect "^browser: settled space $third\$" "the form's page didn't spring back"
send swipe $swipe_point 12 0 10
expect "^browser: cancel space $third\$" "two fingers back off the form didn't cancel it"
else
  send click 114 $((${content#*x} - 74))
  expect "^browser: cancel space $third\$" "a click on Cancel didn't cancel"
fi
expect "^browser: space $first in " "a swipe back off the form didn't show the Space it came from"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"
expect "^browser: spaces $first $second\$" "a swipe back off the form didn't delete its Space"
expect_tabs "$a" "$a" "after a swipe back off the form"
show_space "menu reading 日本語" select-space ui "$second" "$b"
expect "^browser: settled space $second\$" "the Space the menu showed didn't settle"
show_space "key 1 ctrl" select-space ui "$first" "$a"
expect "^browser: settled space $first\$" "the first Space's page didn't settle"

post rightclick $(row 3)
expect "^browser: menu shown $(cased "New Tab, New Folder…, Change Space Icon…, Rename Space…, $colors, $profile, \
Live Folders › GitHub Pull Requests, \
${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click under the Space's rows didn't show New Tab, New Folder… and the Space's menu"
../tools/window-screenshot.sh "$pid" "$out/space-empty-menu.png" || fail "no window to capture"
send choose "$(cased 'New Tab')"
expect '^browser: command new-tab via sidebar$' "New Tab in the empty space's menu didn't run new-tab"
expect '^browser: command bar shown$' "New Tab in the empty space's menu didn't open the command bar"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar New Tab opened"

name_point="100 112"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space's name didn't show its menu"
../tools/window-screenshot.sh "$pid" "$out/space-menu.png" || fail "no window to capture"
send dismiss
expect '^browser: menu closed$' "the Space's menu didn't close"
post rightclick "$(space_button)"
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space button didn't show the shown Space's menu"
send dismiss
expect '^browser: menu closed$' "the Space's menu from the Space button didn't close"
edit_point="202 112"
for holder in ui page; do
  if [ $holder = page ]; then
    send click $page_point
    in_browser RenderWidgetHostViewCocoa "after a click on the page"
  fi
  send move $edit_point
  send click $edit_point
  expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
    "a click on the … didn't show the Space's menu, the $holder holding the keyboard"
  expect '^browser: menu drawn ' "the Space's menu from a click on the … didn't come on screen ($holder)"
  ../tools/window-screenshot.sh "$pid" "$out/space-edit-click-$holder.png" || fail "no window to capture"
  none_since '^browser: menu c' || fail "the Space's menu from a click on the … closed ($holder)"
  send dismiss
  expect '^browser: menu closed$' "the Space's menu from the … didn't close"
done
send key s cmd
expect '^browser: sidebar hidden$' "⌘S didn't hide the sidebar for the … out over the page"
send move $page_point
send move 0 300
send move 0 306
expect '^browser: reveal shown$' "the pointer at the window's edge didn't bring the sidebar out"
expect '^browser: reveal window shown$' "the sidebar out didn't come on screen"
reveal_edit="207 117"
menu_over_reveal() {
  windows || return 0
  send stack
  stack=$(grep '^browser: stack ' "$log" | tail -1 | cut -c16-)
  case $stack in
    *menu*reveal*) ;;
    *) fail "$1 on the sidebar out isn't in front of the sidebar's panel, front first: $stack" ;;
  esac
}
for how in tap press rightclick; do
  case $how in
    tap)
      send move $reveal_edit
      send click $reveal_edit
      ;;
    press)
      send move $reveal_edit
      send press $reveal_edit
      ;;
    *)
      send move 105 117
      post rightclick 105 117
      ;;
  esac
  expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
    "a $how on the sidebar out over the page didn't show the Space's menu"
  expect '^browser: menu drawn ' "the Space's menu from a $how on the sidebar out didn't come on screen"
  expect '^browser: menu window at ' "the menu's window didn't take the keyboard"
  if [ $how = press ]; then send release $reveal_edit; fi
  ../tools/window-screenshot.sh "$pid" "$out/space-edit-reveal-$how.png" || fail "no window to capture"
  menu_over_reveal "the Space's menu from a $how"
  if [ $how = rightclick ]; then
    send key s
    expect "^browser: menu highlights $(cased 'Set Profile') at " "typing s didn't select Set Profile over the sidebar out"
    send key right
    expect "^browser: menu submenu $(cased 'Set Profile') shown at " "→ didn't open Set Profile's submenu over the sidebar out"
    ../tools/window-screenshot.sh "$pid" "$out/space-edit-reveal-profile.png" || fail "no window to capture"
    menu_over_reveal "the Space's Set Profile submenu"
  fi
  none_since '^browser: menu c' || fail "the Space's menu from a $how on the sidebar out closed"
  none_since '^browser: reveal hidden$' || fail "the Space's menu from a $how sent the sidebar out away"
  send dismiss
  expect '^browser: menu closed$' "the Space's menu over the sidebar out didn't close"
done
set -- $(row 0)
post rightclick $(($1 + 5)) $(($2 + 5))
expect "^browser: menu shown $(cased 'Copy Link, ')" "a right-click on a tab in the sidebar out didn't show its menu"
expect '^browser: menu drawn ' "the tab's menu on the sidebar out didn't come on screen"
../tools/window-screenshot.sh "$pid" "$out/tab-menu-reveal.png" || fail "no window to capture"
menu_over_reveal "the tab's menu"
send dismiss
expect '^browser: menu closed$' "the tab's menu over the sidebar out didn't close"
post click 209 $((${content#*x} - 30))
expect "^browser: menu shown \(.*, \)\{0,1\}$(cased 'New Space…, New Folder…')" "the Space button on the sidebar out didn't show its menu"
expect '^browser: menu drawn ' "the Space button's menu on the sidebar out didn't come on screen"
../tools/window-screenshot.sh "$pid" "$out/space-button-menu-reveal.png" || fail "no window to capture"
menu_over_reveal "the Space button's menu"
none_since '^browser: reveal hidden$' || fail "a menu on the sidebar out sent it away"
send dismiss
expect '^browser: menu closed$' "the Space button's menu over the sidebar out didn't close"
send move $page_point
expect '^browser: reveal hidden$' "the pointer past the sidebar out didn't send it away after its menu"
send key s cmd
expect '^browser: sidebar shown$' "⌘S didn't bring the sidebar back after its menus out over the page"
send key n cmd
expect '^browser: window opened [0-9]*$' "⌘N didn't open a second window for the …"
new_window_bar
send window 2
for where in second-window full-screen; do
  if [ $where = full-screen ]; then
    send fullscreen
    expect '^browser: window entered full screen$' "the second window didn't go full screen"
  fi
  send move $page_point
  send move $edit_point
  ../tools/window-screenshot.sh "$pid" "$out/space-edit-$where-before.png" || fail "no window to capture"
  send click $edit_point
  shown="^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$"
  for _ in $(seq 100); do logged "$shown" && break; sleep 0.1; done
  if ! logged "$shown"; then
    first=$step
    send click $edit_point
    for _ in $(seq 100); do logged "$shown" && break; sleep 0.1; done
    if logged "$shown" "$first"; then again=did; else again="didn't"; fi
    fail "a click on the … didn't show the Space's menu in the $where, and a second click $again"
  fi
  expect '^browser: menu drawn ' "the Space's menu from the … didn't come on screen in the $where"
  ../tools/window-screenshot.sh "$pid" "$out/space-edit-$where.png" || fail "no window to capture"
  none_since '^browser: menu c' || fail "the Space's menu from the … closed in the $where"
  send dismiss
  expect '^browser: menu closed$' "the Space's menu from the … didn't close in the $where"
done
send fullscreen
expect '^browser: window left full screen$' "the second window didn't leave full screen"
send key w cmd shift
expect '^browser: window closed [0-9]' "⇧⌘W didn't close the second window"
send window 1
send move $edit_point
send press $edit_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a press on the … at the end of the Space's name didn't show its menu"
expect '^browser: menu drawn ' "the Space's menu from the … didn't come on screen"
send release $edit_point
../tools/window-screenshot.sh "$pid" "$out/space-edit-menu.png" || fail "no window to capture"
none_since '^browser: menu c' || fail "the Space's menu from the … closed as the button came up"
send choose Rename Space…
expect "^browser: rename space $first\$" "Rename Space didn't open the name's field"
send state
in_browser AccessKitSubclassOfGPUIView "in the name's field"
send type work
send key return
expect "^browser: renamed space $first work\$" "return in the name's field didn't rename the Space"
post rightclick $name_point
expect "^browser: menu shown $(cased 'Change Space Icon…'), " "a right-click on the Space's name showed no menu"
send choose Rename Space…
expect "^browser: rename space $first\$" "Rename Space… didn't open the name's field again"
send type Work
../tools/window-screenshot.sh "$pid" "$out/space-done.png" || fail "no window to capture"
send click 198 112
expect '^browser: space name done$' "a click on Done didn't reach it"
expect "^browser: renamed space $first Work\$" "Done didn't keep the name typed"
post rightclick $name_point
expect "^browser: menu shown $(cased 'Change Space Icon…'), " "a right-click on the Space's name showed no menu"
send choose Rename Space…
expect "^browser: rename space $first\$" "Rename Space… didn't open the name's field a third time"
post rightclick $name_point
expect "^browser: menu shown $(cased 'Cut, Copy, Paste, Select All')\$" \
  "a right-click in the name's field didn't show the field's menu"
none_since "^browser: menu shown $(cased 'Change Space Icon…')" || fail "the right-click showed the Space's menu too"
send choose "$(cased 'Select All')"
send type gone
send key escape
expect '^browser: rename cancelled$' \
  "escape in the name's field didn't cancel: $(lost_keyboard)"
none_since '^browser: renamed space' || fail "escape in the name's field renamed the Space"
send menu Rename Space
expect '^browser: command rename-space via ui$' "Rename Space in the menu didn't run rename-space"
expect "^browser: rename space $first\$" "Rename Space in the menu didn't open the name's field"
send key escape
expect '^browser: rename cancelled$' \
  "escape in the name's field didn't cancel: $(lost_keyboard)"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space's name didn't offer Change Icon…"
send choose "$(cased 'Change Space Icon…')"
expect "^browser: icon picker for $first on icon\$" "Change Icon… didn't open the icon picker"
expect '^browser: icon picker shown$' "the icon picker didn't show"
expect '^browser: icon picker drawn$' "the icon picker didn't draw itself on screen"
at=$(grep '^browser: icon picker at' "$log" | tail -1 | cut -d' ' -f5-)
[ "$(echo "$at" | awk '{ print $1, $3, $4 }')" = "13 273 286" ] ||
  fail "the icon picker opened at $at, not 273 by 286 from x 13"
send key escape
expect '^browser: icon picker hidden$' "escape didn't close the icon picker"
none_since '^browser: iconed space' || fail "escape in the icon picker gave the Space an icon"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space's name offered Remove Icon without an icon"
send choose "$(cased 'Change Space Icon…')"
expect '^browser: icon picker shown$' "Change Icon… didn't show the icon picker"
expect '^browser: icon picker drawn$' "the icon picker didn't draw itself on screen"
../tools/window-screenshot.sh "$pid" "$out/space-icon-picker.png" || fail "no window to capture"
send clickkey 151.75 76.25
expect "^browser: iconed space $first glyph:bolt\$" \
  "a click on a glyph didn't become the Space's icon"
expect '^browser: icon picker hidden$' "a click on a glyph didn't close the icon picker"
../tools/window-screenshot.sh "$pid" "$out/space-icon.png" || fail "no window to capture"
send click 23 112
expect "^browser: icon picker for $first on icon\$" \
  "a click on the Space's icon didn't open the picker"
expect '^browser: icon picker shown$' "a click on the Space's icon didn't show the picker"
expect '^browser: icon picker drawn$' "the icon picker didn't draw itself on screen"
send clickkey 27.75 76.25
expect "^browser: iconed space $first glyph:[^ ]*\$" \
  "the first glyph clicked in the picker didn't become the Space's icon"
[ "$(grep '^browser: iconed space ' "$log" | tail -1)" != "browser: iconed space $first glyph:bolt" ] ||
  fail "the first glyph clicked in the picker gave the bolt, the fifth's"
expect '^browser: icon picker hidden$' "a click on the first glyph didn't close the icon picker"
../tools/window-screenshot.sh "$pid" "$out/space-glyph.png" || fail "no window to capture"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Remove Icon, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" "a right-click on the Space's name didn't offer Remove Icon"
send choose "$(cased 'Change Space Icon…')"
expect "^browser: icon picker for $first on icon\$" \
  "Change Icon… didn't open the picker on the Icon tab for a Space with a glyph"
expect '^browser: icon picker shown$' "Change Icon… didn't show the icon picker"
expect '^browser: icon picker drawn$' "the icon picker didn't draw itself on screen"
../tools/window-screenshot.sh "$pid" "$out/space-icon-grid.png" all || fail "no window to capture"
send key escape
expect '^browser: icon picker hidden$' "escape didn't close the icon picker for a Space with a glyph"
none_since '^browser: iconed space' || fail "escape in the icon picker changed the Space's icon"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Remove Icon, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" "a right-click on the Space's name didn't offer Remove Icon"
send choose "$(cased 'Remove Icon')"
expect "^browser: iconed space $first none\$" "Remove Icon didn't take the Space's icon away"
post rightpress $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space's name didn't offer Edit Theme Color…"
send rightrelease $name_point
send order
window_frame=$(grep '^browser: frame window 1 ' "$log" | tail -1 | cut -d' ' -f5-)
frame_kept() {
  send order
  [ "$(grep '^browser: frame window 1 ' "$log" | tail -1 | cut -d' ' -f5-)" = "$window_frame" ] ||
    fail "$1 moved the window from $window_frame: $(grep '^browser: frame window 1 ' "$log" | tail -1)"
}
record space-theme-open 2
send choose "$(cased 'Edit Theme Color…')"
expect "^browser: theme picker for $first\$" "Edit Theme Color… didn't open the theme picker"
expect '^browser: theme picker shown$' "Edit Theme Color… didn't show the theme picker"
expect '^browser: theme picker drawn$' "the theme picker didn't draw itself on screen"
recorded
at=$(grep '^browser: theme picker at' "$log" | tail -1 | cut -d' ' -f5-)
edge=$(grep '^browser: sidebar width ' "$log" | tail -1 | cut -d' ' -f4)
echo "$at" | awk -v edge="${edge:-228}" -v beside="$(panel_at beside)" -v name="${name_point#* }" \
  -v size="$(panel_at size)" '{ x = $1 - (edge + beside); split(size, s, " ") }
  END { exit !(x * x <= 1 && $2 <= name + 1 && name - $2 <= 35 && $3 == s[1] && $4 == s[2]) }' ||
  fail "Edit Theme Color… opened the theme picker at $at, not beside the Space's name"
on_window() { echo "$at" | awk -v on="$*" '{ split(on, p, " "); print $1 + p[1], $2 + p[2] }'; }
if [ "$(uname)" = Darwin ]; then
  shadow=$(grep '^browser: theme picker shadow off by' "$log" | tail -1)
  [ "$shadow" = "browser: theme picker shadow off by 0 0 0 0" ] ||
    fail "the theme picker's shadow isn't round it: ${shadow#browser: theme picker }"
else
  echo "skip: the theme picker's shadow round it: only the Mac's host draws its own."
fi
themes=$(grep -c "^browser: themed space $first " "$log" || true)
empty=$(on_window $(panel_at note 2))
emptied=$(on_window $(panel_at note 42))
send press $empty
send dragto $emptied
send release $emptied
frame_kept "a drag from the picker's empty space"
[ "$(grep -c "^browser: themed space $first " "$log")" = "$themes" ] ||
  fail "a drag from the picker's empty space changed the theme: $(grep "^browser: themed space $first " "$log" | tail -1)"
[ "$(grep '^browser: theme picker \(shown\|hidden\)$' "$log" | tail -1)" = "browser: theme picker shown" ] ||
  fail "a drag from the picker's empty space closed it"
send clickkey $(panel_at palette 6)
expect "^browser: theme picker set $first x=[-0-9.]* y=[-0-9.]* colors=1 intensity=0.810 " \
  "the slate palette gave no colour"
main=$(grep "^browser: theme picker set $first " "$log" | tail -1 | cut -d' ' -f6-7)
expect "^browser: colored space $first [0-9a-f]*\$" "the palette didn't give the Space its colour"
slate=$(grep "^browser: colored space $first " "$log" | tail -1 | cut -d' ' -f5)
near_color "$slate" "$(panel_color 6)" || fail "the slate palette coloured the Space $slate, not $(panel_color 6)"
expect "^browser: themed space $first $main colors=1 intensity=0.810 " "the core didn't keep the palette"
knob=$(on_window $(panel_at bar intensity 0.81))
washed=$(on_window $(panel_at bar intensity 0.35))
send press $knob
expect '^browser: theme picker handles 1 drawn, intensity held$' \
  "Intensity's thumb wasn't drawn held as it was pressed"
send dragto $washed
send release $washed
expect "^browser: theme picker set $first $main colors=1 intensity=0.3[45][0-9] " \
  "Intensity's thumb dragged left didn't wash the colour out"
expect "^browser: themed space $first $main colors=1 intensity=0.3[45][0-9] " \
  "the core didn't keep the theme's intensity"
frame_kept "a drag on Intensity's thumb"
dial=$(on_window $(panel_at bar grain 0))
turned=$(on_window $(panel_at bar grain 0.3))
send press $dial
send dragto $turned
send release $turned
expect "^browser: themed space $first $main colors=1 intensity=0.3[45][0-9] grain=0\.[0-9]*[1-9]" \
  "a drag on Grain's thumb didn't give the theme grain"
frame_kept "a drag on Grain's thumb"
send clickkey $(panel_at plus 1)
expect "^browser: themed space $first $main colors=2 " "+ didn't add a second colour"
send clickkey $(panel_at plus 2)
expect "^browser: themed space $first $main colors=3 " "+ didn't add a third colour"
expect '^browser: theme picker handles 3 drawn$' "the picker didn't draw the three colours at rest"
turned() {
  echo "$main" | awk -v by="$1" -v out="$2" '{ x = substr($1, 3); y = substr($2, 3)
    r = sqrt(x * x + y * y) + out; a = atan2(y, x) + by * atan2(0, -1) / 180
    print r * cos(a), r * sin(a) }'
}
third=$(on_window $(panel_at field $(turned 210 0)))
placed=$(on_window $(panel_at field $(turned 97.2 -0.038)))
send press $third
expect '^browser: theme picker handles 3 drawn, 2 held$' "the third colour wasn't drawn held as it was pressed"
send dragto $placed
send release $placed
alone="$main colors=3 .* places=150.00,0.0000,9[6-8]\.[0-9]*,-0.0[2-5][0-9]*"
expect "^browser: theme picker set $first $alone\$" "the third colour dragged alone didn't go to its own place"
expect "^browser: themed space $first $alone\$" "the core didn't keep the third colour's place"
frame_kept "a drag on a colour's dot"
../tools/window-screenshot.sh "$pid" "$out/space-theme.png" || fail "no window to capture"
send click $page_point
expect '^browser: theme picker hidden$' "a click outside the theme picker didn't close it"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space's name didn't offer Remove Theme Color"
send choose "$(cased 'Remove Theme Color')"
expect "^browser: colored space $first none\$" \
  "Remove Theme Color didn't take the Space's colour away"
expect "^browser: themed space $first none\$" \
  "Remove Theme Color didn't take the Space's theme away"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "the Space's menu offered Remove Theme Color without a colour"
send choose Rename Space…
send key escape
expect '^browser: rename cancelled$' \
  "escape in the name's field didn't cancel: $(lost_keyboard)"
choose_space "$second_name" "$second"
post rightclick "$(space_button)"
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space button didn't show the shown Space's menu"
post choose Delete Space
expect "^browser: spaces $first\$" "Delete didn't delete the Space"
none_since '^browser: dialog shown' || fail "Delete Space asked first"
[ "$(today)" = "$a" ] || fail "deleting the Space shown left the first one's Today as \"$(today)\""
undo=⌘Z
{ windows || [ "$(uname)" = Linux ]; } && undo=Ctrl+Z
deleted="^browser: toast shown Space deleted! Use $undo to undo\\.\$"
expect "$deleted" "the toast didn't say the Space went"
expect '^browser: toast settled$' "the toast didn't settle"
../tools/window-screenshot.sh "$pid" "$out/space-deleted.png" || fail "no window to capture"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo the delete"
for _ in $(seq 15); do logged '^browser: toast hidden$' && break; sleep 0.1; done
logged '^browser: toast hidden$' || fail "the toast still said to use ⌘Z after ⌘Z"
expect "^browser: spaces $first $second\$" "⌘Z didn't bring the Space back where it was"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "⌘Z didn't show the Space it brought back"
expect "^browser: loaded [0-9]* http://localhost:$port/one.html\$" "the Space came back without its tab"
expect "^browser: settled space $second\$" "the Space ⌘Z brought back didn't settle"
expect '^browser: space button settled$' "the Space button's mark didn't settle after ⌘Z brought the Space back"
t=$(today)
post rightclick "$(space_button)"
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, \
Export “reading 日本語” into Folder › Work, \
Export “reading 日本語” into Folder › reading 日本語 (disabled), Export as Markdown…, Manage Spaces…, \
Delete Space")\$" "a right-click on the Space button didn't offer Export into Folder › Work"
../tools/window-screenshot.sh "$pid" "$out/space-export-menu.png" || fail "no window to capture"
post choose Work
expect "^browser: command export-into-folder $second $first via space menu\$" \
  "Export into Folder › Work didn't run"
expect "^browser: space $first\( in .*\)\{0,1\}\$" "Export into Folder didn't show Work"
expect "^browser: space $second exported into folder [0-9][0-9]* in $first\$" \
  "Export into Folder didn't make the Space a folder"
f=$(sed -n "s/^browser: space $second exported into folder \([0-9]*\) in $first\$/\1/p" "$log" | tail -1)
expect "^browser: spaces $first\$" "Export into Folder didn't delete the Space"
expect '^browser: toast shown Space Exported into Folder \[undo\]$' "Export into Folder didn't offer Undo"
expect "^browser: today $t $a\$" "the Space's tab didn't go to the top of Work's Today: Today is \"$(today)\""
expect "^browser: outline \(.* \)\{0,1\}$f+\[\]\$" "the folder isn't at the bottom of Work's pinned tabs, open"
../tools/window-screenshot.sh "$pid" "$out/space-exported.png" || fail "no window to capture"
send key z cmd
expect '^browser: command undo via \(ui\|page\)$' "⌘Z didn't undo Export into Folder"
expect "^browser: spaces $first $second\$" "⌘Z didn't bring the exported Space back where it was"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "⌘Z didn't show the exported Space"
expect "^browser: today $t\$" "⌘Z didn't put the exported Space's tab back: Today is \"$(today)\""
expect "^browser: settled space $second\$" "the exported Space ⌘Z brought back didn't settle"
expect '^browser: space button settled$' "the Space button's mark didn't settle after ⌘Z brought the exported Space back"
post rightclick "$(space_button)"
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space button didn't show the shown Space's menu"
post choose Delete Space
expect "^browser: spaces $first\$" "Delete didn't delete the Space it brought back"
expect "^browser: today $a\$" "the Space shown didn't come back: Today is \"$(today)\""
send key t cmd shift
expect '^browser: command reopen-closed-tab via \(ui\|page\)$' "⇧⌘T didn't reach the browser"
expect "^browser: today [0-9]* $a\$" "⇧⌘T didn't reopen the deleted Space's tab here: Today is \"$(today)\""
expect "^browser: loaded $(today | cut -d' ' -f1) http://localhost:$port/one.html\$" \
  "the reopened tab didn't load its page"
send key z cmd
expect "^browser: spaces $first $second\$" "⌘Z after ⇧⌘T didn't bring the Space back"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "⌘Z after ⇧⌘T didn't show the Space"
expect '^browser: today $' "⌘Z brought back the tab ⇧⌘T had reopened: Today is \"$(today)\""
expect '^browser: space button settled$' "the Space button's mark didn't settle after ⌘Z brought the Space back"
resting_key t "Space ⌘Z brought back"
expect '^browser: command new-tab via ui$' "⌘T in the Space ⌘Z brought back didn't reach the UI"
send type "http://localhost:$port/two.html"
send key return
expect '^browser: today [0-9][0-9]*$' "the tab for two.html didn't open in the Space ⌘Z brought back"
expect "^browser: loaded $(today) http://localhost:$port/two.html\$" "two.html didn't load in its tab"
send key w cmd
expect '^browser: today $' "⌘W didn't take the tab out of Today: Today is \"$(today)\""
expect '^browser: archive [1-9][0-9]* tabs$' "⌘W didn't archive the tab"
archived=$(grep '^browser: archive [0-9]* tabs$' "$log" | tail -1 | cut -d' ' -f3)
send key n cmd
expect '^browser: window opened [0-9]' "⌘N didn't open a window"
other=$(grep '^browser: window opened ' "$log" | tail -1 | cut -d' ' -f4)
new_window_bar
send window 1
post rightclick "$(space_button)"
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $empty_profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space button in the first window didn't show the shown Space's menu"
send choose Delete Space
expect "^browser: spaces $first\$" "Delete in the first window didn't delete the Space"
send window 3
send menu Clear Archive
expect '^browser: archive 0 tabs$' "Clear Archive in the second window didn't empty the archive"
send key z cmd
expect "^browser: archive $archived tabs\$" "the second window's ⌘Z didn't bring back the archive"
none_since "^browser: spaces $first $second\$" ||
  fail "the second window's ⌘Z brought back the first window's Space"
send window 1
send key z cmd
expect "^browser: spaces $first $second\$" "the first window's ⌘Z didn't bring back its Space"
expect "^browser: space $second\( in .*\)\{0,1\}\$" "the first window's ⌘Z didn't show the Space"
none_since '^browser: archive 0 tabs$' || fail "the first window's ⌘Z took the archive back out"
none_since '^browser: dialog shown' || fail "Clear Archive asked first"
send window 3
send key w cmd shift
expect "^browser: window closed $other\$" "⇧⌘W didn't close the second window"
send window 1
send key l cmd shift
expect '^browser: library section spaces$' "⇧⌘L didn't open the Library on its Spaces, as it was left"
expect '^browser: library shown$' "⇧⌘L didn't open the Library over the cards"
card_drag() {
  send press $1 124
  send dragto $(($1 + 10)) 124
  send dragto $2 124
  send release $2 124
}
card_drag $first_x $second_x
expect "^browser: library dragged [0-9]* to space $second\$" \
  "the first card's tab dragged onto the second's didn't go to its Space"
carded=$(grep '^browser: library dragged ' "$log" | tail -1 | cut -d' ' -f4)
expect "^browser: today $carded\$" "the tab dragged onto the second card isn't its Space's Today: \"$(today)\""
none_since '^browser: library hidden$' || fail "the drag onto the second card closed the Library"
../tools/window-screenshot.sh "$pid" "$out/library-card-drag.png" || fail "no window to capture"
card_drag $second_x $first_x
expect "^browser: library dragged $carded to space $first\$" \
  "the tab dragged back from the second card didn't go back to the first Space"
expect '^browser: today $' "the tab dragged back left the second Space's Today \"$(today)\""
none_since '^browser: library hidden$' || fail "the drag back onto the first card closed the Library"
send key escape
expect '^browser: library hidden$' "escape didn't close the Library after the cards' drags"
post rightclick "$(space_button)"
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $themed, $empty_profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space")\$" \
  "a right-click on the Space button didn't show the shown Space's menu"
send choose Delete Space
expect "^browser: spaces $first\$" "Delete didn't delete the empty Space"
none_since '^browser: dialog shown' || fail "deleting an empty Space asked first"
expect "$deleted" "the toast didn't say the empty Space went"
post rightclick $name_point
expect "^browser: menu shown $(cased "Change Space Icon…, Rename Space…, $colors, $profile, \
New Folder…, Live Folders › GitHub Pull Requests, ${into}Export as Markdown…, Manage Spaces…, Delete Space (disabled)")\$" \
  "the last Space's menu offered Delete"
send choose Rename Space…
send key escape
expect '^browser: rename cancelled$' \
  "escape in the name's field didn't cancel: $(lost_keyboard)"
send key t cmd
expect '^browser: \(command bar shown\|resting field has the keyboard\)$' \
  "⌘T opened no bar for Edit Theme…, neither the command bar nor the Space's resting bar"
send type theme
send key return
expect '^browser: command edit-theme via ' "Edit Theme… in the command bar didn't run"
expect "^browser: theme picker for $first\$" "Edit Theme… didn't open the theme picker for the Space shown"
expect '^browser: theme picker shown$' "Edit Theme… didn't show the theme picker"
expect '^browser: theme picker drawn$' "the theme picker from the bar didn't draw itself on screen"
../tools/window-screenshot.sh "$pid" "$out/theme-from-bar.png" || fail "no window to capture"
send key escape
expect '^browser: theme picker hidden$' "escape didn't hide the theme picker from the bar"
hidden_quiet "the page behind Today's tab ran frames while hidden, other than its picture's"
send click "$(row 1)"
last_title=$(grep "^browser: title $a " "$log" | tail -1 | cut -d' ' -f4-)
[ "${last_title%% *}" = visible ] ||
  expect "^browser: title $a visible " "a click on the page's row didn't show it"
ran_hidden "the page shown by its row had run frames while hidden, other than its picture's"
if [ "$(uname)" = Linux ]; then
  echo "skip: a minimized window and a hidden app, which sway and Linux have no way to make."
else
  send minimize
  expect "^browser: title $a hidden\$" "the page in the minimized window isn't hidden"
  send minimize
  expect "^browser: title $a visible 0\$" \
    "the page isn't visible after the window came back, or ran frames while minimized"
  if windows; then
    echo "skip: a hidden app, which Windows has no way to make."
  else
    send hide
    expect "^browser: title $a hidden\$" "the page isn't hidden while the app is"
    send hide
    expect "^browser: title $a visible 0\$" \
      "the page isn't visible after the app came back, or ran frames while hidden"
  fi
fi
exec 3>&-
quit
spaces_ms=$(sed -n 's/^browser: space [0-9]* in \([0-9.]*\) ms$/\1/p' "$log" | summary)
paged=$(sed -n '/^browser: paged frames /s/[^0-9.][^0-9.]*/ /gp' "$log" | sort -k2 -n |
  awk '{ n += $1; m[NR] = $2; if ($3 > x) x = $3 }
    END { if (NR) printf "%d page changes, %d frames, median %.2f ms, max %.2f ms",
      NR, n, m[int((NR + 1) / 2)], x }')
echo "ok: New Space makes an empty Space whose form takes the keyboard and Japanese input, and names it, and ⌘T opens a tab in it; ⌃1 ⌃2 ⌥⌘← ⌥⌘→ with the page or the UI focused, and a Space chosen in the footer's Space button's menu, show each Space with the tab it showed last, the button's mark settling after each, where a tab opened from the command bar no longer closes back to the tab it opened over; a tab's row held on the Space button opens its menu, whose Space row it's let go on takes the tab, which ⌘Z takes back; a Library card dragged by its handle or flicked moves its Space, which ⌘Z undoes; two fingers across the sidebar page to the Space a flick or the pages' place points at, never past the last, and a wheel's tick across pages once; past the first Space, fingers and a wheel's tick bring the Library out and put it back, its Spaces section as wide as its cards, and fingers let go short of halfway put it back, and past where it opens take it on a little, its column's fill at the window's edge; a right-click on a row as the Space's rows slide in shows its tab's menu; a tab's menu moves it to another Space, which shows with it; the command bar finds the second Space by its name, Focus shows it and Move to moves the tab there, and finds a folder by its name and moves the tab into it, each of which ⌘Z undoes; a row held at the sidebar's edge pages to the next Space without joining the row under it in a split, and let go there moves to it; fingers held past the last Space ready a new Space and let go make it, with its form, and let go short of that don't; Cancel, and two fingers back, delete a new Space and go back to the Space it was made from, and fingers going on past its form rubber-band it. The first launch's lone Space, unnamed, hides its name row with Hide Space Header in the sidebar's empty space's menu, its rows rising into its place, and Show Space Header brings it back. A right-click on a Space's name, the Space button, which is the shown Space's, or a Library card shows Change Space Icon…, Rename Space…, Edit Theme Color…, Set Profile, New Folder…, Manage Spaces… and Delete Space, as its ••• does, and one on the sidebar's empty space New Tab before them, which opens the command bar; the theme picker, from the form's row and the menu, the menu's against the sidebar's edge at the window's top, gives a Space its colours from its field, a swatch's own, + and the wave, and a colour dragged alone to a place of its own, the window taking them as they're made, and Remove Theme Color, offered once it has one, takes them away; a glyph clicked in its icon picker, which has no Emoji tab for a Space, is its icon, in the Space button's place too, until Remove Icon, and escape leaves it as it was; Done in the •••'s place keeps the name typed, as return does, a right-click in its field shows the field's menu, and escape cancels; a Library card's field lights with the pointer on its brush or icon slot, the brush opens the theme picker beside itself, which makes the Space light and dark, and the slot the icon picker, which another card's slot moves, both over the Library, which stays open until escape closes the picker and then it, and a click on the card's name edits it in the card with the Library left open; in a window too narrow for its cards they scroll across under two fingers and spring back from past their last. Delete takes a Space with tabs at once, closing them, and the toast says so until ⌘Z brings the Space back where it was with its name and tabs, ⇧⌘T reopens them in the Space shown, and ⌘Z then leaves those out; the last Space can't go. The Spaces menu names each Space and shows it, and its Rename Space opens the name's field. Move to Space offers Undo, ⌘Z takes the tab back to its Space and ⇧⌘Z moves it again. Move to › lists the other Space's Today and its folder, and moves the tab into the folder, which ⌘Z undoes. The folder's Move to Space › moves it with its tab to the other Space, the window going with it, and ⌘Z takes it back. Export “name” into Folder › another Space makes the Space a folder there, its Today tab going too, and ⌘Z brings it back whole ($out/space-export-menu.png, $out/space-exported.png). With two windows, each one's ⌘Z undoes only what was done in it: a Space deleted in one, the archive cleared in the other. A page behind another tab, in a Space not shown, in a minimized window or a hidden app is hidden and runs no animation frames, and is visible once back. Paging, the sidebar a frame: ${paged:-not logged}. Windows: $out/swipe.png, $out/library-swipe.png, $out/library-end.png, $out/library-spaces.png, $out/library-field-hover.png, $out/library-theme-picker.png, $out/library-icon-picker.png, $out/library-space-drag.png and its motion in $out/library-space-drag.mp4, $out/library-rename.png, $out/library-cards.png and its motion in $out/library-cards.mp4, $out/new-space-pull.png, $out/space-empty-menu.png, $out/space-menu.png, $out/space-edit-menu.png, $out/space-done.png, $out/space-deleted.png, $out/bar-space-by-name.png, $out/bar-folder-by-name.png"
echo "  Space switch, key to the core's report: $spaces_ms. Windows: $out/space-header-hidden.png, $out/space-form.png, $out/space-form-ime.png, $out/theme-picker.png, $out/space-theme.png and its opening in $out/space-theme-open.mp4, $out/new-space.png, $out/spaces.png, $out/space-drag.png, $out/space-icon-picker.png, $out/space-icon.png, $out/space-glyph.png, $out/move-to-folder.png, $out/folder-move-menu.png, $out/folder-moved.png, $out/library-card-drag.png"
