# check.sh runs this at 665.
if [ "$(uname)" != Darwin ]; then
  echo "skip: sidebar: the rail's reveal over the page's native view is the Mac's."
else
  page='data:text/html;charset=utf-8,<title>ready</title><body style="margin:0;height:100vh;background:%23e8edf0">'
  log="$out/sidebar.log"
  step=0
  BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await_load
  send click 700 300
  await '^browser: ui2 rail at ' || fail "the rail never placed itself"
  rail() { grep '^browser: ui2 rail at ' "$log" | tail -1 | sed 's/.* //'; }
  hidden=$(rail)
  : > "$out/sidebar.txt"
  send move 2 300
  for _ in $(seq 50); do
    [ "$(rail)" != "$hidden" ] && break
    send move 3 300
    sleep 0.1
  done
  shown=$(rail)
  [ "$shown" != "$hidden" ] || fail "the pointer at the window's left edge didn't reveal the rail (at $hidden)"
  echo "revealed: $hidden to $shown" >> "$out/sidebar.txt"
  send cursor 40 300
  expect '^browser: cursor ' "the driver didn't read the rail"
  over=$(grep '^browser: cursor [^s]' "$log" | tail -1)
  echo "rail: $over" >> "$out/sidebar.txt"
  case "$over" in
  *" over GPUIView" | *" over AccessKitSubclassOfGPUIView") ;;
  *) fail "the revealed rail isn't GPUI's view under the pointer: $over" ;;
  esac
  ../tools/window-screenshot.sh "$pid" "$out/sidebar.png" || fail "no window to capture"
  send move 900 300
  for _ in $(seq 50); do
    [ "$(rail)" = "$hidden" ] && break
    send move 901 300
    sleep 0.1
  done
  [ "$(rail)" = "$hidden" ] || fail "the rail stayed out with the pointer over the page (at $(rail))"
  send cursor 700 300
  expect '^browser: cursor .* over ' "the driver didn't read the page"
  case "$(grep '^browser: cursor [^s]' "$log" | tail -1)" in
  *" over GPUIView" | *" over AccessKitSubclassOfGPUIView")
    fail "the page's view isn't what's under the pointer in the page" ;;
  esac
  exec 3>&-
  quit
  echo "ok: the rail reveals at the left edge as GPUI's view and hides over the page: $out/sidebar.txt," \
    "$out/sidebar.png"
fi
