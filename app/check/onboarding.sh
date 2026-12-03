# check.sh runs this at 360.

serve
fixture="$PWD/src/import/fixture"
import_home=$fixture
found=Arc
chip=Spaces
if [ "$(uname)" != Darwin ]; then
  fixture="$PWD/$out/onboarding-home"
  import_home=$fixture
  found=Chrome
  chip=Bookmarks
  chrome="$fixture/.config/google-chrome"
  if windows; then
    chrome="$fixture/AppData/Local/Google/Chrome/User Data"
    import_home=$(cygpath -w "$fixture")
  fi
  rm -rf "$fixture"
  mkdir -p "$chrome/Default"
  printf '%s' '{"profile":{"info_cache":{"Default":{"name":"Me"}}}}' > "$chrome/Local State"
  printf '%s' '{}' > "$chrome/Default/Preferences"
  printf '%s' '{"roots":{"bookmark_bar":{"type":"folder","name":"Bookmarks bar","children":[{"type":"url","name":"Example","url":"https://example.org/"}]}}}' > "$chrome/Default/Bookmarks"
fi
capture_step() {
  ../tools/window-screenshot.sh "$pid" "$out/onboarding-$1.png" || fail "no window to capture"
}
import_choices() {
  local at
  ! grep -q '^browser: import pick ' "$log" || fail "$1: the import step picked a browser before a click"
  at=$(drawn "import-browser $found") || fail "$1: the import step drew no $found"
  send click $at
  expect "^browser: import pick $found\$" "$1: a click on $found didn't pick it"
  await "^browser: import read $found: " || fail "$1: picking $found didn't read it"
  at=$(drawn "import-chip $chip") || fail "$1: the import's list drew no $chip chip"
  send click $at
  expect "^browser: import chip $chip false\$" "$1: a click on $chip didn't leave it out"
  send state
  capture_step "$1-import-chips"
  send click $at
  expect "^browser: import chip $chip true\$" "$1: a second click on $chip didn't bring it back"
  none_since '^browser: onboarding left 3 ' || fail "$1: a click on a chip left the import step"
}
last_move() {
  grep -E '^browser: onboarding (step |left |done$)' "$log" | tail -1
}
launch_new() {
  log="$out/onboarding-$1.log"
  step=0
  rm -f "$saved" "$profile_dir/Account"
  BROWSER_IMPORT_HOME="$import_home" BROWSER_DRIVE=1 BROWSER_ONBOARDING=$1 \
    "$browser" --daily-count-url=http://127.0.0.1:9/v1/daily < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: onboarding started$' || fail "$1: a new profile didn't start the onboarding"
  steps=$(onboarding_steps)
  echo "$steps" | grep -Eq '^(1 )?(2 )?3 4 (5 )?6$' ||
    fail "$1: the steps were '$steps', not the import, Your first Space and the last, in order, with only the others that may come"
  case "$steps" in
    "1 "*) [ -s branding/sync-server ] || fail "$1: the Welcome came in a build that names no sync server" ;;
    *) [ ! -s branding/sync-server ] || fail "$1: the Welcome didn't come, though the build names a sync server" ;;
  esac
  first=${steps%% *}
  step_settled "$first" "$1: the first step, $first, didn't draw"
  look=Light
  [ "$1" = light ] || look=Dark
  send menu "$(cased "Appearance › $look")"
  expect "^browser: appearance $1\$" "$1: View › Appearance › $look didn't set ilo's look"
}

glass_follows_card() {
  [ "$(uname)" = Darwin ] || return 0
  expect '^browser: onboarding exit grows$' \
    "$1the Mac's host didn't grow first run's window for its exit, so its glass can't be read"
  local last lag
  last=$(sed -n 's/^browser: onboarding card frame [0-9]* drawn \(.*\)/\1/p' "$log" | tail -1)
  expect "^browser: first run glass $last committed at frame " \
    "$1the host didn't log the glass of the card's last frame, $last, as committed"
  lag=$(awk '
    /^browser: onboarding exit (grows|fades)$/ { n = 0; split("", card); split("", went); exit_ = 1; next }
    /^browser: onboarding card frame / {
      shape = $7 " " $8
      if (exit_ && !(shape in card)) card[shape] = $5
    }
    /^browser: first run glass .* committed at frame / {
      shape = $5 " " $6
      if (shape == had) next
      had = shape
      if (exit_) went[++n] = shape " " $10
    }
    END {
      for (i = 1; i <= n; i++) {
        split(went[i], g, " ")
        shape = g[1] " " g[2]
        # A shape the card never drew in the exit puts glass on screen that no frame of the card matches.
        if (!(shape in card)) {
          printf "glass %s went out with frame %d, a shape the card never drew in the exit; ", shape, g[3]
          continue
        }
        read++
        if (g[3] != card[shape])
          printf "glass %s went out with frame %d, the card drew it at frame %d; ", shape, g[3], card[shape]
      }
      if (!read) printf "no glass shape of the grow matched a frame the card drew in it"
    }' "$log")
  [ -z "$lag" ] || fail "$1the grow's glass didn't go out with the card's frame: $lag
$(sed -n '/^browser: onboarding exit grows$/,$p' "$log" |
    grep -e '^browser: first run shaped ' -e '^browser: first run glass ' \
      -e '^browser: onboarding card frame ' | head -40)"
}

launch_new light
capture_step "light-$first"
if [ "$(uname)" = Darwin ]; then
  send reopen
  expect '^browser: reopen brought first run to the front$' "light: a reopen didn't come to first run"
  send front
  grep '^browser: front ' "$log" | tail -1 | grep -q '^browser: front GPUIWindow .*, key GPUIWindow ' ||
    fail "light: a reopen put a window in front of first run's: $(grep '^browser: front ' "$log" | tail -1)"
  ! grep -q '^browser: window on screen after first run$' "$log" ||
    fail "light: a reopen showed the browser's window while first run showed"
  open -a "$app" "${site}index.html"
  little_link="^browser: link from another app ${site}index.html: tab [1-9][0-9]* in little window [0-9]* of space [0-9]*\$"
  expect "$little_link" "light: a link while first run showed didn't open in a Little window"
  tab=$(grep "$little_link" "$log" | tail -1 | sed 's/.*: tab \([0-9]*\) .*/\1/')
  little=$(grep "$little_link" "$log" | tail -1 | sed 's/.* little window \([0-9]*\) .*/\1/')
  expect "^browser: loaded $tab ${site}index.html\$" "light: the link didn't load in its Little window"
  send key w cmd
  expect "^browser: window closed $little\$" "light: ⌘W didn't close the link's Little window"
  for _ in $(seq 20); do
    send front
    case "$(grep '^browser: front ' "$log" | tail -1)" in *", key GPUIWindow "*) break ;; esac
  done
  grep '^browser: front ' "$log" | tail -1 | grep -q ', key GPUIWindow ' ||
    fail "light: first run's window didn't get the keyboard back: $(grep '^browser: front ' "$log" | tail -1)"
  ! grep -q '^browser: onboarding left ' "$log" ||
    fail "light: the link's Little window took first run off its first step"
  ! grep -q '^browser: window on screen after first run$' "$log" ||
    fail "light: a link showed the browser's window while first run showed"
fi
for each in $steps; do
  step_settled "$each" "light: the step $each didn't come"
  [ "$each" = "$first" ] || capture_step "light-$each"
  if [ "$each" = 3 ]; then
    grep -q "^browser: import found $found\$" "$log" ||
      fail "light: the import step didn't find the fixture's $found"
    import_choices light
  fi
  pass_step "$each" "light: "
done
expect '^browser: onboarding done$' "light: the flow didn't end after its last step"
grep -q '^browser: window held for first run$' "$log" ||
  fail "light: the browser's window came on screen while first run showed"
[ "$(uname)" != Darwin ] || grep -q '^browser: window held off screen$' "$log" ||
  fail "light: the Mac left the browser's window on screen while first run showed"
expect '^browser: window on screen after first run$' \
  "light: the browser's window didn't come on screen as first run ended"
glass_follows_card "light: "
! grep -q '^browser: onboarding sign in via ' "$log" || fail "light: Not Now at the Welcome signed in"
expect '^browser: command new-tab via onboarding$' "light: the flow didn't end with the command bar"
expect '^browser: command bar shown$' "light: the command bar didn't come up after the flow"
capture_step light-in
exec 3>&-
quit

log="$out/onboarding-relaunch.log"
step=0
BROWSER_DRIVE=1 BROWSER_ONBOARDING=light "$browser" < "$out/drive" \
  > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await '^browser: restored in ' || fail "the relaunch didn't bring the Spaces back"
await '^browser: UI shown at ' || fail "the relaunch didn't show its UI"
grep -q '^browser: onboarding' "$log" &&
  fail "a launch that brought Spaces back started the onboarding"
exec 3>&-
quit

reduced=
if windows && [ -n "${GITHUB_ACTIONS:-}" ]; then
  windows_animations 0 || fail "PowerShell didn't turn Windows' animations off"
  reduced=windows
elif [ "$(uname)" = Linux ] && [ -n "${GITHUB_ACTIONS:-}" ]; then
  gtk="${XDG_CONFIG_HOME:-$HOME/.config}/gtk-4.0/settings.ini"
  rm -f "$out/gtk-settings.ini"
  [ ! -f "$gtk" ] || cp "$gtk" "$out/gtk-settings.ini"
  mkdir -p "$(dirname "$gtk")"
  printf '[Settings]\ngtk-enable-animations=0\n' > "$gtk"
  reduced=linux
fi
launch_new dark
case $reduced in
  windows)
    await '^browser: reduce motion on$' ||
      fail "dark: with Windows' animations off, the app didn't reduce its motion"
    ;;
  linux)
    await '^browser: reduce motion on$' ||
      fail "dark: with GTK's animations off, the app didn't reduce its motion"
    if [ -f "$out/gtk-settings.ini" ]; then
      mv "$out/gtk-settings.ini" "$gtk"
    else
      rm -f "$gtk"
    fi
    ;;
esac
before_last=$(echo "$steps" | awk '{ print $(NF - 1) }')
for each in $steps; do
  step_settled "$each" "dark: the step $each didn't come"
  case $each in
    3)
      capture_step dark-3
      import_choices dark
      ;;
    4)
      send key right
      capture_step dark-4
      send key escape
      send key w cmd
      if windows; then
        send key f4 ctrl
      fi
      send state
      [ "$(last_move)" = "browser: onboarding step 4 settled" ] ||
        fail "dark: Esc, ⌘W or Alt+F4 at Your first Space moved the card: $(last_move)"
      ! grep -q '^browser: first run ended without its exit$' "$log" ||
        fail "dark: Esc, ⌘W or Alt+F4 at Your first Space closed first run's window"
      ;;
    5)
      capture_step dark-5
      ;;
    6)
      capture_step dark-6
      await '^browser: onboarding help-improve at ' ||
        fail "dark: the last step didn't draw Help improve's switch, though the run names an endpoint"
      send key tab shift
      send key tab shift
      send key space
      expect '^browser: onboarding switch slid$' \
        "dark: ⇧⇥ from Start Browsing past Back then Space didn't turn Help improve's switch"
      capture_step dark-6-keys
      send key space
      expect '^browser: onboarding switch slid$' "dark: Space again didn't turn Help improve's switch back"
      send key tab
      ! grep -q '^browser: onboarding left 6 ' "$log" || fail "dark: the keys at Help improve left the last step"
      if [ "$(uname)" = Linux ] && [ -n "${GITHUB_ACTIONS:-}" ] && command -v xdg-settings > /dev/null
      then
        apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
        lists="${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list $apps/mimeapps.list"
        at=0
        for list in $lists; do
          at=$((at + 1))
          rm -f "$out/mimeapps-$at.list"
          [ ! -f "$list" ] || cp "$list" "$out/mimeapps-$at.list"
        done
        entry="$apps/$(cat branding/id).desktop"
        mkdir -p "$apps"
        printf '[Desktop Entry]\nType=Application\nName=%s\nExec=%s %%U\nMimeType=%s\n' \
          "$app_name" "$browser" \
          'text/html;x-scheme-handler/http;x-scheme-handler/https;x-scheme-handler/about;x-scheme-handler/unknown;' \
          > "$entry"
        send key tab shift
        send key tab shift
        send key return
        ! grep -q '^browser: onboarding left 6 ' "$log" ||
          fail "dark: ⇧⇥ twice from Back and ↩ left the last step, not pressing Make Default"
        for _ in $(seq 50); do
          made=$(xdg-settings get default-web-browser 2> /dev/null || true)
          [ "$made" = "${entry##*/}" ] && break
          sleep 0.1
        done
        [ "$made" = "${entry##*/}" ] ||
          fail "dark: Make Default left the default '$made', not ${entry##*/}"
        for _ in $(seq 100); do
          pgrep -x xdg-settings > /dev/null || break
          sleep 0.1
        done
        ! pgrep -x xdg-settings > /dev/null ||
          fail "dark: the app's xdg-settings was still setting the default 10 s after it read as ilo"
        at=0
        for list in $lists; do
          at=$((at + 1))
          if [ -f "$out/mimeapps-$at.list" ]; then
            mv "$out/mimeapps-$at.list" "$list"
          else
            rm -f "$list"
          fi
        done
        rm -f "$entry"
      elif [ "$(uname)" = Linux ] && [ -n "${GITHUB_ACTIONS:-}" ]; then
        echo "skip: onboarding's Make Default. The VM has no xdg-settings."
      fi
      send key '[' cmd
      expect '^browser: onboarding left 6$' "dark: ⌘[ didn't go back from the last step"
      step_settled "$before_last" "dark: ⌘[ at the last step didn't come back to step $before_last"
      pass_step "$before_last" "dark: "
      step_settled 6 "dark: the last step didn't come again after step $before_last"
      ;;
    *) capture_step "dark-$each" ;;
  esac
  pass_step "$each" "dark: "
  [ "$each" != 1 ] || ! grep -q '^browser: onboarding sign in via ' "$log" ||
    fail "dark: Not Now at the Welcome signed in"
  if [ "$each" = "$first" ] && [ "$reduced" = windows ]; then
    windows_animations 1 || fail "PowerShell didn't turn Windows' animations back on"
    expect '^browser: reduce motion off$' \
      "dark: Windows' animations turned back on didn't bring the app's motion back"
  fi
done
expect '^browser: onboarding done$' "dark: the flow didn't end after its last step"
expect '^browser: command bar shown$' "dark: the command bar didn't come up after the flow"
capture_step dark-in
send key escape
expect '^browser: command bar hidden$' "dark: Esc didn't close the command bar the flow left up"

record onboarding-entry 5
send menu "Welcome to $app_name"
expect '^browser: command welcome via ui$' "Welcome to $app_name didn't run"
expect '^browser: onboarding started$' "Welcome to $app_name didn't play the card again"
steps=$(onboarding_steps)
first=${steps%% *}
step_settled "$first" "Welcome to $app_name didn't settle on its first step, $first"
recorded
send key escape
send key w cmd
send state
[ "$(last_move)" = "browser: onboarding step $first settled" ] ||
  fail "Esc and ⌘W at the replay's first step moved the card: $(last_move)"
walk_steps "" "the replay: "
expect '^browser: command bar shown$' "the replay didn't end with the command bar"
send key escape
expect '^browser: command bar hidden$' "Esc didn't close the command bar the replay left up"

send key t cmd
expect '^browser: command bar shown$' "⌘T didn't open the command bar"
send type "${site#http://}index.html"
send key return
expect "^browser: loaded [0-9]* ${site}index.html\$" "the page from the command bar didn't load"
send menu "Welcome to $app_name"
expect '^browser: first run shown$' "Welcome to $app_name over a page didn't show first run's window"
expect '^browser: onboarding started$' "Welcome to $app_name over a page didn't play the card"
step_settled "$(onboarding_steps | cut -d' ' -f1)" "Welcome to $app_name over a page didn't settle on its first step"
capture_step replay
walk_steps "" "the replay over a page: "
expect '^browser: command bar shown$' "the replay over a page didn't end with the command bar"
exec 3>&-
quit

if ! windows; then
  skill_home="$PWD/$out/onboarding-skill-home"
  rm -rf "$skill_home"
  mkdir -p "$skill_home/.claude"
  skills="$skill_home/.claude/skills"
  skill_file=
  skill_is() {
    for _ in $(seq 300); do
      case $1 in
        there)
          set -- "$skills"/*/SKILL.md
          [ $# -eq 1 ] && [ -f "$1" ] && skill_file=$1 && return 0
          set -- there
          ;;
        gone) [ ! -e "$skill_file" ] && return 0 ;;
      esac
      kill -0 "$pid" 2>/dev/null || return 1
      sleep 0.1
    done
    return 1
  }
  log="$out/onboarding-skill.log"
  step=0
  rm -f "$saved" "$profile_dir/Account"
  HOME="$skill_home" BROWSER_IMPORT_HOME="$import_home" BROWSER_DRIVE=1 BROWSER_ONBOARDING=dark \
    "$browser" < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: onboarding started$' || fail "skill: the first launch didn't start the onboarding"
  walk_steps 5 "skill: "
  await '^browser: onboarding command at ' || fail "skill: Other apps didn't draw the command's Install"
  logged '^browser: onboarding command Install$' || fail "skill: the command's button didn't read Install"
  [ ! -e "$skill_home/.claude/skills" ] || fail "skill: .claude/skills was there before a click"
  send click $(grep '^browser: onboarding command at ' "$log" | tail -1 | cut -d' ' -f5-6)
  expect_late '^browser: agent ilo-command \(connected\|couldn.t connect: .*\)$' \
    "skill: Install didn't finish installing the command"
  logged '^browser: agent ilo-command connected$' || fail "skill: Install didn't install the command"
  expect '^browser: onboarding command Installed$' "skill: the command's button didn't read Installed once it was"
  skill_is there ||
    fail "skill: Install wrote no SKILL.md in a folder of .claude/skills"
  entries=$(set -- "$skills"/*; echo $#)
  [ "$entries" -eq 1 ] || fail "skill: .claude/skills holds $entries entries, not one folder"
  skill_name=$(basename "$(dirname "$skill_file")")
  mode=$(stat -c %a "$skill_file" 2>/dev/null || stat -f %Lp "$skill_file")
  [ "$mode" = 600 ] || fail "skill: .claude/skills/$skill_name/SKILL.md is mode $mode, not 600"
  grep -Fqx "name: $skill_name" "$skill_file" ||
    fail "skill: .claude/skills/$skill_name/SKILL.md doesn't name its folder, $skill_name"
  expect '^browser: onboarding sidebar card came$' "skill: Installed brought no sidebar card under the knot"
  capture_step skill-5-on
  pass_step 5 "skill: "
  step_settled 6 "skill: first run's last step didn't come"
  pass_step 6 "skill: "
  expect '^browser: onboarding done$' "skill: first run's card didn't end after its last step"
  glass_follows_card "skill: "
  expect '^browser: command bar shown$' "skill: the command bar didn't come up after the flow"
  send key escape
  expect '^browser: command bar hidden$' "skill: Esc didn't close the command bar the flow left up"
  send menu Settings…
  settings_on_general "skill: Settings… didn't show Settings"
  send clickkey $(drawn "toolbar Other apps")
  expect '^browser: settings tab Other apps$' "skill: a click on Other apps didn't show its section"
  settings_drew 'Other apps'
  click_in_sight "ilo-command remove"
  expect_late '^browser: agent ilo-command disconnected$' \
    "skill: a click on Settings › Other apps' Remove didn't remove the ilo command"
  skill_is gone ||
    fail "skill: Remove left .claude/skills/$skill_name/SKILL.md"
  for _ in $(seq 300); do
    [ -e "$skill_home/.claude/skills" ] || break
    sleep 0.1
  done
  [ ! -e "$skill_home/.claude/skills" ] || fail "skill: Remove left the .claude/skills it made"
  [ -d "$skill_home/.claude" ] || fail "skill: Remove took .claude away"
  exec 3>&-
  quit
  rm -rf "$skill_home"
fi

fav_home="$PWD/$out/onboarding-favorites-home"
rm -rf "$fav_home"
if [ "$(uname)" = Darwin ]; then
  fav_chrome="$fav_home/Library/Application Support/Google/Chrome"
elif windows; then
  fav_chrome="$fav_home/AppData/Local/Google/Chrome/User Data"
else
  fav_chrome="$fav_home/.config/google-chrome"
fi
mkdir -p "$fav_chrome/Default"
printf '%s' '{"profile":{"info_cache":{"Default":{"name":"Me"}}}}' > "$fav_chrome/Local State"
printf '%s' '{}' > "$fav_chrome/Default/Preferences"
printf '%s' '{"roots":{"bookmark_bar":{"type":"folder","name":"Bookmarks bar","children":[
  {"type":"url","name":"Docs","url":"https://docs.example.org/"},
  {"type":"url","name":"Wiki","url":"https://wiki.example.org/"},
  {"type":"url","name":"Calendar","url":"https://calendar.example.org/"}]}},"version":1}' \
  > "$fav_chrome/Default/Bookmarks"
mkdir -p "$fav_chrome/Default/Sessions"
perl -e '
sub cmd { my ($id, $body) = @_; pack("S<C", length($body) + 1, $id) . $body }
sub nav { my ($tab, $index, $url) = @_;
  my $pickle = pack("l<3", $tab, $index, length $url) . $url;
  $pickle .= "\0" x (-length($pickle) % 4);
  $pickle .= pack("l<", 0);
  pack("l<", length $pickle) . $pickle }
print "SNSS", pack("l<", 3), cmd(9, pack("l<2", 1, 0));
for my $tab (2 .. 56) {
  print cmd(0, pack("l<2", 1, $tab)), cmd(2, pack("l<2", $tab, $tab - 2)),
    cmd(6, nav($tab, 0, "https://open.example.org/" . ($tab - 1)));
}
print cmd(255, "")' > "$fav_chrome/Default/Sessions/Session_13400000000000000" ||
  fail "couldn't write the made-up Chrome's session"
python3 -I -c '
import sqlite3, sys, time
db = sqlite3.connect(sys.argv[1])
now = int((time.time() + 11644473600) * 1000000)
db.executescript("""CREATE TABLE urls(id INTEGER PRIMARY KEY AUTOINCREMENT, url LONGVARCHAR,
  title LONGVARCHAR, visit_count INTEGER DEFAULT 0 NOT NULL, typed_count INTEGER DEFAULT 0 NOT NULL,
  last_visit_time INTEGER NOT NULL, hidden INTEGER DEFAULT 0 NOT NULL);""")
db.executemany("INSERT INTO urls(url, title, visit_count, typed_count, last_visit_time) "
               "VALUES (?, ?, ?, 1, ?)",
               [("https://news.example.org/", "News", 5, now - 3600000000),
                ("https://mail.example.org/", "Mail", 4, now - 3600000000)])
db.commit()
' "$fav_chrome/Default/History" || fail "couldn't write the made-up Chrome's history"
fav_import_home=$fav_home
! windows || fav_import_home=$(cygpath -w "$fav_home")
log="$out/onboarding-favorites.log"
step=0
rm -f "$saved" "$profile_dir/Account" "$profile_dir/first-run-step"
BROWSER_IMPORT_HOME="$fav_import_home" BROWSER_DRIVE=1 BROWSER_ONBOARDING=dark \
  "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await '^browser: onboarding started$' || fail "favorites: the first launch didn't start the onboarding"
walk_steps 3 "favorites: "
at=$(drawn "import-browser Chrome") || fail "favorites: the import step drew no Chrome"
send click $at
expect '^browser: import pick Chrome$' "favorites: a click on the made-up Chrome didn't pick it"
await '^browser: import read Chrome: ' || fail "favorites: picking Chrome didn't read it"
send key return
expect '^browser: onboarding import button via return$' "favorites: ↩ at the import didn't press its button"
await '^browser: import suggests https://news\.example\.org/ https://mail\.example\.org/$' ||
  fail "favorites: the import didn't work out the sites its history visited most: $(grep 'import suggests' "$log")"
expect '^browser: import from Chrome: [0-9]* Spaces, 3 pinned tabs, 55 open tabs, ' \
  "favorites: the import didn't plan Chrome's bookmarks and open tabs: $(grep 'import from Chrome' "$log")"
expect '^browser: import done: ' "favorites: the import with open tabs didn't finish"
await '^browser: onboarding left 3$' || fail "favorites: the import didn't go on from its step"
step_settled 3b "favorites: the step after the import wasn't Your favorites"
capture_step favorites
skip_step 3b
expect '^browser: onboarding left 3b$' "favorites: Skip didn't leave the step"
send menu "$(cased 'Appearance › Automatic')"
expect '^browser: appearance automatic$' \
  "favorites: View › Appearance › Automatic didn't give the look back to the system"
exec 3>&-
quit

echo "ok: a new profile's first launch plays the onboarding's card in a window of its own, the only one on screen until it ends, through the steps it shows, $steps in the replay: the Welcome's Not Now while the build names a sync server, Just the Browser at the assistants', the import of the fixture's $found and its Skip, Your first Space, with → picking the next palette and Esc and ⌘W leaving it as it is, Other apps where it comes, the command's Install writing its skill into a made-up home off Windows as its sidebar card comes and Settings' Remove taking it away, and the last, its Help improve turned on and off from the keyboard and ⌘[ going back from it, ended by Start Browsing for the first Space with the command bar up, in light and dark; the import's ↩ brings in a made-up Chrome, after which Your favorites offers its sites; Help › Welcome to $app_name plays it again in first run's window, over a page too; a launch that brings Spaces back doesn't. Captures: $out/onboarding-*.png, and the replayed entry's motion in $out/onboarding-entry.mp4"
