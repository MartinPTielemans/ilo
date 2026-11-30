#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
app=$1
dmg=$2
name=$(basename "$app" .app)

work=$(mktemp -d)
mount=$work/mount
cleanup() {
  hdiutil detach -quiet -force "$mount" 2> /dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

src=$work/src
mkdir -p "$src/.background"
ditto "$app" "$src/$name.app"
ln -s /Applications "$src/Applications"
tiffutil -cathidpicheck "$here/dmg/background.png" "$here/dmg/background@2x.png" \
  -out "$src/.background/background.tiff" 2> /dev/null
cp "$here/../app/branding/ilo.icns" "$src/.VolumeIcon.icns"

size=$(($(du -sm "$src" | cut -f1) + 16))
hdiutil create -quiet -volname "$name" -fs HFS+ -srcfolder "$src" -size "${size}m" -format UDRW \
  -ov "$work/rw.dmg"
mkdir "$mount"
hdiutil attach -quiet -nobrowse -noautoopen -owners off -mountpoint "$mount" "$work/rw.dmg"
python3 "$here/dmg/layout.py" "$mount" "$name" "$name.app"
xattr -wx com.apple.FinderInfo \
  0000000000000000040000000000000000000000000000000000000000000000 "$mount"
rm -rf "$mount/.fseventsd" "$mount/.Trashes"
hdiutil detach -quiet "$mount"

rm -f "$dmg"
hdiutil convert -quiet "$work/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$dmg"
