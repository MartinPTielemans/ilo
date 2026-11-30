#!/bin/sh
set -e
cd "$(dirname "$0")"
ZED_REV=b36b283021c48f1712714b8a0e2ad6ffb578920b
ZED_URL=https://github.com/zed-industries/zed
PATCHES="gpui-macos-embedded.patch gpui-windows-embedded.patch gpui-linux-embedded.patch \
  gpui-scale.patch gpui-wgpu.patch gpui-apple-atlas.patch"
mkdir -p .deps
sha256() { if command -v shasum >/dev/null; then shasum -a 256 "$@"; else sha256sum "$@"; fi; }

cache=${ILO_SETUP_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/ilo-setup}
[ -z "${GITHUB_ACTIONS:-}" ] || cache=
case $(uname -s) in MINGW*) cache= ;; esac
shared=$cache
[ -z "${ILO_SETUP_LOCAL:-}" ] || shared=
changed=$(git status --porcelain -- patches 2>/dev/null || echo unknown)
if [ -n "$shared" ] && [ -n "$changed" ]; then
  echo "setup: patches/ has changes not yet committed, so GPUI is a checkout of its own." >&2
  shared=
fi
if [ -n "$shared" ] && [ -d .deps/zed ] && [ ! -L .deps/zed ]; then
  echo "setup: .deps/zed is a checkout of its own, kept; remove it to share the cache's." >&2
  shared=
fi

locked=
lock() {
  [ -z "$locked" ] || return 0
  mkdir -p "$cache"
  trap unlock EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM HUP
  waited=0
  until ln -s "$$" "$cache/lock" 2>/dev/null; do
    holder=$(readlink "$cache/lock" 2>/dev/null || true)
    if [ -n "$holder" ] && ! kill -0 "$holder" 2>/dev/null; then
      echo "setup: process $holder, which has ended, holds $cache/lock." >&2
      echo "setup: remove it if no setup is running." >&2
      exit 1
    fi
    [ "$waited" -gt 0 ] ||
      echo "setup: waiting for the setup${holder:+ in process $holder} using $cache" >&2
    waited=$((waited + 1))
    [ "$waited" -lt 1800 ] || { echo "setup: $cache/lock was held for 30 minutes" >&2; exit 1; }
    sleep 1
  done
  locked=1
}
unlock() {
  if [ -n "$cache" ] && [ "$(readlink "$cache/lock" 2>/dev/null)" = "$$" ]; then
    rm -f "$cache/lock"
  fi
  locked=
}
archive() {
  echo "$3  $1" | sha256 -c --status 2>/dev/null && return
  [ -z "$cache" ] || lock
  if ! echo "$3  $1" | sha256 -c --status 2>/dev/null; then
    curl -sSfL --retry 5 "$2" -o "$1.part"
    echo "$3  $1.part" | sha256 -c --status
    mv "$1.part" "$1"
  fi
}
archives=.deps
if [ -n "$cache" ]; then
  archives=$cache/archives
  mkdir -p "$archives"
fi
apply() {
  (cd "$1" && shift && GIT_CEILING_DIRECTORIES=$cache git apply "$@")
}
seal() {
  chmod -R a-w "$1.part"
  mv "$1.part" "$1"
}
unbuilt() {
  if [ -e "$1.part" ]; then
    chmod -R u+w "$1.part"
    rm -rf "$1.part"
  fi
}
RECIPE=1
unagent() {
  find "$1" \( -name AGENTS.md -o -name CLAUDE.md -o -name GEMINI.md -o -name .rules \
    -o -name .cursorrules -o -name .windsurfrules -o -name .clinerules -o -name copilot-instructions.md \
    -o -name .agents -o -name .claude -o -name .codex -o -name .cursor -o -name .factory \
    -o -name .gemini -o -name .junie \) -prune -exec rm -rf {} +
}
pin=refs/tags/pin-$ZED_REV
mirror() {
  lock
  [ -d "$cache/zed.git" ] || git init -q --bare "$cache/zed.git"
  git -C "$cache/zed.git" rev-parse -q --verify "$pin" >/dev/null && return
  git -C "$cache/zed.git" cat-file -e "$ZED_REV^{commit}" 2>/dev/null ||
    git -C "$cache/zed.git" fetch -q --depth 1 "$ZED_URL" "$ZED_REV"
  git -C "$cache/zed.git" update-ref "$pin" "$ZED_REV"
}

if [ -n "$shared" ]; then
  key=$({ echo "zed $ZED_REV $RECIPE"; for p in $PATCHES; do cat "patches/$p"; done; } | sha256)
  key=$(echo "$key" | cut -c1-16)
  tree=$cache/zed/$(echo "$ZED_REV" | cut -c1-12)-$key
  [ -d "$tree" ] || mirror
  if [ ! -d "$tree" ]; then
    mkdir -p "$cache/zed"
    unbuilt "$tree"
    mkdir "$tree.part"
    GIT_INDEX_FILE=$cache/zed.index git -C "$cache/zed.git" -c core.autocrlf=false \
      --work-tree="$tree.part" read-tree "$ZED_REV"
    GIT_INDEX_FILE=$cache/zed.index git -C "$cache/zed.git" -c core.autocrlf=false \
      --work-tree="$tree.part" checkout-index -a
    rm -f "$cache/zed.index"
    unagent "$tree.part"
    (set --; for p in $PATCHES; do set -- "$@" "$PWD/patches/$p"; done; apply "$tree.part" "$@")
    seal "$tree"
  fi
  rm -f .deps/zed
  ln -s "$tree" .deps/zed
else
  if [ ! -d .deps/zed ] || [ -L .deps/zed ]; then
    rm -f .deps/zed
    if [ -n "$cache" ]; then
      mirror
      git clone -q -c core.autocrlf=false --no-checkout "$cache/zed.git" .deps/zed
    else
      git clone -c core.autocrlf=false -c core.longpaths=true --filter=blob:none --no-checkout \
        "$ZED_URL" .deps/zed
    fi
    git -C .deps/zed checkout -q "$ZED_REV"
  fi
  git -C .deps/zed reset -q
  git -C .deps/zed checkout -q -- .
  git -C .deps/zed clean -fdq
  if [ "$(git -C .deps/zed rev-parse HEAD)" != "$ZED_REV" ]; then
    origin=$(git -C .deps/zed config remote.origin.url || true)
    if [ -n "$cache" ] && [ "$origin" = "$cache/zed.git" ]; then
      mirror
      git -C .deps/zed fetch -q --depth 1 origin "$pin"
    else
      git -C .deps/zed fetch -q origin "$ZED_REV"
    fi
    git -C .deps/zed checkout -q "$ZED_REV"
  fi
  unagent .deps/zed
  (set --; for p in $PATCHES; do set -- "$@" "$PWD/patches/$p"; done; git -C .deps/zed apply "$@")
fi

vendor() {
  crate=$archives/$1-$2.crate
  archive "$crate" "https://static.crates.io/crates/$1/$1-$2.crate" "$3"
  rm -rf ".deps/$1" ".deps/$1-$2"
  if [ -n "$shared" ]; then
    built=$cache/crates/$1-$2-$({ echo "$3 $RECIPE"; cat "patches/$4"; } | sha256 | cut -c1-16)
    [ -d "$built" ] || lock
    if [ ! -d "$built" ]; then
      mkdir -p "$cache/crates"
      unbuilt "$built"
      mkdir "$built.part"
      tar xzf "$crate" -C "$built.part" --strip-components 1
      apply "$built.part" "$PWD/patches/$4"
      seal "$built"
    fi
    ln -s "$built" ".deps/$1"
    return
  fi
  tar xzf "$crate" -C .deps
  mv ".deps/$1-$2" ".deps/$1"
  git -C ".deps/$1" init -q
  git -C ".deps/$1" config core.autocrlf false
  git -C ".deps/$1" add -A
  git -C ".deps/$1" -c user.name=setup -c user.email=setup@localhost commit -s -qm upstream
  git -C ".deps/$1" apply "$PWD/patches/$4"
}
vendor accesskit_macos 0.26.3 ce02dc63b43f0c9296af9ac946312a2dc8814427d7a64d2d600971dac55b6076 \
  accesskit-macos-actions.patch
vendor accesskit_atspi_common 0.19.1 \
  023da0e5097f46df7092d5280b02efb9bbf8d93298daeced42652463e357d636 accesskit-atspi-expanded.patch

if [ "$(uname -s)" = Darwin ]; then
  SPARKLE=2.10.1
  SPARKLE_SHA256=1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27
  sparkle=$archives/Sparkle-$SPARKLE.tar.xz
  archive "$sparkle" \
    "https://github.com/sparkle-project/Sparkle/releases/download/$SPARKLE/Sparkle-$SPARKLE.tar.xz" \
    "$SPARKLE_SHA256"
  rm -rf .deps/Sparkle
  mkdir .deps/Sparkle
  tar xJf "$sparkle" -C .deps/Sparkle
fi

unlock

case $(uname -s) in
  Darwin)
    engines=$(cd .. && pwd)/engine
    case ${1:-} in
      "")
        engine=$engines/.deps/src/out/Release/Chromium.app
        [ -d "$engine" ] || engine=$("$engines/fetch.sh")
        ;;
      dev) engine=$engines/.deps/src/out/Dev/Chromium.app ;;
      prebuilt) engine=$("$engines/fetch.sh") ;;
      ui) ;;
      *) echo "usage: setup.sh [dev|prebuilt|ui]" >&2 && exit 2 ;;
    esac
    if [ "${1:-}" = ui ]; then
      rm -f .deps/Chromium.app
    else
      [ -d "$engine" ] || { echo "No engine at $engine. Build it with engine/build.sh ${1:-}." >&2; exit 1; }
      ln -sfn "$engine" .deps/Chromium.app
    fi
    ;;
  Linux)
    engines=$(cd .. && pwd)/engine
    if engine=$("$engines/fetch.sh"); then
      ln -sfn "$engine" .deps/engine
    else
      echo "No Linux engine for this checkout yet, so only the tests and the preview build." >&2
    fi
    ;;
  MINGW*)
    engines=$(cd .. && pwd)/engine
    if engine=$("$engines/fetch.sh"); then
      if [ "$(cat .deps/engine/.from 2>/dev/null)" != "$engine" ]; then
        rm -rf .deps/engine
        cp -r "$engine" .deps/engine
        echo "$engine" >.deps/engine/.from
      fi
    else
      echo "No Windows engine for this checkout yet, so only the tests and the preview build." >&2
    fi
    ;;
esac
