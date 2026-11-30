# check.sh runs this at 285.

serve
printf '%s' '<title>loading</title>
<a id=link href="copy-link.txt" style="position:fixed;inset:0;display:flex;align-items:center;
  justify-content:center;background:#2563eb;color:#fff;font:32px sans-serif;text-decoration:none"
  >Download</a>
<script>
requestAnimationFrame(() => setTimeout(() => document.title = "ready"));
link.onclick = e => e.preventDefault();
onkeydown = e => {
  if (e.key == "s") {
    link.href = "copy-link-selected.txt";
    getSelection().selectAllChildren(link);
    document.title = "selected " + getSelection();
  }
};
</script>' > "$out/site/copy-link.html"
log="$out/page-menu.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL="${site}copy-link.html" "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* ready$' || fail "the link's page didn't draw"
send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: a page's menu. Browser wasn't the active app, so the page ignored the click."
  exit 0
fi
if windows || [ "$(uname)" = Linux ]; then
  copy='Copy link address'
else
  copy='Copy Link Address'
fi
copy_link() {
  post rightclick $page_point
  expect "^browser: menu shown .*$copy" \
    "a right-click on the link didn't show $copy: $(grep '^browser: menu shown' "$log" | tail -1)"
  send choose "$copy"
  expect "^browser: menu chose $copy\$" "the link's menu didn't choose $copy"
  if [ "$(uname)" = Linux ] && [ -n "${WAYLAND_DISPLAY:-}" ]; then
    clipboard_holds "$1" || fail "$copy didn't put $1 on the clipboard"
  else
    send pasteboard
    logged "^browser: pasteboard text $1\$" ||
      fail "$copy put \"$(sed -n 's/^browser: pasteboard text //p' "$log" | tail -1)\" on the clipboard, not $1"
  fi
}
copy_link "${site}copy-link.txt"
send click $page_point
send key s
expect '^browser: title [0-9]* selected Download$' "s didn't select the link's text"
copy_link "${site}copy-link-selected.txt"
exec 3>&-
quit
echo "ok: Copy Link Address in a link's menu puts its address on the clipboard, with the link's text selected and without, and the browser goes on."
