#!/bin/sh
set -e
cd "$(dirname "$0")"
looks="${*:-light dark}"
mkdir -p bau/bilder bau/buehne
rm -rf bau/ergebnis*
cargo build --locked --release -p vibebird-phone --example stage
home=/Users/Shared/garten
mkdir -p "$home/Bilder" "$home/Dokumente" "$home/Downloads" "$home/Musik"
printf 'Milch\nBrot\nKaffee\n' > "$home/Notizen.txt"
printf 'fn main() {}\n' > "$home/main.rs"
head -c 184000 /dev/urandom > "$home/Beetplan.pdf"
head -c 2700000 /dev/urandom > "$home/Ernte.jpg"
head -c 48000000 /dev/zero > "$home/Zeitraffer.mp4"
cat > "$home/.bash_profile" <<'END'
export CLICOLOR=1 BASH_SILENCE_DEPRECATION_WARNING=1
PS1='\[\e[32m\]garten\[\e[0m\]:\[\e[34m\]\w\[\e[0m\]\$ '
END
HOME="$home" SHELL=/bin/bash ../target/release/examples/stage buehne/arbeitsplatz.film bau/buehne > bau/buehne.log 2>&1 &
stage=$!
trap 'kill $stage' EXIT
phone="${PHONE:-iPhone 17}"
xcrun simctl boot "$phone" 2>/dev/null || true
xcrun simctl bootstatus "$phone" -b > /dev/null
xcrun simctl status_bar "$phone" override --time 09:41 --batteryState charged --batteryLevel 100 --wifiBars 3
defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool false
version="$(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -1)"
failed=0
for look in $looks; do
  xcrun simctl ui "$phone" appearance "$look"
  name=$([ "$look" = light ] && echo hell || echo dunkel)
  only=""
  [ "$look" = dark ] && for test in PageTests/testStartAndDevice PageTests/testFiles PageTests/testTerminal PageTests/testSettings \
    PostTests/testShareMenu PostTests/testClipboard PostTests/testArrived CareTests/testLastingConsole; do
    only="$only -only-testing:VibeBirdTests/$test"
  done
  TEST_RUNNER_LOOK="$name" xcodebuild -project VibeBird.xcodeproj -scheme VibeBird -destination "platform=iOS Simulator,name=$phone" \
    -derivedDataPath bau/daten -clonedSourcePackagesDirPath bau/pakete -skipPackagePluginValidation -skipMacroValidation \
    -resultBundlePath "bau/ergebnis-$name.xcresult" MARKETING_VERSION="$version" \
    CODE_SIGNING_ALLOWED=YES CODE_SIGN_IDENTITY=- $only test > "bau/probe-$name.log" 2>&1 || failed=1
  grep -E "error:|Test Case.*(passed|failed)" "bau/probe-$name.log" | sort -u | head -60 || true
  xcrun xcresulttool export attachments --path "bau/ergebnis-$name.xcresult" --output-path "bau/roh-$name" || true
  python3 bilder.py "bau/roh-$name" bau/bilder || true
done
for crash in "$HOME"/Library/Logs/DiagnosticReports/VibeBird*; do
  if [ -f "$crash" ]; then cp "$crash" "bau/absturz-$(basename "$crash").log"; fi
done
echo "Was am Geraet ankam:"
sort bau/buehne.log | uniq -c | sort -rn | head -40
case "$looks" in *light*) python3 zug.py bau/buehne.log || failed=1; python3 ankunft.py bau/buehne.log || failed=1 ;; esac
exit $failed
