#!/bin/bash
set -uo pipefail

strip() {
  perl -0777 -ne '
    s/\r\n/\n/g;
    s/\\\n//g;
    my $literal = qr/"(?:\\.|[^"\\\n])*"|\x27(?:\\.|[^\x27\\\n])*\x27/;
    s{($literal)|//[^\n]*|/\*.*?\*/}{defined $1 ? $1 : " "}gse;
    s{($literal)|[ \t\f]+}{defined $1 ? $1 : " "}ge;
    s{($literal)|([(\[]) | ([)\],;])}{defined $1 ? $1 : defined $2 ? $2 : $3}ge;
    s/^ +| +$//mg;
    s/\n\n+/\n/g;
    s/^\n//;
    print;
  '
}

if [ "${1:-}" = --strip ]; then
  strip
  exit
fi
[ $# -ge 3 ] || {
  echo "usage: core-same.sh <a> <b>|- <path>... or core-same.sh --strip < file" >&2
  exit 2
}
cd "$(dirname "$0")/.." || exit 2
a=$1 b=$2
shift 2
if [ "$b" = - ]; then
  files=$(git diff --name-only --no-renames "$a" -- "$@") || exit 2
else
  files=$(git diff --name-only --no-renames "$a" "$b" -- "$@") || exit 2
fi
version() {
  if [ "$2" = - ]; then cat -- "$1"; else git show "$2:$1"; fi
}
same=0
while IFS= read -r file; do
  [ -n "$file" ] || continue
  case $file in
  *.h | *.hh | *.hpp | *.c | *.cc | *.cpp | *.m | *.mm | *.mojom | *.proto)
    if left=$(version "$file" "$a" 2>/dev/null | strip) &&
      right=$(version "$file" "$b" 2>/dev/null | strip) && [ "$left" = "$right" ]; then
      echo "core-same: $file differs from ${a:0:12}'s only in comments and spacing" >&2
      continue
    fi
    ;;
  esac
  same=1
done <<EOF
$files
EOF
exit $same
