#!/bin/bash
set -euo pipefail
[ $# -eq 1 ] || { echo "usage: check-linux.sh <work directory>" >&2 && exit 2; }

src=$("$(dirname "$0")/linux/prepare.sh" "$1")
cd "$src"
out/Default/gn gen out/Default --root-target=//browser_core
objects=$(ninja -C out/Default -t targets all | sed -n 's#^\(obj/browser_core/[^:]*\.o\):.*#\1#p')
[ -n "$objects" ] || { echo "check-linux: the build has no objects for //browser_core" >&2; exit 1; }
# shellcheck disable=SC2086
ninja -C out/Default $objects
