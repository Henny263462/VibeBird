#!/bin/sh
set -e
cd "$(dirname "$0")"
if [ -n "$CZB" ]; then
  export PYTHONPATH="$CZB" CARGO_ZIGBUILD_ZIG_PATH="$CZB/ziglang/zig.exe" PATH="$PATH:$CZB/bin"
fi
cargo-zigbuild zigbuild --release --target x86_64-unknown-linux-musl -p vibebird-server "$@"
