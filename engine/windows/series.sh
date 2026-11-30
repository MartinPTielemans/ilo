#!/bin/bash
set -euo pipefail
src=$(cygpath -u "$1")
. "$(dirname "$0")/../tree.sh"
remove_agent_instructions "$src"
apply_series "$src"
windows_icons "$src"
