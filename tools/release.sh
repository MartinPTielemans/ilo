#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../app" && pwd)"
name=$(cat "$root/branding/name")
built=$root/build/Browser.app
out=$root/build/release
app=$out/$name.app
dmg=$out/$name.dmg
profile=${NOTARY_PROFILE:-notary}
identity=${SIGN_IDENTITY:?"name the Developer ID: SIGN_IDENTITY=\"Developer ID Application: … (TEAMID)\" (security find-identity -v -p codesigning)"}

if [ "$(plutil -extract CFBundleIdentifier raw "$built/Contents/Info.plist")" != "$(cat "$root/branding/id")" ]; then
  echo "$built isn't a prod build. Make one with app/build.sh prod." >&2
  exit 1
fi
if [ "$identity" != - ] && ! plutil -extract SUPublicEDKey raw "$built/Contents/Info.plist" > /dev/null 2>&1; then
  echo "$built has no updater. Build it with the key in app/branding/update-key (tools/appcast.sh)." >&2
  exit 1
fi

entitlements=$root/entitlements/app.plist
if [ "$identity" != - ]; then
  entitlements=$root/entitlements/release.plist
  provision=${PROVISIONING_PROFILE:-$root/entitlements/developer-id.provisionprofile}
  PROVISIONING_PROFILE=$provision "$(dirname "$0")/check-profile.sh" "$identity"
fi

rm -rf "$out"
mkdir -p "$out"
ditto --norsrc --noextattr "$built" "$app"

sign() {
  if [ "$identity" = - ]; then
    codesign --force --sign - --options runtime "$@"
  else
    codesign --force --sign "$identity" --options runtime --timestamp "$@"
  fi
}

framework=$app/Contents/Frameworks/Chromium\ Framework.framework
version=$(cd "$framework/Versions/Current" && pwd -P)
while IFS= read -r -d '' f; do
  case $(file -bh "$f") in Mach-O*) sign "$f" ;; esac
done < <(find "$version/Libraries" "$version/Helpers" -name '*.app' -prune -o -type f -print0)
for helper in "$version"/Helpers/*.app; do
  case $helper in
    *"Renderer).app" | *"GPU).app") sign --entitlements "$root/entitlements/helper-jit.plist" "$helper" ;;
    *) sign "$helper" ;;
  esac
done
sign "$framework"
sign "$app/Contents/MacOS/mcp-bridge"
sign "$app/Contents/MacOS/ilo-command"
sign "$app/Contents/MacOS/wall-launcher"
sparkle=$app/Contents/Frameworks/Sparkle.framework
if [ -d "$sparkle" ]; then
  sign "$sparkle/Versions/B/Autoupdate"
  sign "$sparkle/Versions/B/Updater.app"
  sign "$sparkle"
fi
requirement=$("$(dirname "$0")/requirement.sh" "$(cat "$root/branding/id")" "$identity")
[ "$identity" = - ] || cp "$provision" "$app/Contents/embedded.provisionprofile"
sign --entitlements "$entitlements" ${requirement:+"-r=$requirement"} "$app"
codesign --verify --deep --strict --verbose=2 "$app"
"$(dirname "$0")/start-signed.sh" "$app"
[ "$identity" = - ] && exit 0
codesign -d --entitlements - --xml "$app" 2> /dev/null | plutil -convert xml1 -o "$out/signed.plist" -
plutil -convert xml1 -o "$out/claimed.plist" "$entitlements"
if ! cmp -s "$out/signed.plist" "$out/claimed.plist" || ! cmp -s "$provision" "$app/Contents/embedded.provisionprofile"; then
  echo "$app doesn't carry $entitlements and $provision as signed." >&2
  exit 1
fi
rm "$out/signed.plist" "$out/claimed.plist"
plutil -p "$entitlements"

notarize() {
  local result id
  result=$(xcrun notarytool submit "$1" --keychain-profile "$profile" --wait)
  echo "$result"
  if ! echo "$result" | grep -q '^ *status: Accepted'; then
    id=$(echo "$result" | sed -n 's/^ *id: //p' | head -1)
    echo "Notarization didn't accept $1. Why: xcrun notarytool log $id --keychain-profile $profile" >&2
    exit 1
  fi
}

notarized=
if xcrun notarytool history --keychain-profile "$profile" > /dev/null 2>&1; then
  ditto -c -k --keepParent "$app" "$out/$name.zip"
  notarize "$out/$name.zip"
  rm "$out/$name.zip"
  xcrun stapler staple "$app"
  notarized=1
fi

"$(dirname "$0")/dmg.sh" "$app" "$dmg"
codesign --force --sign "$identity" --timestamp "$dmg"

if [ -z "$notarized" ]; then
  echo "Signed $dmg, but not notarized: there's no notarytool profile \"$profile\" in the Keychain." >&2
  echo "Make one with: xcrun notarytool store-credentials $profile, then run this again." >&2
  exit 1
fi
notarize "$dmg"
xcrun stapler staple "$dmg"
spctl -a -t exec -vv "$app"
spctl -a -t open --context context:primary-signature -vv "$dmg"

echo "$dmg"
