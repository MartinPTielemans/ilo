#!/bin/bash
set -euo pipefail
out=$1 framework=$2 dest=$3 home_ok=${4:-}
asset=Chromium-mac-arm64-dSYMs.tar.xz

fail() {
  echo "mac-dsyms: $*" >&2
  exit 1
}
uuid() { dwarfdump --uuid "$1" | awk '$1 == "UUID:" && $3 == "(arm64)" { print $2; exit }'; }

[ -d "$out/Chromium Framework.dSYM" ] ||
  fail "$out has no Chromium Framework.dSYM. An official build writes one (enable_dsyms)."
want=$(uuid "$framework")
got=$(uuid "$out/Chromium Framework.dSYM")
[ -n "$want" ] && [ "$want" = "$got" ] ||
  fail "Chromium Framework.dSYM is ${got:-without a UUID} and the framework is ${want:-without one}: the dSYMs are another build's."

names=$(find "$out/Chromium.app" | sed 's|.*/||; s/\.app$//; s/\.framework$//' | sort -u)
set --
framework_in=
for dsym in "$out"/*.dSYM; do
  name=${dsym##*/}
  grep -qxF "${name%.dSYM}" <<<"$names" || continue
  set -- "$@" "$name"
  [ "$name" != "Chromium Framework.dSYM" ] || framework_in=1
done
[ $# -gt 0 ] && [ -n "$framework_in" ] ||
  fail "$# of $out's dSYMs are of what Chromium.app holds, and Chromium Framework.dSYM isn't one of them."
if [ -z "${GITHUB_ACTIONS:-}" ] && [ "$home_ok" != home-ok ]; then
  for name; do
    status=0
    grep -rqaF "${HOME:?}/" "$out/$name" || status=$?
    case $status in
    0) fail "$name holds this account's home directory, its build directory, so none is packed: publishing one waits on the owner's yes (#2951)." ;;
    1) ;;
    *) fail "couldn't read $name's DWARF." ;;
    esac
  done
fi

mkdir -p "$dest"
archive=$dest/$asset
tar -cJf "$archive" --no-mac-metadata --options xz:threads=0 -C "$out" "$@"
size=$(stat -f %z "$archive")
[ "$size" -lt 2147483648 ] || { rm "$archive"; fail "$asset is $size bytes, over the 2 GiB a release asset can be."; }
shasum -a 256 "$archive" | cut -d' ' -f1 >"$archive.sha256"
echo "mac-dsyms: packed $asset, $((size / 1048576)) MiB, for the framework $want, with $# dSYMs:" >&2
printf '  %s\n' "$@" >&2
