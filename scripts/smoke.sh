#!/bin/sh
# Launch smoke (AGENT-WORKFLOW.md): the built app starts with the default flags (map + education on, generative aids off), its daemon
# comes up on the socket, and the app is still alive after a few seconds. Opens a window briefly.
# Uses a throwaway project dir and config path, so a running Symbiote session is never touched.
set -eu
cd "$(dirname "$0")/.."
# Build first unless BIN points elsewhere: `cargo test` never rebuilds symbiote-app, so a smoke
# without this can silently exercise a stale binary (happened 2026-11-30).
[ -z "${BIN:-}" ] && cargo build --workspace -q
BIN=${BIN:-target/debug}
tmp=$(cd "$(mktemp -d /tmp/sym-smoke.XXXXXX)" && pwd -P)
trap 'kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null || true; pkill -f "symbiote daemon --root $tmp" 2>/dev/null || true; rm -rf "$tmp"' EXIT
SYMBIOTE_CONFIG="$tmp/config.toml" SYMBIOTE_LOG_DIR="$tmp/logs" SYMBIOTE_LLM_URL=http://127.0.0.1:9/v1 \
  "$BIN/symbiote-app" "$tmp" >"$tmp/app.out" 2>&1 &
pid=$!
i=0
until [ -S "$tmp/.symbiote/symbiote.sock" ]; do
  i=$((i + 1)); [ $i -gt 100 ] && { echo "SMOKE FAIL: daemon socket never appeared"; cat "$tmp/app.out"; exit 1; }
  sleep 0.1
done
sleep 4
kill -0 "$pid" 2>/dev/null || { echo "SMOKE FAIL: app exited"; cat "$tmp/app.out"; exit 1; }
echo "SMOKE OK: app pid $pid alive 4s after daemon socket came up (default flags)"
