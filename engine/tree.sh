engine=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

unlink_esbuild() {
  local module=$1/third_party/devtools-frontend/src/node_modules/esbuild
  if [ -L "$module" ]; then
    rm "$module"
  fi
}

remove_agent_instructions() {
  local src=$1
  find "$src" \( -name AGENTS.md -o -name CLAUDE.md -o -name GEMINI.md -o -name SKILL.md \
    -o -name .cursorrules -o -name .rules -o -name copilot-instructions.md \) \
    \( -type f -o -type l \) -delete
  find "$src" \( -name .claude -o -name .gemini -o -name .cursor -o -name .agents \) -type d -prune \
    -exec rm -rf {} +
  rm -rf "$src/agents"
}

windows_icons() {
  local theme=$1/chrome/app/theme/chromium/win name
  local ico=$engine/../app/platform/windows/package/Assets/ilo.ico
  for name in chromium chromium_doc chromium_pdf; do
    cmp -s "$ico" "$theme/$name.ico" || cp "$ico" "$theme/$name.ico"
  done
}

linux_icons() {
  local theme=$1/chrome/app/theme size file png
  local ico=$engine/../app/platform/windows/package/Assets/ilo.ico
  png=$(mktemp)
  while read -r size file; do
    python3 -I "$engine/icons.py" png "$ico" "$size" "$png"
    cmp -s "$png" "$theme/$file" || cp "$png" "$theme/$file"
  done <<'LOGOS'
16 chromium/product_logo_16.png
24 chromium/product_logo_24.png
64 chromium/product_logo_64.png
128 chromium/product_logo_128.png
64 chromium/linux/product_logo_64.png
128 chromium/linux/product_logo_128.png
256 chromium/linux/product_logo_256.png
16 default_100_percent/chromium/linux/product_logo_16.png
32 default_100_percent/chromium/product_logo_32.png
64 default_200_percent/chromium/product_logo_32.png
LOGOS
  rm -f "$png"
}

rebased_platform() {
  local tag
  tag=$(git config -f "$engine/pins.ini" "$1.tag") || return 1
  [ -d "$engine/patches/$1" ] && [ "${tag%%-*}" != "$(git config -f "$engine/pins.ini" chromium.version)" ]
}

rebase_platform() {
  local dir=$1 name=$2 copies=$engine/patches/$2 uc_tag file
  rebased_platform "$name" || return 0
  uc_tag=$(git config -f "$engine/pins.ini" ungoogled-chromium.tag)
  git -C "$dir/ungoogled-chromium" fetch -q --depth 1 origin "refs/tags/$uc_tag:refs/tags/$uc_tag"
  git -C "$dir/ungoogled-chromium" -c advice.detachedHead=false checkout -q "refs/tags/$uc_tag"
  for file in $(cd "$copies" && find patches -name '*.patch' -type f | sort); do
    if [ ! -f "$dir/$file" ]; then
      echo "$name has no $file for ilo's rebased copy to replace" >&2
      return 1
    fi
    if grep -q '^--- ' "$copies/$file"; then
      cp "$copies/$file" "$dir/$file"
    else
      grep -vxF "${file#patches/}" "$dir/patches/series" >"$dir/patches/series.new" || true
      mv "$dir/patches/series.new" "$dir/patches/series"
    fi
  done
  for file in $(cd "$copies" && find . -type f ! -path './patches/*' | sed 's|^\./||' | sort); do
    if [ ! -f "$dir/$file" ]; then
      echo "$name has no $file for ilo's rebased copy to replace" >&2
      return 1
    fi
    cp "$copies/$file" "$dir/$file"
  done
}

platform_stamp() {
  local sum
  rebased_platform "$1" || { echo "$2" && return; }
  sum=$(cd "$engine/patches/$1" && find . -type f | sort | xargs cat | cksum | cut -d' ' -f1)
  echo "$2 on ungoogled-chromium $(git config -f "$engine/pins.ini" ungoogled-chromium.tag), rebased $sum"
}

check_ungoogled() {
  local uc=$1 platform_tag=$2 version uc_tag pinned tag_version
  version=$(git config -f "$engine/pins.ini" chromium.version)
  tag_version=${platform_tag##* }
  tag_version=${tag_version%%-*}
  if [ "$tag_version" != "$version" ] && ! rebased_platform "${platform_tag%% *}"; then
    if [ "$(cat "$uc/chromium_version.txt")" != "$tag_version" ]; then
      echo "$platform_tag builds Chromium $(cat "$uc/chromium_version.txt"), not $tag_version" >&2
      exit 1
    fi
    return
  fi
  uc_tag=$(git config -f "$engine/pins.ini" ungoogled-chromium.tag)
  pinned=$(git ls-remote https://github.com/ungoogled-software/ungoogled-chromium.git \
    "refs/tags/$uc_tag^{}" | cut -f1)
  git -C "$uc" fetch -q --deepen=20
  if ! git -C "$uc" merge-base --is-ancestor "$pinned" HEAD 2>/dev/null; then
    echo "$platform_tag doesn't build ungoogled-chromium $uc_tag" >&2
    exit 1
  fi
  if [ "$(cat "$uc/chromium_version.txt")" != "$version" ]; then
    echo "ungoogled-chromium $uc_tag is for Chromium $(cat "$uc/chromium_version.txt"), not $version" >&2
    exit 1
  fi
}

apply_series() {
  local src=$1 platform=${2:-} kept=$1/.browser_core-series name patch first=0 i list
  local -a names=() applied=()
  ln -sfn "$(dirname "$engine")/core" "$src/browser_core"
  list=$(series_for "$(sed -n 's/^MAJOR=//p' "$src/chrome/VERSION")" "$platform") || exit 1
  while read -r name; do [ -z "$name" ] || names+=("$name"); done <<<"$list"
  if [ -f "$kept/series" ]; then
    while read -r name; do applied+=("$name"); done <"$kept/series"
  elif ! series_fits "$src" "${names[@]}"; then
    unapply_history "$src" "${names[@]}"
  fi
  while [ "$first" -lt "${#applied[@]}" ] && [ "${applied[first]}" = "${names[first]:-}" ] &&
    cmp -s "$kept/${applied[first]}" "$engine/patches/${applied[first]}"; do
    first=$((first + 1))
  done
  for ((i = ${#applied[@]} - 1; i >= first; i--)); do
    patch -d "$src" -p1 -F0 -R -s <"$kept/${applied[i]}" ||
      { echo "${applied[i]} won't come out of the tree" >&2 && exit 1; }
    echo "took out ${applied[i]}" >&2
  done
  mkdir -p "$kept"
  : >"$kept/series"
  for ((i = 0; i < first; i++)); do echo "${applied[i]}" >>"$kept/series"; done
  for ((i = first; i < ${#names[@]}; i++)); do
    name=${names[i]}
    patch=$engine/patches/$name
    if patch -d "$src" -p1 -F0 -N --dry-run -s <"$patch" >/dev/null 2>&1; then
      patch -d "$src" -p1 -F0 -N -s <"$patch"
      echo "applied $name" >&2
    elif ! patch -d "$src" -p1 -F0 -R --dry-run -s <"$patch" >/dev/null 2>&1; then
      echo "$name has drifted: it doesn't apply, and it isn't in the tree" >&2
      exit 1
    fi
    mkdir -p "$(dirname "$kept/$name")"
    cp "$patch" "$kept/$name"
    echo "$name" >>"$kept/series"
  done
}

series_for() {
  local major=$1 platform=${2:-} name when
  [ -n "$major" ] || { echo "series: no Chromium major for the tree" >&2 && return 1; }
  while read -r name when; do
    [ "${name%%/*}" != mac ] || [ "$platform" = mac ] || continue
    case $when in
      '') ;;
      '<'*) [ "$major" -lt "${when#<}" ] || continue ;;
      '>='*) [ "$major" -ge "${when#>=}" ] || continue ;;
      *) echo "series: $name ends in $when, which is neither <N nor >=N" >&2 && return 1 ;;
    esac
    echo "$name"
  done < <(grep -v -e '^#' -e '^$' "$engine/series")
}

series_fits() {
  local src=$1 name file try fits=0
  shift
  try=$(mktemp -d)
  for name in "$@"; do
    for file in $(sed -n 's|^+++ b/\([^[:space:]]*\).*|\1|p' "$engine/patches/$name"); do
      [ ! -e "$src/$file" ] || [ -e "$try/$file" ] ||
        { mkdir -p "$(dirname "$try/$file")" && cp "$src/$file" "$try/$file"; }
    done
  done
  for name in "$@"; do
    patch -d "$try" -p1 -F0 -N -s <"$engine/patches/$name" >/dev/null 2>&1 ||
      patch -d "$try" -p1 -F0 -R --dry-run -s <"$engine/patches/$name" >/dev/null 2>&1 ||
      { fits=1 && break; }
  done
  rm -rf "$try"
  return "$fits"
}

unapply_history() {
  local src=$1 name rev i
  shift
  local -a names=("$@")
  for ((i = ${#names[@]} - 1; i >= 0; i--)); do
    name=${names[i]}
    for rev in $(git -C "$engine" log --format=%H -- "patches/$name"); do
      if git -C "$engine" show "$rev:./patches/$name" |
        patch -d "$src" -p1 -F0 -R --dry-run -s >/dev/null 2>&1; then
        git -C "$engine" show "$rev:./patches/$name" | patch -d "$src" -p1 -F0 -R -s
        echo "took out $name as of ${rev:0:12}" >&2
        break
      fi
    done
  done
}
