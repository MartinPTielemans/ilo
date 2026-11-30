#!/bin/bash
set -euo pipefail
fail() {
  echo "flatpak-repo: $*" >&2
  exit 1
}
[ $# -eq 4 ] || fail "usage: tools/flatpak-repo.sh <ilo.flatpak> <repo> <URL> <out>"
bundle=$1
repo=$2
url=${3%/}/
out=$4
[ -n "${FLATPAK_GPG_KEY:-}" ] || fail "no FLATPAK_GPG_KEY, the key the repository is signed with."
for tool in flatpak ostree gpg; do
  command -v "$tool" >/dev/null || fail "needs flatpak, ostree and gpg: no $tool."
done
id=app.ilo.browser
name=$(cat "$(dirname "$0")/../app/branding/name")
flathub=https://dl.flathub.org/repo/flathub.flatpakrepo

gpghome=$(mktemp -d)
trap 'rm -rf "$gpghome"' EXIT
printf '%s\n' "$FLATPAK_GPG_KEY" | gpg --homedir "$gpghome" --batch --quiet --import 2>/dev/null ||
  fail "FLATPAK_GPG_KEY isn't a GPG key."
key=$(gpg --homedir "$gpghome" --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" { print $10; exit }')
[ -n "$key" ] || fail "FLATPAK_GPG_KEY holds no private key."
gpg --homedir "$gpghome" --batch --export "$key" >"$gpghome/public.gpg"
sign=(--gpg-sign="$key" --gpg-homedir="$gpghome")

[ -f "$repo/config" ] || ostree init --repo="$repo" --mode=archive-z2
mkdir -p "$repo"/refs/{heads,mirrors,remotes} "$repo"/{objects,state,tmp/cache,extensions}
flatpak build-import-bundle "${sign[@]}" --update-appstream --no-update-summary "$repo" "$bundle"
flatpak build-update-repo "${sign[@]}" --title="$name" --prune --prune-depth=2 \
  --generate-static-deltas "$repo"
ref=$(ostree refs --repo="$repo" | grep -x "app/$id/x86_64/[^/]*") ||
  fail "$repo has no x86_64 build of $id."
branch=${ref##*/}

mkdir -p "$out"
flatpak build-bundle --repo-url="$url" --gpg-keys="$gpghome/public.gpg" --runtime-repo="$flathub" \
  "$repo" "$out/ilo-linux-x86_64.flatpak" "$id" "$branch"
cat >"$out/ilo.flatpakref" <<EOF
[Flatpak Ref]
Name=$id
Branch=$branch
Title=$name
Url=$url
RuntimeRepo=$flathub
IsRuntime=false
SuggestRemoteName=$name
GPGKey=$(base64 -w0 "$gpghome/public.gpg")
EOF
echo "flatpak-repo: $ref, $(ostree rev-parse --repo="$repo" "$ref"), in $repo for $url" >&2
