#!/bin/sh
# Captures the running FLEETOR window to a PNG. Needs Screen Recording for the terminal;
# prints "screen capture not permitted" and exits 1 when macOS denies it, never writes a blank PNG.
# usage: scripts/window-shot.sh <out.png>
set -eu
out=$1
mkdir -p "$(dirname "$out")"; rm -f "$out"

probe=$(swift -e '
import CoreGraphics
if !CGPreflightScreenCaptureAccess() { print("denied"); exit(0) }
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
for w in list {
  let owner = (w[kCGWindowOwnerName as String] as? String ?? "").lowercased()
  if (owner == "fLeetor" || owner == "fleetor" || owner == "fleetor-shell"), (w[kCGWindowLayer as String] as? Int) == 0 {
    print(w[kCGWindowNumber as String] as? Int ?? 0); exit(0)
  }
}
print("none")' 2>/dev/null || echo denied)

case $probe in
  denied) echo "screen capture not permitted (grant Screen Recording to this terminal in System Settings)" >&2; exit 1 ;;
  none) echo "no FLEETOR window on screen (start the app first)" >&2; exit 2 ;;
esac

if ! screencapture -x -o -l "$probe" "$out" 2>/dev/null || [ ! -s "$out" ]; then
  rm -f "$out"; echo "screen capture not permitted" >&2; exit 1
fi
if [ "$(wc -c <"$out")" -lt 4000 ]; then
  rm -f "$out"; echo "screen capture not permitted (image was blank)" >&2; exit 1
fi
echo "$out"
