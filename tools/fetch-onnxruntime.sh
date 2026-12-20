#!/usr/bin/env bash
# Fetch the ONNX Runtime library the built-in voices run on (MIT licence, Microsoft), checked
# against a pinned SHA-256. Build input only: nothing here is uploaded anywhere.
#
#   tools/fetch-onnxruntime.sh android   → rust/crates/bsr-app/android-native/arm64-v8a/libonnxruntime.so
#                                          (packaged into the APK by gen/android/app/build.gradle.kts)
#   tools/fetch-onnxruntime.sh linux     → rust/crates/bsr-app/linux-native/libonnxruntime.so
#                                          (shipped in the Linux packages: tauri.linux.conf.json),
#                                          from the onnxruntime 1.32.0 PyPI wheel (manylinux x86_64),
#                                          unpacked by hand into models/onnxruntime/linux-x86_64/
#   tools/fetch-onnxruntime.sh windows   → rust/crates/bsr-app/windows-native/onnxruntime.dll
#                                          from the onnxruntime 1.32.0 PyPI wheel (cp312 win_amd64)
#   tools/fetch-onnxruntime.sh macos     → rust/crates/bsr-app/macos-native/{arm64,x86_64}/libonnxruntime.dylib
#                                          arm64: onnxruntime 1.32.0 PyPI wheel (cp312 macosx_14_0_arm64);
#                                          x86_64: 1.23.2 (cp312 macosx_13_0_x86_64), the last release for Intel Macs
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=1.32.0
AAR_SHA256=8e8dbb412ed4939675a157702f0c1e3621b436a645af7f7244536ac20bfad628
LIB_SHA256=cdb41e8b7d0e3cb5e000c705e9904979c3b11de6e4614d2e4398e04ae8dcb1bb
# The 32-bit ARM library from the same AAR, for the Lite APKs that run on older budget phones.
LIB_V7_SHA256=082422326f55cf41b97818a319175489cff44aadbc745d629ad30098079c8b55
LINUX_SHA256=6c1585d1bbf45b0712ea4a21b705c5fcb4ba04ff2e30f1fbf81a49faf658638f
WIN_WHEEL_URL=https://files.pythonhosted.org/packages/a9/3e/27039badc39a1b01628b6b40b1ff1bf4a886e6dfb2f311c483606b7c86f7/onnxruntime-1.32.0-cp312-cp312-win_amd64.whl
WIN_WHEEL_SHA256=efe7456952c243a05a53d5b8732953625144642c2f3989094277f6217f0c0c40
WIN_DLL_SHA256=443c0065fcdba17618ddef05050308f4b471893c5c7da0337d6957c9073ad8a7
MAC_WHEEL_URL=https://files.pythonhosted.org/packages/6f/a4/480cd367bc135dd9951c89d461cc6af6be9302cd2ce91e231f6cb0e7ee1b/onnxruntime-1.32.0-cp312-cp312-macosx_14_0_arm64.whl
MAC_WHEEL_SHA256=d52510bbbcc880c13b826f7d75cdf33ac5cf0bb864d960000fc29ce73f0cb83e
MAC_DYLIB_SHA256=fa585fabbea65b823b9a8f7e27d46aee3989d1be7e36b528203d3a1fd613aae7
MACX_WHEEL_URL=https://files.pythonhosted.org/packages/91/9d/a81aafd899b900101988ead7fb14974c8a58695338ab6a0f3d6b0100f30b/onnxruntime-1.23.2-cp312-cp312-macosx_13_0_x86_64.whl
MACX_WHEEL_SHA256=218295a8acae83905f6f1aed8cacb8e3eb3bd7513a13fe4ba3b2664a19fc4a6b
MACX_DYLIB_SHA256=41e7960eccef34f60ca21d091d37bc97d0e70a0b4ce902babf5f795a76e1af74
URL="https://repo1.maven.org/maven2/com/microsoft/onnxruntime/onnxruntime-android/$VERSION/onnxruntime-android-$VERSION.aar"

case "${1:-}" in
  android) ;;
  linux)
    src=models/onnxruntime/linux-x86_64/libonnxruntime.so
    out=rust/crates/bsr-app/linux-native
    echo "$LINUX_SHA256  $src" | sha256sum -c --quiet
    mkdir -p "$out"
    cp "$src" "$out/libonnxruntime.so"
    echo "ONNX Runtime $VERSION for Linux → $out/libonnxruntime.so"
    exit 0 ;;
  windows)
    cache=models/onnxruntime/win-x64/onnxruntime.dll
    out=rust/crates/bsr-app/windows-native
    if ! echo "$WIN_DLL_SHA256  $cache" | sha256sum -c --quiet 2>/dev/null; then
      tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
      curl -sSfL -o "$tmp/ort.whl" "$WIN_WHEEL_URL"
      echo "$WIN_WHEEL_SHA256  $tmp/ort.whl" | sha256sum -c --quiet
      mkdir -p "$(dirname "$cache")"
      python3 -I -c "import zipfile,sys; open(sys.argv[2],'wb').write(zipfile.ZipFile(sys.argv[1]).read('onnxruntime/capi/onnxruntime.dll'))" "$tmp/ort.whl" "$cache"
    fi
    echo "$WIN_DLL_SHA256  $cache" | sha256sum -c --quiet
    mkdir -p "$out"
    cp "$cache" "$out/onnxruntime.dll"
    echo "ONNX Runtime $VERSION for Windows → $out/onnxruntime.dll"
    exit 0 ;;
  macos)
    fetch_mac() {  # arch wheel-url wheel-sha dylib-name dylib-sha
      local cache=models/onnxruntime/macos-$1/libonnxruntime.dylib out=rust/crates/bsr-app/macos-native/$1
      if ! echo "$5  $cache" | sha256sum -c --quiet 2>/dev/null; then
        local tmp; tmp=$(mktemp -d)
        curl -sSfL -o "$tmp/ort.whl" "$2"
        echo "$3  $tmp/ort.whl" | sha256sum -c --quiet
        mkdir -p "$(dirname "$cache")"
        python3 -I -c "import zipfile,sys; open(sys.argv[2],'wb').write(zipfile.ZipFile(sys.argv[1]).read('onnxruntime/capi/'+sys.argv[3]))" "$tmp/ort.whl" "$cache" "$4"
        rm -rf "$tmp"
      fi
      echo "$5  $cache" | sha256sum -c --quiet
      mkdir -p "$out"
      cp "$cache" "$out/libonnxruntime.dylib"
      echo "ONNX Runtime for macOS $1 → $out/libonnxruntime.dylib"
    }
    fetch_mac arm64 "$MAC_WHEEL_URL" "$MAC_WHEEL_SHA256" libonnxruntime.1.32.0.dylib "$MAC_DYLIB_SHA256"
    fetch_mac x86_64 "$MACX_WHEEL_URL" "$MACX_WHEEL_SHA256" libonnxruntime.1.23.2.dylib "$MACX_DYLIB_SHA256"
    exit 0 ;;
  *) echo "usage: $0 android|linux|windows|macos" >&2; exit 2 ;;
esac

out=rust/crates/bsr-app/android-native/arm64-v8a
out7=rust/crates/bsr-app/android-native/armeabi-v7a
if [ -f "$out/libonnxruntime.so" ] && echo "$LIB_SHA256  $out/libonnxruntime.so" | sha256sum -c --quiet 2>/dev/null \
   && [ -f "$out7/libonnxruntime.so" ] && echo "$LIB_V7_SHA256  $out7/libonnxruntime.so" | sha256sum -c --quiet 2>/dev/null; then
  echo "already there: $out/libonnxruntime.so"; exit 0
fi
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
cache=models/onnxruntime/aar/onnxruntime-android-$VERSION.aar
if [ -f "$cache" ]; then cp "$cache" "$tmp/ort.aar"; else curl -sSfL -o "$tmp/ort.aar" "$URL"; fi
echo "$AAR_SHA256  $tmp/ort.aar" | sha256sum -c --quiet
python3 -I -c "import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extract('jni/arm64-v8a/libonnxruntime.so', sys.argv[2])" "$tmp/ort.aar" "$tmp"
echo "$LIB_SHA256  $tmp/jni/arm64-v8a/libonnxruntime.so" | sha256sum -c --quiet
mkdir -p "$out"
cp "$tmp/jni/arm64-v8a/libonnxruntime.so" "$out/"
python3 -I -c "import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extract('jni/armeabi-v7a/libonnxruntime.so', sys.argv[2])" "$tmp/ort.aar" "$tmp"
echo "$LIB_V7_SHA256  $tmp/jni/armeabi-v7a/libonnxruntime.so" | sha256sum -c --quiet
mkdir -p "$out7"
cp "$tmp/jni/armeabi-v7a/libonnxruntime.so" "$out7/"
echo "ONNX Runtime $VERSION for Android → $out/libonnxruntime.so and $out7/libonnxruntime.so"
