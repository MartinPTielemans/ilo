#!/bin/bash
set -euo pipefail
[ $# -ge 1 ] || { echo "usage: build.sh <work directory> [target...]" >&2 && exit 2; }
out=$1/src/out/Default
targets=("${@:2}")
[ ${#targets[@]} -gt 0 ] || targets=(chrome chrome_crashpad_handler)
. "$(dirname "$0")/../tree.sh"
apply_series "$1/src"
[ -f "$out/build.ninja" ] || (cd "$1/src" && out/Default/gn gen out/Default)
ninja -C "$out" build.ninja >/dev/null
export PYTHON_CPU_COUNT=2
jobs=${BUILD_JOBS:-$(($(awk '/^MemTotal:/ { print $2 }' /proc/meminfo) / (3 << 20)))}
exec ninja -C "$out" -j "$jobs" "${targets[@]}"
