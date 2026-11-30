#!/bin/bash
set -euo pipefail
app=$(cd "$(dirname "$0")/../app" && pwd)
[ "$(uname -s)" = Linux ] || { echo "A Flatpak builds on Linux." >&2; exit 1; }
for tool in flatpak flatpak-builder; do
  command -v "$tool" >/dev/null || { echo "Needs flatpak and flatpak-builder: no $tool." >&2; exit 1; }
done

"$app/build.sh" prod
out=$app/build/flatpak
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak-builder --user --install-deps-from=flathub --force-clean --disable-rofiles-fuse \
  --state-dir="$out/state" --repo="$out/repo" "$out/app" "$app/platform/linux/flatpak/app.ilo.browser.yml"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
  "$out/repo" "$app/build/ilo.flatpak" app.ilo.browser
echo "$app/build/ilo.flatpak"
