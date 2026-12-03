#!/bin/bash
set -euo pipefail

catch() {
  local dir=$1
  mkdir -p "$dir"
  dir=$(cd "$dir" && pwd)
  cat > "$dir/handler" << EOF
#!/bin/sh
# Run by the kernel as root, with the dying process's host pid, the time and the signal.
dir=$dir
umask 077
[ -e "\$dir/hold" ] && exit 0
tr '\\0' ' ' < "/proc/\$1/cmdline" | grep -q -- '--type=' && exit 0
name=\$dir/core-\$2-\$1
cat > "\$name.core"
printf '%s\\n' "\$3" "\$(readlink "/proc/\$1/exe")" > "\$name.about"
chown $(id -u):$(id -g) "\$name.core" "\$name.about"
EOF
  chmod 755 "$dir/handler"
  sudo sysctl -q -w kernel.core_pipe_limit=4 "kernel.core_pattern=|$dir/handler %P %t %s"
}

read_cores() {
  local out=$2 about core exe name runtime root signal when x
  cores=$1
  shopt -s nullglob
  trap 'rm -f "$cores"/*.core' EXIT
  mkdir -p "$out"
  if ! command -v gdb > /dev/null; then
    echo "::warning::No gdb to read the app's core with."
    return 0
  fi
  root=$(mktemp -d)
  runtime=$(flatpak info --show-runtime app.woven.browser)
  ln -s "$(flatpak info --show-location "$runtime")/files" "$root/usr"
  ln -s "$(flatpak info --show-location app.woven.browser)/files" "$root/app"
  for x in bin sbin lib lib32 lib64; do
    [ ! -e "$root/usr/$x" ] || ln -s "usr/$x" "$root/$x"
  done
  for core in "$cores"/*.core; do
    about=${core%.core}.about
    name=$(basename "${core%.core}")
    signal=$(sed -n 1p "$about")
    exe=$(sed -n 2p "$about")
    when=$(date -u -d "@$(echo "$name" | cut -d- -f2)" +%TZ)
    [ ! -e "$root$exe" ] || exe=$root$exe
    gdb -batch -nx -iex 'set auto-load off' -iex 'set debuginfod enabled off' \
      -iex "set sysroot $root" -iex 'set print frame-arguments none' -iex 'set print entry-values no' \
      -ex 'echo == The thread that died\n' -ex 'bt 40' \
      -ex 'echo == Every thread\n' -ex 'info threads' -ex 'thread apply all bt 40' \
      "$exe" "$core" 2>&1 |
      grep -v 'during file-backed mapping note processing' | sed "s#$root/#/#g" | cat -s \
        > "$out/$name.txt" || true
    rm -f "$core"
    echo "::warning::The Flatpak's ${exe##*/} died on signal $signal at $when. Its backtrace is $name.txt in the artifact woven-flatpak-traces."
    grep -E '^(Core was generated|Program terminated)' "$out/$name.txt" || true
    sed -n '/^== The thread that died/,/^== Every thread/p' "$out/$name.txt" | grep '^#' | head -15 || true
  done
}

case ${1:-} in
  catch) catch "$2" ;;
  read) read_cores "$2" "$3" ;;
  *) echo "Usage: $0 catch DIR | $0 read DIR OUT" >&2; exit 2 ;;
esac
