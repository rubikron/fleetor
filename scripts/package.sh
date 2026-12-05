#!/bin/sh
set -e
cd "$(dirname "$0")/.."
triple=$(rustc -vV | sed -n 's/^host: //p')
cargo build --release -p fleetor-cli --bin fleet
mkdir -p src-tauri/binaries
cp target/release/fleet "src-tauri/binaries/fleet-$triple"
npm run tauri -- build --config src-tauri/tauri.bundle.conf.json

app=src-tauri/target/release/bundle/macos/fLeetor.app
test -x "$app/Contents/MacOS/fleet" || { echo "package: $app has no executable Contents/MacOS/fleet" >&2; exit 1; }
codesign --verify --deep --strict "$app"

sha=$(git rev-parse --short HEAD)
[ -z "$(git status --porcelain)" ] || sha="$sha-dirty"
dmg="release/fLeetor-$sha-arm64.dmg"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p release
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
rm -f "$dmg"
hdiutil create -quiet -volname fLeetor -srcfolder "$stage" -format UDZO "$dmg"

mnt=$(mktemp -d)
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$dmg"
ok=0
test -x "$mnt/fLeetor.app/Contents/MacOS/fleet" && ok=1
hdiutil detach -quiet "$mnt"
[ "$ok" = 1 ] || { echo "package: $dmg does not hold a complete fLeetor.app" >&2; exit 1; }

echo "app: $PWD/$app"
echo "dmg: $PWD/$dmg"
echo "sha256: $(shasum -a 256 "$dmg" | cut -d' ' -f1)"
