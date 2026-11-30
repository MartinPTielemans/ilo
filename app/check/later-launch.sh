# check.sh runs this at 680.

if [ "$(uname)" != Linux ] || [ -n "${WAYLAND_DISPLAY:-}" ]; then
  echo "skip: later-launch. A lock left on the keyboard is the X server's."
else
  rm -f "$saved"
  log="$out/later-launch-1.log"
  step=0
  BROWSER_DRIVE=1 "$browser" < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: window opened [0-9]' || fail "the first launch opened no window"
  send key l cmd
  quit

  log="$out/later-launch-2.log"
  step=0
  BROWSER_DRIVE=1 "$browser" < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await '^browser: window opened [0-9]' || fail "the second launch opened no window"
  send menu Settings…
  expect '^browser: settings shown ' "Settings… didn't show Settings"
  settings_drew
  send clickkey $(drawn "search")
  send type zoom
  expect '^browser: settings search "zoom" finds ' \
    "the search typed in the second launch didn't take its keys"
  quit
  echo "ok: later-launch: keys typed in a later launch reach the UI as typed"
fi
