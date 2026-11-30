#!/bin/sh
set -e
root="$(cd "$(dirname "$0")/../app" && pwd)"
rework= dry=
while :; do
  case ${1:-} in
  --rework) rework=1 ;;
  --dry-run) dry=1 ;;
  *) break ;;
  esac
  shift
done
daily_name=$(cat "$root/branding/name") daily_id=$(cat "$root/branding/id")
name=$daily_name id=$daily_id build="app/build.sh prod"
if [ -n "$rework" ]; then
  name=$(cat "$root/branding/rework/name") id=$(cat "$root/branding/rework/id")
  build="app/build.sh rework"
  product=$(cat "$root/branding/product" 2>/dev/null || echo "$daily_name")
  if [ "$name" = "$daily_name" ] || [ "$id" = "$daily_id" ]; then
    echo "branding/rework names the daily app ($daily_name, $daily_id); the rework's copy never installs as it." >&2
    exit 1
  fi
  ships=
  [ "$name" != "$product" ] || ships=1
  case $id in "app.$product.rework") ;; "app.$product."*) ships=1 ;; esac
  if [ -n "$ships" ]; then
    echo "branding/rework names the product that ships ($name, $id); the rework's copy is app.$product.rework, never $product.app." >&2
    exit 1
  fi
fi
to=${1:-/Applications}
app=$root/build/Browser.app
target=$to/$name.app
bundle_id() {
  python3 -I -c 'import plistlib, sys; print(plistlib.load(open(sys.argv[1], "rb")).get("CFBundleIdentifier", ""))' \
    "$1/Contents/Info.plist" 2>/dev/null || true
}
if [ "$(bundle_id "$app")" != "$id" ]; then
  echo "$app isn't a build of $id. Make one with $build." >&2
  exit 1
fi
if [ -e "$target" ] && [ "$(bundle_id "$target")" != "$id" ]; then
  echo "$target is $(bundle_id "$target"), not $id. It's left as it is." >&2
  exit 1
fi
if pgrep -f "$target/Contents" > /dev/null; then
  echo "$name in $to is running. Quit it first." >&2
  exit 1
fi
if [ ! -w "$to" ] || { [ -e "$target" ] && [ ! -w "$target" ]; }; then
  echo "$target would need a password to replace. Nothing was installed." >&2
  exit 1
fi
if [ -n "$dry" ]; then
  echo "would install $app ($id) as $target"
  exit 0
fi
identity=${SIGN_IDENTITY:-$(security find-identity -v -p codesigning |
  sed -n 's/^ *1) [0-9A-F]* "\(.*\)"$/\1/p')}
rm -rf "$target"
ditto "$app" "$target"
codesign --force --deep --sign "${identity:--}" "$target"
requirement=$("$(dirname "$0")/requirement.sh" "$id" "${identity:--}")
[ -z "$requirement" ] || codesign --force --sign "$identity" -r="$requirement" "$target"
codesign --verify --deep --strict "$target"
echo "open $target"
