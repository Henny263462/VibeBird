#!/bin/sh
set -e
cd "$(dirname "$0")"
cargo build --release -p vibebird -p vibebird-service
cargo build --release -p vibebird-setup
ls -la target/release/vibebird-setup.exe
