#!/bin/sh
# The real app for layer 3 of docs/ui-testing.md: a debug bundle on a fresh test
# root with scripted fake panes. Stops only what it started.
# usage: scripts/real-app.sh start [--no-build] [--keep] [--fleet | --spec file] [--scripts dir]
#   --fleet: start orch and three workers on a fresh sample repo, no click needed
#        scripts/real-app.sh stop | status
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
name=$(basename "$root")
test_root="$HOME/harness/.fleetor-roots/$name-real"
app="$root/src-tauri/target/debug/bundle/macos/fLeetor.app"
pidfile="$test_root.pid"

cmd=${1:-}; [ $# -gt 0 ] && shift
build=1 keep=0 fleet=0 spec="" scripts="$root/tests/fake-pane/scripts"
while [ $# -gt 0 ]; do
  case $1 in
    --no-build) build=0 ;;
    --keep) keep=1 ;;
    --fleet) fleet=1 ;;
    --spec) spec=$2; shift ;;
    --scripts) scripts=$(cd "$2" && pwd); shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done

running() { [ -f "$pidfile" ] && kill -0 "$(cat "$pidfile")" 2>/dev/null; }

case $cmd in
  start)
    if running; then echo "already running (pid $(cat "$pidfile")); run stop first" >&2; exit 1; fi
    if [ $build = 1 ]; then
      (cd "$root" && cargo build --bin fleet)
      mkdir -p "$root/src-tauri/binaries"
      cp "$root/target/debug/fleet" "$root/src-tauri/binaries/fleet-aarch64-apple-darwin"
      (cd "$root/src-tauri" && npx tauri build --debug --bundles app --config tauri.bundle.conf.json \
        --config '{"build":{"beforeBuildCommand":"npm run build"}}')
    fi
    [ -d "$app" ] || { echo "no bundle at $app; run without --no-build" >&2; exit 1; }
    [ $keep = 1 ] || rm -rf "$test_root"
    mkdir -p "$test_root"
    if [ $fleet = 1 ]; then
      target="$test_root-target"
      rm -rf "$target"; mkdir -p "$target/src"
      printf '# sample\n' >"$target/README.md"; printf 'export const rows = [];\n' >"$target/src/rows.ts"
      git -C "$target" init -q -b main
      git -C "$target" add -A
      git -C "$target" -c user.name=fleetor-test -c user.email=test@localhost commit -qm init
      spec="$test_root.spec.json"
      cat >"$spec" <<JSON
{ "target": "$target",
  "orch": { "harness": "claude-code", "model": null },
  "workers": [{ "harness": "claude-code", "model": null }, { "harness": "codex", "model": null }, { "harness": "opencode", "model": null }] }
JSON
    fi
    set -- "$app/Contents/MacOS/fLeetor"
    [ -n "$spec" ] && set -- "$@" "--launch=$spec"
    FLEETOR_TEST_ROOT="$test_root" FLEETOR_PANE_CMD="$root/tests/fake-pane/scripted-pane.sh" \
      FLEETOR_PANE_SCRIPTS="$scripts" nohup "$@" >"$test_root.log" 2>&1 &
    echo $! >"$pidfile"
    echo "pid       $(cat "$pidfile")"
    echo "bundle id dev.fleetor.app"
    echo "test root $test_root"
    echo "socket    $test_root/_shell/fleet.sock"
    echo "log       $test_root.log"
    ;;
  stop)
    if running; then kill "$(cat "$pidfile")"; echo "stopped $(cat "$pidfile")"; else echo "not running"; fi
    rm -f "$pidfile"
    ;;
  status)
    if running; then echo "running, pid $(cat "$pidfile"), root $test_root"; else echo "not running"; fi
    ;;
  *) sed -n '2,6p' "$0"; exit 2 ;;
esac
