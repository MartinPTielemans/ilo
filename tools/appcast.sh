#!/bin/bash
set -euo pipefail
tools="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$tools/../app" && pwd)"
usage="usage: tools/appcast.sh notes.md [--windows installer.exe] [--publish | --nightly FEED RELEASE]
       tools/appcast.sh notes.md --local APP DIR URL KEYFILE [--informational]"
notes=${1:?$usage}
shift
if [ "${1:-}" = --local ]; then
  { [ $# -eq 5 ] || [ $# -eq 6 ]; } && [ "${6:---informational}" = --informational ] ||
    { echo "$usage" >&2; exit 2; }
  plist=$2/Contents/Info.plist
  version=$(plutil -extract CFBundleShortVersionString raw "$plist")
  build=$(($(plutil -extract CFBundleVersion raw "$plist") + 1))
  mkdir -p "$3"
  if [ -n "${6:-}" ]; then
    python3 -I "$tools/appcast.py" local "$3/appcast.xml" "$version" "$build" "$notes"
  else
    archive=$3/update-$build.zip
    ditto -c -k "$notes" "$archive"
    signature=$("$root/.deps/Sparkle/bin/sign_update" --ed-key-file "$5" -p "$archive")
    python3 -I "$tools/appcast.py" local "$3/appcast.xml" "$version" "$build" "$notes" \
      "$4$(basename "$archive")" "$(wc -c < "$archive" | tr -d ' ')" "$signature"
    python3 -I "$tools/appcast.py" signed "$3/appcast.xml" "$build"
  fi
  echo "$3/appcast.xml"
  exit 0
fi
windows=
publish=
nightly=
release=
while [ $# -gt 0 ]; do
  case $1 in
    --windows) windows=${2:?$usage} && shift 2 ;;
    --publish) publish=1 && shift ;;
    --nightly) nightly=${2:?$usage} && release=${3:?$usage} && shift 3 ;;
    *) echo "$usage" >&2 && exit 2 ;;
  esac
done
[ -z "$publish" ] || [ -z "$nightly" ] || { echo "$usage" >&2; exit 2; }
name=$(cat "$root/branding/name")
out=$root/build/release
app=$out/$name.app
dmg=$out/$name.dmg
bin=$root/.deps/Sparkle/bin
feed=$(cat "$root/branding/update-feed")
repo=${feed%%/releases/*}
slug=${repo#https://github.com/}
feed_tag=${feed#"$repo"/releases/download/}
feed_tag=${feed_tag%%/*}
if [ -n "$nightly" ]; then
  feed_tag=$nightly
  feed=$repo/releases/download/$feed_tag/appcast.xml
fi

[ -f "$dmg" ] || { echo "No $dmg. Make it with tools/release.sh." >&2; exit 1; }
[ -z "$windows" ] || [ -f "$windows" ] || { echo "No $windows." >&2; exit 1; }
[ -x "$bin/generate_appcast" ] || { echo "No Sparkle in app/.deps. Run app/setup.sh." >&2; exit 1; }
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
build=$(plutil -extract CFBundleVersion raw "$app/Contents/Info.plist")
notes_url=$(cat "$root/branding/site")/changelog#$version
prefix=$repo/releases/download/v$version/
archive=$name.dmg
if [ -n "$nightly" ]; then
  notes_url=
  prefix=$repo/releases/download/$release/
  archive=$name-mac-arm64-$build.dmg
  installer=$name-windows-x64-setup-$build.exe
fi
if [ -n "${UPDATE_PRIVATE_KEY:-}" ]; then
  signing=(--ed-key-file -)
elif [ -n "${CI:-}" ]; then
  echo "In CI the signing key is UPDATE_PRIVATE_KEY; the Keychain isn't read." >&2
  exit 1
else
  signing=(--account "$name")
  key=$(plutil -extract SUPublicEDKey raw "$app/Contents/Info.plist")
  if [ "$("$bin/generate_keys" --account "$name" -p)" != "$key" ]; then
    echo "The key in the Keychain isn't the one $app carries." >&2
    exit 1
  fi
fi
private_key() { [ -z "${UPDATE_PRIVATE_KEY:-}" ] || printf '%s\n' "$UPDATE_PRIVATE_KEY"; }

work=$out/appcast
rm -rf "$work"
mkdir "$work"
cp "$dmg" "$work/$archive"
cp "$notes" "$work/${archive%.dmg}.md"
aside=$out/appcast-windows.xml
bases=$out/delta-bases.txt
: > "$bases"
before=0
case $(curl -sSL -w '%{http_code}' -o "$work/appcast.xml" "$feed") in
  200)
    before=$(python3 -I "$tools/appcast.py" aside "$work/appcast.xml" "$aside")
    python3 -I "$tools/appcast.py" bases "$work/appcast.xml" "$build" 3 > "$bases"
    ;;
  404)
    rm "$work/appcast.xml"
    printf '<rss version="2.0"><channel/></rss>\n' > "$aside"
    ;;
  *) echo "Couldn't fetch $feed." >&2 && exit 1 ;;
esac
private_key | "$bin/generate_appcast" "${signing[@]}" \
  --download-url-prefix "$prefix" \
  ${notes_url:+--full-release-notes-url "$notes_url"} \
  --embed-release-notes --maximum-deltas 0 \
  -o "$work/appcast.xml" "$work"
after=$(grep -c '<item>' "$work/appcast.xml")
if ! python3 -I "$tools/appcast.py" signed "$work/appcast.xml" "$build" || [ "$after" -lt "$before" ]; then
  echo "generate_appcast made an appcast without a signature, or lost an update: $work/appcast.xml" >&2
  exit 1
fi
base_dir=$out/delta-base
deltas=()
while read -r base url <&3; do
  rm -rf "$base_dir"
  mkdir "$base_dir"
  if ! curl -sSfL --retry 3 -o "$base_dir/base.dmg" "$url"; then
    echo "No delta from build $base: couldn't download $url." >&2
    continue
  fi
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$base_dir/volume" "$base_dir/base.dmg"
  ditto "$base_dir/volume/$name.app" "$base_dir/$name.app"
  hdiutil detach -quiet "$base_dir/volume"
  delta=$name-mac-arm64-$base-to-$build.delta
  "$bin/BinaryDelta" create "$base_dir/$name.app" "$app" "$work/$delta"
  "$bin/BinaryDelta" apply "$base_dir/$name.app" "$base_dir/applied.app" "$work/$delta"
  signature=$(private_key | "$bin/sign_update" "${signing[@]}" -p "$work/$delta")
  python3 -I "$tools/appcast.py" delta "$work/appcast.xml" "$build" "$base" "$prefix$delta" \
    "$(wc -c < "$work/$delta" | tr -d ' ')" "$signature"
  deltas+=("$work/$delta")
  echo "Delta from build $base: $(wc -c < "$work/$delta" | tr -d ' ') bytes" >&2
done 3< "$bases"
rm -rf "$base_dir" "$bases"
if [ -n "$windows" ]; then
  signature=$(private_key | "$bin/sign_update" "${signing[@]}" -p "$windows")
  python3 -I "$tools/appcast.py" finish "$work/appcast.xml" "$aside" --windows \
    "$prefix${installer:-$(basename "$windows")}" "$(wc -c < "$windows" | tr -d ' ')" \
    "$signature" "$version" "$build" "$notes_url"
else
  python3 -I "$tools/appcast.py" finish "$work/appcast.xml" "$aside"
fi
rm "$aside"
if [ -n "$nightly" ]; then
  python3 -I "$tools/appcast.py" nightly "$work/appcast.xml" "$build" 3
  rm "$work/${archive%.dmg}.md"
  [ -z "$windows" ] || cp "$windows" "$work/$installer"
fi
echo "$work/appcast.xml"
[ -n "$publish" ] || exit 0

gh release create "v$version" "$dmg" ${windows:+"$windows"} ${deltas[@]+"${deltas[@]}"} \
  --repo "$slug" --target "$(git -C "$root" rev-parse HEAD)" --title "$name $version" \
  --notes-file "$notes" --latest
gh release view "$feed_tag" --repo "$slug" > /dev/null 2>&1 ||
  gh release create "$feed_tag" --repo "$slug" --prerelease --latest=false --title "Updates" \
    --notes "The appcast every copy of $name checks for updates (app/branding/update-feed)."
gh release upload "$feed_tag" "$work/appcast.xml" --repo "$slug" --clobber
