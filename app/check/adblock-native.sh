# check.sh runs this at 750, only when named.
if [ -z "${ADBLOCK_PARITY_BASELINE:-}" ]; then
  if [ -z "$(find build/adblock-parity-sites.tsv -mmin -60 2>/dev/null)" ]; then
    run=adblock-parity engine=ublock
    . check/adblock-parity.sh
    run=adblock-native
    for _ in $(seq 200); do
      pgrep -f "$procs" > /dev/null || break
      sleep 0.1
    done
  fi
  ADBLOCK_PARITY_BASELINE=build/adblock-parity-sites.tsv
fi
engine=native
. check/adblock-parity.sh
engine=
