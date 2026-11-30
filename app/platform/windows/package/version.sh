#!/bin/bash
set -euo pipefail
echo "1.0.$(git rev-list --count "${1:-HEAD}").0"
