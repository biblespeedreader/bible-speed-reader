#!/bin/bash
# Bible Speed Reader: build the macOS app on a Mac.
#   Apple Silicon (M1 or newer): macOS 14 or newer, ONNX Runtime 1.32.0
#   Intel:                       macOS 13 or newer, ONNX Runtime 1.23.2 (the last release for Intel Macs)
# Local build only: the result goes in dist/ and is not uploaded anywhere.
#
#   bash tools/build-macos.sh          build dist/bible-speed-reader-<version>-macos-<arm64|x86_64>.dmg (and .app.zip)
#   bash tools/build-macos.sh --check  only check the tools and files, don't build
#
# What it needs (it checks each one and says what's missing):
#   Xcode Command Line Tools   xcode-select --install
#   Rust 1.92 or newer         MacPorts: sudo port install rust cargo   (or rustup from https://rustup.rs)
#   Node.js 18 or newer        https://nodejs.org  (or: brew install node)
# The voices and ONNX Runtime come inside the source bundle; Rust crates and the pinned
# Tauri CLI are downloaded on the first build (a few hundred MB), then cached.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd -P)
app=rust/crates/bsr-app

red() { printf '\033[31m%s\033[0m\n' "$*"; }
ok() { printf '  ok  %s\n' "$*"; }
fail=0
need() { red "  missing: $1"; echo "        $2"; fail=1; }

echo "Checking this Mac…"
[ "$(uname -s)" = Darwin ] || { red "This script is for macOS."; exit 1; }
arch=$(uname -m)
case "$arch" in
  arm64)  target=aarch64-apple-darwin; minos=14; minname="14 (Sonoma)"
          ort_sha=fa585fabbea65b823b9a8f7e27d46aee3989d1be7e36b528203d3a1fd613aae7 ;;
  x86_64) target=x86_64-apple-darwin;  minos=13; minname="13 (Ventura)"
          ort_sha=41e7960eccef34f60ca21d091d37bc97d0e70a0b4ce902babf5f795a76e1af74 ;;
  *) red "Unknown Mac processor: $arch"; exit 1 ;;
esac
major=$(sw_vers -productVersion | cut -d. -f1)
[ "$major" -ge "$minos" ] || { red "macOS $minname or newer is needed; this Mac has $(sw_vers -productVersion)."; exit 1; }
ok "macOS $(sw_vers -productVersion), $(uname -m)"

xcode-select -p >/dev/null 2>&1 && ok "Xcode Command Line Tools" || need "Xcode Command Line Tools" "run: xcode-select --install"
# Rust from MacPorts (/opt/local/bin) or rustup (~/.cargo/bin), whichever is installed.
export PATH="/opt/local/bin:$HOME/.cargo/bin:$PATH"
if command -v rustc >/dev/null 2>&1 && command -v cargo >/dev/null 2>&1; then
  rv=$(rustc --version | cut -d' ' -f2)
  rmaj=$(echo "$rv" | cut -d. -f1); rmin=$(echo "$rv" | cut -d. -f2)
  if [ "$rmaj" -gt 1 ] || { [ "$rmaj" -eq 1 ] && [ "$rmin" -ge 92 ]; }; then ok "Rust $rv ($(command -v rustc))"
  else need "Rust 1.92 or newer (this Mac has $rv)" "run: sudo port selfupdate && sudo port upgrade rust cargo"; fi
else need "Rust" "run: sudo port install rust cargo"; fi
if command -v node >/dev/null 2>&1 && [ "$(node -p 'process.versions.node.split(".")[0]')" -ge 18 ]; then ok "Node.js $(node --version)"
else need "Node.js 18 or newer" "install from https://nodejs.org or run: brew install node"; fi

# Bundled files, each checked against its known SHA-256.
check() {
  if [ ! -f "$2" ]; then need "$2" "it should be in the source bundle"; return; fi
  have=$(shasum -a 256 "$2" | cut -d' ' -f1)
  [ "$have" = "$1" ] && ok "$2" || need "$2 (wrong SHA-256)" "the file is damaged; copy the source bundle again"
}
v=$app/voices-bundle/voices
check 6e742170d309016e5891a994e1ce1559c702a2ccd0075e67ef7157974f6406cb "$v/kokoro.onnx"
check c464354da545583dea2919047c337b70a3fc3ba11679141e3faf9fcd0a343434 "$v/kokoro.kvx"
check 45a5fe1f4dc027fdd39d3a2ce80242580f234ae6319b6e8c67f6966e4cc4fe23 "$v/he_IL-saspeech-medium.onnx"
check 8890c2f49f9deb82ec8bc8f4a4df36abeb0fc31383be638bbb0977ed96457cbe "$v/he_IL-saspeech-medium.onnx.json"
check 31b1d51dc72dd43a5429b67798e27599f8cdcfce8a80265bc6f50d932bf144bc "$v/el_GR-joy-medium.onnx"
check 451a8885a0ea72e4432fffe22e65a75bbd2e65f6757273d1a5a9ed8a3419852e "$v/el_GR-joy-medium.onnx.json"
check abf4b998e34045cbd00eaf050de2de620f81ded6eb8b85a24b022a1c2b3f08d2 "$v/en_US-joe-medium.onnx"
check 9b91a652090ffa8a49e36569afa9acc8ead2b3a22a950e8e6ca11914f3e85d56 "$v/en_US-joe-medium.onnx.json"
# ONNX Runtime for this Mac's processor: macos-native/<arch>/ (the first source bundle had the
# Apple Silicon one directly in macos-native/).
ort="$app/macos-native/$arch/libonnxruntime.dylib"
[ "$arch" = arm64 ] && [ ! -f "$ort" ] && ort="$app/macos-native/libonnxruntime.dylib"
check "$ort_sha" "$ort"

if [ "$fail" -ne 0 ]; then red "Fix the items above, then run this again."; exit 1; fi
[ "${1:-}" = "--check" ] && { echo "Everything is ready."; exit 0; }

version=$(sed -n 's/.*"version": *"\([0-9.]*\)".*/\1/p' "$app/tauri.conf.json" | head -1)
echo "Building Bible Speed Reader $version for macOS (the first build takes 10–20 minutes)…"
# The app bundles macos-native/libonnxruntime.dylib (tauri.macos.conf.json): put this Mac's one there.
[ "$ort" = "$app/macos-native/libonnxruntime.dylib" ] || cp "$ort" "$app/macos-native/libonnxruntime.dylib"
# MacPorts' Rust builds for this Mac's own processor; rustup may need the target added.
if command -v rustup >/dev/null 2>&1 && [ "$(command -v rustc)" != /opt/local/bin/rustc ]; then rustup target add "$target" >/dev/null; fi
# The English edition (the six base Bibles, the ASV and the FBV), as on Windows and Linux; other languages are added from
# language packs (⚙ Settings → Library). The Bibles are checked against the publisher's key first.
(cd rust && cargo build --release -q --locked -p bsr)
python3 -I tools/stage-edition.py english
cd "$app"
npm ci --no-audit --no-fund
npx tauri build --target "$target" --bundles app,dmg \
  --config "{\"build\":{\"frontendDist\":\"edition-app\"}}" \
  --config "{\"bundle\":{\"macOS\":{\"minimumSystemVersion\":\"$minos.0\"}}}" -- --locked || dmg_failed=1
cd "$root"

out=rust/target/$target/release/bundle
appdir="$out/macos/Bible Speed Reader.app"
[ -d "$appdir" ] || { red "The build failed: no app was made. The messages above say why."; exit 1; }
for f in Contents/Resources/voices/kokoro.onnx Contents/Resources/onnxruntime/libonnxruntime.dylib; do
  [ -f "$appdir/$f" ] || { red "The app is missing $f."; exit 1; }
done
# The app may only use libraries every Mac has (macOS itself), never ones from MacPorts or Homebrew.
bin="$appdir/Contents/MacOS/bible-speed-reader"
foreign=$(otool -L "$bin" | tail -n +2 | awk '{print $1}' | grep -vE '^(/usr/lib/|/System/Library/)' || true)
if [ -n "$foreign" ]; then
  red "The app links to libraries that other Macs don't have:"; echo "$foreign"; exit 1
fi
# xz must be built in (rust/.cargo/config.toml LZMA_API_STATIC): macOS's own liblzma is too old.
if otool -L "$bin" | grep -q liblzma; then red "The app links to an outside liblzma (should be built in): see rust/.cargo/config.toml."; exit 1; fi
echo "  ok  app uses only macOS's own libraries"
codesign --verify --deep "$appdir" && echo "  ok  app signature (ad-hoc, for this Mac)"

mkdir -p dist
zip="dist/bible-speed-reader-$version-macos-$arch.app.zip"
rm -f "$zip"
ditto -c -k --norsrc --keepParent "$appdir" "$zip"
dmg=$(ls "$out"/dmg/*.dmg 2>/dev/null | head -1 || true)
if [ -n "$dmg" ] && [ -z "${dmg_failed:-}" ]; then
  cp "$dmg" "dist/bible-speed-reader-$version-macos-$arch.dmg"
  echo "Made dist/bible-speed-reader-$version-macos-$arch.dmg"
else
  # Tauri's styled .dmg drives Finder, which fails over SSH or without a screen: make a plain one instead.
  plain="dist/bible-speed-reader-$version-macos-$arch.dmg"
  rm -f "$plain"
  if hdiutil create -quiet -volname "Bible Speed Reader" -srcfolder "$appdir" -ov -format UDZO "$plain"; then
    echo "Made $plain (plain disk image: Tauri's styled one needs Finder on the Mac's screen)"
  else
    echo "Couldn't make a .dmg; the .app.zip below works the same way."
  fi
fi
echo "Made $zip"
(cd dist && shasum -a 256 bible-speed-reader-"$version"-macos-$arch.*)
echo
echo "To install: open the .dmg and drag Bible Speed Reader to Applications,"
echo "or unzip the .app.zip and move Bible Speed Reader.app to Applications."
