#!/bin/bash
set -euo pipefail
tools="$(cd "$(dirname "$0")" && pwd)"
usage="usage: tools/nightly-release.sh FEED RELEASE COMMIT TITLE NOTES DIR
  Publishes DIR's packages as the prerelease RELEASE on COMMIT, then DIR/appcast.xml in FEED,
  then deletes the builds and FEED's files the appcast no longer points at (tools/nightly-release.py)."
[ $# -eq 6 ] || { echo "$usage" >&2; exit 2; }
feed=$1 release=$2 commit=$3 title=$4 notes=$5 dir=$6
repo=${GITHUB_REPOSITORY:?}
r=(--repo "$repo")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

releases() {
  gh api --paginate "repos/$repo/releases?per_page=100" \
    --jq '.[] | select(.draft | not) | {tag: .tag_name, assets: [.assets[].name]}'
}

releases > "$scratch/before.jsonl"
python3 -I "$tools/nightly-release.py" check "$repo" "$feed" "$release" "$dir/appcast.xml" "$dir" "$scratch/before.jsonl" \
  > "$scratch/packages"
packages=()
while IFS= read -r name; do
  packages+=("$dir/$name")
done < "$scratch/packages"
[ ${#packages[@]} -gt 0 ] || { echo "$dir has no packages for $release." >&2; exit 1; }

gh release view "$release" "${r[@]}" > /dev/null 2>&1 ||
  gh release create "$release" "${r[@]}" --prerelease --latest=false --target "$commit" \
    --title "$title" --notes-file "$notes"
gh release upload "$release" "${r[@]}" --clobber "${packages[@]}"

{
  echo "The feed a copy with Get nightly builds on, in Settings › About, updates from. Its appcast.xml lists each OS's newest three nightlies, each a prerelease of its own, tagged v<version>-${feed#woven-}.<build>."
  echo
  echo "Newest: [$title](https://github.com/$repo/releases/tag/$release)"
} > "$scratch/feed.md"
gh release view "$feed" "${r[@]}" > /dev/null 2>&1 ||
  gh release create "$feed" "${r[@]}" --prerelease --latest=false --title "$feed" --notes-file "$scratch/feed.md"
gh release upload "$feed" "${r[@]}" --clobber "$dir/appcast.xml"
gh release edit "$feed" "${r[@]}" --notes-file "$scratch/feed.md"
url=https://github.com/$repo/releases/download/$feed/appcast.xml
served=
for wait in 5 10 20 40 0; do
  if curl -fsSL --retry 3 "$url" | cmp -s - "$dir/appcast.xml"; then
    served=1
    break
  fi
  [ "$wait" = 0 ] || sleep "$wait"
done
[ -n "$served" ] || { echo "$url isn't the appcast just uploaded, so nothing was deleted." >&2; exit 1; }

releases > "$scratch/after.jsonl"
python3 -I "$tools/nightly-release.py" prune "$repo" "$feed" "$dir/appcast.xml" "$scratch/after.jsonl" > "$scratch/prune"
while read -r kind name; do
  case $kind in
    release) gh release delete "$name" "${r[@]}" --cleanup-tag -y ;;
    asset) gh release delete-asset "$feed" "$name" "${r[@]}" -y ;;
  esac
  echo "Deleted $kind $name: the appcast no longer points at it."
done < "$scratch/prune"
