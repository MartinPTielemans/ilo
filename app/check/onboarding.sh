# check.sh runs this at 360.

launch_new() {
  log="$out/onboarding-$1.log"
  step=0
  rm -f "$saved" "$profile_dir/Account"
  BROWSER_DRIVE=1 BROWSER_ONBOARDING=$1 "$browser" --daily-count-url=http://127.0.0.1:9/v1/daily \
    < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: first frame at ' || fail "$1: the browser window didn't draw"
}

launch_new light
await '^browser: onboarding window opened$' || fail "light: a new profile didn't open the onboarding"
grep -q '^browser: onboarding window couldn.t open' "$log" &&
  fail "light: $(grep '^browser: onboarding window couldn.t open' "$log")"
await '^browser: ui2 shell opened$' || fail "light: the browser window behind the onboarding didn't open"
front=
for _ in $(seq 20); do
  send front
  front=$(grep '^browser: front ' "$log" | tail -1)
  case "$front" in *", key GPUIWindow "*) break ;; esac
  sleep 0.1
done
case "$front" in
*", key GPUIWindow "*) ;;
*) fail "light: the onboarding's window didn't take the keyboard: $front" ;;
esac
../tools/window-screenshot.sh "$pid" "$out/onboarding-light.png" all || fail "no window to capture"
exec 3>&-
quit

launch_new skip
sleep 2 # the window the onboarding would open in, as it opened in light
send state
! grep -q '^browser: onboarding window opened$' "$log" ||
  fail "skip: BROWSER_ONBOARDING=skip still opened the onboarding"
exec 3>&-
quit

echo "ok: a new profile opens the onboarding window in front with the keyboard, the browser window" \
  "behind it, and BROWSER_ONBOARDING=skip leaves it closed. Window: $out/onboarding-light.png"
