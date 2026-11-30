#!/bin/bash
set -euo pipefail

if [ "${CI_XCODEBUILD_ACTION:-}" = test-without-building ]; then
  exit 0
fi
cd "$(dirname "$0")/.."

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1
command -v xcodegen > /dev/null || brew install xcodegen
command -v cargo > /dev/null || brew install rust

[ -d Blocking/Rules ] || Blocking/build.sh

[ -d ilo.xcodeproj ] || xcodegen generate
