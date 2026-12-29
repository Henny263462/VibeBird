#!/bin/sh
set -e
cd "$(dirname "$0")"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -1)"
mkdir -p bau
xcodebuild -project VibeBird.xcodeproj -scheme VibeBird -configuration Release -destination generic/platform=iOS \
  -derivedDataPath bau/daten -clonedSourcePackagesDirPath bau/pakete -skipPackagePluginValidation -skipMacroValidation \
  MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="${GITHUB_RUN_NUMBER:-1}" build > bau/app.log 2>&1 || {
  grep -E "error:|warning: unre|BUILD" bau/app.log | sort -u | head -80
  exit 1
}
grep -E "App/.*warning:" bau/app.log | sort -u | head -40 || true
rm -rf bau/Payload bau/VibeBird.ipa
mkdir bau/Payload
cp -R bau/daten/Build/Products/Release-iphoneos/VibeBird.app bau/Payload/
for part in PlugIns/VibeBirdShare.appex ""; do
  codesign -f -s - --entitlements Both/rechte.entitlements --generate-entitlement-der "bau/Payload/VibeBird.app/$part"
done
codesign -d --entitlements - bau/Payload/VibeBird.app/PlugIns/VibeBirdShare.appex
cd bau
zip -qry VibeBird.ipa Payload
rm -rf Payload
ls -l VibeBird.ipa
