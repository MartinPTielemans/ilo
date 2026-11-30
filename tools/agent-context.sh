#!/bin/bash
set -euo pipefail

if [ "${1:-}" = --source ]; then
  rev=${2:-HEAD}
  limit=2000
  if ! git rev-parse --verify --quiet "$rev^{commit}" >/dev/null; then
    echo "agent-context.sh: $rev is no commit here." >&2
    exit 1
  fi
  {
    git grep -I -c '' "$rev" -- . \
      ':(exclude,glob)**/*.lock' ':(exclude,glob)**/*-lock.yaml' ':(exclude,glob)**/*-lock.json' \
      ':(exclude,glob)**/*.gen.*' ':(exclude,glob)**/*.patch' ':(exclude,glob)**/*.md' \
      ':(exclude,glob)**/.deps/**' ':(exclude,glob)**/vendor/**' \
      ':(exclude,glob)**/third_party/**' ':(exclude,glob)**/node_modules/**' || [ $? = 1 ]
  } | awk -F : -v prefix="$rev:" -v limit="$limit" '
    {
      lines = $NF
      path = substr($0, length(prefix) + 1, length($0) - length(prefix) - length(lines) - 1)
      if (lines > limit) print lines "\t" path
    }' | sort -t "$(printf '\t')" -k1,1nr -k2,2 | awk -F '\t' -v rev="$rev" -v limit="$limit" '
    NR == 1 { printf "Source files over %d lines at %s, largest first:\n", limit, rev }
    { printf "%8d  %s\n", $1, $2; total += $1 }
    END {
      if (NR == 0) printf "No source file is over %d lines at %s.\n", limit, rev
      else printf "%8d  total, %d files\n", total, NR
    }'
  exit 0
fi

rev=${1:-HEAD}
files=$(
  {
    echo AGENTS.md
    git show "$rev:AGENTS.md" | grep -o '](\([^)#]*\.md\)' | sed 's/^](//'
  } | grep -v '://' | awk '!seen[$0]++'
)
total=0
for file in $files; do
  bytes=$(git cat-file -s "$rev:$file" 2>/dev/null || echo 0)
  printf '%8d  %s\n' "$bytes" "$file"
  total=$((total + bytes))
done
printf '%8d  total\n' "$total"
