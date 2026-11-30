# check.sh runs this at 670.

page='data:text/html;charset=utf-8,<title>ready</title>
<body style="margin:0;height:100vh;background:linear-gradient(%23d9e2e6,%23f3f5f6)">'
shots=
for kind in arrange point long; do
  log="$out/foot-bar-$kind.log"
  rm -f "$saved" "$launch_frame"
  BROWSER_FOOT_BAR=$kind BROWSER_URL="$page" "$browser" < /dev/null > "$log" 2>&1 &
  pid=$!
  await_load
  await '^browser: foot bar shown over [0-9]*$' || fail "the foot bar wasn't shown ($kind)"
  await '^browser: foot bar drawn over [0-9]*$' || fail "the foot bar didn't draw ($kind)"
  ../tools/window-screenshot.sh "$pid" "$out/foot-bar-$kind.png" || fail "no window to capture"
  shots="$shots $out/foot-bar-$kind.png"
  quit
done
echo "ok: the foot bar showed and drew over the page with one line, two, and a long question." \
  "Windows:$shots"
