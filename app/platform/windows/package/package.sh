#!/bin/bash
set -euo pipefail
release=
if [ "${1:-}" = --release ]; then
  release=1
  shift
fi
[ $# -eq 1 ] || { echo "usage: package.sh [--release] <out directory>" >&2 && exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
app=$(cd "$here/../../.." && pwd)
mkdir -p "$1"
out=$(cd "$1" && pwd)

fail() {
  echo "package: $*" >&2
  exit 1
}

name=$(cat "$app/branding/name")
product=$(cat "$app/branding/product")
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$app/Cargo.toml" | head -1)
if [ -n "$release" ] && [ "$(git -C "$app" rev-parse --is-shallow-repository)" = true ]; then
  fail "a release's build number needs the whole history: git fetch --unshallow"
fi
file_version=$("$here/version.sh")
publisher=$(git config -f "$app/branding/winget.ini" winget.publisher)
store() { git config -f "$app/branding/windows-store.ini" "store.$1"; }
dll=$app/windows/target/release/Browser.dll
engine=$app/.deps/engine
[ -f "$dll" ] || fail "no $dll. Build it with cargo build --release --features prod in app/windows."
bridge=$app/windows/target/release/mcp-bridge.exe
[ -f "$bridge" ] || fail "no $bridge, the agents' bridge. Build it as this file's head says."
command=$app/windows/target/release/ilo-command.exe
[ -f "$command" ] || fail "no $command, the ilo command. Build it as this file's head says."

alone=
if [ ! -f "$engine/chrome.exe" ]; then
  [ -z "$release" ] || fail "no engine in $engine, which setup.sh fetches."
  alone=-app-only
  echo "package: no engine in $engine, so Browser.dll is packed alone, which doesn't run."
fi
test_identity=
if store identity-name | grep -q PLACEHOLDER || store publisher | grep -q PLACEHOLDER ||
  store publisher-display-name | grep -q PLACEHOLDER; then
  [ -z "$release" ] || fail "branding/windows-store.ini still holds placeholders, not Partner Center's identity."
  test_identity=-placeholder-identity
  echo "package: the MSIX has branding/windows-store.ini's placeholders, which the Store refuses."
fi

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/app"
if [ -z "$alone" ]; then
  cp -r "$engine/." "$stage/app/"
  rm -f "$stage/app/chrome.dll.lib" "$stage/app/.from"
fi
cp "$dll" "$bridge" "$here/Assets/ilo.ico" "$stage/app/"
mkdir "$stage/app/bin"
cp "$command" "$stage/app/bin/$product.exe"
cp -R "$("$app/fetch-ublock.sh")" "$stage/app/ublock"
"$app/copy-board.sh" "$stage/app/board"
"$app/../tools/licences.sh" "$stage/app" "$app/windows/Cargo.toml" \
  "$(rustc -vV | sed -n 's/^host: //p')" --features prod

msix=$out/$name-$version-x64$alone$test_identity.msix
"$here/msix.sh" "$stage/app" "$msix"

iscc=$(command -v iscc || echo "/c/Program Files (x86)/Inno Setup 6/ISCC.exe")
[ -x "$iscc" ] || fail "no ISCC.exe: install Inno Setup 6."
MSYS2_ARG_CONV_EXCL='*' "$iscc" /Q "/DAppName=$name" "/DProduct=$product" "/DAppPublisher=$publisher" \
  "/DAppVersion=$version" "/DFileVersion=$file_version" "/DSuffix=$alone" "/DSource=$(cygpath -w "$stage/app")" \
  "/DOutput=$(cygpath -w "$out")" "$(cygpath -w "$here/ilo.iss")"

cd "$out"
sha256sum -- *.msix *.exe >SHA256SUMS
cat SHA256SUMS
