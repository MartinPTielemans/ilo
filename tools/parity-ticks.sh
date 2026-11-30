#!/bin/bash
set -euo pipefail
repo=${PARITY_REPO:-MartinPTielemans/woven}
since=${1:-$(gh pr list -R "$repo" --state merged --base main --limit 50 \
  --search 'head:docs/parity-ticks- sort:updated-desc' --json headRefName,mergedAt \
  --jq '[.[] | select(.headRefName | test("^docs/parity-ticks-[0-9]{4}-[0-9]{2}-[0-9]{2}$")) | .mergedAt] | max // empty')}
if [ -z "$since" ]; then
  echo "no parity-ticks PR has merged yet: give the date to start from, such as $0 2026-11-09" >&2
  exit 2
fi
gh pr list -R "$repo" --state merged --base main --limit 500 --search "merged:>$since" \
  --json number,title,body --jq '
    .[] | .number as $n | (.body // "" | gsub("<!--(.|\n)*?-->"; "") | split("\n")[] | sub("\r$"; ""))
    | select(test("^\\s*Parity:")) | sub("^\\s*Parity:\\s*"; "") | select(test("^(none\\b|\\s*$)"; "i") | not)
    | "#\($n)\t\(.)"'
