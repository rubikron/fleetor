#!/bin/sh
# Renders each .mock-block of a mockup page to PNG, light and dark, with headless Chrome.
# usage: scripts/mockup-shots.sh docs/notes/redesign-mockup.html .scratch/readable-operations/shots/mock
set -eu
page=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
out=$2; mkdir -p "$out"
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
n=$(grep -c 'class="mock-block' "$page")
i=0
while [ "$i" -lt "$n" ]; do
  for theme in dark light; do
    "$chrome" --headless=new --disable-gpu --hide-scrollbars --window-size=1500,1900 \
      --screenshot="$out/mock-$i-$theme.png" "file://$page?only=$i&theme=$theme" >/dev/null 2>&1
  done
  i=$((i + 1))
done
ls "$out"
