#!/bin/bash
set -uo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export LC_ALL=C GITHUB_REPOSITORY=example/woven
export FAKE_STATE=$scratch/state
download=https://github.com/$GITHUB_REPOSITORY/releases/download
failed=0
mkdir -p "$scratch/bin" "$FAKE_STATE/releases"

cat > "$scratch/bin/gh" <<'EOF'
#!/bin/bash
releases=$FAKE_STATE/releases
echo "gh $*" >> "$FAKE_STATE/log"
case "$1 $2" in
  "api --paginate")
    for tag in $(ls "$releases"); do
      printf '{"tag": "%s", "assets": [%s]}\n' "$tag" \
        "$(ls "$releases/$tag" | sed 's/.*/"&"/' | paste -sd, -)"
    done
    ;;
  "release view") [ -d "$releases/$3" ] ;;
  "release create") mkdir "$releases/$3" && echo "$*" > "$FAKE_STATE/created-$3" ;;
  "release upload")
    tag=$3
    shift 3
    for file in "$@"; do [ ! -f "$file" ] || cp "$file" "$releases/$tag/"; done
    ;;
  "release edit") ;;
  "release delete") [[ " $* " == *" --cleanup-tag "* ]] && rm -r "$releases/$3" ;;
  "release delete-asset") rm "$releases/$3/$4" ;;
  *) echo "fake gh: no $*" >&2 && exit 1 ;;
esac
EOF
cat > "$scratch/bin/curl" <<'EOF'
#!/bin/bash
for url; do :; done
echo "curl $url" >> "$FAKE_STATE/log"
cat "$FAKE_STATE/releases/${url#https://github.com/*/*/releases/download/}"
EOF
chmod +x "$scratch/bin/gh" "$scratch/bin/curl"
export PATH="$scratch/bin:$PATH"

cast() {
  local out=$1 os build tag bases base url
  shift
  {
    echo '<?xml version="1.0" encoding="utf-8"?>'
    echo '<rss xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle" version="2.0"><channel>'
    for entry; do
      IFS=: read -r os build tag bases <<< "$entry"
      if [ "$os" = windows ]; then
        url=$download/$tag/woven-windows-x64-setup-$build.exe
        echo "<item><sparkle:version>$build</sparkle:version><enclosure url=\"$url\" sparkle:os=\"windows-x64\"/></item>"
        continue
      fi
      echo "<item><sparkle:version>$build</sparkle:version>"
      echo "<enclosure url=\"$download/$tag/woven-mac-arm64-$build.dmg\" sparkle:os=\"macos\"/><sparkle:deltas>"
      for base in ${bases//,/ }; do
        echo "<enclosure url=\"$download/$tag/woven-mac-arm64-$base-to-$build.delta\" sparkle:deltaFrom=\"$base\"/>"
      done
      echo "</sparkle:deltas></item>"
    done
    echo '</channel></rss>'
  } > "$out"
}

urls() {
  sed -n 's#.*url="'"$download"'/\([^"]*\)".*#\1#p' "$1"
}

files_of() {
  local release=$1 appcast=$2 dir=$3 path
  for path in $(urls "$appcast"); do
    [ "${path%%/*}" != "$release" ] || echo "$path" > "$dir/${path#*/}"
  done
}

seed() {
  cast "$scratch/seed.xml" "$@"
  local path
  for path in $(urls "$scratch/seed.xml"); do
    mkdir -p "$FAKE_STATE/releases/${path%%/*}"
    echo "$path" > "$FAKE_STATE/releases/$path"
  done
}

state() {
  local release
  for release in "$FAKE_STATE"/releases/*; do
    echo "${release##*/}: $(find "$release" -type f | sed 's#.*/##' | sort | paste -sd' ' -)"
  done
}

fail() {
  echo "FAIL nightly-release-test: $*"
  failed=1
}

night() {
  local name=$1 feed=$2 release=$3 want=$4 dir path line was=$failed
  failed=0
  shift 4
  dir=$scratch/$name
  mkdir "$dir"
  cast "$dir/appcast.xml" "$@"
  files_of "$release" "$dir/appcast.xml" "$dir"
  echo "woven $release" > "$scratch/$name.md"
  : > "$FAKE_STATE/log"
  if ! "$here/tools/nightly-release.sh" "$feed" "$release" "c0ffee$name" "woven $release" "$scratch/$name.md" "$dir" \
    > "$scratch/$name.out" 2>&1; then
    fail "$name: it failed: $(cat "$scratch/$name.out")"
    failed=$((failed | was))
    return
  fi
  for path in $(urls "$dir/appcast.xml"); do
    [ -f "$FAKE_STATE/releases/$path" ] || fail "$name: the appcast points at $path, which isn't published"
  done
  [ "$(state)" = "$want" ] || fail "$name: the releases are
$(state)
and should be
$want"
  line=$(grep -n "upload $feed .*appcast.xml" "$FAKE_STATE/log" | head -1 | cut -d: -f1)
  if grep -n 'release delete' "$FAKE_STATE/log" | cut -d: -f1 | awk -v at="${line:-0}" '$1 < at { bad = 1 } END { exit !bad }'; then
    fail "$name: it deleted before the appcast was up"
  fi
  grep -qF -- "--prerelease --latest=false --target c0ffee$name " "$FAKE_STATE/created-$release" 2> /dev/null ||
    fail "$name: $release isn't a prerelease, not latest, on its commit"
  [ "$failed" = 1 ] || echo "ok: $name"
  failed=$((failed | was))
}

refused() {
  local name=$1 feed=$2 release=$3 why=$4 dir before
  shift 4
  dir=$scratch/$name
  mkdir "$dir"
  cast "$dir/appcast.xml" "$@"
  files_of "$release" "$dir/appcast.xml" "$dir"
  echo "woven $release" > "$scratch/$name.md"
  before=$(state)
  : > "$FAKE_STATE/log"
  if "$here/tools/nightly-release.sh" "$feed" "$release" c0ffee "woven $release" "$scratch/$name.md" "$dir" \
    > "$scratch/$name.out" 2>&1; then
    fail "$name: it published, and should have refused: $why"
  elif ! grep -q "$why" "$scratch/$name.out"; then
    fail "$name: it refused, but not because $why: $(cat "$scratch/$name.out")"
  elif [ "$(state)" != "$before" ] || grep -qv '^gh api ' "$FAKE_STATE/log"; then
    fail "$name: it refused after changing a release: $(cat "$FAKE_STATE/log")"
  else
    echo "ok: $name"
  fi
}

seed mac:7923:woven-nightly:7883,7845,7840 mac:7883:woven-nightly:7845,7840 mac:7845:woven-nightly:7840
echo feed > "$FAKE_STATE/releases/woven-nightly/appcast.xml"
mkdir "$FAKE_STATE/releases/ilo-v0.3.0" "$FAKE_STATE/releases/nightly" "$FAKE_STATE/releases/woven-updates"
echo dmg > "$FAKE_STATE/releases/ilo-v0.3.0/ilo-mac-arm64.dmg"
echo feed > "$FAKE_STATE/releases/woven-updates/appcast.xml"
seed mac:7000:v0.1.0-nightly-foo.7000
echo feed > "$FAKE_STATE/releases/v0.1.0-nightly-foo.7000/appcast.xml"
mkdir "$FAKE_STATE/releases/woven-nightly-foo"
echo feed > "$FAKE_STATE/releases/woven-nightly-foo/appcast.xml"
others="ilo-v0.3.0: ilo-mac-arm64.dmg
nightly: "

refused "a removed file" woven-nightly v0.1.0-nightly.7950 "woven-nightly/woven-mac-arm64-7840.dmg" \
  mac:7950:v0.1.0-nightly.7950:7923 mac:7923:woven-nightly mac:7840:woven-nightly
refused "a file in no release" woven-nightly v0.1.0-nightly.7950 "v0.1.0-nightly.7900/woven-mac-arm64-7900.dmg" \
  mac:7950:v0.1.0-nightly.7950 mac:7900:v0.1.0-nightly.7900
refused "a branch's tag on main's feed" woven-nightly v0.1.0-nightly-foo.7950 "isn't a build of woven-nightly" \
  mac:7950:v0.1.0-nightly-foo.7950
refused "main's tag on a branch's feed" woven-nightly-foo v0.1.0-nightly.7950 "isn't a build of woven-nightly-foo" \
  mac:7950:v0.1.0-nightly.7950
refused "a release's tag" woven-nightly v0.1.0 "isn't a build of woven-nightly" mac:7950:v0.1.0
refused "a build in no release" woven-nightly v0.1.0-nightly.7950 "points at nothing in v0.1.0-nightly.7950" \
  mac:7923:woven-nightly:7883,7845,7840

night "the first build of its own, beside woven-nightly's" woven-nightly v0.1.0-nightly.7950 "$others
v0.1.0-nightly-foo.7000: appcast.xml woven-mac-arm64-7000.dmg
v0.1.0-nightly.7950: woven-mac-arm64-7845-to-7950.delta woven-mac-arm64-7883-to-7950.delta woven-mac-arm64-7923-to-7950.delta woven-mac-arm64-7950.dmg woven-windows-x64-setup-7950.exe
woven-nightly: appcast.xml woven-mac-arm64-7840-to-7883.delta woven-mac-arm64-7840-to-7923.delta woven-mac-arm64-7845-to-7883.delta woven-mac-arm64-7845-to-7923.delta woven-mac-arm64-7883-to-7923.delta woven-mac-arm64-7883.dmg woven-mac-arm64-7923.dmg
woven-nightly-foo: appcast.xml
woven-updates: appcast.xml" \
  mac:7950:v0.1.0-nightly.7950:7923,7883,7845 mac:7923:woven-nightly:7883,7845,7840 \
  mac:7883:woven-nightly:7845,7840 windows:7950:v0.1.0-nightly.7950

night "the second" woven-nightly v0.1.0-nightly.7990 "$others
v0.1.0-nightly-foo.7000: appcast.xml woven-mac-arm64-7000.dmg
v0.1.0-nightly.7950: woven-mac-arm64-7845-to-7950.delta woven-mac-arm64-7883-to-7950.delta woven-mac-arm64-7923-to-7950.delta woven-mac-arm64-7950.dmg woven-windows-x64-setup-7950.exe
v0.1.0-nightly.7990: woven-mac-arm64-7883-to-7990.delta woven-mac-arm64-7923-to-7990.delta woven-mac-arm64-7950-to-7990.delta woven-mac-arm64-7990.dmg woven-windows-x64-setup-7990.exe
woven-nightly: appcast.xml woven-mac-arm64-7840-to-7923.delta woven-mac-arm64-7845-to-7923.delta woven-mac-arm64-7883-to-7923.delta woven-mac-arm64-7923.dmg
woven-nightly-foo: appcast.xml
woven-updates: appcast.xml" \
  mac:7990:v0.1.0-nightly.7990:7950,7923,7883 mac:7950:v0.1.0-nightly.7950:7923,7883,7845 \
  mac:7923:woven-nightly:7883,7845,7840 windows:7990:v0.1.0-nightly.7990 windows:7950:v0.1.0-nightly.7950

night "the third, when woven-nightly holds the appcast alone" woven-nightly v0.1.0-nightly.8030 "$others
v0.1.0-nightly-foo.7000: appcast.xml woven-mac-arm64-7000.dmg
v0.1.0-nightly.7950: woven-mac-arm64-7845-to-7950.delta woven-mac-arm64-7883-to-7950.delta woven-mac-arm64-7923-to-7950.delta woven-mac-arm64-7950.dmg woven-windows-x64-setup-7950.exe
v0.1.0-nightly.7990: woven-mac-arm64-7883-to-7990.delta woven-mac-arm64-7923-to-7990.delta woven-mac-arm64-7950-to-7990.delta woven-mac-arm64-7990.dmg woven-windows-x64-setup-7990.exe
v0.1.0-nightly.8030: woven-mac-arm64-7923-to-8030.delta woven-mac-arm64-7950-to-8030.delta woven-mac-arm64-7990-to-8030.delta woven-mac-arm64-8030.dmg woven-windows-x64-setup-8030.exe
woven-nightly: appcast.xml
woven-nightly-foo: appcast.xml
woven-updates: appcast.xml" \
  mac:8030:v0.1.0-nightly.8030:7990,7950,7923 mac:7990:v0.1.0-nightly.7990:7950,7923,7883 \
  mac:7950:v0.1.0-nightly.7950:7923,7883,7845 windows:8030:v0.1.0-nightly.8030 \
  windows:7990:v0.1.0-nightly.7990 windows:7950:v0.1.0-nightly.7950

night "a Mac build alone keeps the build whose Windows installer is still listed" woven-nightly v0.1.0-nightly.8070 "$others
v0.1.0-nightly-foo.7000: appcast.xml woven-mac-arm64-7000.dmg
v0.1.0-nightly.7950: woven-mac-arm64-7845-to-7950.delta woven-mac-arm64-7883-to-7950.delta woven-mac-arm64-7923-to-7950.delta woven-mac-arm64-7950.dmg woven-windows-x64-setup-7950.exe
v0.1.0-nightly.7990: woven-mac-arm64-7883-to-7990.delta woven-mac-arm64-7923-to-7990.delta woven-mac-arm64-7950-to-7990.delta woven-mac-arm64-7990.dmg woven-windows-x64-setup-7990.exe
v0.1.0-nightly.8030: woven-mac-arm64-7923-to-8030.delta woven-mac-arm64-7950-to-8030.delta woven-mac-arm64-7990-to-8030.delta woven-mac-arm64-8030.dmg woven-windows-x64-setup-8030.exe
v0.1.0-nightly.8070: woven-mac-arm64-7950-to-8070.delta woven-mac-arm64-7990-to-8070.delta woven-mac-arm64-8030-to-8070.delta woven-mac-arm64-8070.dmg
woven-nightly: appcast.xml
woven-nightly-foo: appcast.xml
woven-updates: appcast.xml" \
  mac:8070:v0.1.0-nightly.8070:8030,7990,7950 mac:8030:v0.1.0-nightly.8030:7990,7950,7923 \
  mac:7990:v0.1.0-nightly.7990:7950,7923,7883 windows:8030:v0.1.0-nightly.8030 \
  windows:7990:v0.1.0-nightly.7990 windows:7950:v0.1.0-nightly.7950

night "the next Windows build lets it go" woven-nightly v0.1.0-nightly.8110 "$others
v0.1.0-nightly-foo.7000: appcast.xml woven-mac-arm64-7000.dmg
v0.1.0-nightly.7990: woven-mac-arm64-7883-to-7990.delta woven-mac-arm64-7923-to-7990.delta woven-mac-arm64-7950-to-7990.delta woven-mac-arm64-7990.dmg woven-windows-x64-setup-7990.exe
v0.1.0-nightly.8030: woven-mac-arm64-7923-to-8030.delta woven-mac-arm64-7950-to-8030.delta woven-mac-arm64-7990-to-8030.delta woven-mac-arm64-8030.dmg woven-windows-x64-setup-8030.exe
v0.1.0-nightly.8070: woven-mac-arm64-7950-to-8070.delta woven-mac-arm64-7990-to-8070.delta woven-mac-arm64-8030-to-8070.delta woven-mac-arm64-8070.dmg
v0.1.0-nightly.8110: woven-mac-arm64-7990-to-8110.delta woven-mac-arm64-8030-to-8110.delta woven-mac-arm64-8070-to-8110.delta woven-mac-arm64-8110.dmg woven-windows-x64-setup-8110.exe
woven-nightly: appcast.xml
woven-nightly-foo: appcast.xml
woven-updates: appcast.xml" \
  mac:8110:v0.1.0-nightly.8110:8070,8030,7990 mac:8070:v0.1.0-nightly.8070:8030,7990,7950 \
  mac:8030:v0.1.0-nightly.8030:7990,7950,7923 windows:8110:v0.1.0-nightly.8110 \
  windows:8030:v0.1.0-nightly.8030 windows:7990:v0.1.0-nightly.7990

night "a branch's nightly prunes its own builds alone" woven-nightly-foo v0.1.0-nightly-foo.7010 "$others
v0.1.0-nightly-foo.7010: woven-mac-arm64-7010.dmg
v0.1.0-nightly.7990: woven-mac-arm64-7883-to-7990.delta woven-mac-arm64-7923-to-7990.delta woven-mac-arm64-7950-to-7990.delta woven-mac-arm64-7990.dmg woven-windows-x64-setup-7990.exe
v0.1.0-nightly.8030: woven-mac-arm64-7923-to-8030.delta woven-mac-arm64-7950-to-8030.delta woven-mac-arm64-7990-to-8030.delta woven-mac-arm64-8030.dmg woven-windows-x64-setup-8030.exe
v0.1.0-nightly.8070: woven-mac-arm64-7950-to-8070.delta woven-mac-arm64-7990-to-8070.delta woven-mac-arm64-8030-to-8070.delta woven-mac-arm64-8070.dmg
v0.1.0-nightly.8110: woven-mac-arm64-7990-to-8110.delta woven-mac-arm64-8030-to-8110.delta woven-mac-arm64-8070-to-8110.delta woven-mac-arm64-8110.dmg woven-windows-x64-setup-8110.exe
woven-nightly: appcast.xml
woven-nightly-foo: appcast.xml
woven-updates: appcast.xml" \
  mac:7010:v0.1.0-nightly-foo.7010

exit "$failed"
