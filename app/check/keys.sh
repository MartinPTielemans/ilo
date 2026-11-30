# check.sh runs this at 20.

alone='if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) document.title = "page saw alone " + e.key;'
[ "$(uname)" = Darwin ] || alone=
page='data:text/html,<title>loading</title>
<textarea id=text autofocus style="font:24px system-ui;width:95%25;height:90vh"></textarea>
<button onfocus="document.title = %27page focus end%27">End</button>
<script>
requestAnimationFrame(() => setTimeout(() => document.title = "ready"));
text.oninput = () => document.title = "value " + text.value;
// Like Google Docs, the page keeps ⌘F, and ⌘L once its field ends with "keep", as a web terminal
// does. It answers ⌘L late, as a busy page can, past the 0.4 s the keys typed after it were once
// held for. No number sign: it would end this data URL.
addEventListener("keydown", e => {
  if (!e.'"$cmd_key"') return;
  document.title = "page saw cmd-" + e.key;
  if (e.key == "f" || (e.key == "l" && text.value.endsWith("keep"))) e.preventDefault();
  for (const until = performance.now() + (e.key == "l" ? 700 : 0); performance.now() < until;);
}, true);
addEventListener("keydown", e => {
  if (e.key == "Escape") document.title = "page saw escape " + (e.repeat ? "repeat" : "press");
  '"$alone"'
});
</script>'
serve
serve_tls keys '<meta charset=utf-8><link rel=icon href="data:,"><title>served by the run</title>' \
  duckduckgo.com docs.new
log="$out/keys.log"
step=0
rm -f "$saved" "$launch_frame" "$(dirname "$saved")/Shortcuts"
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" \
  --host-resolver-rules="$tls_rules" --ignore-certificate-errors-spki-list="$tls_key" \
  < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
for _ in $(seq 3000); do
  grep -q '^browser: first frame at ' "$log" && break
  kill -0 "$pid" 2>/dev/null || fail "the app exited"
  sleep 0.005
done
send key t cmd
if [ "$active" = 1 ]; then
  expect '^browser: command bar shown$' "⌘T as the window came on screen didn't open the command bar"
  send key escape
  expect '^browser: command bar hidden$' "escape didn't close the bar ⌘T opened at launch"
  launch_bar="ok: ⌘T as the window comes on screen opens the bar, its window made then."
  grep -q '^browser: overlays opened for a shortcut$' "$log" ||
    launch_bar="skip: ⌘T at launch came after the overlays' windows were made."
else
  launch_bar="skip: ⌘T at launch. Browser wasn't the active app."
fi
await_load
await '^browser: title [0-9]* ready$' || fail "the test page didn't draw"

send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: keyboard, focus, window states and scrolling. Browser wasn't the active app, so the"
  echo "  page ignored the click. macOS decides which app is active; a background process can't."
  exit 0
fi
[ "$focus" = RenderWidgetHostViewCocoa ] || fail "a click on the page left focus on $focus"
send type abc
expect '^browser: title [0-9]* value abc$' "typing didn't reach the focused page"
if [ "$(uname)" = Darwin ]; then
  for modifier in shift:Shift ctrl:Control alt:Alt cmd:Meta; do
    send flags "${modifier%%:*}"
    expect "^browser: title [0-9]* page saw alone ${modifier#*:}\$" \
      "${modifier%%:*} pressed alone didn't reach the page as ${modifier#*:}"
    send flags
  done
fi
send key left cmd
send key right cmd

for shortcut in "t new-tab" "l edit-url"; do
  page_shortcut $shortcut
  expect '^browser: command bar shown$' "$shortcut didn't open the command bar"
  if [ "$shortcut" = "t new-tab" ]; then
    expect '^browser: new tab plate 1$' "⌘T didn't give New Tab the selected plate"
    ../tools/window-screenshot.sh "$pid" "$out/new-tab-plate.png" || fail "no window to capture"
  fi
  send state
  [ "$key" = GPUIPanel ] && [ "$focus" = GPUIView ] ||
    fail "the command bar opened without the keyboard, which is in $key, on $focus"
  send key escape
  expect '^browser: command bar hidden$' "escape didn't close the command bar"
  if [ "$shortcut" = "t new-tab" ]; then
    expect '^browser: new tab plate 0$' "escape didn't give the tab back its plate"
  fi
  in_browser RenderWidgetHostViewCocoa "after the command bar closed"
done
page_shortcut l edit-url
expect '^browser: command bar shown$' "⌘L didn't open the command bar"
send keydown escape
expect '^browser: command bar hidden$' "escape going down didn't close the command bar"
in_browser RenderWidgetHostViewCocoa "after a held escape closed the command bar"
held=$step
send keydown escape repeat
send keydown escape repeat
send keyup escape
send key escape
expect '^browser: title [0-9]* page saw escape press$' "escape pressed again didn't reach the page"
sed -n "/^browser: drive $held: /,\$p" "$log" | grep -q '^browser: title [0-9]* page saw escape repeat$' &&
  fail "a held escape's repeats went on to the page after it closed the command bar"
send key f cmd
expect '^browser: title [0-9]* page saw cmd-f$' "⌘F with the page focused didn't reach the page"
one_window_since() {
  ran=$(since "$1" | grep -c '^browser: command new-window via ')
  [ "$ran" = 1 ] || fail "$2 ran new-window $ran times"
}
page_shortcut n new-window
pressed=$step
expect '^browser: window opened [0-9]' "⌘N with the page focused didn't open a window"
new_window_bar
one_window_since $pressed "⌘N with the page focused, after ⌘F"
send state
in_browser AccessKitSubclassOfGPUIView "in the window ⌘N opened"
send key w cmd shift
expect '^browser: command close-window via ui$' "⇧⌘W with the UI focused didn't reach the UI"
expect '^browser: window closed [0-9]' "⇧⌘W with the UI focused didn't close the window"
send window 1
send click $page_point
in_browser RenderWidgetHostViewCocoa "before ⌘N opened a window for ⌘W"
page_shortcut n new-window
pressed=$step
expect '^browser: window opened [0-9]' "⌘N with the page focused didn't open a window"
new_window_bar
one_window_since $pressed "⌘N with the page focused"
send key w cmd
expect '^browser: command close-tab via ui$' "⌘W with the UI focused didn't reach the UI"
expect '^browser: window closed [0-9]' "⌘W in a window with no page didn't close it"
send window 1

send click $sidebar_point
in_browser AccessKitSubclassOfGPUIView "after a click on the sidebar"
send type x
send key f cmd
expect '^browser: command find via ui$' "⌘F with the UI focused didn't reach the UI"
send key t cmd
expect '^browser: command new-tab via ui$' "⌘T with the UI focused didn't reach the UI"
expect '^browser: command bar shown$' "⌘T with the UI focused didn't open the command bar"
send click $page_point
expect '^browser: command bar hidden$' "a click on the page didn't close the command bar"
expect '^browser: new tab plate 0$' "a click on the page didn't give the tab back its plate"
in_browser RenderWidgetHostViewCocoa "after a click on the page closed the command bar"
send type d
expect '^browser: title [0-9]* value abcd$' "the page got keys meant for the UI: $(grep '^browser: title' "$log" | tail -1)"
tab=$(today)
send click $sidebar_point
send key n cmd
pressed=$step
expect '^browser: command new-window via ui$' "⌘N with the UI focused didn't reach the UI"
expect '^browser: window opened [0-9]' "⌘N with the UI focused didn't open a window"
first=$(grep -m1 '^browser: window opened ' "$log" | cut -d' ' -f4)
second=$(grep '^browser: window opened ' "$log" | tail -1 | cut -d' ' -f4)
new_window_bar
one_window_since $pressed "⌘N with the UI focused"
send window "$(grep -c '^browser: window opened ' "$log")"
send click $(row 0)
expect "^browser: window $second shows $tab\$" \
  "a click on the page's row didn't move it to the new window"
send click $page_point
in_browser RenderWidgetHostViewCocoa "after a click on the page in the new window"
send key w cmd shift
expect '^browser: command close-window via page$' "⇧⌘W with the page focused didn't reach the UI"
expect "^browser: window closed $second\$" \
  "⇧⌘W with the page focused didn't close the window"
expect "^browser: window $first shows $tab\$" "the first window didn't get its page back"
ran_once close-window "one ⇧⌘W with the page focused"
[ "$(grep -c "^browser: loaded $tab " "$log")" = 1 ] ||
  fail "the page loaded again as it moved"
send window 1
send click $page_point
in_browser RenderWidgetHostViewCocoa "after the window ⌘N opened closed"
grep -q '^browser: title [0-9]* page saw cmd-[twnW]$' "$log" && fail "the page saw a reserved shortcut"
grep -q '^browser: title [0-9]* page saw cmd-l$' "$log" || fail "⌘L with the page focused didn't reach the page first"
grep -q '^browser: command find via page$' "$log" && fail "the page kept ⌘F, but the UI ran it too"
grep -q '^browser: command \(back\|forward\) via page$' "$log" && fail "⌘← or ⌘→ in the page's text field went back or forward"

page_keeps_ctrl_l() {
  send key a cmd
  send type keep
  expect '^browser: title [0-9]* value keep$' "the page didn't get \"keep\""
  send ime "$1"
  from=$((step + 1))
  post key l cmd
  send type "$2"
  expect "^browser: title [0-9]* value keep$3\$" \
    "$1 typed right after Ctrl+L in a page that keeps it didn't compose $3 there: $(grep '^browser: title' "$log" | tail -1)"
  logged '^browser: held [0-9]* key events for BrowserCoreNSWindow$' "$from" ||
    fail "the host held none of the keys typed right after Ctrl+L, so the step proves nothing"
  ! logged '^browser: command bar shown$' "$from" || fail "a page that keeps Ctrl+L opened the command bar"
  send key return
  send ime off
}
korean=
if [ "$(uname)" = Linux ]; then
  echo "skip: Korean in a page: the Linux driver types plain keys there; check/ime.sh covers it with fcitx5's Hangul engine."
elif windows; then
  powershell.exe -NoProfile -NonInteractive -Command "(Get-WinUserLanguageList).InputMethodTips" \
    2> /dev/null | grep -qi '0412:' && korean=1
  [ -n "$korean" ] || echo "skip: Korean in a page: the runner has no Korean IME."
else
  korean=1
fi
if [ -n "$korean" ]; then
  send ime ko
  send type gksr
  expect '^browser: title [0-9]* value abcd한ㄱ$' \
    "the page didn't commit 한 and compose ㄱ: $(grep '^browser: title' "$log" | tail -1)"
  send type mf
  expect '^browser: title [0-9]* value abcd한글$' \
    "the page didn't compose 한글: $(grep '^browser: title' "$log" | tail -1)"
  send key backspace
  expect '^browser: title [0-9]* value abcd한그$' "backspace didn't take ㄹ off the syllable composing"
  send type f
  send key return
  send ime off
  send type x
  expect '^browser: title [0-9]* value abcd한글 x$' \
    "return didn't commit 한글 and go on to the page: $(grep '^browser: title' "$log" | tail -1)"
  send key a cmd
  send type abcd
  expect '^browser: title [0-9]* value abcd$' "⌘A in the page didn't select all"
fi
if windows && [ -n "$korean" ]; then
  page_keeps_ctrl_l ko dkssudgktpdy 안녕하세요
  send key a cmd
  send type abcd
  expect '^browser: title [0-9]* value abcd$' "⌘A in the page didn't select all"
fi

composed=日本語
ime="ime on" preedit=nihongo preedit_marked=0,7
japanese=
if windows; then
  powershell.exe -NoProfile -NonInteractive -Command "(Get-WinUserLanguageList).InputMethodTips" \
    2> /dev/null | grep -qi 03B5835F-F03C-411B-9CE2-AA23E1171E36 && japanese=1
  [ -z "$japanese" ] || { ime="ime ja"; preedit=にほんご; preedit_marked=0,4; }
fi
if [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
  echo "skip: composing in a page: on X11 the Linux driver types plain keys there; check/ime.sh covers it with a real input method."
  composed=
elif windows && [ -z "$japanese" ]; then
  echo "skip: composing in a page: the runner has no Japanese IME, and the Windows driver's own input method composes in the UI's fields alone."
  composed=
else
  if windows; then
    send key tab shift
    expect '^browser: sidebar keyed ' "⇧Tab from the page's field didn't ring the tab's row"
    send key tab
    expect '^browser: ring gave the page its first control$' "Tab from the ring didn't give the page's field back the keyboard"
  fi
  send $ime
  send type nihongo
  expect "^browser: title [0-9]* value abcd$preedit\$" "the page didn't show the composition"
  send key space
  expect '^browser: title [0-9]* value abcd日本語$' "the page didn't show the conversion"
  send key return
  send ime off
fi
send type x
expect "^browser: title [0-9]* value abcd${composed}x\$" "return in the page did more than commit: $(grep '^browser: title' "$log" | tail -1)"
send key z cmd
expect "^browser: title [0-9]* value abcd$composed\$" "⌘Z in the page's text field didn't undo"
send key z cmd shift
expect "^browser: title [0-9]* value abcd${composed}x\$" "⇧⌘Z in the page's text field didn't redo"
send key a cmd
send type y
expect '^browser: title [0-9]* value y$' "⌘A in the page didn't select all"

typed_after() {
  post key "$1" cmd
  send type "$2"
}
drew() {
  grep "^browser: $1 drew" "$log" | tail -1
}
send key t cmd
expect '^browser: command bar suggestions "" in ' "the command bar didn't ask for nothing typed"
ms=$(grep '^browser: command bar suggestions "" in ' "$log" | tail -1 |
  sed 's/.* in \([0-9]*\).*/\1/')
[ "$ms" -lt 1000 ] || fail "the command bar's suggestions for nothing typed logged $ms ms"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
in_browser RenderWidgetHostViewCocoa "after the command bar closed"
for shortcut in t l; do
  typed_after $shortcut abc
  expect '^browser: command bar drew "abc"$' \
    "keys typed right after ⌘$shortcut with the page focused went elsewhere: $(drew 'command bar')"
  send key escape
  expect '^browser: command bar hidden$' "escape didn't close the command bar"
  in_browser RenderWidgetHostViewCocoa "after the command bar closed"
done
if [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
  echo "skip: composing right after ⌘L: on X11 the Linux driver types plain keys in a page."
elif windows && [ -z "$japanese" ]; then
  echo "skip: composing right after ⌘L: the runner has no Japanese IME, and the Windows driver's own composes in the UI's fields alone, not in a page."
elif windows; then
  echo "skip: composing right after Ctrl+L in the command bar: on Windows the keys held for it reach it as plain letters, and only those typed after compose (#1784)."
  send $ime
  from=$((step + 1))
  typed_after l nihongo
  expect '^browser: command bar drew ".*ご"$' \
    "Japanese typed right after Ctrl+L didn't reach the command bar: $(drew 'command bar')"
  ! logged '^browser: title [0-9]* value ' "$from" ||
    fail "Japanese typed right after Ctrl+L for the command bar reached the page: $(grep '^browser: title' "$log" | tail -1)"
  for _ in 1 2 3; do
    logged '^browser: command bar hidden$' "$from" && break
    send key escape
  done
  send ime off
  expect '^browser: command bar hidden$' "escape didn't close the command bar" "$from"
  in_browser RenderWidgetHostViewCocoa "after the command bar closed"
  page_keeps_ctrl_l ja nihongo "$preedit"
  send key a cmd
  send type y
  expect '^browser: title [0-9]* value y$' "Ctrl+A in the page didn't select all"
else
  send $ime
  typed_after l nihongo
  typed=$step
  expect "^browser: command bar drew \"$preedit\"\$" \
    "a composition typed right after ⌘L didn't go to the command bar: $(drew 'command bar')"
  [ "$(grep -n "^browser: drive $typed done" "$log" | cut -d: -f1)" -lt \
    "$(grep -n '^browser: command bar shown$' "$log" | tail -1 | cut -d: -f1)" ] ||
    fail "the composition after ⌘L was typed once the command bar showed, not while ⌘L was held"
  send state
  [ "$marked" = "$preedit_marked" ] || fail "the command bar didn't take all of the composition: marked $marked"
  send key escape
  send key escape
  expect '^browser: command bar hidden$' "escape didn't close the command bar"
  send ime off
  in_browser RenderWidgetHostViewCocoa "after the command bar closed"
  send key a cmd
  send type keep
  expect '^browser: title [0-9]* value keep$' "the page didn't take \"keep\""
  send $ime
  typed_after l nihongo
  kept=$step
  expect "^browser: title [0-9]* value keep$preedit\$" \
    "the page that kept ⌘L didn't get the composition typed while it was held: $(grep '^browser: title' "$log" | tail -1)"
  [ -n "${WAYLAND_DISPLAY:-}" ] || send key return
  send ime off
  send type x
  expect "^browser: title [0-9]* value keep${preedit}x\$" \
    "the page that kept ⌘L lost or doubled the composition typed while it was held: $(grep '^browser: title' "$log" | tail -1)"
  ! sed -n "/^browser: drive $kept done/,\$p" "$log" | grep -q '^browser: command bar shown$' ||
    fail "the page kept ⌘L, but the command bar opened"
  if [ -n "${WAYLAND_DISPLAY:-}" ]; then
    send $ime
    send type nihongo
    expect "^browser: title [0-9]* value keep${preedit}x$preedit\$" "the page didn't show the composition"
    post key f cmd
    send key return
    send ime off
    send type z
    expect "^browser: title [0-9]* value keep${preedit}x${preedit}z\$" \
      "the page that kept ⌘F lost or doubled the composition it had open: $(grep '^browser: title' "$log" | tail -1)"
    send key a cmd
    send type keep
    expect '^browser: title [0-9]* value keep$' "the page didn't take \"keep\""
    send $ime
    typed_after l n
    expect '^browser: title [0-9]* value keepn$' \
      "the page that kept ⌘L didn't get the letter composed while it was held: $(grep '^browser: title' "$log" | tail -1)"
    send type ihongo
    send key escape
    send ime off
    send type x
    expect '^browser: title [0-9]* value keepnx$' \
      "the next composition replaced the letter the page that kept ⌘L got: $(grep '^browser: title' "$log" | tail -1)"
  fi
  send key a cmd
  send type y
  expect '^browser: title [0-9]* value y$' "⌘A in the page didn't select all"
fi
if windows; then
  echo "skip: Korean composing right after Ctrl+L in the command bar: on Windows the keys held for it reach it as plain letters, and only those typed after compose (#1784)."
elif [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
  echo "skip: Korean composing right after ⌘L: on X11 the Linux driver types plain keys in a page."
else
  send ime ko
  typed_after l dkssudgktpdy
  expect '^browser: command bar drew "안녕하세요"$' \
    "Korean typed right after ⌘L didn't compose in the command bar: $(drew 'command bar')"
  send state
  [ "$marked" = 4,1 ] || fail "the command bar wasn't composing 요 alone: marked $marked"
  send key escape
  expect '^browser: command bar hidden$' "escape didn't commit the Korean and close the command bar"
  send ime off
  in_browser RenderWidgetHostViewCocoa "after the command bar closed"
fi
send click $sidebar_point
in_browser AccessKitSubclassOfGPUIView "after a click on the sidebar"
for shortcut in t l; do
  typed_after $shortcut abc
  expect '^browser: command bar drew "abc"$' \
    "keys typed right after ⌘$shortcut with the UI focused went elsewhere: $(drew 'command bar')"
  send key escape
  expect '^browser: command bar hidden$' "escape didn't close the command bar"
done
word=alt start=cmd
[ "$(uname)" = Darwin ] || word=cmd start="cmd shift"
typed_after t "abc def"
expect '^browser: command bar drew "abc def"$' "the command bar didn't take \"abc def\""
send key backspace $word
expect '^browser: command bar drew "abc "$' \
  "⌥⌫ in the command bar didn't delete the word before the caret: $(drew 'command bar')"
if windows; then
  echo "skip: ⌘⌫ in the command bar: Windows' fields have no key for it."
else
  send key backspace $start
  expect '^browser: command bar drew ""$' \
    "⌘⌫ in the command bar didn't delete what was before the caret: $(drew 'command bar')"
fi
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
find_keys_refused() {
  sway_xwayland || return 1
  set -- $(sway --version 2>/dev/null | sed -n 's/.*version \([0-9]*\)\.\([0-9]*\).*/\1 \2/p')
  [ $# = 2 ] && { [ "$1" -lt 1 ] || { [ "$1" = 1 ] && [ "$2" -lt 11 ]; }; }
}
close_find_bar() {
  set -- $(grep '^browser: find bar at ' "$log" | tail -1 | cut -d' ' -f5-)
  [ $# = 4 ] || fail "the find bar didn't say where it is"
  send click $(($1 + 284)) $(($2 + 16))
  expect '^browser: find bar hidden$' "a click on the find bar's close button didn't hide it"
}
if find_keys_refused; then
  echo "skip: escape and typing in the find bar, after ⌘F with the UI focused, a second ⌘F and" \
    "⌘F with Prefer $product, known under #2904: on sway's Xwayland before wlroots 0.19" \
    "($(sway --version)) the find bar can't keep the X focus"
  send key f cmd
  expect '^browser: find bar drew ' "⌘F with the UI focused didn't open the find bar"
  close_find_bar
  send click $sidebar_point
  in_browser AccessKitSubclassOfGPUIView "after a click on the sidebar"
else
  send key f cmd
  send key escape
  expect '^browser: find bar hidden$' "escape didn't close the find bar"
  send click $sidebar_point
  in_browser AccessKitSubclassOfGPUIView "after a click on the sidebar"
  typed_after f abc
  expect '^browser: find bar drew "abc" ' \
    "keys typed right after ⌘F with the UI focused went elsewhere: $(drew 'find bar')"
  send key escape
  expect '^browser: find bar hidden$' "escape didn't close the find bar"
fi
send click $page_point
in_browser RenderWidgetHostViewCocoa "after a click on the page"
post key f cmd
send type abc
title=$(grep '^browser: title' "$log" | tail -1)
expect '^browser: title [0-9]* value yabc$' \
  "the page that keeps ⌘F didn't get the keys after it, or got a bar's: $title"

before=$(today)
page_shortcut y view-history
expect "^browser: today [0-9][0-9]*${before:+ $before}\$" \
  "⌘Y with the page focused didn't open a tab"
tab=$(today | cut -d' ' -f1)
expect "^browser: loaded $tab chrome://history/\$" \
  "⌘Y with the page focused didn't open the history page"
send key w cmd
expect "^browser: today $before\$" "⌘W didn't close the history tab"
expect '^browser: window [0-9]* shows [0-9]*$' "⌘W didn't show the tab before the history tab"
send click $sidebar_point
send key y cmd
expect '^browser: command view-history via ui$' "⌘Y with the UI focused didn't reach the UI"
expect "^browser: today [0-9][0-9]*${before:+ $before}\$" \
  "⌘Y with the UI focused didn't open a tab"
tab=$(today | cut -d' ' -f1)
expect "^browser: loaded $tab chrome://history/\$" \
  "⌘Y with the UI focused didn't open the history page"
send key w cmd
expect "^browser: today $before\$" "⌘W didn't close the history tab"
send click $page_point
in_browser RenderWidgetHostViewCocoa "after the history tab closed"
if [ "$(uname)" != Darwin ]; then
  page_shortcut y view-history
  expect "^browser: today [0-9][0-9]*${before:+ $before}\$" \
    "⌘Y with the page focused didn't open a tab for Ctrl+F4 to close"
  tab=$(today | cut -d' ' -f1)
  expect "^browser: loaded $tab chrome://history/\$" \
    "⌘Y with the page focused didn't open the history page for Ctrl+F4 to close"
  send click $page_point
  in_browser RenderWidgetHostViewCocoa "before Ctrl+F4"
  send key f4 cmd
  expect '^browser: command close-tab via page$' "Ctrl+F4 with the page focused didn't reach the UI"
  expect "^browser: today $before\$" "Ctrl+F4 with the page focused didn't close the history tab"
  ran_once close-tab "one Ctrl+F4 with the page focused"
  expect '^browser: window [0-9]* shows [0-9]*$' "Ctrl+F4 didn't show the tab before the history tab"
  send click $page_point
  in_browser RenderWidgetHostViewCocoa "after Ctrl+F4 closed the history tab"
fi

send menu Settings…
expect '^browser: settings shown ' "Settings… didn't show Settings"
settings_drew
send clickkey $(drawn "toolbar Shortcuts")
expect '^browser: settings tab Shortcuts$' "a click on Shortcuts didn't show its tab"
settings_drew Shortcuts
send clickkey $(drawn "search")
send type new tab
expect '^browser: settings search "new tab" finds New Tab, Paste URL as New Tab$' \
  "the search didn't find New Tab by name"
send key a cmd
send type cmd t
expect '^browser: settings search "cmd t" finds New Tab, Restore Last Closed Tab$' \
  "the search didn't find ⌘T and ⇧⌘T by their keys"
../tools/window-screenshot.sh "$pid" "$out/shortcuts-search.png" || fail "no window to capture"
send key a cmd
send type copy
expect '^browser: settings search "copy" finds ' "the search for copy didn't end"
../tools/window-screenshot.sh "$pid" "$out/shortcuts-rows.png" || fail "no window to capture"
for name in "Duplicate Current Tab" "Favorite Tab" "Rename Current Tab" Share "Capture Full Page" \
  "Site Controls" "Export Space as Markdown" "View Media" "About $product" "Check for Updates" \
  "Import from Other Browsers" "Privacy Policy" Passwords "Site Search Settings" \
  "Welcome to $app_name" "Help Center" "What's New" "Report a Problem" "Copy Build Info"; do
  query=$(printf '%s' "$name" | tr 'A-Z' 'a-z' | sed "s/[^a-z. ].*//; s/ *\$//")
  send key a cmd
  send type $query
  expect "^browser: settings search \"$query\" finds " "the search for $name didn't end"
  grep "^browser: settings search \"$query\" finds " "$log" | tail -1 |
    grep -q -e "finds $name\$" -e "finds $name, " -e ", $name\$" -e ", $name, " ||
    fail "Settings › Shortcuts has no row $name"
done
send key a cmd
send key backspace
expect '^browser: settings search cleared$' "⌫ didn't clear the search"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
in_browser RenderWidgetHostViewCocoa "before ⌘, from the page"
send key , cmd
expect '^browser: settings shown ' "⌘, with the page focused didn't show Settings"
settings_drew
send type peek
expect '^browser: settings search "peek" finds Peek$' "typing once ⌘, opened Settings didn't search"
send key tab
../tools/window-screenshot.sh "$pid" "$out/settings-focus-ring.png" || fail "no window to capture"
send key space
expect '^browser: link previews off$' "Space on Peek's switch, reached by ⇥, didn't turn it off"
send key space
expect '^browser: link previews on$' "Space on Peek's switch didn't turn it on again"
send key escape
expect '^browser: settings search cleared$' "⎋ didn't empty the search"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $sidebar_point
in_browser AccessKitSubclassOfGPUIView "before ⌘, from the UI"
send key , cmd
expect '^browser: settings shown ' "⌘, with the UI focused didn't show Settings"
settings_drew
send type page zoom
expect '^browser: settings search "page zoom" finds Page zoom$' \
  "typing once ⌘, opened Settings didn't find Page zoom"
send key tab
send key return
expect '^browser: menu shown ' "Return on Page zoom's pop-up, reached by ⇥, didn't open its menu"
../tools/window-screenshot.sh "$pid" "$out/settings-focus-popup.png" || fail "no window to capture"
expect '^browser: menu window at ' "the menu's window didn't take the keyboard"
send key escape
expect '^browser: menu closed$' "⎋ didn't close the pop-up's menu"
none_since '^browser: settings \(hidden\|search cleared\)$' || fail "⎋ in the pop-up's menu went on to Settings"
send key return
expect '^browser: menu shown ' "Return didn't open the pop-up's menu again"
expect '^browser: menu window at ' "the menu's window didn't take the keyboard"
send key down
send key return
expect '^browser: page zoom 110%$' "↓ and Return in the pop-up's menu didn't choose 110%"
send key return
expect '^browser: menu shown ' "Return didn't open the pop-up's menu a third time"
expect '^browser: menu window at ' "the menu's window didn't take the keyboard"
send key up
send key return
expect '^browser: page zoom 100% (default)$' "↑ and Return didn't choose the default back"
send key escape
expect '^browser: settings search cleared$' "⎋ didn't empty the search"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type peek
expect '^browser: command bar settings "peek": Peek — Settings$' "⌘T didn't list Peek — Settings"
for _ in 1 2 3 4 5; do
  send key down
  logged '^browser: command bar selected Peek — Settings$' && break
done
logged '^browser: command bar selected Peek — Settings$' || fail "↓ didn't reach Peek — Settings"
../tools/window-screenshot.sh "$pid" "$out/command-bar-setting.png" || fail "no window to capture"
send key return
expect '^browser: command bar shows setting General › Peek$' "↩ on Peek — Settings didn't open it"
expect '^browser: settings found General › Peek$' "Settings didn't show General at Peek"
settings_drew General
../tools/window-screenshot.sh "$pid" "$out/settings-from-bar.png" || fail "no window to capture"
grep -q '^browser: settings index [0-9]* rows in ' "$log" || fail "the bar didn't read Settings' index"
send clickkey $(drawn "toolbar Shortcuts")
settings_drew Shortcuts
send clickkey $(drawn "search")
send key a cmd
send type archive
found='Archive windows left unused after, Archive Tab, View Archive, Clear Archive, Archive Today tabs after'
expect "^browser: settings search \"archive\" finds $found\$" \
  "the search for archive didn't find its five rows: $(grep '"archive" finds' "$log" | tail -1)"
../tools/window-screenshot.sh "$pid" "$out/settings-search.png" || fail "no window to capture"
send key escape
expect '^browser: settings search cleared$' "Esc didn't empty the search"
send key f cmd
send type archive
expect "^browser: settings search \"archive\" finds $found\$" "⌘F didn't search again"
click_in_sight "found General Archive windows left unused after"
expect '^browser: settings found General › Archive windows left unused after$' \
  "a click on General's name didn't show its row"
settings_drew General
../tools/window-screenshot.sh "$pid" "$out/settings-found.png" || fail "no window to capture"
send clickkey $(drawn "toolbar Shortcuts")
settings_drew Shortcuts
send clickkey $(drawn "toolbar Threads")
settings_drew Threads
click_in_sight "switch agents" clickkey '^browser: settings drew Threads$'
expect '^browser: agents on$' "a click on Let agents use the browser didn't turn threads on"
../tools/window-screenshot.sh "$pid" "$out/settings-agent-tasks-on.png" || fail "no window to capture"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type summarise this
send key tab
expect '^browser: command bar asks an agent$' "⇥ didn't make a task with threads on"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar from the composer"
if [ "$(uname)" = Darwin ]; then
  clang++ -fobjc-arc -framework Cocoa -o "$out/other-app" check/other-app.mm \
    2> "$out/other-app-build.log" || fail "check/other-app.mm didn't build: $(cat "$out/other-app-build.log")"
  rm -f "$out/other-in"
  mkfifo "$out/other-in"
  "$out/other-app" < "$out/other-in" > "$out/other-window.log" 2>&1 &
  other=$!
  exec 7> "$out/other-in"
  for _ in $(seq 50); do grep -q '^ready ' "$out/other-window.log" && break; sleep 0.1; done
  grep -q "^ready $other\$" "$out/other-window.log" ||
    fail "another app's window didn't open: $(cat "$out/other-window.log")"
  for leaving in "a press outside" "the app giving way to another"; do
    send key t cmd
    expect '^browser: command bar shown$' "⌘T didn't open the command bar before the model menu"
    send type summarise this
    send key tab
    expect '^browser: command bar asks an agent$' "⇥ didn't open the composer for the model menu"
    for _ in $(seq 50); do
      grep -q '^browser: trigger composer-model at ' "$log" && break
      sleep 0.1
    done
    grep -q '^browser: trigger composer-model at ' "$log" || fail "the composer drew no model chip"
    set -- $(grep '^browser: trigger composer-model at ' "$log" | tail -1 | cut -d' ' -f5-8)
    send clickkey $(($1 + $3 / 2)) $(($2 + $4 / 2))
    expect '^browser: menu window at ' "a click on the model chip didn't open its menu"
    menu_opened=$step
    if [ "$leaving" = "a press outside" ]; then
      send click $page_point
    else
      send yield "$other"
    fi
    expect '^browser: menu window hidden$' "$leaving left the model menu's window up" "$menu_opened"
    menu_window_gone "$leaving closed the model menu"
    if [ "$leaving" = "a press outside" ]; then
      send menuback
      expect '^browser: menu window ordered back in$' "the driver found no hidden menu window to order in"
      expect '^browser: menu window back on screen while hidden, taken off$' \
        "the menu's window, ordered in again after its hide, stayed on screen"
      menu_window_gone "the menu's window ordered in again after its hide"
    fi
    if [ "$leaving" != "a press outside" ]; then
      echo "back $pid" >&7
      for _ in $(seq 50); do grep -q "^yielded to $pid\$" "$out/other-window.log" && break; sleep 0.1; done
      grep -q "^yielded to $pid\$" "$out/other-window.log" || fail "the other app didn't give the activation back"
    fi
    if logged '^browser: command bar hidden$' "$menu_opened"; then
      :
    else
      send key escape
      expect '^browser: command bar hidden$' "escape didn't close the command bar after the model menu"
    fi
  done
  exec 7>&-
  wait "$other" 2> /dev/null || true
fi
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send key tab
expect '^browser: command bar asks an agent$' "⇥ in the empty field didn't open the composer"
send key tab
expect '^browser: command bar leaves the ask$' "⇥ in the empty composer didn't go back to search"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
send menu Settings…
expect '^browser: settings shown Threads$' "Settings… didn't show Threads again"
settings_drew Threads
click_in_sight "switch agents"
expect '^browser: agents off$' "a click on Let agents use the browser didn't turn threads off"
../tools/window-screenshot.sh "$pid" "$out/settings-agent-tasks-off.png" || fail "no window to capture"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type summarise this
send key tab
none_while '^browser: command bar asks an agent$' || fail "⇥ made a task with threads off"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
send menu Settings…
expect '^browser: settings shown Threads$' "Settings… didn't show Threads again"
settings_drew Threads
send clickkey $(drawn "toolbar Shortcuts")
settings_drew Shortcuts
click_in_sight "shortcut new-tab"
expect '^browser: shortcut recording new-tab$' "a click on New Tab's keys didn't record them"
send key t cmd ctrl
new_tab_key=ctrl-cmd-t
[ "$(uname)" = Darwin ] || new_tab_key=alt-cmd-t
expect "^browser: shortcut new-tab $new_tab_key\$" "⌃⌘T didn't become New Tab's key"
../tools/window-screenshot.sh "$pid" "$out/shortcuts.png" || fail "no window to capture"
whole_in_sight() {
  for _ in 1 2 3 4; do
    in_sight "$1" "${2:-}" || return 1
    y=${at#* }
    [ -z "$sight" ] || { [ "$y" -ge "$top" ] && [ "$y" -le "$bottom" ]; } && return 0
  done
  return 0
}
shortcut_shown() {
  local at sight top bottom y by rest
  whole_in_sight "$1" || fail "Settings didn't draw $1 (#3328)"
  ../tools/window-screenshot.sh "$pid" "$out/$2" || fail "no window to capture"
}
drawn "shortcut next-tab 2" >/dev/null || fail "Settings didn't draw Next Tab's second key (#3328)"
shortcut_shown "switch favorites numbered" shortcuts-tabs.png
shortcut_shown "shortcut stop 2" shortcuts-page.png
click_in_sight "shortcut back 2"
expect '^browser: shortcut recording back$' "a click on Go Back's second key didn't record it"
../tools/window-screenshot.sh "$pid" "$out/shortcuts-recording.png" || fail "no window to capture"
send key backspace
expect '^browser: shortcut back cmd-\[$' "⌫ didn't take only Go Back's second key away"
restore=$(drawn_after "restore back" '^browser: shortcut back cmd-[[]$') || fail "Settings didn't draw Go Back's ↺ once its key was gone"
send clickkey $restore
expect '^browser: shortcut back cmd-\[ cmd-left$' "↺ didn't give Go Back both its keys back"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
send key t cmd ctrl
expect '^browser: command new-tab via page$' "⌃⌘T with the page focused didn't reach the UI"
expect '^browser: command bar shown$' "⌃⌘T with the page focused didn't open the command bar"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
in_browser RenderWidgetHostViewCocoa "after the command bar closed"
send type z
expect '^browser: title [0-9]* value yabcz$' "typing didn't reach the page after ⌃⌘T"
grep -q '^browser: title [0-9]* page saw cmd-t$' "$log" &&
  fail "the page saw ⌃⌘T, New Tab's reserved key"
send key t cmd
expect '^browser: title [0-9]* page saw cmd-t$' "⌘T with the page focused didn't reach the page"
none_since '^browser: command new-tab' || fail "⌘T with the page focused still ran New Tab"
send click $sidebar_point
in_browser AccessKitSubclassOfGPUIView "after a click on the sidebar"
cmd_t=$((step + 1))
send key t cmd
send key t cmd ctrl
expect '^browser: command new-tab via ui$' "⌃⌘T with the UI focused didn't reach the UI"
[ "$(since "$cmd_t" | grep -c '^browser: command new-tab')" = 1 ] ||
  fail "⌘T with the UI focused still ran New Tab"
expect '^browser: command bar shown$' "⌃⌘T with the UI focused didn't open the command bar"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
send menu Settings…
expect '^browser: settings shown Shortcuts$' \
  "Settings… didn't show the Shortcuts tab it showed last"
settings_drew Shortcuts
restore_new_tab() {
  local at sight top bottom y by rest
  whole_in_sight "restore new-tab" '^browser: command settings via ' ||
    fail "Settings didn't draw New Tab's ↺ after it showed again"
  send clickkey $at
}
restore_new_tab
expect '^browser: shortcut new-tab cmd-t$' "↺ didn't give New Tab ⌘T back"
[ "$key" = GPUIWindow ] || fail "Settings didn't have the keyboard after a click on ↺: $key does"
send menu About $product
expect '^browser: settings tab About$' "About $product didn't show Settings' About tab"
expect '^browser: settings drew About$' \
  "Settings didn't draw About after About $product with Settings key"
../tools/window-screenshot.sh "$pid" "$out/about.png" || fail "no window to capture"
send menu About $product
expect '^browser: settings drew About$' \
  "Settings didn't draw About after About $product with About already showing"
none_since '^browser: settings tab ' || fail "About $product with About showing changed the tab"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
page_shortcut t new-tab
expect '^browser: command bar shown$' "⌘T didn't open the command bar once it was New Tab's again"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
in_browser RenderWidgetHostViewCocoa "after the command bar closed"

send menu Settings…
expect '^browser: settings shown ' "Settings… didn't show Settings"
settings_drew
send clickkey $(drawn "toolbar Shortcuts")
expect '^browser: settings tab Shortcuts$' "a click on Shortcuts didn't show its tab"
settings_drew Shortcuts
send clickkey $(drawn "search")
send type sidebar
expect '^browser: settings search "sidebar" finds ' "the search for sidebar didn't end"
../tools/window-screenshot.sh "$pid" "$out/shortcuts-sidebar.png" || fail "no window to capture"
alone_key=⌥
[ "$(uname)" = Darwin ] || alone_key=Alt
found="Sidebar position, Reveal Tab in Sidebar, Focus Sidebar, Show/Hide Sidebar, Restore Earlier Sidebar, Show the hidden sidebar at the window's edge, Show the hidden sidebar when $alone_key is pressed alone"
grep -q "^browser: settings search \"sidebar\" finds $found\(, Restore an earlier sidebar\)\{0,1\}\$" "$log" ||
  fail "the search didn't find the sidebar's commands: $(grep '"sidebar" finds' "$log" | tail -1)"
send key a cmd
send type pinned tabs
expect '^browser: settings search "pinned tabs" finds Collapse Pinned Tabs, Expand Pinned Tabs$' \
  "the search didn't find Collapse and Expand Pinned Tabs"
send key a cmd
send type focus sidebar
expect '^browser: settings search "focus sidebar" finds Focus Sidebar$' \
  "the search didn't find Focus Sidebar"
click_in_sight "shortcut focus-sidebar"
expect '^browser: shortcut recording focus-sidebar$' \
  "a click on Focus Sidebar's keys didn't record them"
send key k cmd ctrl
sidebar_key=ctrl-cmd-k
[ "$(uname)" = Darwin ] || sidebar_key=alt-cmd-k
expect "^browser: shortcut focus-sidebar $sidebar_key\$" "⌃⌘K didn't become Focus Sidebar's key"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
send key k cmd ctrl
expect '^browser: sidebar keyed ' "⌃⌘K with the page focused didn't give the sidebar the keyboard"
send key escape
expect '^browser: sidebar keys left by escape$' "escape didn't take the sidebar's keyboard away"
in_browser RenderWidgetHostViewCocoa "after escape left the sidebar"
send key k cmd ctrl
expect '^browser: sidebar keyed ' "⌃⌘K with the page focused didn't give the sidebar the keyboard"
send key l cmd
expect '^browser: command bar shown$' "⌘L with the sidebar's keyboard didn't open the command bar"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the bar ⌘L opened over the sidebar"
send key escape
expect '^browser: sidebar keys left by escape$' \
  "the sidebar didn't have the keyboard back as the bar ⌘L opened over it closed"
in_browser RenderWidgetHostViewCocoa "after escape left the sidebar the bar gave back"
send menu Settings…
expect '^browser: settings shown Shortcuts$' \
  "Settings… didn't show the Shortcuts tab it showed last"
settings_drew Shortcuts
send clickkey $(drawn "search")
send key a cmd
send type focus sidebar
expect '^browser: settings search "focus sidebar" finds Focus Sidebar$' \
  "the search didn't find Focus Sidebar again"
click_in_sight "restore shortcuts"
expect '^browser: shortcuts restored$' "a click on Restore Defaults didn't restore the keys"
expect '^browser: shortcut focus-sidebar f6$' \
  "Restore Defaults didn't give Focus Sidebar F6 back"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
in_browser RenderWidgetHostViewCocoa "after a click on the page"
send key f6
expect '^browser: sidebar keyed ' "F6 with the page focused didn't give the sidebar the keyboard"
send key 2 ctrl shift
expect '^browser: command focus-pane via ui$' "⌃⇧2 with the sidebar's keyboard didn't run Go to Pane 2"
send key ] ctrl shift
expect '^browser: command next-pane via ui$' "⌃⇧] with the sidebar's keyboard didn't run Next Pane"
send key escape
expect '^browser: sidebar keys left by escape$' "escape didn't take F6's sidebar keyboard away"
in_browser RenderWidgetHostViewCocoa "after escape left the sidebar F6 gave the keyboard"
if [ "$(uname)" = Darwin ]; then
  send key '"' ctrl shift
  expect '^browser: command focus-pane via page$' \
    "⌃⇧2 typing \" with the page focused didn't run Go to Pane 2"
fi

ring_stayed() {
  sed -n "/^browser: drive $1: /,/^browser: drive $step: /p" "$log" |
    grep -c '^browser: \(sidebar keyed\|strip keyed\|ring gave the page\) ' | grep -qx 1 ||
    fail "the ring moved on from the tab's row by itself after $2"
}
send click $page_point
send key tab
expect '^browser: title [0-9]* page focus end$' "Tab from the field didn't reach the page's button"
send key tab
expect '^browser: sidebar keyed ' "Tab past the page's last control didn't ring the tab's row"
row=$(since | sed -n 's/^browser: sidebar keyed \([0-9]*\)$/\1/p' | head -1)
expect "^browser: sidebar ring $row at " "Tab past the page's last control didn't draw the row's ring"
left=$step
../tools/window-screenshot.sh "$pid" "$out/page-end-row.png" || fail "no window to capture"
send key tab
expect '^browser: ring gave the page its first control$' "Tab from the ring didn't go into the page"
ring_stayed $left "Tab past the page's last control"
send type y
expect '^browser: title [0-9]* value .*y$' "Tab from the ring didn't give the page's field the keyboard"
send key tab shift
expect '^browser: sidebar keyed ' "⇧Tab before the page's first control didn't ring the tab's row"
row=$(since | sed -n 's/^browser: sidebar keyed \([0-9]*\)$/\1/p' | head -1)
expect "^browser: sidebar ring $row at " "⇧Tab before the page's first control didn't draw the row's ring"
left=$step
../tools/window-screenshot.sh "$pid" "$out/page-start-row.png" || fail "no window to capture"
send key tab shift
expect '^browser: ring gave the page its last control$' "⇧Tab from the ring didn't go into the page"
ring_stayed $left "⇧Tab before the page's first control"
expect '^browser: title [0-9]* page focus end$' "⇧Tab from the ring didn't give the page's button the keyboard"

send click $page_point
send type x
expect '^browser: title [0-9]* value .*x$' "the page didn't get the x typed before ⌘F"
send key f cmd
expect '^browser: title [0-9]* page saw cmd-f$' "the page didn't get ⌘F first"
send key f cmd
expect '^browser: second press cmd-f$' "a second ⌘F at once wasn't taken as a second press"
expect '^browser: command find via page$' "a second ⌘F at once didn't run Find"
expect '^browser: find bar drew ' "a second ⌘F at once didn't open the find bar"
if find_keys_refused; then
  close_find_bar
else
  send key escape
  expect '^browser: find bar hidden$' "escape didn't close the find bar the second ⌘F opened"
fi
prefer() {
  send menu Settings…
  expect '^browser: settings shown Shortcuts$' \
    "Settings… didn't show the Shortcuts tab it showed last"
  send clickkey $(drawn "search")
  send key a cmd
  send type find
  expect '^browser: settings search "find" finds \(.*, \)\{0,1\}Find\(, .*\)\{0,1\}$' \
    "the search didn't find Find"
  at=$(drawn "shortcut find") || fail "Find's keys weren't drawn"
  post rightclickkey $at
  expect "^browser: menu shown $(cased "$1")\$" "a right-click on Find's keys didn't offer $3: \
$(grep '^browser: menu shown' "$log" | tail -1)"
  send choose "$(cased "$3")"
  expect "^browser: shortcut find prefers $2\$" "$3 didn't take for Find"
}
prefer "Prefer Websites (checked), Prefer $product" ilo "Prefer $product"
../tools/window-screenshot.sh "$pid" "$out/shortcuts-prefer.png" || fail "no window to capture"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
send type y
expect '^browser: title [0-9]* value .*y$' "the page didn't get the y typed before ⌘F"
send key f cmd
pressed=$step
expect '^browser: command find via page$' "⌘F with Prefer $product didn't run Find at once"
expect '^browser: find bar drew ' "⌘F with Prefer $product didn't open the find bar"
saw='^browser: title [0-9]* page saw cmd-f$'
sed -n "/^browser: drive $pressed: /,\$p" "$log" | grep -q "$saw" &&
  fail "the page saw ⌘F with Prefer $app_name"
if find_keys_refused; then
  close_find_bar
else
  send key escape
  expect '^browser: find bar hidden$' "escape didn't close the find bar"
fi
prefer "Prefer Websites, Prefer $product (checked)" websites "Prefer Websites"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
send key f cmd
expect '^browser: title [0-9]* page saw cmd-f$' "the page didn't get ⌘F first with Prefer Websites"

send key l cmd
expect '^browser: command bar shown$' "⌘L didn't open the command bar"
send $ime
send type nihongo
[ "$marked" = "$preedit_marked" ] || fail "the command bar didn't take the composition: marked $marked"
[ -z "$japanese" ] || ../tools/window-screenshot.sh "$pid" "$out/ime-composing.png" ||
  fail "no window to capture"
send key escape
[ "$marked" = none ] || [ -z "$japanese" ] || send key escape
none_since '^browser: command bar hidden$' || fail "escape while composing closed the command bar"
[ "$marked" = none ] || fail "escape didn't cancel the composition: marked $marked"
send type nihongo
send key space
expect '^browser: command bar drew "日本語"$' "space didn't convert the composition in the command bar: \
$(since | grep '^browser: command bar drew \|^browser: drive: ' | tail -4 | tr '\n' ' ')"
send state
[ "$marked" = 0,3 ] || fail "the command bar didn't take the conversion: marked $marked"
../tools/window-screenshot.sh "$pid" "$out/ime.png" || fail "no window to capture"
committed=$((step + 1))
send key return
[ "$marked" = none ] || fail "return didn't commit the composition: marked $marked"
send ime off
send type .invalid
send key return
expect '^browser: command bar typed 日本語.invalid$' "the command bar didn't keep the committed text: $(grep '^browser: command bar typed' "$log" | tail -1)"
searching '%E6%97%A5%E6%9C%AC%E8%AA%9E\.invalid' \
  "the committed text didn't start a search for it: $(grep '^browser: page ' "$log" | tail -1)"
[ "$(since "$committed" | grep -c '^browser: command bar typed')" = 1 ] ||
  fail "return while composing went somewhere"

edit_url_over_search() {
  send key l cmd
  for _ in $(seq 100); do
    logged '^browser: command bar shown$' && return 0
    sleep 0.1
  done
  logged "^browser: title $searched " || fail "⌘L didn't open the command bar"
  send key l cmd
  expect '^browser: command bar shown$' "⌘L didn't open the command bar, again once the search's page came"
}
edit_url_over_search
send type "http://localhost:$port/one.html"
../tools/window-screenshot.sh "$pid" "$out/command-bar.png" || fail "no window to capture"
send key return
expect "^browser: command bar go http://localhost:$port/one.html\$" "return in the command bar didn't go to what was typed: $(grep '^browser: command bar go' "$log" | tail -1)"
expect '^browser: command bar hidden$' "going somewhere didn't close the command bar"
expect "^browser: loaded [0-9]* http://localhost:$port/one.html\$" "the page didn't load what was typed in the command bar"
send state
in_browser RenderWidgetHostViewCocoa "after the command bar loaded a page"
searched_from=$(today)
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type arc browser
send key return
expect '^browser: command bar go https://duckduckgo.com/?q=arc+browser$' "words in the command bar didn't search: $(grep '^browser: command bar go' "$log" | tail -1)"
searching 'arc+browser' "the search didn't start: $(grep '^browser: page ' "$log" | tail -1)"
../tools/window-screenshot.sh "$pid" "$out/search.png" || fail "no window to capture"
send key w cmd
expect "^browser: today $searched_from\$" "⌘W didn't close the search's tab"
before=$(today)
send key l cmd
expect '^browser: command bar shown$' "⌘L didn't open the command bar"
send type docs.new
expect '^browser: command bar new document docs.new: New Google Doc$' \
  "docs.new typed in the command bar didn't get its row"
../tools/window-screenshot.sh "$pid" "$out/new-document.png" || fail "no window to capture"
send key return
expect '^browser: command bar new tab https://docs.new/$' "the docs.new row didn't open a new tab"
expect "^browser: today [0-9][0-9]*${before:+ $before}\$" "the docs.new row's tab isn't in Today"
tab=$(today | cut -d' ' -f1)
expect "^browser: loaded $tab https://docs\.new/\$" "docs.new didn't load in its tab"
send key w cmd
expect "^browser: today $before\$" "⌘W didn't close the docs.new tab"
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type "${site}autofocus.html"
send key return
expect "^browser: command bar go ${site}autofocus.html\$" \
  "the command bar didn't go to the page typed: $(grep '^browser: command bar go' "$log" | tail -1)"
expect '^browser: command bar hidden$' "going somewhere didn't close the command bar"
expect "^browser: loaded [0-9]* ${site}autofocus.html\$" "the page typed in the bar didn't load"
tab=$(grep "^browser: loaded [0-9]* ${site}autofocus.html\$" "$log" | tail -1 | cut -d' ' -f3)
expect "^browser: title $tab ready\$" "the page the bar opened didn't draw"
send type new
expect "^browser: title $tab value new\$" \
  "typing didn't reach the field of the page the bar opened in a new tab"
page_shortcut t new-tab
expect '^browser: command bar shown$' "⌘T in the page the bar opened didn't open the command bar"
send key escape
expect '^browser: command bar hidden$' "escape didn't close the command bar"
other=$(today | cut -d' ' -f2)
page_shortcut t new-tab
expect '^browser: command bar shown$' "⌘T in the page the bar opened didn't open the command bar"
send click $(row 1)
pressed=$step
expect '^browser: command select via sidebar$' \
  "a press on another tab's row with the bar open didn't select it" "$pressed"
expect "^browser: selected $other\( in .*\)\{0,1\}\$" \
  "a press on tab $other's row with the bar open didn't show it" "$pressed"
expect '^browser: command bar hidden$' \
  "a press on a tab's row didn't close the command bar" "$pressed"
send state
in_browser RenderWidgetHostViewCocoa "after a press on another tab's row closed the command bar"
send click $(row 0)
expect "^browser: selected $tab\( in .*\)\{0,1\}\$" "a press on tab $tab's row didn't show it again"
after_shown=
[ "$(uname)" != Linux ] || after_shown=1
awk -v after_shown="$after_shown" '
  function wrong() { return (command == "new-tab") != (drew == "browser: command bar drew \"\"") }
  /^browser: command (new-tab|edit-url) via/ { command = $3 }
  /^browser: command bar drew/ { drew = $0; if (shown && wrong()) exit 1; shown = 0 }
  /^browser: command bar shown$/ { if (after_shown) shown = 1; else if (wrong()) exit 1 }' "$log" ||
  fail "the command bar went on screen still showing what it drew last"
kill_pages || fail "no renderer to kill"
expect 'browser: tab [0-9]* page gone' "a killed renderer didn't report its page gone"
send click $sidebar_point
send key r cmd
expect '^browser: loaded [0-9]* ' "⌘R didn't load the crashed page again"
none_since '^browser: extensions menu $' || fail "the pages' renderers took the extension with them"
send click $page_point

first=$(space)
send menu New Space…
expect '^browser: command new-space via ui$' "New Space in the menu didn't run new-space"
expect "^browser: spaces $first [0-9]*\$" "New Space didn't make a second Space"
second=$(grep '^browser: spaces' "$log" | tail -1 | cut -d' ' -f4)
expect "^browser: space $second in " "the window didn't show the new Space"
expect '^browser: field Space name has the keyboard$' "New Space's name didn't have the keyboard"
send type two
send key return
expect "^browser: create space $second two\$" "return didn't name the new Space"
expect '^browser: space form gone$' "the form didn't leave after Create"
send menu Settings…
expect '^browser: settings shown Shortcuts$' \
  "Settings… didn't show the Shortcuts tab it showed last"
settings_drew Shortcuts
send clickkey $(drawn "search")
send key a cmd
send type go to space
expect '^browser: settings search "go to space" finds Go to Space 1, Go to Space 2, ' \
  "the search didn't find Go to Space 1 first"
click_in_sight "shortcut select-space-1"
expect '^browser: shortcut recording select-space-1$' \
  "a click on Go to Space 1's keys didn't record them"
send key 1 cmd ctrl
space_key=ctrl-cmd-1
first_key=ctrl-1
[ "$(uname)" = Darwin ] || space_key=alt-cmd-1
expect "^browser: shortcut select-space-1 $space_key\$" "⌃⌘1 didn't become Go to Space 1's key"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
for _ in $(seq 100); do
  [ "$key" = BrowserCoreNSWindow ] && break
  sleep 0.1
  send state
done
in_browser AccessKitSubclassOfGPUIView "in the second Space, which has no page"
send key 1 ctrl
pressed=$step
send state
sed -n "/^browser: drive $pressed: /,\$p" "$log" | grep -q '^browser: command select-space' &&
  fail "⌃1 still ran Go to Space 1 once it had ⌃⌘1"
send key 1 cmd ctrl
expect '^browser: command select-space via ui$' "⌃⌘1 didn't run Go to Space 1"
expect "^browser: space $first in " "⌃⌘1 didn't show the first Space"

send click $page_point
in_browser RenderWidgetHostViewCocoa "after a click on the first Space's page"
favorite=$(grep '^browser: selected' "$log" | tail -1 | cut -d' ' -f3)
send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type favorite tab
expect '^browser: command bar commands "favorite tab": Favorite Tab' \
  "the command bar didn't find Favorite Tab"
send key return
expect '^browser: command add-to-favorites via command bar$' "Favorite Tab didn't run from the bar"
expect "^browser: favorites $favorite\$" "Favorite Tab didn't make the tab shown a favorite"
expect '^browser: today ' "Favorite Tab didn't take the tab out of Today"
unfavored=$(today | cut -d' ' -f1)
[ -n "$unfavored" ] || fail "no Today tab was left for ⌘1 to show"
page_shortcut 2 select-tab
expect "^browser: selected $unfavored\( in .*\)\{0,1\}\$" \
  "⌘2 didn't show the first Today tab, after the favorite"
send click $page_point
page_shortcut 1 select-tab
expect "^browser: selected $favorite\( in .*\)\{0,1\}\$" "⌘1 didn't show the favorite"
send menu Settings…
expect '^browser: settings shown Shortcuts$' \
  "Settings… didn't show the Shortcuts tab it showed last"
settings_drew Shortcuts
send clickkey $(drawn "search")
send key a cmd
send type include favorites
numbered='⌘1–⌘8'
[ "$(uname)" = Darwin ] || numbered='Ctrl+1–Ctrl+8'
expect "^browser: settings search \"include favorites\" finds Include Favorites in $numbered\$" \
  "the search didn't find Include Favorites in $numbered"
at=$(drawn "switch favorites numbered") || fail "Include Favorites has no switch"
send clickkey $at
expect '^browser: favorites numbered off$' "a click on Include Favorites didn't turn it off"
../tools/window-screenshot.sh "$pid" "$out/shortcuts-favorites.png" || fail "no window to capture"
send clickkey $(drawn "search")
send key a cmd
send type ninth
expect '^browser: settings search "ninth" finds Last Tab Goes to the Ninth Tab$' \
  "the search didn't find Last Tab Goes to the Ninth Tab"
at=$(drawn "switch last tab ninth") || fail "Last Tab Goes to the Ninth Tab has no switch"
send clickkey $at
expect '^browser: last tab ninth on$' "a click on Last Tab Goes to the Ninth Tab didn't turn it on"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
page_shortcut 1 select-tab
expect "^browser: selected $unfavored\( in .*\)\{0,1\}\$" \
  "⌘1 with the favorites left out didn't show the first tab that isn't one"
ninth=$(echo $(pinned) $(today) | tr ' ' '\n' | sed -n 9p)
send click $page_point
page_shortcut 9 select-last-tab
pressed=$step
if [ -n "$ninth" ]; then
  expect "^browser: selected $ninth\( in .*\)\{0,1\}\$" "⌘9 didn't show the ninth tab"
else
  send state
  sed -n "/^browser: drive $pressed: /,\$p" "$log" | grep -q '^browser: selected ' &&
    fail "⌘9 showed a tab with fewer than nine to count"
fi
send menu Settings…
expect '^browser: settings shown Shortcuts$' \
  "Settings… didn't show the Shortcuts tab it showed last"
settings_drew Shortcuts
click_in_sight "restore shortcuts"
expect '^browser: shortcuts restored$' "a click on Restore Defaults didn't restore the keys"
expect "^browser: shortcut select-space-1 $first_key\$" \
  "Restore Defaults didn't give Go to Space 1 ⌃1"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
send click $page_point
page_shortcut 1 select-tab
expect "^browser: selected $favorite\( in .*\)\{0,1\}\$" \
  "⌘1 after Restore Defaults didn't show the favorite"
send click $page_point
last=$(today | tr ' ' '\n' | tail -1)
page_shortcut 9 select-last-tab
expect "^browser: selected $last\( in .*\)\{0,1\}\$" \
  "⌘9 after Restore Defaults didn't show the last tab"
send click $page_point

page_shortcut n new-window
expect '^browser: window opened [0-9]' "⌘N didn't open a window for the page from its bar"
new_window_bar
send window "$(grep -c '^browser: window opened ' "$log")"
resting_key t "new window"
send insert 'data:text/html,<title>first</title>'
send key return
expect '^browser: loaded [0-9]* data:text/html,<title>first</title>$' \
  "the page from the command bar in a window with no page didn't load"
send state
in_browser RenderWidgetHostViewCocoa "after ↩ in ⌘T's bar in a window with no page"
send key w cmd shift
expect '^browser: command close-window via page$' "⇧⌘W with the page from the bar focused didn't reach the UI"
expect '^browser: window closed [0-9]' "⇧⌘W didn't close the window the page from the bar opened in"
send window 1
send click $page_point

send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send insert 'data:text/html,<title>left</title>'
send key return
expect '^browser: loaded [0-9]* data:text/html,<title>left</title>$' "the tab to leave didn't load"
left=$(grep '^browser: loaded [0-9]* data:text/html,<title>left</title>$' "$log" | tail -1 | cut -d' ' -f3)
before=$(today | tr ' ' '\n' | grep -vx "$left" | tr '\n' ' ' | sed 's/ $//')
send key l cmd
expect '^browser: command bar shown$' "⌘L didn't open the command bar"
send key down alt cmd
expect '^browser: command next-tab via ' "⌥⌘↓ in ⌘L's bar didn't reach the UI"
expect '^browser: command bar follows the tab shown$' \
  "the command bar didn't follow the tab ⌥⌘↓ showed: $(grep '^browser: selected ' "$log" | tail -1)"
followed=$(grep '^browser: selected ' "$log" | tail -1 | cut -d' ' -f3)
../tools/window-screenshot.sh "$pid" "$out/bar-follows.png" || fail "no window to capture"
send insert 'data:text/html,<title>typed</title>'
send key return
expect '^browser: loaded [0-9]* data:text/html,<title>typed</title>$' "the page typed after ⌥⌘↓ didn't load"
typed=$(grep '^browser: loaded [0-9]* data:text/html,<title>typed</title>$' "$log" | tail -1 | cut -d' ' -f3)
[ "$typed" != "$left" ] || fail "↩ in ⌘L's bar loaded in tab $left, which ⌥⌘↓ had left"
send key w cmd
expect "^browser: tab $typed closed\$" "⌘W didn't close the typed page's tab"
expect "^browser: selected $followed\( in .*\)\{0,1\}\$" \
  "closing the typed page's tab didn't show tab $followed, the one the bar followed and it opened over"
send key up alt cmd
expect '^browser: command previous-tab via ' "⌥⌘↑ after closing the typed page's tab didn't reach the UI"
expect "^browser: selected $left\( in .*\)\{0,1\}\$" "⌥⌘↑ didn't go back to tab $left, which ⌥⌘↓ left"
send key w cmd
expect "^browser: tab $left closed\$" "⌘W didn't close the tab ⌥⌘↓ left"
expect "^browser: today $before\$" "Today isn't as it was after the steps for #3428"
send click $page_point

send layout
content=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: layout content' |
  sed 's/^browser: layout content \([0-9]*x[0-9]*\),.*/\1/')
width=${content%x*}
height=${content#*x}
post key q cmd
expect '^browser: command quit via page$' "⌘Q with the page focused didn't reach the UI"
expect "^browser: dialog shown Quit $product?\$" "⌘Q didn't ask before quitting"
expect '^browser: dialog settled$' "the dialog asking to quit didn't settle"
../tools/window-screenshot.sh "$pid" "$out/quit.png" || fail "no window to capture"
send key escape
expect '^browser: dialog cancelled$' "escape didn't cancel quitting"
expect '^browser: dialog hidden$' "the dialog asking to quit didn't go"
post key q cmd
expect "^browser: dialog shown Quit $product?\$" "⌘Q didn't ask again after Cancel"
expect '^browser: dialog settled$' "the dialog asking to quit didn't settle again"
post click $((width / 2 - 225 + 29 + 40)) $((height / 2 - 86 + 1 + 38 + 22 + 46 + 18))
exec 3>&-
await '^browser: warn before quitting off$' ||
  fail "Quit, and don't ask again didn't turn the warning off"
exited
kill "$tls" 2> /dev/null || true
tls=
ours=$(grep -E '^browser: loaded [0-9]+ https://(duckduckgo\.com|docs\.new)/' "$log" | cut -d' ' -f4- | sort -u)
while read -r url; do
  [ -n "$url" ] || continue
  grep -qxF "keys: GET $url" "$out/keys-tls.log" ||
    fail "$url loaded, but not from the run's server: $(grep -v '^keys: ' "$out/keys-tls.log" | tail -3)"
done << EOF
$ours
EOF
grep -qxF 'keys: GET https://docs.new/' "$out/keys-tls.log" || fail "docs.new didn't come from the run's server"
echo "ok: the DuckDuckGo and docs.new pages the launch loaded came from the run's own server: $(echo "$ours" | tr '\n' ' ')"
echo "ok: focus follows clicks, typing reaches the focused side, reserved shortcuts skip the page and the others reach it first, ⌘Q asks first in the dialog, and escape keeps the browser and Quit, and don't ask again quits, the command bar takes the keyboard and gives it back, a held escape that closes it doesn't repeat into the page, keys typed right after ⌘T, ⌘L and ⌘F land in the bar they open from both sides, a composition too, and reach a page that keeps ⌘F after it, and a composition once a page that keeps ⌘L late, with New Tab's plate while ⌘T's is open, goes to a host over https and searches for words, names docs.new typed and opens it in a new tab, and a page it opens in a new tab has the keyboard, in a window with no page too, its autofocused field and the browser's shortcuts too, a press on another tab's row with the bar open shows it and gives its page the keyboard, Japanese input composes in both, on the Mac Korean composes a syllable at a time in both, and on Windows in the page, and under Wayland in the bar right after Ctrl+L, on Windows Japanese and Korean typed right after Ctrl+L in a page that keeps it compose there and Japanese typed for the bar stays out of the page, and the Edit menu undoes, redoes and selects in the page, ⌘Y opens the history page from both sides, Settings › Shortcuts' search finds New Tab by name and ⌘T's rows by their keys, and the rows of the commands it lacked, and New Tab rebound to ⌃⌘T there stays reserved from both sides while ⌘T runs nothing, until ↺ gives it back, each of a command's keys has its own chip, ⌫ on Go Back's second takes only that key and ↺ gives it back, About ilo shows Settings' About tab with Settings key and again with About showing, Shortcuts lists the sidebar's commands and Focus Sidebar given ⌃⌘K there gives the sidebar the keyboard from the page until escape, and back as the bar ⌘L opened over it closes, Go to Space 1 given ⌃⌘1 there shows the first Space while ⌃1 runs nothing, Include Favorites in ⌘1–⌘8 off has ⌘1 show the first tab that isn't a favorite, Last Tab Goes to the Ninth Tab has ⌘9 count the ninth tab and Restore Defaults has it show the last again, a second ⌘F at once runs Find after the page kept the first, Prefer ilo on Find from a right-click on its keys has ⌘F run it before the page sees it and Prefer Websites gives the page it first again, and a killed page's renderer leaves the browser running and ⌘R loads the page again. Windows: $out/quit.png, $out/command-bar.png, $out/search.png, $out/new-document.png, $out/ime.png, $out/shortcuts-search.png, $out/shortcuts-rows.png, $out/shortcuts.png, $out/shortcuts-tabs.png, $out/shortcuts-page.png, $out/shortcuts-recording.png, $out/about.png, $out/shortcuts-sidebar.png, $out/shortcuts-favorites.png, $out/shortcuts-prefer.png"
echo "$launch_bar"
