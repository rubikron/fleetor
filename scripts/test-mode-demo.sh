#!/bin/sh
# WP-39 demo: a zero-token test-mode fleet beside the operator's own.
# Usage: scripts/test-mode-demo.sh [--keep]   (--keep reuses the existing test root)
set -eu
cd "$(dirname "$0")/.."

ROOT=/Users/bubblyducks/.ft/r/04d6a4
TARGET=/Users/bubblyducks/.ft/w/04d6a4
SPEC=/Users/bubblyducks/.ft/spec.json
PORT=5199

case "$ROOT" in "$HOME/.fleetor"*|"") echo "refusing: test root is the real state root" >&2; exit 1;; esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN >/dev/null 2>&1; then
  echo "port $PORT is in use; stop whatever holds it first" >&2; exit 1
fi

if [ "${1:-}" != "--keep" ]; then
  rm -rf "$ROOT"
  git -C "$TARGET" worktree prune
fi

cat > "$SPEC" <<EOF
{
  "target": "$TARGET",
  "orch": { "harness": "claude-code", "model": null },
  "workers": [
    { "harness": "claude-code", "model": null },
    { "harness": "claude-code", "model": null },
    { "harness": "claude-code", "model": null },
    "off"
  ]
}
EOF

echo "== building"
cargo build -q -p fleetor-cli --bin fleet
(cd src-tauri && TAURI_CONFIG="{\"build\":{\"devUrl\":\"http://localhost:$PORT\"}}" cargo build -q)

echo "== starting vite on $PORT"
npx vite --port $PORT --strictPort >/dev/null 2>&1 &
VITE=$!
APP=
cleanup() {
  [ -n "$APP" ] && kill "$APP" 2>/dev/null || true
  kill "$VITE" 2>/dev/null || true
}
trap cleanup EXIT INT TERM
until curl -s -o /dev/null "http://localhost:$PORT"; do sleep 0.2; done

echo "== launching fleet (close the window or Ctrl-C to stop)"
FLEETOR_TEST_ROOT="$ROOT" FLEETOR_PANE_CMD="$PWD/tests/fake-pane/fake-pane.sh" \
  src-tauri/target/debug/fleetor-shell --launch "$SPEC" &
APP=$!

export FLEET_SOCKET="$ROOT/_shell/fleet.sock" FLEETOR_PANE=operator
until [ -S "$FLEET_SOCKET" ]; do
  kill -0 "$APP" 2>/dev/null || { echo "fleetor-shell exited early" >&2; exit 1; }
  sleep 0.2
done
sleep 3

echo "== fleet roster"
target/debug/fleet roster || true
echo "== fleet send 4 hi (expect: not delivered)"
target/debug/fleet send 4 hi || true
echo
echo "drive it from another terminal: export FLEET_SOCKET=$FLEET_SOCKET FLEETOR_PANE=operator"

wait "$APP" || true
