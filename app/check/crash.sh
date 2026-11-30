# check.sh runs this at 330.

crashpad="$(dirname "$saved")/Crashpad"
rm -rf "$crashpad"
rm -f "$saved" "$launch_frame"
python3 -I -c '
import json, sys
with open(sys.argv[1], encoding="utf-8") as f:
    prefs = json.load(f)
prefs.setdefault("profile", {})["exit_type"] = "Normal"
with open(sys.argv[1], "w", encoding="utf-8") as f:
    json.dump(prefs, f)
' "$prefs" || fail "the session couldn't be marked clean in $prefs"
user_data=$(dirname "$saved")
home=$HOME
! windows || { user_data=$(cygpath -w "$user_data") && home=$(cygpath -w "$HOME"); }
python3 -I check/collector.py "$out/collector-port" --user-data-dir "$user_data" "$home" \
  > "$out/collector.log" 2>&1 &
collector=$!
for _ in $(seq 50); do
  [ -s "$out/collector-port" ] && break
  sleep 0.1
done
[ -s "$out/collector-port" ] || fail "the crash collector didn't start"
collector_url="http://127.0.0.1:$(cat "$out/collector-port")"
reports="$collector_url/api/1/minidump/?sentry_key=check"
page='data:text/html,<title>crash</title>'
waiting="$crashpad/pending"
! windows || waiting="$crashpad/reports"
pending() {
  find "$waiting" -name '*.dmp' 2>/dev/null | wc -l | tr -d ' '
}
await_pending() {
  for _ in $(seq 20); do
    [ "$(pending)" = "$1" ] && return 0
    sleep 0.5
  done
  return 1
}
crash() {
  log="$out/crash.log"
  "$browser" --crash-after-start "--crash-upload-url=$1" < /dev/null > "$log" 2>&1 &
  pid=$!
  await '^browser: crash test$' || fail "the app didn't start its crash test"
  for _ in $(seq 20); do
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.5
  done
  kill -0 "$pid" 2>/dev/null && fail "the app didn't crash"
  status=0
  wait "$pid" || status=$?
  [ "$status" -ne 0 ] || fail "the app exited cleanly from its crash test"
  await_pending 1 || fail "Crashpad wrote no minidump in $waiting"
  dump=$(find "$waiting" -name '*.dmp' | head -1)
  head -c 4 "$dump" | grep -q '^MDMP$' || fail "$dump isn't a minidump"
  for _ in $(seq 20); do
    pgrep -f "$procs" > /dev/null || break
    sleep 0.5
  done
  pgrep -f "$app/.*chrome_crashpad_handler" > /dev/null &&
    fail "Crashpad's handler outlived the crash"
  pgrep -f "$procs" > /dev/null && fail "Chromium processes outlived the crash"
  return 0
}
launch() {
  step=0
  BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" "--crash-upload-url=$1" < "$out/drive" \
    > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await_load
}
mkdir -p "$out/crash-home"
import_home="$PWD/$out/crash-home"
! windows || import_home=$(cygpath -w "$import_home")
first_launch() {
  log=$1
  step=0
  rm -f "$saved"
  BROWSER_DRIVE=1 BROWSER_ONBOARDING=light BROWSER_IMPORT_HOME="$import_home" \
    "$browser" "--crash-upload-url=$reports" < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: onboarding started$' || fail "the first launch didn't play the onboarding"
  walk_steps 6 "the first launch: "
  expect '^browser: onboarding help-improve at ' "the last step didn't draw Help improve's switch"
}
start_browsing() {
  send key return
  expect '^browser: onboarding left 6$' "Return didn't leave the last step"
  expect '^browser: onboarding done$' "Return at the last step didn't end the onboarding"
}

first_launch "$out/crash-first.log"
../tools/window-screenshot.sh "$pid" "$out/crash-help-improve.png" || fail "no window to capture"
start_browsing
exec 3>&-
quit

crash "$reports"
bytes=$(wc -c < "$dump" | tr -d ' ')

log="$out/crash-off.log"
launch "$reports"
await '^browser: crash report offered$' || fail "the launch after the crash didn't offer its report"
await "^browser: toast shown $product quit unexpectedly\. \[send, don't send\]\$" ||
  fail "the offer's toast didn't show"
await '^browser: toast settled$' || fail "the offer's toast didn't settle"
../tools/window-screenshot.sh "$pid" "$out/crash-offer.png" || fail "no window to capture"
await '^browser: toast plate .* in [0-9]* [0-9]*$' ||
  fail "the offer's toast didn't say where its plate is"
plate=$(grep '^browser: toast plate' "$log" | tail -1)
set -- $(echo "${plate#browser: toast plate }" | sed 's/ in / /')
[ "$1" -ge 0 ] && [ "$2" -ge 0 ] && [ $(($1 + $3)) -le "$5" ] && [ $(($2 + $4)) -le "$6" ] ||
  fail "the offer's toast runs past its window, which cuts it: $plate"
exec 3>&-
quit
[ -s "$out/collector.log" ] && fail "a report was sent while Send Crash Reports was off"
[ "$(pending)" = 1 ] || fail "the report didn't wait while Send Crash Reports was off"

first_launch "$out/crash-on.log"
send click $(grep '^browser: onboarding help-improve at ' "$log" | tail -1 | cut -d' ' -f5-6)
expect '^browser: onboarding switch slid$' "a click on Help improve's switch didn't turn it"
grep -q '^browser: crash report sent$' "$log" &&
  fail "the report was sent while the step showed, before Start Browsing left it"
start_browsing
await '^browser: crash report sent$' ||
  fail "the report wasn't sent once Start Browsing left the step with Help improve on"
grep -q '^refused' "$out/collector.log" &&
  fail "the collector refused the report: $(cat "$out/collector.log")"
grep -q "^report [0-9]* /api/1/minidump/?sentry_key=check\$" "$out/collector.log" ||
  fail "the collector didn't get the report"
await_pending 0 || fail "the report sent wasn't deleted"
exec 3>&-
quit

crash "$reports"
log="$out/crash-refused.log"
launch "$collector_url/refuse/"
await '^browser: crash report not sent$' || fail "the refused report wasn't tried"
[ "$(pending)" = 1 ] || fail "the refused report didn't wait"
send click $page_point
if [ "$(uname)" != Darwin ] || [ "$active" = 1 ]; then
  send key , cmd
  settings_on_general "⌘, didn't show Settings"
  settings_drew General
  send clickkey $(drawn "toolbar Privacy")
  expect '^browser: settings tab Privacy$' "a click on Privacy didn't show its section"
  settings_drew Privacy
  ../tools/window-screenshot.sh "$pid" "$out/privacy.png" || fail "no window to capture"
  click_in_sight "switch send crash reports"
  expect '^browser: send crash reports off$' "a click on the switch didn't turn crash reports off"
  expect '^browser: crash reports deleted 1$' "turning crash reports off didn't delete the report"
  [ "$(pending)" = 0 ] || fail "the report not sent outlived turning crash reports off"
  turned_off=" Turned off in Settings › Privacy, it deleted that one."
  windows="$out/crash-help-improve.png, $out/crash-offer.png, $out/privacy.png"
else
  echo "skip: crash's Settings switch. Browser wasn't the active app."
  turned_off=
  windows="$out/crash-help-improve.png, $out/crash-offer.png"
fi
exec 3>&-
quit
kill "$collector" 2>/dev/null || true
annotations=$(grep -m1 '^annotations ' "$out/collector.log" | cut -d' ' -f2-)
echo "ok: a new profile's first launch offered crash reports in Help improve at its last step;" \
  "left off there, the crash left a minidump of $bytes bytes, which the next launch offered to" \
  "send and kept, and turned on at a new first launch's step, it was sent as Start Browsing left" \
  "the step and deleted once the collector had it," \
  "with Sentry's field to keep no IP address and annotations naming neither the profile nor the" \
  "home: $annotations." \
  "One the collector refused waited.$turned_off Windows: $windows"
