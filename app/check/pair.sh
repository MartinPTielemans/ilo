# check.sh runs this at 480.

log="$out/pair.log"
step=0
rm -f "$saved" "$launch_frame"
BROWSER_DRIVE=1 BROWSER_URL=about:blank "$browser" < "$out/drive" > "$log" 2>&1 &
pid=$!
exec 3> "$out/drive"
await_load
await '^browser: selected [0-9]' || fail "the app showed no tab"
pair_tab=$(grep '^browser: selected [0-9]' "$log" | tail -1 | cut -d' ' -f3)
pair_at() {
  grep "^browser: pair $pair_tab at " "$log" | tail -1 | cut -d' ' -f5-
}

send pair "$pair_tab" pin
expect "^browser: pair $pair_tab Check device Pin\$" "the core's PIN prompt didn't reach the app"
expect "^browser: pair $pair_tab at " "the PIN prompt's card wasn't drawn"
expect '^browser: pair pin field focused$' "the PIN field didn't take the keyboard"
send type a1b2
../tools/window-screenshot.sh "$pid" "$out/pair-pin.png" || fail "no window to capture"
send key return
expect '^browser: command pair via card$' "↩ in the PIN field didn't pair"
expect "browser: tab $pair_tab paired a1b2\$" "the page's pairing didn't get the PIN as typed"
expect "^browser: pair $pair_tab ended\$" "pairing didn't take the card away"

send pair "$pair_tab" passkey
expect "^browser: pair $pair_tab Check device Passkey(\"123456\")\$" \
  "the core's passkey prompt didn't reach the app"
expect "^browser: pair $pair_tab at " "the passkey prompt's card wasn't drawn"
../tools/window-screenshot.sh "$pid" "$out/pair-passkey.png" || fail "no window to capture"
read -r pair_x pair_y pair_w pair_h << EOF
$(pair_at)
EOF
send click $((pair_x + pair_w - 18)) $((pair_y + 18))
expect '^browser: command pair-close via card$' "the passkey card's × didn't take the click"
expect "browser: tab $pair_tab pairing cancelled\$" "× didn't cancel the page's pairing"
expect "^browser: pair $pair_tab ended\$" "× didn't take the card away"

send pair "$pair_tab" confirm
expect "^browser: pair $pair_tab Check device Confirm\$" "the core's question didn't reach the app"
expect "^browser: pair $pair_tab at " "the question's card wasn't drawn"
read -r pair_x pair_y pair_w pair_h << EOF
$(pair_at)
EOF
send click $((pair_x + 32)) $((pair_y + pair_h - 13 - 14))
expect '^browser: command pair via card$' "the question card's Pair didn't take the click"
expect "browser: tab $pair_tab paired\$" "Pair didn't agree to the page's pairing"
expect "^browser: pair $pair_tab ended\$" "Pair didn't take the card away"
quit
echo "ok: a Bluetooth device's PIN prompt shows in the card, whose field takes the keyboard and"
echo "  pairs with the PIN as typed on ↩; × cancels a passkey prompt, and Pair agrees to a plain"
echo "  question, each taking the card away. Captures: $out/pair-pin.png, $out/pair-passkey.png"
