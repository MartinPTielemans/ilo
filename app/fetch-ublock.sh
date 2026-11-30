#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"

fail() {
  echo "fetch-ublock: $*" >&2
  exit 1
}

changed="// Changed by ilo's app/fetch-ublock.sh: its housekeeping doesn't wake an idle browser, it doesn't reload as it first starts, it says when it's ready to block, its cache isn't compressed, it skips the malware lists' stale mirrors, and it takes ilo's Settings › Ad blocking."

edit() {
  local file=$dir.part/uBlock0.chromium/$1
  [ "$(grep -cxF -- "$2" "$file")" = 1 ] || fail "$1 no longer has the line: $2"
  old="$2" new="$3" changed="$changed" awk '
    NR == 1 && $0 != ENVIRON["changed"] { print ENVIRON["changed"] }
    $0 == ENVIRON["old"] { if (ENVIRON["new"] != "") print ENVIRON["new"]; next }
    { print }' "$file" > "$file.new"
  mv "$file.new" "$file"
}

sha256() { if command -v shasum >/dev/null; then shasum -a 256 "$@"; else sha256sum "$@"; fi; }

version=$(git config -f ublock.ini ublock.version)
url=$(git config -f ublock.ini ublock.url)
sha256=$(git config -f ublock.ini ublock.sha256)
key=$(git config -f ublock.ini ublock.key)

dir=$PWD/.deps/ublock/$sha256
if [ ! -f "$dir/manifest.json" ] || ! grep -qF "\"key\": \"$key\"" "$dir/manifest.json" ||
  [ "$(head -n 1 "$dir/js/tab.js")" != "$changed" ] ||
  [ "$(head -n 1 "$dir/js/start.js")" != "$changed" ] ||
  [ "$(head -n 1 "$dir/js/background.js")" != "$changed" ] ||
  [ "$(head -n 1 "$dir/js/assets.js")" != "$changed" ] ||
  ! cmp -s ublock-settings.js "$dir/js/ilo.js"; then
  mkdir -p .deps/ublock
  rm -rf "$dir" "$dir.part" "$dir.zip"
  echo "fetch-ublock: downloading uBlock Origin $version" >&2
  curl -fL --progress-bar -o "$dir.zip" "$url"
  echo "$sha256  $dir.zip" | sha256 -c --status ||
    { rm -f "$dir.zip"; fail "the download doesn't match ublock.ini's sha256."; }
  mkdir "$dir.part"
  unzip -q "$dir.zip" -d "$dir.part"
  rm "$dir.zip"
  manifest=$dir.part/uBlock0.chromium/manifest.json
  [ "$(head -n 1 "$manifest")" = "{" ] || fail "the manifest doesn't start as uBlock Origin's did."
  awk -v key="$key" 'NR == 1 { print; print "  \"key\": \"" key "\","; next } { print }' \
    "$manifest" > "$dir.part/manifest.json"
  mv "$dir.part/manifest.json" "$manifest"
  edit js/traffic.js '        gcTimer.on(30011);' '        reset();'
  edit js/tab.js '            this.gcTimer.on(gcPeriod);' ''
  edit js/tab.js '        pageStoreJanitorTimer.on(pageStoreJanitorPeriod);' ''
  edit js/tab.js '    const pageStoreJanitorPeriod = { min: 15 };' \
    '    const pageStoreJanitorPeriod = { sec: 5 };'
  edit js/tab.js '    pageStoreJanitorTimer.on(pageStoreJanitorPeriod);' \
    '    µb.pageStoreJanitorSoon = ( ) => { pageStoreJanitorTimer.on(pageStoreJanitorPeriod); };'
  edit js/tab.js '        super.onClosed(tabId);' \
    $'        super.onClosed(tabId);\n        µb.pageStoreJanitorSoon();'
  edit js/start.js "        if ( lastVersionInt === 0 && vAPI.webextFlavor.soup.has('chromium') ) {" \
    '        if ( false ) {'
  edit js/traffic.js '            vAPI.net.setSuspendableListener(onBeforeRequest);' \
    $'            vAPI.net.setSuspendableListener(onBeforeRequest);\n            chrome.runtime.onRestartRequired.addListener(( ) => { });'
  edit js/background.js '    cacheStorageCompression: true,' '    cacheStorageCompression: false,'
  edit js/assets.js '        const cdnURLs = entry.cdnURLs.slice();' \
    "        const cdnURLs = entry.cdnURLs.filter(url => /^https:\/\/(malware|phishing)-filter\.pages\.dev\//.test(url) === false);"
  cp ublock-settings.js "$dir.part/uBlock0.chromium/js/ilo.js"
  edit js/start.js "import µb from './background.js';" \
    "import µb from './background.js';"$'\n'"import settingsFromIlo from './ilo.js';"
  edit js/start.js '    ubolog(`All ready ${µb.supportStats.allReadyAfter} after launch`);' \
    $'    ubolog(`All ready ${µb.supportStats.allReadyAfter} after launch`);\n    settingsFromIlo();'
  edit managed_storage.json '    "toOverwrite": {' '    "ilo": {
      "title": "Settings › Ad blocking, from ilo: the lists to turn on and off, and My filters",
      "type": "object",
      "properties": {
        "on": { "type": "array", "items": { "type": "string" } },
        "off": { "type": "array", "items": { "type": "string" } },
        "filters": { "type": "string" }
      }
    },
    "toOverwrite": {'
  mv "$dir.part/uBlock0.chromium" "$dir"
  rm -rf "$dir.part"
  find .deps/ublock -mindepth 1 -maxdepth 1 ! -name "$sha256" -exec rm -rf {} +
fi
echo "$dir"
