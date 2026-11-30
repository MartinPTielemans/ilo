#!/bin/sh
set -e
[ "$2" != - ] && [ -n "$2" ] || exit 0
certificate=$(security find-certificate -c "$2" -p 2> /dev/null) || exit 0
field() {
  echo "$certificate" | openssl x509 -noout "$1" -nameopt RFC2253 |
    sed -n "s/.*[=,]$2=\([^,]*\).*/\1/p"
}
[ "$(field -issuer O)" = "Apple Inc." ] || exit 0
team=$(field -subject OU)
[ -n "$team" ] || exit 0
echo "designated => identifier \"$1\" and anchor apple generic and certificate leaf[subject.OU] = \"$team\""
