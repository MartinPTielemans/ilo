# check.sh runs this at 340.

serve
printf '%s' '<title>import ready</title>' > "$out/site/import.html"
log="$out/import.log"
step=0
rules_file="$(dirname "$saved")/Link rules"
rm -f "$saved" "$rules_file"
home="$out/import-home"
rm -rf "$home"
cp -R src/import/fixture "$home"
arc_dir="$home/Library/Application Support/Arc"
if [ "$(uname)" = Darwin ]; then
  arc=1
  chrome="$home/Library/Application Support/Google/Chrome"
  firefox="$home/Library/Application Support/Firefox"
elif windows; then
  arc=1
  store="$home/AppData/Local/Packages/TheBrowserCompany.Arc_ttt1ap7aakyb4/LocalCache/Local"
  mkdir -p "$store"
  mv "$arc_dir" "$store/Arc"
  arc_dir="$store/Arc"
  chrome="$home/AppData/Local/Google/Chrome/User Data"
  firefox="$home/AppData/Roaming/Mozilla/Firefox"
  mkdir -p "$home/AppData/Local/Google/Chrome/Application"
  python3 -I -c '
import ctypes, shutil, struct, sys, zlib
from ctypes import wintypes
size = 256
rows = b"".join(b"\0" + bytes([40, 120, 220, 255]) * size for _ in range(size))
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
# A group of one 256 px icon, 0 being 256, whose image is the PNG.
group = struct.pack("<HHHBBBBHHIH", 0, 1, 1, 0, 0, 0, 0, 1, 32, len(png), 1)
shutil.copyfile(sys.argv[1], sys.argv[2])
kernel = ctypes.WinDLL("kernel32", use_last_error=True)
kernel.BeginUpdateResourceW.restype = wintypes.HANDLE
kernel.BeginUpdateResourceW.argtypes = [wintypes.LPCWSTR, wintypes.BOOL]
kernel.UpdateResourceW.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p,
                                   wintypes.WORD, ctypes.c_char_p, wintypes.DWORD]
kernel.EndUpdateResourceW.argtypes = [wintypes.HANDLE, wintypes.BOOL]
update = kernel.BeginUpdateResourceW(sys.argv[2], True)
ok = bool(update)
ok = ok and kernel.UpdateResourceW(update, 3, 1, 1033, png, len(png))
ok = ok and kernel.UpdateResourceW(update, 14, 1, 1033, group, len(group))
ok = ok and kernel.EndUpdateResourceW(update, False)
sys.exit(0 if ok else "the icon did not go in: %d" % ctypes.get_last_error())
' "$(cygpath -W)\\System32\\whoami.exe" \
    "$(cygpath -w "$home/AppData/Local/Google/Chrome/Application/chrome.exe")" ||
    fail "couldn't make the made-up Chrome's exe"
else
  arc=
  chrome="$home/.config/google-chrome"
  firefox="$home/.mozilla/firefox"
  mkdir -p "$home/.local/share/applications" "$home/.local/share/icons/hicolor/64x64/apps"
  printf '[Desktop Entry]\nName=Chrome\nIcon=google-chrome\n' \
    > "$home/.local/share/applications/google-chrome.desktop"
  python3 -I -c '
import struct, sys, zlib
size = 64
rows = b"".join(b"\0" + bytes([40, 120, 220, 255]) * size for _ in range(size))
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)
' "$home/.local/share/icons/hicolor/64x64/apps/google-chrome.png" || fail "couldn't write the made-up icon"
fi
mkdir -p "$chrome/Default"
printf '%s' '{"profile":{"info_cache":{"Default":{"name":"Me"}}}}' > "$chrome/Local State"
printf '%s' '{}' > "$chrome/Default/Preferences"
cat > "$chrome/Default/Bookmarks" << 'EOF'
{"roots": {
  "bookmark_bar": {"type": "folder", "name": "Bookmarks bar", "children": [
    {"type": "url", "name": "Mail", "url": "https://mail.example.org/"},
    {"type": "url", "name": "", "url": "https://example.org/"}]},
  "other": {"type": "folder", "name": "Other bookmarks", "children": [
    {"type": "url", "name": "Docs", "url": "https://docs.example.org/"}]},
  "synced": {"type": "folder", "name": "Mobile bookmarks", "children": []}}, "version": 1}
EOF
mkdir -p "$chrome/Default/Sessions"
perl -e '
sub cmd { my ($id, $body) = @_; pack("S<C", length($body) + 1, $id) . $body }
sub nav { my ($tab, $index, $url) = @_;
  my $pickle = pack("l<3", $tab, $index, length $url) . $url;
  $pickle .= "\0" x (-length($pickle) % 4);
  $pickle .= pack("l<", 0);
  pack("l<", length $pickle) . $pickle }
print "SNSS", pack("l<", 3), cmd(9, pack("l<2", 1, 0)),
  cmd(0, pack("l<2", 1, 2)), cmd(2, pack("l<2", 2, 0)), cmd(6, nav(2, 0, "https://open.example.org/")),
  cmd(0, pack("l<2", 1, 3)), cmd(2, pack("l<2", 3, 1)), cmd(6, nav(3, 0, "https://mail.example.org/")),
  cmd(255, "")' > "$chrome/Default/Sessions/Session_13400000000000000"
sql() {
  if command -v sqlite3 > /dev/null; then
    sqlite3 "$1" "$2"
  else
    python3 -c 'import sqlite3, sys
db = sqlite3.connect(sys.argv[1])
db.executescript(sys.argv[2])
db.commit()' "$1" "$2"
  fi
}
now=$(( ($(date +%s) + 11644473600) * 1000000 ))
sql "$chrome/Default/History" "
  CREATE TABLE urls(id INTEGER PRIMARY KEY AUTOINCREMENT, url LONGVARCHAR, title LONGVARCHAR,
    visit_count INTEGER DEFAULT 0 NOT NULL, typed_count INTEGER DEFAULT 0 NOT NULL,
    last_visit_time INTEGER NOT NULL, hidden INTEGER DEFAULT 0 NOT NULL);
  INSERT INTO urls(url, title, visit_count, typed_count, last_visit_time) VALUES
    ('https://history-one.example.org/', 'One', 3, 1, $now - 3600000000),
    ('https://history-two.example.org/', 'Two', 1, 0, $now - 7200000000);"
sql "$chrome/Default/Web Data" "
  CREATE TABLE address_type_tokens(guid VARCHAR, type INTEGER, value VARCHAR,
    verification_status INTEGER DEFAULT 0, observations BLOB);
  INSERT INTO address_type_tokens(guid, type, value, verification_status) VALUES
    ('a', 7, 'Check Example', 4), ('a', 33, 'Utrecht', 4), ('a', 36, 'NL', 4);
  CREATE TABLE credit_cards(guid VARCHAR, card_number_encrypted BLOB);
  INSERT INTO credit_cards VALUES ('card', x'763130');"
mkdir -p "$firefox/Profiles/x.default-release"
printf '[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/x.default-release\n' \
  > "$firefox/profiles.ini"
now=$(( $(date +%s) * 1000000 ))
sql "$firefox/Profiles/x.default-release/places.sqlite" "
  CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR,
    visit_count INTEGER DEFAULT 0, hidden INTEGER DEFAULT 0 NOT NULL,
    typed INTEGER DEFAULT 0 NOT NULL, last_visit_date INTEGER, guid TEXT);
  CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER DEFAULT NULL,
    parent INTEGER, position INTEGER, title LONGVARCHAR, guid TEXT);
  INSERT INTO moz_places(id, url, title, visit_count, last_visit_date) VALUES
    (1, 'https://fox-mail.example.org/', 'Mail', 0, NULL),
    (2, 'https://fox-docs.example.org/', 'Docs', 0, NULL),
    (3, 'https://history-three.example.org/', 'Three', 2, $now - 3600000000),
    (4, 'https://history-four.example.org/', 'Four', 1, $now - 7200000000);
  INSERT INTO moz_bookmarks(id, type, fk, parent, position, title, guid) VALUES
    (1, 2, NULL, NULL, 0, '', 'root________'), (2, 2, NULL, 1, 0, 'menu', 'menu________'),
    (3, 2, NULL, 1, 1, 'toolbar', 'toolbar_____'), (4, 1, 1, 3, 0, 'Mail', NULL),
    (5, 1, 2, 2, 0, 'Docs', NULL);"
touch -t 200001010000 "$chrome/Default/History" "$chrome/Default/Preferences"
touch -t 199901010000 "$firefox/Profiles/x.default-release/places.sqlite"
touch "$arc_dir/StorableSidebar.json"
passwords="$out/passwords.csv"
printf '%s\n' 'name,url,username,password,note' \
  'login,https://login.example.test/,check@example.test,made-up-one,' \
  'mail,https://mail.example.test/,check@example.test,made-up-two,' > "$passwords"
bookmarks="$out/bookmarks.html"
printf '%s\n' '<!DOCTYPE NETSCAPE-Bookmark-file-1>' '<TITLE>Bookmarks</TITLE>' \
  '<H1>Bookmarks</H1>' '<DL><p>' '<DT><H3 PERSONAL_TOOLBAR_FOLDER="true">Bookmarks bar</H3>' \
  '<DL><p>' '<DT><A HREF="https://bar.example.test/">Bar &amp; Grill</A>' '</DL><p>' \
  '<DT><H3>Reading</H3>' '<DL><p>' '<DT><A HREF="https://read.example.test/">Read</A>' \
  '</DL><p>' '</DL><p>' > "$bookmarks"
web_data="$profile_dir/Default/Web Data"
[ ! -e "$web_data" ] || sql "$web_data" "DELETE FROM addresses; DELETE FROM address_type_tokens;" ||
  fail "the check's profile kept its addresses"
serve_tls store '<meta charset=utf-8><link rel=icon href="data:,"><title>Check Pinned</title>
<h1>Check Pinned</h1>' chromewebstore.google.com
BROWSER_IMPORT_HOLD=Work BROWSER_IMPORT_HOME="$(native_path "$PWD/$home")" \
  BROWSER_IMPORT_PASSWORDS="$(native_path "$PWD/$passwords")" \
  BROWSER_IMPORT_BOOKMARKS="$(native_path "$PWD/$bookmarks")" BROWSER_DRIVE=1 BROWSER_URL="${site}import.html" \
  "$browser" --extension-mime-request-handling=always-prompt-for-install \
  --host-resolver-rules="$tls_rules" --ignore-certificate-errors-spki-list="$tls_key" < "$out/drive" \
  > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: title [0-9]* import ready$' || fail "the import's page didn't draw"
send click $page_point
if [ "$active" != 1 ]; then
  exec 3>&-
  quit
  echo "skip: import. Browser wasn't the active app, so Settings would ignore the clicks."
  exit 0
fi
first=$(space)
if [ -n "$arc" ]; then
  send key s cmd
  expect '^browser: sidebar hidden$' "⌘S didn't hide the sidebar before the import"
fi
if [ -n "$arc" ]; then found="Arc, Chrome, Firefox"; else found="Chrome, Firefox"; fi
send menu Settings…
expect '^browser: settings shown ' "Settings… didn't show Settings"
click_drawn() {
  local at sight top bottom y by rest
  expect "^browser: settings $1 at " "the import didn't draw $1"
  in_sight "$1" "^browser: drive $step: " || fail "the import didn't draw $1"
  send clickkey $at
}
settings_drew
send clickkey $(drawn "toolbar Sync & Import")
expect '^browser: settings tab Sync & Import$' \
  "a click on Sync & Import didn't show its section"
settings_drew 'Sync & Import'
expect "^browser: import found $found\$" \
  "the import didn't find the fixture's $found, and only them: $(grep 'import found' "$log")"
expect '^browser: import drawn list$' "Settings › Sync & Import didn't draw the import's list"
if [ "$(uname)" = Linux ] || windows; then
  await '^browser: import icons [0-9]* px: Chrome$' ||
    fail "Chrome's row didn't get the made-up icon: $(grep 'import icon' "$log")"
fi
../tools/window-screenshot.sh "$pid" "$out/import-list.png" || fail "no window to capture"
settings_tone() {
  case "$(grep '^browser: settings look ' "$log" | tail -1)" in
    *light) echo light ;;
    *) echo dark ;;
  esac
}
settings_at() {
  for _ in $(seq 100); do
    [ "$(grep '^browser: settings drawn at ' "$log" | tail -1)" = "browser: settings drawn at $1x$2" ] &&
      return 0
    sleep 0.1
  done
  fail "Settings didn't draw at $1 by $2: $(grep '^browser: settings drawn at ' "$log" | tail -1)"
}
settings_shots() {
  for size in "820 660" "720 480"; do
    send resizekey $size
    settings_at $size
    was=$(settings_tone)
    ../tools/window-screenshot.sh "$pid" "$out/import-settings-$1-${size% *}-$was.png" ||
      fail "no window to capture"
    if [ "$was" = light ]; then other=Dark; else other=Light; fi
    send menu "$(cased "Appearance › $other")"
    expect "^browser: settings look $(echo "$other" | tr DL dl)\$" \
      "View › Appearance › $other didn't change Settings' look"
    ../tools/window-screenshot.sh "$pid" "$out/import-settings-$1-${size% *}-$(settings_tone).png" ||
      fail "no window to capture"
    send menu "$(cased 'Appearance › Automatic')"
    expect "^browser: settings look $was\$" \
      "View › Appearance › Automatic didn't give Settings its look back"
  done
  send resizekey 820 660
  settings_at 820 660
}
settings_shots list
if [ -n "$arc" ]; then
  first_found=Arc
  counts='spaces: 2, pinned: 6, folders: 2, link_rules: 6, favorites: 3, bookmarks: 0, bookmark_folders: 0, open_tabs: 1, reading_list: 0, pages: 0, addresses: 0, extensions: 0'
else
  first_found=Chrome
  counts='spaces: 0, pinned: 0, folders: 0, link_rules: 0, favorites: 0, bookmarks: 3, bookmark_folders: 1, open_tabs: 2, reading_list: 0, pages: 2, addresses: 1, extensions: 0'
fi
click_in_sight "import-from $first_found"
expect "^browser: import pick $first_found\$" "Import… on $first_found's row didn't show its choices"
expect '^browser: import drawn pick$' "$first_found's choices didn't draw"
expect "^browser: import read $first_found: Tally { $counts }\$" \
  "picking $first_found didn't read it: $(grep '^browser: import read' "$log" | tail -1)"
settings_shots choose
send key escape
expect '^browser: import escape$' "Esc in $first_found's choices didn't reach the import"
expect '^browser: import drawn list$' "Esc didn't go back from $first_found's choices to the list"
if [ -n "$arc" ]; then
  click_in_sight "import-from Arc"
  expect '^browser: import pick Arc$' "Import… on Arc's row didn't show what comes from it"
  expect '^browser: import drawn pick$' "Arc's choices didn't draw"
  ../tools/window-screenshot.sh "$pid" "$out/import-pick.png" || fail "no window to capture"
  record import-arrival 2
  click_drawn import-go
  go=$step
  expect '^browser: import cards Personal, Work$' "Arc's Spaces didn't come as cards, Personal then Work"
  expect '^browser: import holds space [0-9]* from profile [0-9]*$' "the run didn't hold Work's Space back"
  expect '^browser: import drawn running$' "Arc's cards didn't draw"
  recorded
  ../tools/window-screenshot.sh "$pid" "$out/import-arriving.png" || fail "no window to capture"
  expect '^browser: import from Arc: 2 Spaces, 6 pinned tabs, 1 open tabs, 3 favorites, 0 pages, 0 addresses$' \
    "Import didn't plan Arc's 2 Spaces, 6 pinned tabs, Today tab and 3 favorites"
  expect '^browser: import from Arc: 6 link rules$' "Import didn't plan Arc's 5 link rules and everything else"
  expect '^browser: added profile [0-9]* Work$' "Arc's Work profile didn't come in"
  for _ in 1 2 3; do await '^browser: import stalled: ' && break; done
  expect '^browser: import stalled: Work hasn.t opened' "Work's held profile didn't stall the import"
  expect '^browser: import drawn stalled$' "the stalled import didn't draw"
  send state
  ../tools/window-screenshot.sh "$pid" "$out/import-stalled.png" || fail "no window to capture"
  send key f12 shift
  expect '^browser: import releases 1 Spaces to profile [0-9]*$' "Shift+F12 didn't release Work's Space"
  arc_done='2 Spaces, 6 pinned tabs, 1 open tab, 3 favorites and 6 link rules came in from Arc'
  await "^browser: import done: $arc_done\\.\$" ||
    fail "the import didn't finish once the Work profile loaded"
  t=$(printf '\t')
  rules="rule${t}contains${t}front${t}meet.google.com
rule${t}contains${t}3${t}work.example.com
rule${t}is${t}2${t}https://news.ycombinator.com/
rule${t}contains${t}Little ilo${t}meet.example.com
rule${t}contains${t}front${t}front.example.com
rule${t}is${t}3${t}https://docs.example.com/
otherwise${t}2
seeded${t}meet"
  [ "$(cat "$rules_file" 2>/dev/null)" = "$rules" ] ||
    fail "Arc's link rules didn't come in to its Spaces: $(cat "$rules_file" 2>/dev/null)"
  ../tools/window-screenshot.sh "$pid" "$out/import-done.png" || fail "no window to capture"
  expect "^browser: spaces $first [0-9]* [0-9]*\$" "the import didn't add Arc's two Spaces after the first" "$go"
  expect '^browser: toast shown Added 2 Spaces \[show\]$' \
    "Arc's two Spaces made with the sidebar hidden had no toast" "$go"
  spaces=$(grep '^browser: spaces' "$log" | tail -1)
  personal=$(echo "$spaces" | cut -d' ' -f4)
  work=$(echo "$spaces" | cut -d' ' -f5)
  work_profile=$(sed -n 's/^browser: added profile \([0-9]*\) Work$/\1/p' "$log" | tail -1)
  grep -q "^browser: profiled space $work $work_profile\$" "$log" ||
    fail "Arc's Work Space isn't in the Work profile"
  grep -q "^browser: themed space $personal x=[^ ]* y=[^ ]* colors=3 intensity=0\.600 grain=0\.300 appearance=dark .*texture=dust third=33cc99" "$log" ||
    fail "Arc's Personal theme didn't come in: $(grep "^browser: themed space $personal " "$log" | tail -1)"
  grep -q "^browser: themed space $work x=[^ ]* y=[^ ]* colors=1 [^ ]* grain=0\.000 appearance=automatic .*dark=" "$log" ||
    fail "Arc's Work theme didn't come in with its dark look: $(grep "^browser: themed space $work " "$log" | tail -1)"
  expect '^browser: import drawn done$' "the import's end didn't draw"
  click_drawn import-done
  expect '^browser: import drawn list$' "Done didn't go back to the list"
  click_in_sight "import-from Arc"
  expect '^browser: import pick Arc$' "Import… didn't show Arc's choices again"
  expect '^browser: import drawn pick$' "Arc's choices didn't draw"
  click_drawn import-go
  expect '^browser: import from Arc: 0 Spaces, 0 pinned tabs, 0 open tabs, 0 favorites, 0 pages, 0 addresses$' \
    "the second import would add something again"
  expect '^browser: import from Arc: 0 link rules$' \
    "the second import would add Arc's link rules again"
  expect '^browser: import done: Everything from Arc is here already\.$' "the second import said it added something"
  ../tools/window-screenshot.sh "$pid" "$out/import-again.png" || fail "no window to capture"
  expect '^browser: import drawn done$' "the import's end didn't draw"
  click_drawn import-done
  expect '^browser: import drawn list$' "Done didn't go back to the list"
fi
click_in_sight "import-from Chrome"
expect '^browser: import pick Chrome$' "Import… on Chrome's row didn't show what comes from it"
expect '^browser: import drawn pick$' "Chrome's choices didn't draw"
click_drawn import-go
expect '^browser: import from Chrome: 1 Spaces, 3 pinned tabs, 1 open tabs, 0 favorites, 2 pages, 1 addresses$' \
  "Import didn't plan Chrome's bookmarks, open tab, history and address"
expect '^browser: import cards Chrome$' "Chrome's Space didn't come as a card"
expect '^browser: import \(drawn placed\|done: \)' "Chrome's tabs didn't go in"
../tools/window-screenshot.sh "$pid" "$out/import-placed.png" || fail "no window to capture"
await '^browser: history added 2 to profile [0-9]*$' || fail "the core didn't add Chrome's 2 pages"
await '^browser: addresses added 1 to profile [0-9]*$' || fail "the core didn't add Chrome's address"
expect '^browser: import done: 1 Space, 3 pinned tabs, 1 open tab, 2 pages of history and 1 address came in from Chrome\.$' \
  "the import didn't say what came from Chrome"
../tools/window-screenshot.sh "$pid" "$out/import-chrome.png" || fail "no window to capture"
expect '^browser: import kept Chrome$' "Chrome's import wasn't kept as its last"
expect '^browser: import drawn done$' "the import's end didn't draw"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
../tools/window-screenshot.sh "$pid" "$out/import-again-list.png" || fail "no window to capture"
click_in_sight "import-from Chrome"
expect '^browser: import pick Chrome$' "Import… didn't show Chrome's choices again"
expect '^browser: import drawn pick$' "Chrome's choices didn't draw"
click_drawn import-go
await '^browser: history added 0 to profile [0-9]*$' || fail "the core added Chrome's pages again"
await '^browser: addresses added 0 to profile [0-9]*$' || fail "the core added Chrome's address again"
expect '^browser: import done: Everything from Chrome is here already\.$' \
  "the second import from Chrome said it added something"
expect '^browser: import drawn done$' "the import's end didn't draw"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
click_in_sight "import-from Firefox"
expect '^browser: import pick Firefox$' "Import… on Firefox's row didn't show what comes from it"
expect '^browser: import drawn pick$' "Firefox's choices didn't draw"
click_drawn import-go
expect '^browser: import from Firefox: 1 Spaces, 2 pinned tabs, 0 open tabs, 0 favorites, 2 pages, 0 addresses$' \
  "Import didn't plan Firefox's bookmarks and history"
await '^browser: history added 2 to profile [0-9]*$' || fail "the core didn't add Firefox's 2 pages"
expect '^browser: import done: 1 Space, 2 pinned tabs and 2 pages of history came in from Firefox\.$' \
  "the import didn't say what came from Firefox"
../tools/window-screenshot.sh "$pid" "$out/import-firefox.png" || fail "no window to capture"
expect '^browser: import drawn done$' "the import's end didn't draw"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
click_in_sight "import-from Firefox"
expect '^browser: import pick Firefox$' "Import… didn't show Firefox's choices again"
expect '^browser: import drawn pick$' "Firefox's choices didn't draw"
click_drawn import-go
await '^browser: history added 0 to profile [0-9]*$' || fail "the core added Firefox's pages again"
expect '^browser: import done: Everything from Firefox is here already\.$' \
  "the second import from Firefox said it added something"
expect '^browser: import drawn done$' "the import's end didn't draw"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
click_in_sight "import-bookmarks"
expect '^browser: import bookmarks file bookmarks\.html$' "Choose File… didn't import the bookmarks file"
await '^browser: import done: 1 Space and 2 pinned tabs came in from bookmarks\.html\.$' ||
  fail "the bookmarks file didn't come in: $(grep '^browser: import done' "$log" | tail -1)"
expect '^browser: import drawn done$' "the bookmarks file's end didn't draw"
../tools/window-screenshot.sh "$pid" "$out/import-bookmarks.png" || fail "no window to capture"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
click_in_sight "import-bookmarks"
await '^browser: import done: Everything from bookmarks\.html is here already\.$' ||
  fail "the bookmarks file came in twice: $(grep '^browser: import done' "$log" | tail -1)"
expect '^browser: import drawn done$' "the second bookmarks file's end didn't draw"
rm -f "$bookmarks"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
click_in_sight "import-passwords"
expect '^browser: import passwords$' "Choose File… didn't import the passwords file"
await "^browser: import done: 2 passwords came in${arc:+ to Default} from passwords\\.csv\\.\$" ||
  fail "the import didn't say the file's 2 passwords came in: $(grep '^browser: import done' "$log" | tail -1)"
../tools/window-screenshot.sh "$pid" "$out/import-passwords.png" || fail "no window to capture"
[ -e "$passwords" ] || fail "the import deleted the passwords file before the user asked"
expect '^browser: import drawn done with file$' "the import's end didn't draw with Delete File"
click_in_sight "import-delete"
expect '^browser: import deleted the passwords file$' "Delete File didn't delete the passwords file"
expect '^browser: import drawn done$' "the import's end didn't draw again without Delete File"
[ ! -e "$passwords" ] || fail "the passwords file is still there after Delete File"
printf '%s\n' 'url,username,password' \
  'https://login.example.test/,check@example.test,made-up-changed' \
  'https://new.example.test/,new@example.test,made-up-three' > "$passwords"
click_drawn import-done
expect '^browser: import drawn list$' "Done didn't go back to the list"
click_in_sight "import-passwords"
expect '^browser: import passwords$' "Choose File… didn't import the second passwords file"
await "^browser: import done: 1 password came in${arc:+ to Default} from passwords\.csv\. 1 conflicted with a saved password, which was kept\.\$" ||
  fail "the import didn't say 1 came in and 1 conflicted: $(grep '^browser: import done' "$log" | tail -1)"
../tools/window-screenshot.sh "$pid" "$out/import-passwords-conflict.png" || fail "no window to capture"
rm -f "$passwords"
send clickkey $(drawn "toolbar Passwords")
expect '^browser: settings tab Passwords$' "a click on Passwords didn't show its section"
settings_drew Passwords
await '^browser: passwords [0-9]*: login\.example\.test check@example\.test, mail\.example\.test check@example\.test, new\.example\.test new@example\.test$' ||
  fail "Settings didn't list the imported logins: $(grep '^browser: passwords [0-9]*:' "$log" | tail -1)"
send menu Import from Other Browsers…
expect '^browser: settings tab Sync & Import$' \
  "Import from Other Browsers… didn't show Settings' Sync & Import"
settings_drew 'Sync & Import'
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
if [ -n "$arc" ]; then
  send key s cmd
  expect '^browser: sidebar shown$' "⌘S didn't bring the sidebar back after the import"
  send key 2 ctrl
  expect "^browser: space $personal in " "⌃2 didn't show Arc's Personal Space"
  expect '^browser: pinned [0-9]*\( [0-9]*\)\{6\}$' \
    "Personal's pinned tabs and folders aren't the 7 rows Arc's are: $(pinned)"
  expect '^browser: splits [0-9][0-9]*+[0-9][0-9]*$' \
    "Arc's split view of b and c didn't come in as one: $(grep '^browser: splits' "$log" | tail -1)"
  expect '^browser: today [0-9][0-9]*$' \
    "Personal's Today tab didn't come in from Arc: $(grep '^browser: today' "$log" | tail -1)"
  ../tools/window-screenshot.sh "$pid" "$out/import-personal.png" || fail "no window to capture"
  send key n cmd
  expect '^browser: window opened [0-9]' "⌘N didn't open a second window"
  opened=$(sed -n 's/^browser: window opened \([0-9]*\)$/\1/p' "$log" | tail -1)
  new_window_bar
  send window "$(grep -c '^browser: window opened ' "$log")"
  send resize 640 400
  ../tools/window-screenshot.sh "$pid" "$out/import-personal-inactive.png" all ||
    fail "no window to capture"
  send key w cmd shift
  expect "^browser: window closed $opened\$" "⇧⌘W didn't close the second window"
  send window 1
fi
if [ "$(uname)" = Darwin ]; then
  brave="$home/Library/Application Support/BraveSoftware/Brave-Browser"
elif windows; then
  brave="$home/AppData/Local/BraveSoftware/Brave-Browser/User Data"
else
  brave="$home/.config/BraveSoftware/Brave-Browser"
fi
mkdir -p "$brave/Default"
printf '%s' '{"profile":{"info_cache":{"Default":{"name":"Brave Me"}}}}' > "$brave/Local State"
cat > "$brave/Default/Bookmarks" << 'JSON'
{"roots": {
  "bookmark_bar": {"type": "folder", "name": "Bookmarks bar", "children": [
    {"type": "url", "name": "Mail", "url": "https://brave-mail.example.org/"},
    {"type": "folder", "name": "Reading", "children": [
      {"type": "url", "name": "Read", "url": "https://brave-read.example.org/"}]}]},
  "other": {"type": "folder", "name": "Other bookmarks", "children": [
    {"type": "url", "name": "Docs", "url": "https://brave-docs.example.org/"}]},
  "synced": {"type": "folder", "name": "Mobile bookmarks", "children": []}}, "version": 1}
JSON
pinned_src="$out/pinned-extension"
rm -rf "$pinned_src"
mkdir -p "$pinned_src/source"
printf '%s' '{"manifest_version": 3, "name": "Check Pinned", "version": "1",
 "action": {"default_title": "Check Pinned"}}' > "$pinned_src/source/manifest.json"
pinned_id=$(python3 -I -c '
import hashlib, io, os, struct, subprocess, sys, zipfile

source, crx = sys.argv[1], sys.argv[2]
key = os.path.join(os.path.dirname(source), "key.pem")
subprocess.run(["openssl", "genrsa", "-out", key, "2048"], check=True, capture_output=True)
public = subprocess.run(["openssl", "rsa", "-in", key, "-pubout", "-outform", "DER"],
                        check=True, capture_output=True).stdout
archive = io.BytesIO()
with zipfile.ZipFile(archive, "w") as z:
    for name in sorted(os.listdir(source)):
        z.write(os.path.join(source, name), name)
archive = archive.getvalue()

# A length-delimited protobuf field.
def field(number, data):
    out = b""
    for value in (number << 3 | 2, len(data)):
        while value > 0x7f:
            out += bytes([value & 0x7f | 0x80])
            value >>= 7
        out += bytes([value])
    return out + data

# CRX3 (components/crx_file/crx3.proto): the key, and its signature of the id and the zip.
crx_id = hashlib.sha256(public).digest()[:16]
signed = field(1, crx_id)
signature = subprocess.run(
    ["openssl", "dgst", "-sha256", "-sign", key], check=True, capture_output=True,
    input=b"CRX3 SignedData\x00" + struct.pack("<I", len(signed)) + signed + archive).stdout
header = field(2, field(1, public) + field(2, signature)) + field(10000, signed)
with open(crx, "wb") as f:
    f.write(b"Cr24" + struct.pack("<II", 3, len(header)) + header + archive)
print("".join(chr(ord("a") + int(c, 16)) for c in crx_id.hex()))
' "$pinned_src/source" "$out/site/pinned.crx") || fail "couldn't make the pinned extension's .crx"
printf '{"extensions": {"pinned_extensions": ["%s"]}}' "$pinned_id" > "$brave/Default/Preferences"
store_manifest() {
  mkdir -p "$brave/Default/Extensions/$1/1_0"
  printf '{"manifest_version": 3, "name": "%s", "version": "1", "update_url": "%s"}' "$2" \
    "https://clients2.google.com/service/update2/crx" > "$brave/Default/Extensions/$1/1_0/manifest.json"
}
store_manifest "$pinned_id" "Check Pinned"
store_manifest cjpalhdlnbpafiamejdnhcphjbkeiagm "uBlock Origin"
send menu Import from Other Browsers…
expect '^browser: settings shown ' "Import from Other Browsers… didn't show Settings again"
settings_drew 'Sync & Import'
send clickkey $(drawn "toolbar Passwords")
expect '^browser: settings tab Passwords$' "a click on Passwords didn't show its section"
settings_drew Passwords
send clickkey $(drawn "toolbar Sync & Import")
expect '^browser: settings tab Sync & Import$' "a click on Sync & Import didn't show its section"
settings_drew 'Sync & Import'
expect '^browser: import found .*Brave' "Settings didn't find the made-up Brave once it showed again"
click_in_sight "import-from Brave"
expect '^browser: import pick Brave$' "Import… on Brave's row didn't show its choices"
expect '^browser: import read Brave: ' "picking Brave didn't read it"
click_in_sight "import-choose-folders"
expect '^browser: import folders .*Other bookmarks' "Choose folders didn't list Brave's folders"
send state
../tools/window-screenshot.sh "$pid" "$out/import-folders.png" || fail "no window to capture"
click_in_sight "import-folder Reading"
expect '^browser: import leaves out Reading$' "a click didn't untick Reading"
click_in_sight "import-choose-folders"
click_drawn import-go
expect '^browser: import from Brave: 1 Spaces, 2 pinned tabs, 0 open tabs, 0 favorites, 0 pages, 0 addresses$' \
  "the import didn't leave the unticked folder out: $(grep '^browser: import from Brave' "$log" | tail -1)"
expect "^browser: import lists extensions .*$pinned_id" "Brave's import didn't list its extension"
await '^browser: import done: .* from Brave' || fail "Brave's import didn't end"
expect '^browser: import drawn done$' "Brave's import's end didn't draw"
send state
../tools/window-screenshot.sh "$pid" "$out/import-extensions.png" || fail "no window to capture"
click_in_sight "import-add-extension $pinned_id"
expect "^browser: import add extension $pinned_id\$" "Add… didn't take the extension off the list"
store="https://chromewebstore.google.com/detail/$pinned_id"
expect "^browser: loaded [0-9]* $store\$" "Add… didn't load the extension's Web Store page"
grep -qxF "store: GET $store" "$out/store-tls.log" ||
  fail "the Web Store page didn't come from the run's server: $(grep -v '^store: ' "$out/store-tls.log" | tail -3)"
send key w cmd
expect '^browser: settings hidden$' "⌘W didn't hide Settings"
go_from_bar "${site}pinned.crx"
expect '^browser: dialog shown Add "Check Pinned"?$' "the .crx didn't ask to add Check Pinned"
expect '^browser: dialog takes input$' "the install dialog never took input"
send key return
expect '^browser: dialog confirmed$' "return didn't add Check Pinned"
await "^browser: extension $pinned_id pinned as it was in the browser imported from\$" ||
  fail "the extension Brave pinned wasn't pinned once it came in"
../tools/window-screenshot.sh "$pid" "$out/import-pinned-extension.png" || fail "no window to capture"
placed=
for file in check/import/*.sh; do
  [ -e "$file" ] || continue
  why=$(sh -n "$file" 2>&1) || fail "$file doesn't parse: $why"
  name=${file##*/} sidebar_source= sidebar_space= sidebar_skip=
  name=${name%.sh}
  . "./$file"
  if [ -z "$sidebar_source" ]; then
    echo "skip: import's $name step. ${sidebar_skip:-$file placed nothing on this system.}"
    continue
  fi
  placed="${placed:+$placed, }$sidebar_source"
  send menu Import from Other Browsers…
  expect '^browser: settings shown ' "Import from Other Browsers… didn't show Settings for $sidebar_source"
  settings_drew 'Sync & Import'
  send clickkey $(drawn "toolbar Passwords")
  expect '^browser: settings tab Passwords$' "a click on Passwords didn't show its section"
  settings_drew Passwords
  send clickkey $(drawn "toolbar Sync & Import")
  expect '^browser: settings tab Sync & Import$' "a click on Sync & Import didn't show its section"
  settings_drew 'Sync & Import'
  expect "^browser: import found .*$sidebar_source" \
    "Settings didn't find the made-up $sidebar_source $file placed: $(grep 'import found' "$log" | tail -1)"
  click_in_sight "import-from $sidebar_source"
  expect "^browser: import pick $sidebar_source\$" "Import… on $sidebar_source's row didn't show its choices"
  expect '^browser: import drawn pick$' "$sidebar_source's choices didn't draw"
  expect "^browser: import read $sidebar_source: Tally { spaces: [1-9]" \
    "picking $sidebar_source read no Spaces from its sidebar: $(grep '^browser: import read' "$log" | tail -1)"
  click_drawn import-go
  expect "^browser: import cards \\(.*, \\)\\{0,1\\}$sidebar_space\\(, .*\\)\\{0,1\\}\$" \
    "$sidebar_source's Space $sidebar_space didn't come as a card: $(grep '^browser: import cards' "$log" | tail -1)"
  await "^browser: import done: .* from $sidebar_source\\.\$" || fail "$sidebar_source's import didn't end"
  expect '^browser: import drawn done$' "$sidebar_source's import's end didn't draw"
  ../tools/window-screenshot.sh "$pid" "$out/import-$name.png" || fail "no window to capture"
  send key w cmd
  expect '^browser: settings hidden$' "⌘W didn't hide Settings after $sidebar_source's import"
done
if [ "$(uname)" = Darwin ]; then
  safari="$home/Library/Safari"
  mkdir -p "$safari"
  leaf() {
    printf '<dict><key>WebBookmarkType</key><string>WebBookmarkTypeLeaf</string>'
    printf '<key>URLString</key><string>%s</string>' "$1"
    printf '<key>URIDictionary</key><dict><key>title</key><string>%s</string></dict></dict>' "$2"
  }
  list() {
    printf '<dict><key>WebBookmarkType</key><string>WebBookmarkTypeList</string>'
    printf '<key>Title</key><string>%s</string><key>Children</key><array>%s</array></dict>' "$1" "$2"
  }
  {
    printf '<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict>'
    printf '<key>WebBookmarkType</key><string>WebBookmarkTypeList</string><key>Children</key><array>'
    list BookmarksBar "$(leaf https://safari-bar.example.org/ Bar)"
    list BookmarksMenu "$(leaf https://safari-menu.example.org/ Menu)"
    list com.apple.ReadingList "$(leaf https://safari-read.example.org/ Read)"
    printf '</array></dict></plist>\n'
  } > "$safari/Bookmarks.plist"
  now=$(( $(date +%s) - 978307200 ))
  sql "$safari/History.db" "
    CREATE TABLE history_items(id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE,
      visit_count INTEGER NOT NULL);
    CREATE TABLE history_visits(id INTEGER PRIMARY KEY, history_item INTEGER NOT NULL,
      visit_time REAL NOT NULL, title TEXT);
    INSERT INTO history_items(id, url, visit_count) VALUES
      (1, 'https://history-five.example.org/', 2), (2, 'https://history-six.example.org/', 1);
    INSERT INTO history_visits(history_item, visit_time, title) VALUES
      (1, $now - 3600, 'Five'), (2, $now - 7200, 'Six');"
  chmod 000 "$safari/Bookmarks.plist"
  trap 'cleanup; chmod 644 "$safari/Bookmarks.plist" 2> /dev/null || true' EXIT
  send menu Import from Other Browsers…
  expect '^browser: settings shown ' "Import from Other Browsers… didn't show Settings for Safari"
  settings_drew 'Sync & Import'
  send clickkey $(drawn "toolbar Passwords")
  expect '^browser: settings tab Passwords$' "a click on Passwords didn't show its section"
  settings_drew Passwords
  send clickkey $(drawn "toolbar Sync & Import")
  expect '^browser: settings tab Sync & Import$' "a click on Sync & Import didn't show its section"
  settings_drew 'Sync & Import'
  expect '^browser: import found .*Safari' "Settings didn't find the made-up Safari once it showed again"
  click_in_sight "import-from Safari"
  expect '^browser: import pick Safari$' "Import… on Safari's row didn't show its choices"
  expect '^browser: import from Safari needs full disk access$' \
    "Safari's files kept from the app didn't ask for Full Disk Access"
  ../tools/window-screenshot.sh "$pid" "$out/import-safari-access.png" || fail "no window to capture"
  click_in_sight "import-full-disk-access"
  expect '^browser: open full disk access$' "Open System Settings didn't ask for System Settings' list"
  send active
  expect '^browser: import from Safari still needs full disk access$' \
    "back in the app without access, the import didn't say it still waits"
  ../tools/window-screenshot.sh "$pid" "$out/import-safari-still.png" || fail "no window to capture"
  chmod 644 "$safari/Bookmarks.plist"
  trap cleanup EXIT
  send active
  expect '^browser: import read Safari: ' "back in the app with access, the import didn't read Safari"
  expect '^browser: import drawn pick$' "Safari's choices didn't draw once it was read"
  click_in_sight "import-go"
  expect '^browser: import from Safari: 1 Spaces, 3 pinned tabs, 0 open tabs, 0 favorites, 2 pages, 0 addresses$' \
    "Import didn't plan Safari's bookmarks, Reading List and history"
  await '^browser: history added 2 to profile [0-9]*$' || fail "the core didn't add Safari's 2 pages"
  expect '^browser: import done: 1 Space, 3 pinned tabs and 2 pages of history came in from Safari\.$' \
    "the import didn't say what came from Safari"
  ../tools/window-screenshot.sh "$pid" "$out/import-safari.png" || fail "no window to capture"
  expect '^browser: import drawn done$' "Safari's import's end didn't draw"
  click_drawn import-done
  expect '^browser: import drawn list$' "Done didn't go back to the list"
  click_in_sight "import-from Safari"
  expect '^browser: import pick Safari$' "Import… didn't show Safari's choices again"
  expect '^browser: import drawn pick$' "Safari's choices didn't draw"
  click_drawn import-go
  await '^browser: history added 0 to profile [0-9]*$' || fail "the core added Safari's pages again"
  expect '^browser: import done: Everything from Safari is here already\.$' \
    "the second import from Safari said it added something"
else
  echo "skip: importing from Safari, with Full Disk Access: Safari is the Mac's."
fi
quit
kill "$tls" 2> /dev/null || true
tls= tls_port=
[ -n "$arc" ] || echo "skip: import's Arc steps. Arc has no Linux build, so it's never found there."
echo "ok: Settings › Import finds the fixture's Arc, Chrome and Firefox. From Arc come its Spaces,"
echo "  one in a new profile, their pinned tabs and folders, Personal's Today tab, and its favorites; from"
echo "  Chrome and Firefox their bookmarks as a Space and their history, with Chrome's open tab and address; and"
echo "  a second import of each adds nothing."
echo "  A bookmarks file comes in as a Space named Bookmarks, and a second time adds nothing."
echo "  A passwords file comes in, says how many, and is deleted when asked; a second one says its"
echo "  changed login conflicted and kept the saved one; Settings' Passwords tab lists the three,"
echo "  and the app menu's Import from Other Browsers… shows Import again."
echo "  Add… on an imported extension loads its Web Store page, from the run's own server."
[ "$(uname)" != Darwin ] || echo "  Safari waits for Full Disk Access, then its bookmarks, Reading List and history come in, once."
echo "  With the sidebar hidden, Arc's two Spaces say so in a toast."
[ -z "$placed" ] ||
  echo "  From $placed come their Spaces, the one each names among them (check/import/)."
echo "  Settings' list and $first_found's choices, under Import › $first_found, at 820 by 660 and"
echo "  720 by 480, dark and light, and Esc goes back from the choices to the list."
echo "  Windows: $out/import-settings-{list,choose}-{820,720}-{dark,light}.png,"
echo "  $out/import-arriving.png and import-stalled.png (with Arc), $out/import-placed.png,"
echo "  $out/import-folders.png, $out/import-extensions.png, $out/import-pinned-extension.png (not on Windows),"
echo "  $out/import-again-list.png, $out/import-list.png, $out/import-pick.png, $out/import-done.png,"
echo "  $out/import-again.png, $out/import-chrome.png, $out/import-firefox.png,"
echo "  $out/import-bookmarks.png, $out/import-passwords.png,"
echo "  $out/import-passwords-conflict.png, $out/import-personal.png,"
echo "  and on the Mac $out/import-safari-access.png, import-safari-still.png and import-safari.png"
