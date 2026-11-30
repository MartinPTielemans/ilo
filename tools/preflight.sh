#!/bin/bash
set -u
top=$(git rev-parse --show-toplevel) || exit 2
cd "$top" || exit 2

hook=$(git rev-parse --git-path hooks/pre-push)
mark="# ilo: tools/preflight.sh"
case ${1:-} in
--hook)
  if [ -e "$hook" ] && ! grep -qF "$mark" "$hook"; then
    echo "preflight: $hook is another hook; it stays as it is" >&2
    exit 1
  fi
  printf '#!/bin/sh\n%s\nexec "$(git rev-parse --show-toplevel)/tools/preflight.sh"\n' "$mark" > "$hook" &&
    chmod +x "$hook" && echo "preflight: runs before each push, from $hook"
  exit
  ;;
--unhook)
  if [ -e "$hook" ] && grep -qF "$mark" "$hook"; then
    rm "$hook" && echo "preflight: no longer runs before a push"
  else
    echo "preflight: there's no preflight hook in $hook"
  fi
  exit
  ;;
--all) base= ;;
-*)
  echo "usage: tools/preflight.sh [<base> | --all | --hook | --unhook]" >&2
  exit 2
  ;;
*)
  base=${1:-$(git merge-base HEAD origin/main 2> /dev/null)} || base=
  if [ -z "$base" ]; then
    echo "preflight: no base to find changed scripts from; name one, or say --all" >&2
    exit 2
  fi
  ;;
esac

failed=
ok() { echo "ok: $1"; }
fail() {
  echo "FAIL: $1"
  failed="$failed $2"
}

out=$(mktemp "${TMPDIR:-/tmp}/preflight.XXXXXX") || exit 2
trap 'rm -f "$out"' EXIT
if command -v rustfmt > /dev/null; then
  git ls-files -z 'app/*.rs' | xargs -0 -n 25 -P 4 rustfmt --check > "$out" 2>&1 &
  formatting=$!
else
  formatting=
fi

if python3 -I tools/check-lints.py; then
  ok "lints"
else
  fail "lints: the findings above" lints
fi

if [ -z "$formatting" ]; then
  fail "rustfmt isn't installed: rustup component add rustfmt" rustfmt
elif wait "$formatting"; then
  ok "rustfmt"
else
  sed -n '1,40p' "$out"
  fail "rustfmt: the lines above aren't formatted; cargo fmt in app/ formats them" rustfmt
fi

if [ -z "$base" ]; then
  scripts=$(git ls-files -- '*.sh')
  said="every script"
else
  scripts=$( (git diff --name-only --diff-filter=d "$base" -- '*.sh'; git ls-files --others --exclude-standard -- '*.sh') | sort -u)
  said="scripts changed since $(git rev-parse --short "$base")"
fi
bad= n=0
for file in $scripts; do
  [ -f "$file" ] || continue
  n=$((n + 1))
  first=$(head -n 1 "$file")
  case $file in
  app/check/git-bash.sh)
    bash -n "$file" || bad="$bad $file" ;;
  app/check.sh | app/check/*.sh | .github/sparkle-mac-proof/*.sh)
    if [ "$first" = '#!/bin/bash' ]; then mode=; else mode=--posix; fi
    bash $mode -n "$file" || bad="$bad $file"
    if [ -n "${BASH32:-}" ]; then "$BASH32" $mode -n "$file" || bad="$bad $file(bash-3.2)"; fi
    if [ -n "$mode" ] && command -v dash > /dev/null; then dash -n "$file" || bad="$bad $file(dash)"; fi
    if grep -nE '^[^#]*(declare -A|local -A|typeset -A|\<mapfile\>|\<readarray\>|\<coproc\>|\$\{[A-Za-z_][A-Za-z0-9_]*(\[[^]]*\])?(,|\^))' "$file"; then
      bad="$bad $file(bash-4)"
    fi
    ;;
  *)
    case $first in
    '#!/bin/sh' | '#!/usr/bin/env sh') sh -n "$file" || bad="$bad $file" ;;
    *zsh*) command -v zsh > /dev/null && { zsh -n "$file" || bad="$bad $file"; } ;;
    *) bash -n "$file" || bad="$bad $file" ;;
    esac
    ;;
  esac
done
if [ -n "$bad" ]; then
  fail "scripts: these don't parse, or use what the Mac's bash 3.2 lacks:$bad" scripts
else
  ok "scripts: $n parse ($said)"
fi

if [ -n "$failed" ]; then
  echo "preflight: failed:$failed"
  exit 1
fi
echo "preflight: all passed"
