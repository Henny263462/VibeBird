#!/bin/sh
set -e
cd "$(dirname "$0")/.."
list=https://github.com/Henny263462/VibeBird/releases/latest/download/sidestore.json
last="$(curl -fsSL "$list" | sed -n 's/^ *"version": "\(.*\)",*$/\1/p' | sort -u)"
[ -n "$last" ]
set -- iphone crates/phone crates/remote crates/speech/src crates/screen \
  ':(glob)crates/speech/texts/*/phone.txt' ':(glob)crates/speech/texts/*/post.txt' ':(glob)crates/speech/texts/*/system.txt' \
  ':!iphone/betrifft.sh' ':!crates/screen/src/clip.rs' ':!crates/screen/src/host' ':!crates/screen/src/video' ':!crates/screen/examples' \
  "$@"
changed="$(git diff --name-only "v$last" HEAD -- "$@")"
if [ -n "$changed" ]; then
  echo "Seit $last geändert:" >&2
  echo "$changed" >&2
  echo ja
else
  echo "Seit $last nichts fürs iPhone." >&2
  echo nein
fi
