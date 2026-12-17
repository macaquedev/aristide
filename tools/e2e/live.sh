#!/usr/bin/env bash
# Linux only. Live tests edit the loaded organ and the server's settings.
set -euo pipefail
cd "$(dirname "$0")/../.."
demo=testsets/grandorgue-demo
test -f "$demo/demo.organ" || { echo "Missing $demo/demo.organ" >&2; exit 1; }
cargo build --release --locked -p aristide-server

tmp=$(mktemp -d)
cleanup() {
  if [[ -n ${server:-} ]]; then
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
  fi
  rm -rf -- "$tmp"
}
trap cleanup EXIT
cp -R "$demo" "$tmp/demo"
echo 'pcm.!default { type null }' > "$tmp/alsa.conf"
export ARISTIDE_API_PORT=19669 ARISTIDE_TEST_PORT=11420
# The null output runs unpaced. Keep it out of the real-time scheduler.
HOME="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" \
  ALSA_CONFIG_PATH="$tmp/alsa.conf" DBUS_SYSTEM_BUS_ADDRESS="unix:path=$tmp/no-bus" \
  RUST_LOG=info "${CARGO_TARGET_DIR:-target}/release/aristide-server" \
  "$tmp/demo/demo.organ" --http-port "$ARISTIDE_API_PORT" --gain 0 > "$tmp/server.log" 2>&1 &
server=$!
# Require this instance to own the port before allowing any destructive tests.
for attempt in {1..300}; do
  if ! kill -0 "$server" 2>/dev/null; then break; fi
  if grep -q 'control API:' "$tmp/server.log" && grep -q 'organ ready:' "$tmp/server.log"; then
    cd desktop
    CI=1 ARISTIDE_LIVE=1 bun run test 'live.spec.ts' --workers=1 --timeout=90000 --trace=retain-on-failure
    exit 0
  fi
  sleep 0.1
done
tail -40 "$tmp/server.log" >&2
exit 1
