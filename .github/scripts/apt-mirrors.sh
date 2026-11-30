#!/bin/sh
set -eu
list=${1:-/etc/apt/apt-mirrors.txt}
[ -f "$list" ] || exit 0
release=$(. /etc/os-release && echo "$VERSION_CODENAME")
sudo=
[ "$(id -u)" = 0 ] || sudo=sudo
up=
down=
for url in $(cut -f1 "$list" | grep .) http://mirrors.edge.kernel.org/ubuntu/; do
  case " $up $down " in *" $url "*) continue ;; esac
  if curl -fsS --max-time 10 -o /dev/null "${url%/}/dists/$release/InRelease" 2>/dev/null; then
    up="$up $url"
  else
    down="$down $url"
  fi
done
n=0
for url in $up $down; do
  n=$((n + 1))
  printf '%s\tpriority:%d\n' "$url" "$n"
done | $sudo tee "$list" > /dev/null
echo "apt mirrors: answering:${up:- none}; not answering:${down:- none}"
