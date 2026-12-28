#!/bin/sh
set -e
tools="${CZB:-C:/Users/henny/.t3/tools/vibebird-build/czb}"
cd "$(dirname "$0")"
export PYTHONPATH="$tools" CARGO_ZIGBUILD_ZIG_PATH="$tools/ziglang/zig.exe"
"$tools/bin/cargo-zigbuild.exe" zigbuild --release --target x86_64-unknown-linux-musl -p vibebird-server "$@"
