#!/bin/bash
set -euo pipefail
posix() { if command -v cygpath >/dev/null; then cygpath -u "$1"; else printf '%s\n' "$1"; fi; }
app=build/Browser copy="cp -R" tar=tar
[ "$(uname -s)" != Darwin ] || app=build/Browser.app copy="cp -cR" tar="tar --no-mac-metadata"
gone=.app-artifact-gone
case ${1:-} in
find)
  gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=$2&per_page=100" --jq \
    '[.artifacts[] | select((.expired | not) and .workflow_run.head_sha == env.GITHUB_SHA)][0].workflow_run.id // empty'
  ;;
pack)
  engine=$(posix "$2") out=$(posix "$3") root=$PWD/$app
  (cd "$app" && find . -type f | while IFS= read -r file; do
    cmp -s "$file" "$engine/$file" || printf '%s\n' "$file"
  done) >"$out.list"
  (cd "$engine" && find . -type f | while IFS= read -r file; do
    [ -e "$root/$file" ] || [ -L "$root/$file" ] || printf '%s\n' "$file"
  done) >"$app/$gone"
  echo "./$gone" >>"$out.list"
  $tar -cf "$out" -C "$app" -T "$out.list"
  rm "$app/$gone"
  echo "app-artifact: $(wc -l <"$out.list") files, $(wc -c <"$out") bytes"
  ;;
unpack)
  engine=$(posix "$2") out=$(posix "$3")
  rm -rf "$app"
  mkdir -p build
  $copy "$engine" "$app"
  tar -xf "$out" -C "$app"
  if [ -f "$app/$gone" ]; then
    (cd "$app" && while IFS= read -r file; do
      rm -f "$file"
      dir=$(dirname "$file")
      while [ "$dir" != . ] && rmdir "$dir" 2>/dev/null; do dir=$(dirname "$dir"); done
    done <"$gone" && rm "$gone")
  fi
  ;;
*) echo "usage: app-artifact.sh find <name> | pack <engine> <tar> | unpack <engine> <tar>" >&2 && exit 2 ;;
esac
