# check.sh runs this at 735, only when named.

if [ ! -f ../core/live_folder.cc ] || ! engine_has ../core/live_folder.cc ../core/live_folder_rule.cc; then
  echo "skip all: live-folder-site. This tree or the engine linked has no Live Folder fetch yet (core/live_folder.cc)."
  exit 0
fi
command -v curl > /dev/null || fail "curl isn't installed, so a failed answer can't be told from GitHub being down"
page='data:text/html,<title>ready</title>'
log="$out/live-folder-site.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="$page" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the page didn't draw"
post rightclick $(row 3)
expect "^browser: menu shown .*$(cased 'Live Folders › GitHub Pull Requests')" \
  "the Space's menu didn't offer Live Folders › GitHub Pull Requests"
send choose "$(cased 'GitHub Pull Requests')"
expect '^browser: live folder [0-9]* fetch on Made$' "making the Live Folder didn't ask for its lists"
folder=$(grep '^browser: live folder [0-9]* fetch on Made$' "$log" | tail -1 | cut -d' ' -f4)
answer=hung
if await "^browser: live folder $folder answered "; then
  answer=$(grep "^browser: live folder $folder answered " "$log" | head -1 | sed 's/.* answered //')
fi
../tools/window-screenshot.sh "$pid" "$out/live-folder-site.png" || fail "no window to capture"
if [ "$answer" = "signed out" ]; then
  asks=$(grep -c "^browser: live folder $folder fetch on " "$log")
  # The core's two minutes, and 10 s more.
  sleep 130
  again=$(grep "^browser: live folder $folder fetch on " "$log" | tail -n +$((asks + 1)) | head -3)
  [ -z "$again" ] || fail "the idle app asked for the folder's lists again: $again"
  echo "ok: the idle app asked nothing for its Live Folder in 130 s"
fi
exec 3>&-
quit
if [ "$answer" != "signed out" ]; then
  for whose in review-requested author; do
    url="https://github.com/search?q=is%3Apr+is%3Aopen+archived%3Afalse+$whose%3A%40me+sort%3Aupdated-desc&type=pullrequests"
    code=$(curl -sS -o /dev/null -w '%{http_code}' --max-time 20 -H 'Accept: application/json' "$url" \
      2> "$out/live-folder-site-curl.txt") && sent=0 || sent=$?
    case "$sent:$code" in
      6:* | 7:* | 28:* | 0:429 | 0:5??)
        echo "skip all: live-folder-site. GitHub didn't answer its search: the folder's fetch $answer, and curl of the $whose list got exit $sent, HTTP $code (429 is its rate limit)."
        exit 0
        ;;
      0:*) ;;
      *) fail "the folder's fetch $answer, and curl of the $whose list failed with exit $sent, which isn't GitHub down or rate-limiting: $(cat "$out/live-folder-site-curl.txt")" ;;
    esac
  done
fi
[ "$answer" = "signed out" ] ||
  fail "GitHub's answer to a signed-out profile read as \"$answer\", not signed out, while GitHub answered curl: the site's answer may have changed shape. Window: $out/live-folder-site.png"
echo "ok: GitHub answered a new profile's Live Folder, read as signed out. Window: $out/live-folder-site.png"
