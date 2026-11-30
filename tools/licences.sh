#!/bin/sh
set -e
[ $# -ge 3 ] || { echo "usage: $0 <folder> <Cargo.toml> <target triple> [cargo metadata flags...]" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
folder=$1
shift
cp "$root/LICENSE" "$root/NOTICE" "$folder/"
python=python3
command -v python3 > /dev/null || python=python
"$python" -I -X utf8 "$root/tools/third-party.py" "$@" > "$folder/THIRD-PARTY.txt"
