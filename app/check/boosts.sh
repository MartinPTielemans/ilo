# check.sh runs this at 650.

serve
printf '%s' '<!doctype html><meta charset="utf-8"><title>Boosted</title>
<link rel="icon" href="icon.png">
<body style="margin:0;background:rgb(51, 51, 51)">
<div id="ad" style="height:100vh;background:#c33;color:#fff">an ad</div>
<script>
const ad = document.getElementById("ad");
let said;
setInterval(() => {
  const now = "ad " + getComputedStyle(ad).display + " " + getComputedStyle(document.body).backgroundColor;
  if (now !== said) document.title = said = now;
}, 100);
</script>' > "$out/site/boost.html"

host=${site#http://}
host=${host%%:*}
boosts="$profile_dir/Default/Boosts"
file="$boosts/$host.css"
rm -rf "$boosts" "$profile_dir/Default/Boosts off" "$profile_dir/no-boosts"
mkdir -p "$boosts"
printf '%s\n' 'body { background: rgb(0, 0, 128) !important; }' > "$file"

log="$out/boosts-quiet.log"
(
  unset BROWSER_CHECK BROWSER_DRIVE BROWSER_LOG
  export BROWSER_URL="${site}boost.html"
  case $browser in
    /*) exec "$browser" ;;
    *) "$browser" ;;
  esac
) < /dev/null > "$log" 2>&1 &
pid=$!
served "^GET chromium [^ ]*/boost\.html " \
  "a launch the checks don't run didn't load the site's page: $(tail -5 "$log" | tr '\n' '|')"
await '^browser: UI shown at ' || fail "a launch the checks don't run showed no UI"
quit_app
exited
said=$({ grep '^\[[0-9]*:[0-9]*:[0-9/.]*:[A-Z_]*:' "$log"; grep -F "$host" "$log"; } |
  head -5 | tr '\n' '|') || true
[ -z "$said" ] ||
  fail "a launch the checks don't run wrote Chromium's lines, or the site's host: $said"

log="$out/boosts.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="${site}boost.html" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await ':ERROR:[^]]*] browser: ' ||
  fail "a launch under the driver wrote none of the core's lines"
await '^browser: boosts of profile [0-9]* read: 1$' || fail "the app didn't read the profile's Boost"
await "^browser: boost shown $host " || fail "the app didn't give the core the site's Boost"
await '^browser: title [0-9]* ad block rgb(0, 0, 128)$' ||
  fail "the Boost's CSS didn't show on the page as it loaded: $(grep '^browser: title' "$log" | tail -1)"
tab=$(grep '^browser: title [0-9]* ad block' "$log" | tail -1 | cut -d' ' -f3)

printf '%s\n' 'body { background: rgb(0, 128, 0) !important; }' > "$file"
await "^browser: title $tab ad block rgb(0, 128, 0)\$" ||
  fail "a save of the Boost's file didn't show on the page"
../tools/window-screenshot.sh "$pid" "$out/boosted.png" || fail "no window to capture"

send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: boosts' Zap. Browser wasn't the active app, so the page ignored the click." \
    "The Boost's CSS showed as the page loaded and at once as its file changed."
  exit 0
fi

bar_command edit-boost "Edit Boost" "edit boost"
expect "^browser: boost card $tab opened\$" "Edit Boost opened no card"
expect "^browser: boost card $tab at " "the Boost's card wasn't drawn"
send layout
read -r bx by bw bh << EOF
$(grep "^browser: boost card $tab at " "$log" | tail -1 | cut -d' ' -f6-)
EOF
../tools/window-screenshot.sh "$pid" "$out/boost-card.png" || fail "no window to capture"
send click $((bx + bw * 3 / 4)) $((by + bh - 62))
expect "^browser: zap $tab on\$" "the card's Zap didn't turn Zap on"
expect "browser: tab $tab zap on\$" "the core didn't start Zap on the page"
send click $page_point
expect "browser: tab $tab zapped #ad\$" "the core didn't name what Zap's click was on"
expect "^browser: boost shown $host " "Zap's click didn't reach the core as CSS"
expect "^browser: title $tab ad none rgb(0, 128, 0)\$" "what Zap's click was on stayed on the page"
grep -q '^#ad { display: none !important; } /\* Zap \*/$' "$file" ||
  fail "Zap didn't keep what it hid in the Boost's file: $(cat "$file")"
../tools/window-screenshot.sh "$pid" "$out/zapped.png" || fail "no window to capture"
send key escape
expect "^browser: zap $tab off\$" "escape in the page didn't end Zap"
expect "browser: tab $tab zap off\$" "the core didn't end Zap on the page"
send layout
read -r bx by bw bh << EOF
$(grep "^browser: boost card $tab at " "$log" | tail -1 | cut -d' ' -f6-)
EOF
send click $((bx + bw - 18)) $((by + 18))
expect "^browser: boost card $tab closed\$" "the card's × didn't close it"
post rightclick $(row 0)
expect "^browser: menu shown .*, $(cased 'Mute (disabled), Edit Boost…, Add Split View'), " \
  "the tab's menu didn't offer Edit Boost… after Mute"
expect '^browser: menu drawn ' "the tab's menu didn't draw"
../tools/window-screenshot.sh "$pid" "$out/boost-tab-menu.png" || fail "no window to capture"
send choose "$(cased 'Edit Boost…')"
expect "^browser: boost card $tab opened\$" "the tab menu's Edit Boost… opened no card"
post click $(sed -n 's/^browser: space button in window [0-9]* at //p' "$log" | tail -1)
plus=$(cased "New Space…, New Folder…, New Split View, New Board, New Note, Edit Boost…")
expect "^browser: menu shown \(.*, \)\{0,1\}$plus\(, .*\)\{0,1\}\$" "the Space button's menu didn't offer Edit Boost…"
expect '^browser: menu drawn ' "the Space button's menu didn't draw"
../tools/window-screenshot.sh "$pid" "$out/boost-space-menu.png" || fail "no window to capture"
send choose "$(cased 'Edit Boost…')"
expect "^browser: boost card $tab opened\$" "the Space button's Edit Boost… opened no card"

send key n cmd
expect '^browser: window opened [0-9]' "⌘N didn't open a second window"
new_window_bar
send window 2
resting_key t "second window"
send insert "${site}boost.html"
send key return
expect "^browser: loaded [0-9]* ${site}boost.html\$" "the second window didn't load the page"
other=$(sed -n "s|^browser: loaded \([0-9]*\) ${site}boost.html\$|\1|p" "$log" | tail -1)
expect "^browser: title $other ad none rgb(0, 128, 0)\$" "the second window's page wasn't Boosted"
send window 1
both_are() {
  for _ in $(seq 100); do
    [ "$(grep "^browser: title $tab " "$log" | tail -1 | cut -d' ' -f6-)" = "$1" ] &&
      [ "$(grep "^browser: title $other " "$log" | tail -1 | cut -d' ' -f6-)" = "$1" ] &&
      return 0
    sleep 0.1
  done
  fail "$2: $(grep "^browser: title \($tab\|$other\) " "$log" | tail -2 | tr '\n' ' ')"
}

send layout
read -r bx by bw bh << EOF
$(grep "^browser: boost card $tab at " "$log" | tail -1 | cut -d' ' -f6-)
EOF
send click $((bx + bw / 4)) $((by + bh - 26))
expect "^browser: boost editor for $host\$" "Customize… didn't open the Boost editor"
expect '^browser: boost editor drawn$' "the Boost editor didn't draw itself on screen"
../tools/window-screenshot.sh "$pid" "$out/boost-editor.png" || fail "no window to capture"
send clickkey 293.5 83.2
near='ground 0\.60[0-9] -0\.60[0-9]; dragged'
expect "^browser: boost editor set $host $near\$" \
  "a click in the editor's field didn't place the ground's dot"
grep -q "^/\* $near \*/\$" "$file" ||
  fail "the editor didn't keep its change in the Boost's file: $(cat "$file")"
grep -q '^#ad { display: none !important; } /\* Zap \*/$' "$file" ||
  fail "the editor's change took Zap's line away: $(cat "$file")"
for _ in $(seq 100); do
  ground=$(grep "^browser: title $tab " "$log" | tail -1 | cut -d' ' -f6-)
  [ "$ground" != "rgb(0, 128, 0)" ] && break
  sleep 0.1
done
[ "$ground" != "rgb(0, 128, 0)" ] || fail "the editor's ground didn't show on the page"
both_are "$ground" "the second window's page didn't take the editor's ground"
../tools/window-screenshot.sh "$pid" "$out/boost-edited.png" || fail "no window to capture"
send key z cmd
expect '^browser: boost editor undo$' "⌘Z didn't take the editor's change back"
both_are "rgb(0, 128, 0)" "⌘Z left the editor's ground on a page"
send clickkey 306 244
expect '^browser: boost editor advanced true$' "Advanced didn't open"
expect '^browser: boost editor height 600$' "the card didn't grow for Advanced's sliders"
send clickkey 251.75 280
expect "^browser: boost editor set $host contrast 125; advanced; dragged\$" \
  "a click on Contrast's track didn't set it where it was"
send key right
expect "^browser: boost editor set $host contrast 130; advanced; dragged\$" \
  "→ didn't move the focused slider a step"
send clickkey 143.25 312
expect "^browser: boost editor set $host contrast 130; brightness 75; advanced; dragged\$" \
  "a click on Brightness's track didn't set it where it was"
grep -q '^html { filter: contrast(130%) brightness(75%) !important; }$' "$file" ||
  fail "Contrast and Brightness didn't filter the page in the Boost's file: $(cat "$file")"
../tools/window-screenshot.sh "$pid" "$out/boost-advanced.png" || fail "no window to capture"
send clickkey 222 244
expect "^browser: boost editor set $host advanced; dragged\$" "Reset didn't put the sliders back"
send clickkey 306 244
expect '^browser: boost editor advanced false$' "Advanced didn't close"
expect '^browser: boost editor height 496$' "the card didn't shrink as Advanced closed"
send key escape
expect '^browser: boost editor dismissed$' "escape didn't close the Boost editor"

send menubar Window
expect '^browser: menu bar Window: .*, View Media…, View Boards…, View Boosts…, ' \
  "Window has no View Boosts… after View Media… and View Boards…"
send menu 'View Boosts…'
expect '^browser: command view-boosts via ui$' "Window › View Boosts… didn't run"
expect '^browser: library section boosts$' "View Boosts… didn't open the Library on Boosts"
send menu 'View Boosts…'
expect '^browser: library hidden$' "View Boosts… didn't close the Library"

rm -f "$file"
expect "^browser: boost shown $host (0 bytes)\$" "the Boost's file going didn't take its CSS away"
expect "^browser: title $tab ad block rgb(51, 51, 51)\$" "the page kept the Boost's CSS"
exec 3>&-
quit
echo "ok: a site's Boost showed on its page as it loaded and at once as its file changed; Edit" \
  "Boost's card turned Zap on, whose click hid #ad and kept it in the file, and escape ended it;" \
  "the tab's menu and the Space button's offered Edit Boost…, which opened the card; Customize… opened the" \
  "editor, whose field coloured the page in both windows, ⌘Z took it back and escape closed it;" \
  "Advanced grew the card, Contrast's and Brightness's filtered the page and Reset put them back;" \
  "Window › View Boosts… opened the Library on Boosts and closed it;" \
  "with the file gone the page was its own again." \
  "Windows: $out/boosted.png, $out/boost-card.png, $out/zapped.png," \
  "$out/boost-tab-menu.png, $out/boost-space-menu.png, $out/boost-editor.png," \
  "$out/boost-edited.png, $out/boost-advanced.png"
