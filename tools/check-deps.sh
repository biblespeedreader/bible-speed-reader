#!/bin/sh
# Before every build: is any third-party part behind, or named in a security advisory?
# Changes nothing. Needs the internet (crates.io, RustSec on GitHub, Google's Maven, Gradle).
#
#   tools/check-deps.sh
#
# Then update what it lists (Docs/third-party-software.md says how), and write each advisory
# that's left, with why it doesn't apply, in that build's checklist (Docs/build-X.Y.Z.md).
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

echo "== Rust: libraries Cargo.lock could move to (within our version limits)"
(cd rust && cargo update --dry-run 2>&1 | grep -E 'Updating|Adding|Removing' | grep -v 'crates.io index' || echo "  none")
echo
echo "== Rust: held back by a version limit (newer exists)"
(cd rust && cargo update --dry-run --verbose 2>&1 | grep 'Unchanged.*available' | sed 's/^ */  /' || echo "  none")
echo
echo "== RustSec advisories matching Cargo.lock"
if git clone -q --depth 1 https://github.com/rustsec/advisory-db.git "$work/advisory-db" 2>/dev/null; then
  python3 -I tools/check-rustsec.py rust/Cargo.lock "$work/advisory-db" | sed 's/^/  /'
else
  echo "  couldn't download the advisory database"
fi
echo
echo "== Android (rust/crates/bsr-app/gen/android): used → newest stable"
gen=rust/crates/bsr-app/gen/android
newest() { curl -s --max-time 30 "$1" | grep -o '<version>[^<]*' | sed 's/<version>//' | grep -viE 'alpha|beta|rc|dev|-m[0-9]' | tail -n 1; }
used() { grep -ho "$1:[0-9][0-9.]*" "$gen/build.gradle.kts" "$gen/app/build.gradle.kts" | head -n 1 | sed 's/.*://'; }
for a in com.android.tools.build:gradle org.jetbrains.kotlin:kotlin-gradle-plugin androidx.webkit:webkit \
         androidx.appcompat:appcompat androidx.activity:activity-ktx androidx.lifecycle:lifecycle-process; do
  path=$(echo "$a" | tr '.:' '//')
  case $a in org.jetbrains.*) repo=https://repo1.maven.org/maven2 ;; *) repo=https://dl.google.com/android/maven2 ;; esac
  printf '  %-45s %s → %s\n' "$a" "$(used "$a")" "$(newest "$repo/$path/maven-metadata.xml")"
done
gradle_used=$(grep -o 'gradle-[0-9.]*-bin' "$gen/gradle/wrapper/gradle-wrapper.properties" | sed 's/gradle-//; s/-bin//')
gradle_new=$(curl -s --max-time 30 https://services.gradle.org/versions/current | grep -o '"version" *: *"[^"]*"' | sed 's/.*"\([^"]*\)"$/\1/')
printf '  %-45s %s → %s\n' "Gradle" "$gradle_used" "$gradle_new"
echo
echo "== Speech"
printf '  %-45s → %s\n' "ONNX Runtime (Android .aar, newest)" "$(curl -s --max-time 30 https://repo1.maven.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/maven-metadata.xml | grep -o '<release>[^<]*' | sed 's/<release>//')"
printf '  %-45s → %s\n' "eSpeak NG (newest release)" "$(curl -s --max-time 30 https://api.github.com/repos/espeak-ng/espeak-ng/releases/latest | grep -m 1 '"tag_name"' | sed 's/.*: *"\([^"]*\)".*/\1/')"
echo
echo "Also: rebuild the Debian containers (AppImage, Tails, Live USB) to pick up Debian's security updates."
