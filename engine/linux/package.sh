#!/bin/bash
set -euo pipefail
[ $# -eq 2 ] || { echo "usage: package.sh <work directory> <output.tar.xz>" >&2 && exit 2; }
out=$1/src/out/Default
archive=$(realpath -m "$2")

fail() {
  echo "package: $*" >&2
  exit 1
}

nm=$out/../../third_party/llvm-build/Release+Asserts/bin/llvm-nm
exports=$("$nm" -D --defined-only "$out/chrome")
grep -q ' T bc_main$' <<<"$exports" ||
  fail "chrome doesn't export the core's C API (chrome.map, core/BUILD.gn's linux_exports)"
grep -q ' T wl_display_dispatch_queue_pending$' <<<"$exports" ||
  fail "chrome doesn't export libwayland's client API (chromium-core-wayland.patch, linux_exports)"

here=$(cd "$(dirname "$0")" && pwd)
ico=$here/../../app/platform/windows/package/Assets/ilo.ico
while read -r pak sizes; do
  # shellcheck disable=SC2086
  python3 -I "$here/../icons.py" pak "$out/$pak" "$ico" $sizes || fail "$pak has Chromium's logo"
done <<'LOGOS'
resources.pak 16 24 64 64 128 128 256
chrome_100_percent.pak 16 32
chrome_200_percent.pak 16 64
LOGOS

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/Chromium"
for file in chrome chrome_100_percent.pak chrome_200_percent.pak chrome_crashpad_handler icudtl.dat \
  libEGL.so libGLESv2.so libvk_swiftshader.so libvulkan.so.1 locales resources.pak \
  v8_context_snapshot.bin vk_swiftshader_icd.json; do
  cp -r "$out/$file" "$stage/Chromium/"
done
version=$(sed -n 's/^\(MAJOR\|MINOR\|BUILD\|PATCH\)=//p' "$1/src/chrome/VERSION" | paste -sd.)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
  fail "src/chrome/VERSION gave no version: $version"
echo "$version" >"$stage/Chromium/VERSION"
for file in libqt5_shim.so libqt6_shim.so; do
  [ ! -e "$out/$file" ] || cp "$out/$file" "$stage/Chromium/"
done
XZ_OPT=-T0 tar -cJf "$archive" -C "$stage" Chromium
sha256sum "$archive" | cut -d' ' -f1 >"$archive.sha256"
echo "$archive"
