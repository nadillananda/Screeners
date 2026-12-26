#!/bin/sh
# Picks the address Caddy serves, then starts it.
# - SITE_ADDRESS set: use it as is.
# - PUBLIC_URL is https: serve that host (and port) with automatic HTTPS.
# - Otherwise: plain HTTP on :8080, for local use.
set -eu
if [ -z "${SITE_ADDRESS:-}" ]; then
	case "${PUBLIC_URL:-}" in
	https://*)
		host="${PUBLIC_URL#https://}"
		SITE_ADDRESS="${host%%/*}"
		;;
	*)
		SITE_ADDRESS=":8080"
		;;
	esac
fi
export SITE_ADDRESS
echo "serving ${SITE_ADDRESS}"
exec caddy run --config /etc/caddy/Caddyfile --adapter caddyfile
