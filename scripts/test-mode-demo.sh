#!/bin/sh
# WP-39 demo: a zero-token test-mode fleet, its state outside every repo.
# Usage: scripts/test-mode-demo.sh [--side] [--keep]
#   --side  a second fleet beside a running one (own root, own target, reuses its Vite)
#   --keep  reuse the existing state root instead of wiping it
set -eu
cd "$(dirname "$0")/.."

NAME=main
KEEP=
for arg in "$@"; do
  case "$arg" in
    --side) NAME=side ;;
    --keep) KEEP=1 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

WORKTREE="$(basename "$(git rev-parse --show-toplevel)")"
ROOT="$HOME/harness/.fleetor-roots/$WORKTREE"
[ "$NAME" = side ] && ROOT="$ROOT-side"
PORT=5199
if [ "$NAME" = main ]; then
  TARGET=/Users/bubblyducks/.ft/w/04d6a4
  WORKERS='{ "harness": "claude-code", "model": null },
    { "harness": "claude-code", "model": null },
    { "harness": "claude-code", "model": null },
    "off"'
else
  TARGET=/Users/bubblyducks/.ft/w/wp39-side
  WORKERS='{ "harness": "claude-code", "model": null },
    "off",
    { "harness": "claude-code", "model": null },
    "off"'
fi

case "$ROOT" in "$HOME/.fleetor"*|"") echo "refusing: test root is the real state root" >&2; exit 1;; esac
VITE_UP=
if lsof -nP -iTCP:$PORT -sTCP:LISTEN >/dev/null 2>&1; then
  [ "$NAME" = side ] || { echo "port $PORT is in use; stop whatever holds it first" >&2; exit 1; }
  VITE_UP=1
elif [ "$NAME" = side ]; then
  echo "--side runs beside a main fleet: start scripts/test-mode-demo.sh first" >&2; exit 1
fi

if [ ! -d "$TARGET/.git" ]; then
  mkdir -p "$TARGET"
  git -C "$TARGET" init -q
  git -C "$TARGET" -c user.name=demo -c user.email=demo@localhost commit -q --allow-empty -m init
fi
if [ -z "$KEEP" ]; then
  rm -rf "$ROOT"
  git -C "$TARGET" worktree prune
fi
mkdir -p "$ROOT"
SPEC="$ROOT/spec.json"
cat > "$SPEC" <<EOF
{
  "target": "$TARGET",
  "orch": { "harness": "claude-code", "model": null },
  "workers": [
    $WORKERS
  ]
}
EOF

echo "== building"
cargo build -q -p fleetor-cli --bin fleet
(cd src-tauri && TAURI_CONFIG="{\"build\":{\"devUrl\":\"http://localhost:$PORT\"}}" cargo build -q)
# A name of its own in the Dock and Cmd-Tab.
BIN=src-tauri/target/debug/fleetor-wp39-$NAME
cp src-tauri/target/debug/fleetor-shell "$BIN"

VITE=
APP=
cleanup() {
  [ -n "$APP" ] && kill "$APP" 2>/dev/null || true
  [ -n "$VITE" ] && kill "$VITE" 2>/dev/null || true
}
trap cleanup EXIT INT TERM
if [ -z "$VITE_UP" ]; then
  echo "== starting vite on $PORT"
  npx vite --port $PORT --strictPort >/dev/null 2>&1 &
  VITE=$!
  until curl -s -o /dev/null "http://localhost:$PORT"; do sleep 0.2; done
fi

echo "== launching fleetor-wp39-$NAME (close the window or Ctrl-C to stop)"
FLEETOR_TEST_ROOT="$ROOT" FLEETOR_PANE_CMD="$PWD/tests/fake-pane/fake-pane.sh" \
  "$BIN" --launch "$SPEC" &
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
