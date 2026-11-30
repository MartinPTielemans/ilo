#!/bin/sh
set -e
cd "$(dirname "$0")/branding"
name=$(cat name)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
xcrun swiftc -O ../icon-outline.swift -o "$tmp/icon-outline"
"$tmp/icon-outline" ../assets/brand/knot.svg "$name.icon/Assets/knot.svg"
for drawing in knot knot-32 knot-16; do
  "$tmp/icon-outline" "../assets/brand/$drawing.svg" "outline/$drawing.svg" lines
done
flatpak=../platform/linux/flatpak/$(cat id).svg
shape=$(sed 's/.* d="\([^"]*\)".*/\1/' "$name.icon/Assets/knot.svg")
sed "s| d=\"[^\"]*\"| d=\"$shape\"|" "$flatpak" > "$tmp/flatpak.svg"
cp "$tmp/flatpak.svg" "$flatpak"
xcrun actool "$name.icon" --compile "$tmp" --platform macosx --minimum-deployment-target 26.0 \
  --app-icon "$name" --output-partial-info-plist "$tmp/partial.plist" > /dev/null
cp "$tmp/Assets.car" "$tmp/$name.icns" .
