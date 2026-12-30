#!/bin/sh
set -e
cd "$(dirname "$0")"
key="${VIBEBIRD_KEY:-$HOME/.vibebird/release.key}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
out="target/release-$version"
[ -z "$(git status --porcelain)" ] || { echo "Es gibt ungespeicherte Änderungen."; exit 1; }
[ -s notes.md ] || { echo "notes.md fehlt."; exit 1; }
sh build.sh
sh build-server.sh --target-dir target/linux
rm -rf "$out"
mkdir -p "$out"
cp target/release/vibebird-setup.exe "$out/VibeBird-Setup.exe"
cp target/release/vibebird-service.exe "$out/"
cp target/linux/x86_64-unknown-linux-musl/release/vibebird-server "$out/"
python licenses/collect.py > "$out/licenses.txt"
command -v cygpath > /dev/null && key="$(cygpath -m "$key")"
cargo run -q -p vibebird-update --example release -- sign "$key" "$version" "$out/update.txt" \
  "$out/VibeBird-Setup.exe" "$out/vibebird-service.exe" "$out/vibebird-server"
gh release download --pattern sidestore.json --dir "$out"
git push origin HEAD
gh release create "v$version" "$out"/* --target "$(git rev-parse HEAD)" --title "VibeBird $version" --notes-file notes.md
