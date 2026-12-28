#!/bin/sh
set -e
zig="${ZIG:-C:/Users/henny/.t3/tools/vibebird-build/zigpy/ziglang/zig.exe}"
cd "$(dirname "$0")/net"
export CGO_ENABLED=1 CC="$zig cc -target x86_64-windows-gnu" CXX="$zig c++ -target x86_64-windows-gnu"
go build -trimpath -buildmode=c-shared -ldflags="-s -w" -o ../target/vibebird_net.dll .
