store_id=ddkjiahejlhfcafbddmgiahcphecmpfh
store="https://chromewebstore.google.com/detail/$store_id?hl=en"
store_shown() {
  if grep -q '^browser: loaded [0-9]* https://consent\.google\.com/' "$log"; then
    focus_button "reject all" last
    send key return
  fi
  await "^browser: loaded [0-9]* https://chromewebstore.google.com/detail/.*$store_id" ||
    fail "the store's page for the extension didn't load: $(grep '^browser: loaded' "$log")"
  await '^browser: title [0-9]* uBlock Origin Lite' || fail "the store's page didn't show"
  open_find "⌘F didn't open the find bar"
  send type "no thanks"
  if no_thanks; then
    answer_card
  else
    send key escape
    expect '^browser: find [0-9]* closed$' "escape didn't close the find"
  fi
}
open_find() {
  send key f cmd
  first=$step
  logged '^browser: find bar shown$' "$first" && return 0
  send key f cmd
  expect '^browser: find bar shown$' "$1" "$first"
}
no_thanks() {
  typed=$step
  for _ in $(seq 50); do
    logged '^browser: find [0-9]* open [1-9][0-9]* of [0-9]* no thanks$' "$typed" && return 0
    sleep 0.1
  done
  return 1
}
answer_card() {
  for _ in 1 2 3; do
    send key escape
    expect '^browser: find [0-9]* closed$' "escape didn't close the find"
    send key return
    open_find "⌘F didn't open the find bar after No thanks on the store's Switch to Chrome? card"
    send type "no thanks"
    if ! no_thanks; then
      send key escape
      expect '^browser: find [0-9]* closed$' "escape didn't close the find"
      return 0
    fi
  done
  send key escape
  expect '^browser: find [0-9]* closed$' "escape didn't close the find"
  echo "store: the page still names No thanks after three answers, with no card it closes, so the run goes on"
}
focus_button() {
  open_find "⌘F didn't open the find bar"
  send type "$1"
  expect "^browser: find [0-9]* open 1 of [0-9]* $1\$" "the store's page has no \"$1\""
  if [ "${2:-}" = last ]; then
    send key return shift
    expect "^browser: find [0-9]* open \([0-9]*\) of \1 $1\$" "shift-return didn't go to the last \"$1\""
  fi
  send key escape
  expect '^browser: find [0-9]* closed$' "escape didn't close the find"
  find_tab=$(sed -n "/^browser: drive $step: /,\$s/^browser: find \([0-9]*\) closed\$/\1/p" "$log" | tail -1)
  if find_entry "$find_tab" <"$log"; then
    expect "^browser: page $find_tab back [0-9]* forward [1-9]" \
      "the store's page didn't go back from the entry it added for the find, as it does once \"$1\" has the keyboard"
  fi
  send state
  in_browser RenderWidgetHostViewCocoa "after the find for \"$1\""
}
find_entry() {
  awk -v page="browser: page $1 back " '
    /^browser: drive [0-9]*: key f cmd/ { finding = 1 }
    /^browser: find bar hidden/ { finding = 0 }
    index($0, page) == 1 { added = finding && / back [1-9][0-9]* forward 0 loading 0 https:\/\/chromewebstore\.google\.com\// }
    END { exit !added }'
}
listed() {
  grep '^browser: extensions menu' "$log" | tail -1 | grep -q " $store_id"
}

