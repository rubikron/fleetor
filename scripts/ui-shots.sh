#!/bin/sh
# Renders the built frontend in headless Chrome against fixtures, one PNG per view and theme.
# No window, no agents, no Screen Recording. Fails naming any command the stub does not answer.
# SHOT_SCALE=2 doubles the pixel density, for a close review (docs/ui-testing.md).
# usage: scripts/ui-shots.sh <outdir> [view ...]   (views: returning returning-cant returning-running returning-delete-last returning-long continue-draft palette palette-filtered palette-none home terminals seat feed tasks tasks-bygoal tasks-empty integration history history-closed history-delete history-rename history-hover review review-land review-share scoreboard scoreboard-early scoreboard-sorted scoreboard-focus scoreboard-drill scoreboard-teams task gate first fleet)
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=$1; shift
mkdir -p "$out"; out=$(cd "$out" && pwd)
views=${*:-"home terminals feed tasks tasks-bygoal tasks-empty integration history scoreboard scoreboard-early scoreboard-sorted scoreboard-focus scoreboard-drill scoreboard-teams task gate"}
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
bun=${BUN:-$HOME/.bun/bin/bun}
tmp=$(mktemp -d)
cleanup() { rc=$?; { kill "${srv:-}"; wait "${srv:-}"; } 2>/dev/null || true; rm -rf "$tmp"; exit "$rc"; }
trap cleanup EXIT

(cd "$root" && "$bun" --bun x vite build --outDir "$tmp/site" --emptyOutDir >"$tmp/build.log" 2>&1) \
  || { cat "$tmp/build.log"; exit 1; }
cp "$root/scripts/ui-shots/shim.js" "$tmp/site/__shim.js"
"$bun" "$root/scripts/ui-shots/gen-fixtures.ts" > "$tmp/site/__fixtures.json"
sed -i '' 's|<head>|<head><script src="/__shim.js"></script>|' "$tmp/site/index.html"

port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
(cd "$tmp/site" && exec python3 -m http.server "$port" --bind 127.0.0.1 >/dev/null 2>&1) &
srv=$!
sleep 1

fail=0
for name in $views; do
  view=${name%-early}; view=${view%-sorted}; view=${view%-focus}; view=${view%-drill}; view=${view%-teams}; state=default; sort=; focus=; open=; tab=
  case $name in *-early) state=early ;; *-sorted) sort=cost ;; *-focus) view=gate; focus=1 ;; *-drill) open=sonnet ;; *-teams) tab=teams ;; esac
  for theme in light dark; do
    png="$out/$name-$theme.png"
    rm -f "$png"
    TZ=UTC "$chrome" --headless=new --disable-gpu --hide-scrollbars --force-prefers-reduced-motion --run-all-compositor-stages-before-draw --force-device-scale-factor="${SHOT_SCALE:-1}" --window-size="${SHOT_SIZE:-1500,1000}" \
      --user-data-dir="$tmp/profile-$view-$theme" --enable-logging=stderr --v=0 \
      --virtual-time-budget=15000 --screenshot="$png" \
      "http://127.0.0.1:$port/?view=$view&theme=$theme&state=$state&sort=$sort&focus=$focus&open=$open&tab=$tab${SHOT_QUERY:-}" >"$tmp/log" 2>&1 || true
    if grep -q 'UNSTUBBED' "$tmp/log"; then
      echo "FAIL $view-$theme: unstubbed command(s): $(grep -o 'UNSTUBBED [A-Za-z0-9_:|-]*' "$tmp/log" | sort -u | tr '\n' ' ')" >&2
      fail=1
    elif ! grep -q 'SHOT-READY' "$tmp/log"; then
      echo "FAIL $view-$theme: $(grep -o 'SHOT-FAILED[^"]*' "$tmp/log" | head -1 || true) (view never reached)" >&2
      fail=1
    elif [ ! -s "$png" ]; then
      echo "FAIL $view-$theme: no screenshot written" >&2
      fail=1
    fi
  done
done
[ "$fail" -eq 0 ] && ls "$out"
exit "$fail"
