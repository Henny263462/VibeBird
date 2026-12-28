#!/bin/sh
set -e
cd "$(dirname "$0")"
cargo build --release -p vibebird -p vibebird-service
cargo build --release -p vibebird-setup
version="$(sed -n 's/^version = "\(.*\)"/\1/p' crates/setup/Cargo.toml | head -1)"
cp target/release/vibebird-setup.exe "target/VibeBird-Setup-$version.exe"
ls -la "target/VibeBird-Setup-$version.exe"
