#!/bin/sh
set -e
cd "$(dirname "$0")"
program="cargo-zigbuild"
if [ -n "$CZB" ]; then
  export PYTHONPATH="$CZB" CARGO_ZIGBUILD_ZIG_PATH="$CZB/ziglang/zig.exe"
  program="$CZB/bin/cargo-zigbuild.exe"
fi
"$program" zigbuild --release --target x86_64-unknown-linux-musl -p vibebird-server "$@"
