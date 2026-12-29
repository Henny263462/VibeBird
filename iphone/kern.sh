#!/bin/sh
set -e
cd "$(dirname "$0")/.."
export IPHONEOS_DEPLOYMENT_TARGET=26.0
targets="${*:-aarch64-apple-ios aarch64-apple-ios-sim}"
rm -rf iphone/Core
mkdir -p iphone/Core/headers
set --
for target in $targets; do
  cargo build --locked --release -p vibebird-phone --lib --target "$target"
  set -- "$@" -library "target/$target/release/libvibebird_phone.a" -headers iphone/Core/headers
  last="$target"
done
cargo run --locked --profile dev -q -p vibebird-phone --features bindings --bin bindings -- \
  generate --library "target/$last/release/libvibebird_phone.a" --language swift --out-dir iphone/Core
mv iphone/Core/*.h iphone/Core/headers/
mv iphone/Core/*.modulemap iphone/Core/headers/module.modulemap
xcodebuild -create-xcframework "$@" -output iphone/Core/VibeBirdCore.xcframework
python3 licenses/collect.py > iphone/App/lizenzen.txt
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cd iphone
xcodegen generate
echo "VibeBird $version"
