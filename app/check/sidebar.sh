# check.sh runs this at 665.
if [ "$(uname)" != Darwin ]; then
  echo "skip: sidebar: the page's native view that could cover the edge is the Mac's."
else
  page='data:text/html;charset=utf-8,<title>ready</title><body style="margin:0;height:100vh;background:%23e8edf0">'
  log="$out/sidebar.log"
  step=0
  BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
  pid=$!
  exec 3> "$out/drive"
  await_load
  edge_hit() {
    send cursor "$2" 300
    expect '^browser: cursor ' "the driver didn't read the edge ($1)"
    last=$(grep '^browser: cursor ' "$log" | tail -1)
    case "$last" in
      *" over GPUIView" | *" over AccessKitSubclassOfGPUIView") echo "$1: $last" >> "$out/sidebar.txt" ;;
      *) fail "the sidebar's edge isn't GPUI's view ($1): $last" ;;
    esac
  }
  edge_asks() {
    send cursor "$2" 300
    expect '^browser: cursor ' "the driver didn't read the edge ($1)"
    asked=$(grep '^browser: cursor style ' "$log" | tail -1)
    echo "$1: $asked" >> "$out/sidebar.txt"
    case "$asked" in
      "browser: cursor style ResizeLeftRight applied") ;;
      "browser: cursor style ResizeLeftRight dropped")
        fail "GPUI asked for the resize arrows on the sidebar's edge ($1) but the platform dropped it, as the key window isn't GPUI's: $asked" ;;
      *) fail "GPUI didn't ask for the resize arrows on the sidebar's edge ($1): ${asked:-no cursor style asked}" ;;
    esac
  }
  : > "$out/sidebar.txt"
  edge_hit "left, the keyboard in the UI" 223
  edge_asks "left, the keyboard in the UI" 223
  send click 700 300
  edge_hit "left, the page has the keyboard" 223
  edge_asks "left, the page has the keyboard" 223
  asks_before=$(grep -c '^browser: cursor style ' "$log")
  reads_before=$(grep -c '^browser: cursor [^s]' "$log")
  send cursor 700 300
  expect '^browser: cursor .* over ' "the driver didn't read the page"
  tries=0
  while [ "$(grep -c '^browser: cursor [^s]' "$log")" = "$reads_before" ] && [ $tries -lt 50 ]; do
    tries=$((tries + 1))
    sleep 0.1
  done
  [ "$tries" -lt 50 ] || fail "the driver didn't read the page's view"
  case "$(grep '^browser: cursor [^s]' "$log" | tail -1)" in
    *" over GPUIView" | *" over AccessKitSubclassOfGPUIView")
      fail "the page's view isn't what's under the pointer in the page" ;;
  esac
  applied=$(grep '^browser: cursor style ' "$log" | tail -n +$((asks_before + 1)) | grep ' applied$' || true)
  [ -z "$applied" ] || fail "GPUI applied a cursor style with the pointer over the page: $applied"
  send key t cmd
  expect '^browser: command bar shown$' "⌘T didn't open the command bar"
  send type move sidebar
  expect '^browser: command bar commands "move sidebar": Move Sidebar to the Right$' \
    "the command bar didn't list only Move Sidebar to the Right"
  send key return
  expect '^browser: sidebar on the right$' "Move Sidebar to the Right didn't move it"
  edge_hit "right" -223
  edge_asks "right" -223
  quit
  echo "ok: the sidebar's edge is GPUI's view on the left, with the page focused, and on the right: $out/sidebar.txt"
fi
