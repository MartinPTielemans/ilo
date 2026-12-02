# check.sh runs this at 440.

if [ -z "${ILO_SERVER:-}" ]; then
  echo "skip: sync-account. It needs ILO_SERVER, an ilo-server built from its repo, to sign in to."
  return 0
fi
log="$out/sync-account.log"
cdp_log="$out/sync-account-cdp.log"
netlog="$out/sync-account-net.json"
step=0
rm -f "$saved" "$launch_frame" "$profile_dir/Account" "$netlog"
sync_faults=
if engine_has ../core/sync_trouble.cc ../core/sync.cc; then
  sync_faults="$out/sync-account-faults"
else
  echo "note: the engine predates core/sync_trouble.cc, so sync's requests aren't failed and the line's troubles go unchecked"
fi
. check/ilo-server.sh

devtools() {
  seen=$(grep -c "$2" "$cdp_log" || true)
  echo "$1" >&5
  for _ in $(seq 100); do
    answer=$(grep "$2" "$cdp_log" | sed -n "$((seen + 1))p")
    [ -n "$answer" ] && return 0
    kill -0 "$helper" 2>/dev/null || fail "cdp.py stopped: $(tail -3 "$cdp_log")"
    sleep 0.1
  done
  fail "$3: $(tail -3 "$cdp_log")"
}
key_window() {
  send front
  keyed=$(sed -n "/^browser: drive $step: /,\$p" "$log" | grep -m1 '^browser: front ' |
    sed 's/.*, key \(.*\), ax focused .*/\1/')
}

scratch=$(mktemp -d)
start_with_cdp 'data:text/html,<title>account check</title>' "$profile_dir" "" \
  --sync-url="$server_url" --log-net-log="$(app_path "$PWD/$netlog")"
await_load
await 'browser: sync service disabled, not signed in$' ||
  fail "signed out, sync isn't disabled for want of an account"
send menu Settings…
expect '^browser: settings shown ' "Settings… didn't show Settings"
send clickkey $(drawn "toolbar Sync & Import")
expect '^browser: settings tab Sync & Import$' "a click on Sync & Import didn't show its tab"
at=$(drawn "sync sign-in") || fail "Settings › Sync & Import didn't draw Sign In"
../tools/window-screenshot.sh "$(app_pid)" "$out/sync-signed-out.png" || fail "no window to capture"
send clickkey $at
expect '^browser: account SigningIn None$' "Sign In didn't start signing in"
await 'browser: sync sign-in loaded /authorize$' ||
  fail "the sign-in window didn't load the server's page"
devtools "attach $server_url/authorize" '^cdp: attached$' \
  "DevTools didn't find the sign-in window's page"
devtools authenticator '^cdp: authenticator ready$' \
  "DevTools gave the sign-in window's page no virtual authenticator"
devtools "presence 0" '^cdp: presence 0$' "cdp.py didn't stop the key's touches"
sign_in passkey "$out/sync-sign-in-address.png"
[ "$(uname)" != Darwin ] || { key_window; sign_in_key=$keyed; }
sign_in_keys key return
await 'browser: sync sign-in dialog shown$' ||
  fail "Add a Passkey showed no dialog over the sign-in window (#1295)"
if [ "$(uname)" = Darwin ]; then
  for _ in $(seq 100); do
    key_window
    [ "$keyed" != "$sign_in_key" ] && [ "$keyed" != none ] && break
    sleep 0.1
  done
fi
../tools/window-screenshot.sh "$(app_pid)" "$out/sync-passkey-dialog.png" all ||
  fail "no window to capture"
if [ "$(uname)" = Darwin ] && { [ "$keyed" = "$sign_in_key" ] || [ "$keyed" = none ]; }; then
  fail "Chrome's passkey dialog didn't take the keyboard from the sign-in window, $keyed:" \
    "$out/sync-passkey-dialog.png"
fi
[ "$(uname)" != Darwin ] || send key escape
for _ in $(seq 100); do
  grep -q 'browser: sync sign-in dialog closed$' "$log" && break
  if [ "$(uname)" = Linux ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    xdotool key Escape
  elif [ "$(uname)" != Darwin ]; then
    send key escape
  fi
  sleep 0.1
done
grep -q 'browser: sync sign-in dialog closed$' "$log" ||
  fail "escape didn't close Chrome's passkey dialog over the sign-in window"
for _ in $(seq 50); do
  devtools "shows $server_url/authorize cancelled" '^cdp: shows ' \
    "cdp.py didn't read the sign-in window's page"
  [ "$answer" = "cdp: shows yes" ] && break
  sleep 0.2
done
[ "$answer" = "cdp: shows yes" ] ||
  fail "closing Chrome's passkey dialog didn't fail the page's request: $answer"
if [ "$(uname)" = Darwin ]; then
  for _ in $(seq 100); do
    key_window
    [ "$keyed" = "$sign_in_key" ] && [ "$focus" = RenderWidgetHostViewCocoa ] && break
    sleep 0.1
  done
  [ "$keyed" = "$sign_in_key" ] && [ "$focus" = RenderWidgetHostViewCocoa ] ||
    fail "with Chrome's passkey dialog gone, the keyboard is in $keyed on $focus, not the page's"
else
  echo "skip: the keyboard back in the sign-in window's page once Chrome's passkey dialog is gone: it's read from AppKit's key window, and off the Mac it isn't checked yet."
fi
devtools "presence 1" '^cdp: presence 1$' "cdp.py didn't start the key's touches"
sign_in_keys key tab
sign_in_keys key tab shift
sign_in_keys key return
for _ in $(seq 100); do
  grep -q '^cdp: credential added$' "$cdp_log" && break
  sleep 0.1
done
grep -q '^cdp: credential added$' "$cdp_log" || fail "Add a Passkey added no passkey to the key"
await '^browser: account FirstDevice None$' ||
  fail "signing in didn't make this the account's first device"
[ "$(stored "SELECT count(*) FROM passkeys")" = 1 ] ||
  fail "the server didn't keep the account's passkey"
await '^browser: account On None$' || fail "the first device's recovery words didn't turn sync on"
settings_keyboard
on='^browser: account On None$'
at=$(drawn_after "sync done" "$on") || fail "Settings › Sync & Import didn't show the recovery words with Done"
../tools/window-screenshot.sh "$(app_pid)" "$out/sync-words.png" || fail "no window to capture"
send clickkey $(drawn_after "sync copy" "$on")
copied_at=$(date +%s)
words='^\([^ ][^ ]* \)\{23\}[^ ][^ ]*$'
for _ in $(seq 30); do
  clipboard
  echo "$clipped" | grep -q "$words" && break
  sleep 0.1
done
echo "$clipped" | grep -q "$words" ||
  fail "Copy didn't put the 24 recovery words on the clipboard"
send clickkey $(drawn_after "sync done" "$on")
await 'browser: sync service active$' ||
  fail "sync's service didn't become active: $(grep 'browser: sync service ' "$log" | tail -1)"
grep -q 'browser: sync engine ' "$log" || fail "sync's engine made no request"

check_store() {
  python3 -I - "$db" << 'PY'
import sqlite3, sys

def varint(b, i):
    value = shift = 0
    while True:
        c = b[i]
        i += 1
        value |= (c & 0x7F) << shift
        shift += 7
        if c < 0x80:
            return value, i

def fields(b):
    i, out = 0, []
    while i < len(b):
        key, i = varint(b, i)
        number, kind = key >> 3, key & 7
        if kind == 0:
            value, i = varint(b, i)
        elif kind == 1:
            value, i = b[i:i + 8], i + 8
        elif kind == 2:
            n, i = varint(b, i)
            value, i = b[i:i + n], i + n
        elif kind == 5:
            value, i = b[i:i + 4], i + 4
        else:
            raise ValueError(f"wire type {kind}")
        out.append((number, kind, value))
    return out

NIGORI, PASSWORD, DEVICE_INFO, PRIORITY_PREFERENCE, ILO_SPACE = (
    47745, 45873, 154522, 163425, 500000001)

# EncryptedData: its key's name and the blob, nothing readable.
def sealed(b):
    try:
        return all(n in (1, 2) and k == 2 for n, k, v in fields(b))
    except (IndexError, ValueError):
        return False

# Passwords encrypt into their own specifics (PasswordSpecifics.encrypted), beside an encrypted
# backup of their notes (field 5), as the core's commit guard has them (sync_guard.cc).
def password_sealed(b):
    parts = fields(b)
    return any(n == 1 for n, k, v in parts) and all(
        n in (1, 5) and k == 2 and sealed(v) for n, k, v in parts)
db = sqlite3.connect(sys.argv[1])
rows = db.execute("SELECT data_type, deleted, server_tag, entity FROM sync_entities").fetchall()
spaces, labels, plain = 0, [], []
for data_type, deleted, server_tag, entity in rows:
    if deleted or server_tag:
        continue
    item = fields(entity)
    specifics = fields(b"".join(v for n, k, v in item if n == 21))
    if data_type == DEVICE_INFO:
        for n, k, v in specifics:
            if n == DEVICE_INFO:
                labels += [w.decode() for m, j, w in fields(v) if m == 2]
        continue
    if data_type == NIGORI:
        continue
    if data_type == PRIORITY_PREFERENCE:
        plain.append("a priority preference")
        continue
    names = [v for n, k, v in item if n == 7]
    if data_type == PASSWORD:
        ciphertext = any(n == PASSWORD for n, k, v in specifics) and all(
            n == PASSWORD and password_sealed(v) for n, k, v in specifics)
    else:
        ciphertext = any(n == 1 and sealed(v) for n, k, v in specifics) and all(
            (n == 1 and sealed(v)) or (k == 2 and not v) for n, k, v in specifics)
    if not ciphertext or any(name not in (b"", b"encrypted") for name in names):
        plain.append(f"type {data_type} named {names[0].decode(errors='replace') if names else ''}")
    if data_type == ILO_SPACE:
        spaces += 1
print(f"spaces {spaces}, devices {'|'.join(labels) or 'none'}, plain {'|'.join(plain) or 'none'}")
PY
}
for _ in $(seq 60); do
  store=$(check_store) || fail "the server's database couldn't be read"
  case $store in "spaces 0,"*) ;; *) break ;; esac
  sleep 0.5
done
case $store in
"spaces 0,"*) fail "no Space reached the server: $store" ;;
*", plain none") ;;
*) fail "the server holds what it can read: $store" ;;
esac
types=$(grep 'browser: sync types ' "$log" | tail -1)
[ -n "$types" ] || fail "the device's sync never said what it carries"
case $types in
*"Priority Preferences"*) fail "the device syncs priority preferences: $types" ;;
esac
case $store in
*", devices $label"*) ;;
*) fail "the device isn't named by its label: $store" ;;
esac
devices=$(stored "SELECT group_concat(name, '|') FROM devices")
case $devices in
"$label"*) ;;
*) fail "the server knows the device as \"$devices\", not by its label" ;;
esac

send clickkey $(drawn "toolbar General")
expect '^browser: settings tab General$' "a click on General didn't show its tab"
send clickkey $(drawn "toolbar Sync & Import")
expect '^browser: settings tab Sync & Import$' "a click on Sync & Import didn't show its tab again"
expect '^browser: sync activity synced None$' \
  "shown again after the Spaces reached the server, Sync & Import didn't say it had synced"
../tools/window-screenshot.sh "$pid" "$out/sync-status.png" || fail "no window to capture"

if [ -n "$sync_faults" ]; then
  synced_extensions() {
    for _ in $(seq 300); do
      types=$(since | grep 'browser: sync types ' | tail -1)
      case $1,$types in
      with,*Extensions*) return 0 ;;
      without,*Extensions*) ;;
      without,?*) return 0 ;;
      esac
      kill -0 "$pid" 2>/dev/null || gone
      sleep 0.1
    done
    fail "$2: $(grep 'browser: sync types ' "$log" | tail -1)"
  }
  dropped() { grep -c '^dropped ' "$proxy_log" || true; }
  extensions() {
    click_in_sight "sync switch extensions"
    expect "^browser: sync extensions $1\$" "a click on Extensions' switch didn't turn them $1"
  }
  extensions off
  synced_extensions without "sync didn't start again without the extensions"
  echo once > "$sync_faults"
  extensions on
  synced_extensions with "sync, its request dropped once, didn't go through with the extensions"
  [ "$(dropped)" = 1 ] ||
    fail "the proxy dropped $(dropped) of sync's requests, not the one asked: $(tail -3 "$proxy_log")"
  missed=$(since | grep '^browser: sync activity .* Some(' || true)
  [ -z "$missed" ] || fail "one missed sync cycle turned the line red: $missed"

  extensions off
  synced_extensions without "sync didn't start again without the extensions"
  had=$(dropped)
  echo drop > "$sync_faults"
  extensions on
  expect_late '^browser: sync activity synced Some(Offline)$' \
    "sync's cycles failed and the line didn't say there's no connection"
  failed=$(($(dropped) - had))
  [ "$failed" -ge 3 ] || fail "the line turned red after $failed failed cycles, not three"
  in_sight "sync details" || fail "the red line drew no Details…"
  ../tools/window-screenshot.sh "$pid" "$out/sync-trouble.png" || fail "no window to capture"

  send window 1
  send key n cmd shift
  expect '^browser: private window opened [0-9]* profile [0-9]*$' "⇧⌘N didn't open a private window"
  private=$(grep '^browser: private window opened ' "$log" | tail -1 | cut -d' ' -f5)
  private_number=$(grep -c '^browser: window opened ' "$log")
  new_window_bar
  send menu Settings…
  expect '^browser: settings shown ' "Settings… didn't show Settings over the private window"
  click_in_sight "sync details"
  expect '^browser: settings sync details$' "a click on Details… didn't take it"
  expect '^browser: settings hidden$' "Details… didn't hide Settings for its page"
  expect '^browser: loaded [0-9]* chrome://sync-internals/\{0,1\}$' "Details… didn't open sync's page"
  details=$(since | sed -n 's|^browser: loaded \([0-9]*\) chrome://sync-internals/\{0,1\}$|\1|p' | tail -1)
  expect "^browser: window [0-9]* shows $details\$" "no window showed sync's page"
  shown_in=$(since | sed -n "s/^browser: window \([0-9]*\) shows $details\$/\1/p" | tail -1)
  [ "$shown_in" != "$private" ] || fail "Details… opened sync's page in the private window"
  ../tools/window-screenshot.sh "$pid" "$out/sync-details.png" || fail "no window to capture"
  send window "$private_number"
  send key w cmd shift
  expect "^browser: window closed $private\$" "⇧⌘W didn't close the private window"
  send window 1

  send menu Settings…
  expect '^browser: settings shown ' "Settings… didn't show Settings again"
  expect '^browser: sync activity synced Some(Offline)$' "Settings, shown again, didn't read the trouble"
  : > "$sync_faults"
  recovered=
  for _ in $(seq 900); do
    since | grep -q '^browser: sync activity synced None$' && recovered=1 && break
    kill -0 "$pid" 2>/dev/null || gone
    sleep 0.1
  done
  [ -n "$recovered" ] || fail "the server answered again and the line didn't turn green in 90 s"
  ../tools/window-screenshot.sh "$pid" "$out/sync-recovered.png" || fail "no window to capture"

  refused() { grep -c '^unauthorized /token$' "$proxy_log" || true; }
  stayed_signed_in() {
    signed_out=$(since "$unauthorized_from" | grep '^browser: account SignedOut' || true)
    [ -z "$signed_out" ] || fail "a 401 on /token signed the computer out: $signed_out"
  }
  unauthorized_from=$step
  had=$(refused)
  echo unauthorized > "$sync_faults"
  extensions off
  red=
  for _ in $(seq 1200); do
    red=$(since "$unauthorized_from" | grep -n '^browser: sync activity synced Some(ServerError)$' |
      head -1 | cut -d: -f1)
    [ -n "$red" ] && break
    kill -0 "$pid" 2>/dev/null || gone
    sleep 0.1
  done
  stayed_signed_in
  [ "$(refused)" -gt "$had" ] || fail "sync, answered 401, didn't refresh its token: $(tail -3 "$proxy_log")"
  [ -n "$red" ] || fail "/token answered 401 for 2 minutes and the line didn't say the server had errors"
  ../tools/window-screenshot.sh "$pid" "$out/sync-token-refused.png" || fail "no window to capture"
  : > "$sync_faults"
  green=
  for _ in $(seq 3000); do
    since "$unauthorized_from" | tail -n +$((red + 1)) | grep -q '^browser: sync activity synced None$' &&
      green=1 && break
    kill -0 "$pid" 2>/dev/null || gone
    sleep 0.1
  done
  stayed_signed_in
  [ -n "$green" ] || fail "/token answered again and the line didn't turn green in 5 minutes"
  extensions on
  synced_extensions with "sync, once /token answered again, didn't go through with the extensions"
fi

while [ $(($(date +%s) - copied_at)) -le 100 ]; do
  clipboard
  echo "$clipped" | grep -q "$words" || break
  sleep 1
done
! echo "$clipped" | grep -q "$words" ||
  fail "the words were on the clipboard still 100 s after the copy"
kept=$(($(date +%s) - copied_at))
[ "$kept" -ge 89 ] || fail "the words left the clipboard $kept s after the copy, not 90 s"

post clickkey $(drawn "sync sign-out")
asked="Sign Out on the only device didn't ask first"
if [ "$(uname)" = Linux ]; then
  expect "^browser: dialog shown Sign out of $email?\$" "$asked"
  expect '^browser: dialog settled$' "Settings' dialog didn't settle"
else
  [ "$(uname)" != Darwin ] || expect "^browser: alert shown Sign out of $email?\$" "$asked"
  expect "^browser: modal shown Sign out of $email?, This is the account's only device\\. " "$asked"
fi
post key return
await '^browser: account SignedOut None$' || fail "Sign Out didn't sign out"
../tools/window-screenshot.sh "$(app_pid)" "$out/sync-signed-out-again.png" || fail "no window to capture"
for _ in $(seq 50); do
  left=$(stored "SELECT count(*) FROM devices")
  [ "$left" = 0 ] && break
  sleep 0.2
done
[ "$left" = 0 ] || fail "signed out, the server still knows the device"

at=$(drawn_after "sync sign-in" '^browser: account SignedOut None$') ||
  fail "Settings › Sync & Import didn't draw Sign In once signed out"
send clickkey $at
expect '^browser: account SigningIn None$' "Sign In, signed out, didn't start signing in again"
for _ in $(seq 300); do
  [ "$(grep -c 'browser: sync sign-in loaded /authorize$' "$log")" -ge 2 ] && break
  sleep 0.1
done
[ "$(grep -c 'browser: sync sign-in loaded /authorize$' "$log")" -ge 2 ] ||
  fail "the second sign-in window didn't load the server's page"
devtools "attach $server_url/authorize" '^cdp: attached$' \
  "DevTools didn't find the second sign-in window's page"
devtools "authenticator quiet" '^cdp: authenticator ready$' \
  "DevTools gave the second sign-in window's page no virtual authenticator"
sign_in_window=
sign_in_keys key tab
sign_in_keys key tab
sign_in_keys key return
for _ in $(seq 100); do
  grep -q '^cdp: credential asserted$' "$cdp_log" && break
  sleep 0.1
done
grep -q '^cdp: credential asserted$' "$cdp_log" ||
  fail "Use a Passkey didn't sign in with the passkey"
await '^browser: account NeedsSecret None$' ||
  fail "signed in with the passkey, the device didn't need the account's secret"

deleted=,
if [ "$(uname)" = Linux ]; then
  await '^browser: account Pairing None$' ||
    fail "the device without the secret didn't ask the others for it"
  post clickkey $(drawn_after "sync delete-account" '^browser: account Pairing None$')
  expect "^browser: dialog shown Delete the account $email?\$" "Delete Account didn't ask first"
  expect '^browser: dialog settled$' "Settings' dialog didn't settle"
  expect '^browser: dialog confirm at ' "Delete Account's question didn't say where its button is"
  ../tools/window-screenshot.sh "$pid" "$out/sync-delete-asked.png" || fail "no window to capture"
  send clickkey $(sed -n 's/^browser: dialog confirm at //p' "$log" | tail -1)
  expect '^browser: dialog confirmed$' "a click on Delete Account didn't delete it"
  expect '^browser: account SignedOut None$' "Delete Account didn't sign the browser out"
  for table in accounts devices sync_entities sync_stores passkeys; do
    left=$(stored "SELECT count(*) FROM $table")
    [ "$left" = 0 ] || fail "the account deleted, the server still has $left in $table"
  done
  deleted=", deleted the account, after which the server held nothing of it,"
fi
quit
exec 5>&-
rm -f "$profile_dir/Account"
held=$(sed -n '/^browser: account SigningIn /,$p' "$log" | grep -A1 '^browser: ad blocking held a page' |
  grep -v '^--$' || true)
[ -z "$held" ] ||
  fail "the sign-in window's pages were held for an ad blocker that never gets ready in its" \
    "profile: $(printf '%s\n' "$held" | tr '\n' ' ')"
[ -s "$netlog" ] || fail "Chromium wrote no net log"
urls=$(grep -o '"url":"[a-z]*://[^"]*"' "$netlog" | cut -d'"' -f4 | sort -u)
google=$(printf '%s\n' "$urls" | google_asked)
[ -z "$google" ] ||
  fail "the browser asked Google's servers: $(printf "%s\n" "$google" | tr "\n" " ")"
kill "$helper" "$ilo_server" ${collector:+"$collector"} 2>/dev/null || true
helper= ilo_server= collector=
rm -rf "$scratch"
scratch=
echo "ok: signed in to a local ilo-server as $email, where Chrome's passkey dialog showed" \
  "over the sign-in window and escape failed the page's request, added a passkey, synced" \
  "($store), signed out and in again with the passkey$deleted nothing sent to Google's servers." \
  "Log: $log, the server's: $server_log, the dialog: $out/sync-passkey-dialog.png"
