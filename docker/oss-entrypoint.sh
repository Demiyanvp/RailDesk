#!/bin/sh
set -eu

if [ "$#" -gt 0 ]; then
  exec "$@"
fi

cd /data

params=
if [ "${ENCRYPTED_ONLY:-0}" = "1" ]; then
  params="-k _"
fi

if [ -z "${RELAY:-}" ]; then
  echo "RELAY must point to the public hbbr endpoint, for example raildesk.example.com:21117" >&2
  exit 1
fi

stop_services() {
  trap - TERM INT
  kill "$hbbs_pid" "$hbbr_pid" 2>/dev/null || true
  wait "$hbbs_pid" "$hbbr_pid" 2>/dev/null || true
}

trap stop_services TERM INT

/usr/bin/hbbr $params &
hbbr_pid=$!

sleep 2

/usr/bin/hbbs -r "$RELAY" $params &
hbbs_pid=$!

wait -n "$hbbr_pid" "$hbbs_pid"
status=$?
stop_services
exit "$status"
