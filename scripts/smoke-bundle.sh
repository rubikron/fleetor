#!/bin/sh
# Zero-token smoke of the built .app in a Finder-like environment (WP-37, D-191).
# Sends nothing to any pane and starts no fleet: the shell opens on its start gate.
set -e
cd "$(dirname "$0")/.."
app=${1:-src-tauri/target/release/bundle/macos/FLEETOR.app}
app=$(cd "$app" && pwd)
fail() { echo "smoke-bundle: $*" >&2; exit 1; }

tmp=$(mktemp -d)
pid=
cleanup() { [ -z "$pid" ] || { kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; }; rm -rf "$tmp"; }
trap cleanup EXIT
mkdir "$tmp/home"
cp tests/fake-pane/fake-pane.sh "$tmp/fake-pane.sh"

finder() { (cd / && exec env -i HOME="$tmp/home" PATH=/usr/bin:/bin FLEETOR_PANE_CMD="$tmp/fake-pane.sh" "$@"); }

out=$(finder "$app/Contents/MacOS/fleet" roster 2>&1) && fail "bundled fleet answered with no socket"
case "$out" in *FLEET_SOCKET*) ;; *) fail "bundled fleet did not refuse by name: $out" ;; esac

(cd / && exec env -i HOME="$tmp/home" PATH=/usr/bin:/bin FLEETOR_PANE_CMD="$tmp/fake-pane.sh" "$app/Contents/MacOS/fleetor-shell" >"$tmp/shell.log" 2>&1) &
pid=$!
sleep 6
kill -0 "$pid" 2>/dev/null || fail "the shell exited within 6 s: $(cat "$tmp/shell.log")"
[ ! -e "$tmp/home/.fleetor/_shell/fleet.sock" ] || fail "a fleet started with no one pressing Start (D-110)"
echo "smoke-bundle: ok ($app)"
