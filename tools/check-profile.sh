#!/bin/bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../app" && pwd)"
identity=$1
profile=${PROVISIONING_PROFILE:-$root/entitlements/developer-id.provisionprofile}
entitlements=$root/entitlements/release.plist
days=${PROFILE_DAYS:-30}
warn_days=${CERTIFICATE_DAYS:-60}
renew="Make a new one in the developer portal and commit it (docs/releasing.md)."
fail() {
  echo "$profile $*" >&2
  exit 1
}

granted=$(mktemp)
trap 'rm -f "$granted"' EXIT
security cms -D -i "$profile" > "$granted" 2> /dev/null || fail "isn't a provisioning profile. $renew"

app_id=${PROFILE_APP_ID:-$(/usr/libexec/PlistBuddy -c 'Print :com.apple.application-identifier' "$entitlements")}
for_id=$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.application-identifier' "$granted" 2> /dev/null || true)
[ "$for_id" = "$app_id" ] || fail "is for the App ID ${for_id:-(none)}, not $app_id. $renew"

certificate=$(security find-certificate -c "$identity" -p 2> /dev/null) || fail "can't be checked: no certificate \"$identity\" in the Keychain."
signer=$(echo "$certificate" | openssl x509 -noout -fingerprint -sha1 | sed 's/.*=//; s/://g')
listed=
i=0
while listing=$(plutil -extract "DeveloperCertificates.$i" raw -o - "$granted" 2> /dev/null); do
  [ "$(echo "$listing" | base64 -D | shasum -a 1 | cut -d ' ' -f 1 | tr a-f A-F)" != "$signer" ] || listed=1
  i=$((i + 1))
done
[ -n "$listed" ] || fail "doesn't list the signing certificate, \"$identity\" (SHA-1 $signer). $renew"

expires=$(plutil -extract ExpirationDate raw "$granted")
[ "$(date -j -u -f '%Y-%m-%dT%H:%M:%SZ' "$expires" +%s)" -gt $(($(date +%s) + days * 86400)) ] ||
  fail "expires on $expires, within $days days. $renew"
ends=$(echo "$certificate" | openssl x509 -noout -enddate | sed 's/^notAfter=//')
renew_certificate="Renew the certificate in MAC_CERTIFICATE_P12, then the profile with it. $renew"
echo "$certificate" | openssl x509 -noout -checkend 0 > /dev/null ||
  fail "lists a certificate that expired on $ends, which can't sign. $renew_certificate"
if ! echo "$certificate" | openssl x509 -noout -checkend $((warn_days * 86400)) > /dev/null; then
  warning="$profile lists a certificate that expires on $ends, within $warn_days days. $renew_certificate"
  if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::warning::$warning"; else echo "warning: $warning" >&2; fi
fi

values() {
  local printed
  printed=$(/usr/libexec/PlistBuddy -c "Print :$2" "$1" 2> /dev/null) || return 0
  echo "$printed" | sed -e '/^Array {$/d' -e '/^}$/d' -e 's/^ *//'
}
set -f
for key in $(plutil -convert xml1 -o - "$entitlements" | sed -n 's/^	<key>\(.*\)<\/key>$/\1/p'); do
  case $key in com.apple.security.*) continue ;; esac
  allowed=$(values "$granted" "Entitlements:$key")
  for value in $(values "$entitlements" "$key"); do
    ok=
    for pattern in $allowed; do
      case $value in $pattern) ok=1 ;; esac
    done
    [ -n "$ok" ] || fail "doesn't grant $key = $value, which $entitlements claims. $renew"
  done
done
set +f

echo "$profile can sign $app_id with \"$identity\": the certificate lasts until $ends, the profile until $expires."
