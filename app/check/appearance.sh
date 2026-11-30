# check.sh runs this at 410.

serve
log="$out/appearance.log"
step=0
rm -f "$saved" "$launch_frame"
forget_appearance
BROWSER_DRIVE=1 BROWSER_URL="${site}scheme.html" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* scheme ' || fail "the scheme page didn't say its scheme"
system=$(grep '^browser: title [0-9]* scheme ' "$log" | tail -1 | sed 's/.* //')
scheme_tab=$(grep '^browser: title [0-9]* scheme ' "$log" | tail -1 | cut -d' ' -f3)
send state
[ "$(grep '^browser: window [0-9]* shows ' "$log" | tail -1 | cut -d' ' -f5)" = "$scheme_tab" ] ||
  fail "the scheme page, tab $scheme_tab, isn't the one the window shows: $(grep '^browser: window [0-9]* shows ' "$log" | tail -1)"
other=dark
[ "$system" = light ] || other=light
for choice in $other $system $other automatic; do
  case $choice in
  dark) item=Dark scheme=dark ;;
  light) item=Light scheme=light ;;
  *) item=Automatic scheme=$system ;;
  esac
  send menu "Appearance › $item"
  expect "^browser: title [0-9]* scheme $scheme\$" \
    "View › Appearance › $item didn't make the page's prefers-color-scheme $scheme"
done
send menu Settings…
settings_on_general "Settings… didn't show Settings"
settings_drew
send clickkey $(drawn "toolbar Window")
expect '^browser: settings tab Window$' "a click on Window didn't show its section"
settings_drew Window
was=$system
for choice in $other $system automatic; do
  case $choice in
  dark) item=Dark scheme=dark ;;
  light) item=Light scheme=light ;;
  *) item=Automatic scheme=$system ;;
  esac
  if [ "$choice" = "$system" ]; then
    send menu "Appearance › $item"
  else
    at=$(drawn "appearance option $item") || fail "Settings didn't draw Appearance's $item"
    send clickkey $at
  fi
  expect "^browser: appearance $choice\$" "Appearance's $item didn't change the appearance"
  if [ "$scheme" != "$was" ]; then
    expect "^browser: title [0-9]* scheme $scheme\$" \
      "Appearance's $item didn't make the page's prefers-color-scheme $scheme"
  fi
  was=$scheme
  expect "^browser: settings appearance $item\$" "Settings' Appearance didn't take $item"
  if [ "$choice" != automatic ]; then
    expect "^browser: settings appearance $item at " "Settings' Appearance didn't show $item"
    ../tools/window-screenshot.sh "$pid" "$out/settings-appearance-$choice.png" ||
      fail "no window to capture"
  fi
done
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
buttons=
if windows; then
  for scheme in light dark; do
    item=Light
    [ $scheme = light ] || item=Dark
    send menu "Appearance › $item"
    expect "^browser: appearance $scheme\$" "View › Appearance › $item didn't change the appearance"
    send move $page_point
    ../tools/window-screenshot.sh "$pid" "$out/window-buttons-$scheme.png" ||
      fail "no window to capture"
    send move 43 24
    expect '^browser: window button Zoom hovered$' "the pointer on maximize didn't reach its button"
    ../tools/window-screenshot.sh "$pid" "$out/window-buttons-$scheme-maximize.png" ||
      fail "no window to capture"
    send move 66 24
    expect '^browser: window button Close hovered$' "the pointer on close didn't reach its button"
    ../tools/window-screenshot.sh "$pid" "$out/window-buttons-$scheme-close.png" ||
      fail "no window to capture"
  done
  send move $page_point
  send menu "Appearance › Automatic"
  buttons="; Windows' window buttons in $out/window-buttons-*.png"
fi
go_from_bar "${site#http://}theme.html"
expect '^browser: title [0-9]* seen ' "the theme page didn't say what it sees"
seen=$(grep '^browser: title [0-9]* seen ' "$log" | tail -1 | sed 's/^browser: title [0-9]* //')
sees_the_same() {
  before=$(grep -c '^browser: title [0-9]* seen ' "$log")
  send key r cmd
  for _ in $(seq 100); do
    [ "$(grep -c '^browser: title [0-9]* seen ' "$log")" -gt "$before" ] && break
    sleep 0.1
  done
  now=$(grep '^browser: title [0-9]* seen ' "$log" | tail -1 | sed 's/^browser: title [0-9]* //')
  [ "$(grep -c '^browser: title [0-9]* seen ' "$log")" -gt "$before" ] ||
    fail "$1: the reloaded page didn't say what it sees"
  [ "$now" = "$seen" ] || fail "$1: the page saw \"$now\", not \"$seen\""
}
open_picker() {
  bar_command edit-theme "Edit Theme…" theme
  expect '^browser: theme picker shown$' "Edit Theme… didn't show the theme picker"
  expect '^browser: theme picker drawn$' "the theme picker didn't draw itself on screen"
}
close_picker() {
  send key escape
  expect '^browser: theme picker hidden$' "escape didn't hide the theme picker"
}
open_picker
send clickkey $(panel_at field 0.5 0)
expect '^browser: themed space ' "a click in the theme panel's pad didn't theme the Space"
close_picker
sees_the_same "with a red theme"
look=dark
[ "$system" = light ] || look=light
open_picker
send clickkey $(panel_at look $look)
expect '^browser: themed space ' "the theme picker's $look button didn't change the Space's theme"
for key in tab tab right right space; do
  send key $key
done
expect '^browser: colored space [0-9]* [0-9a-f]*$' "the blue palette didn't give the Space its colour"
blue=$(grep '^browser: colored space ' "$log" | tail -1 | cut -d' ' -f5)
near_color "$blue" "$(panel_color 2)" || fail "the blue palette coloured the Space $blue, not $(panel_color 2)"
close_picker
grep -q "^browser: theme picker set [0-9]* .*appearance=$look\$" "$log" ||
  fail "the theme picker's $look button didn't give the theme a $look look"
sees_the_same "with a $look blue theme in a $system system"
../tools/window-screenshot.sh "$pid" "$out/theme-unseen.png" || fail "no window to capture"
for color in $(sed -n 's/^browser: colored space [0-9]* \([0-9a-f]\{6\}\)$/\1/p' "$log"); do
  case " $seen " in *"=$color "*) fail "the page sees the Space's colour $color: $seen" ;; esac
done
exec 3>&-
quit
echo "ok: View › Appearance gives the page its choice as prefers-color-scheme as it changes, and Automatic the system's ($system)," \
  "and Settings' Appearance picks and follows it, captured in $out/settings-appearance-*.png$buttons;" \
  "a red theme and a $look blue one left all the page sees as it was: $seen"
