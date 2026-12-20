#!/usr/bin/env bash
# Build the app's voices for the website's reader: rust/crates/bsr-webvoice as WebAssembly, plus
# ONNX Runtime Web and the WASI shim, into dist/webvoice/ (tools/build-site.py copies it into
# the regular website, read/webvoice/). Local build only; nothing is uploaded.
#
# Needs (in ~/.cache/bsr-web, see below): the WASI sysroot (C headers and libc for eSpeak NG),
# onnxruntime-web and @bjorn3/browser_wasi_shim from npm. Also clang and llvm-ar with the
# wasm32 target, and `rustup target add wasm32-wasip1`.
#
#   bash tools/build-webvoice.sh
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
CACHE=${BSR_WEB_CACHE:-$HOME/.cache/bsr-web}
SYSROOT_VER=34.0
SYSROOT_SHA=9d813544eeebe38b7b8f2244ed591de46b6db812c6dd1a257ff9f0d2a905a2be
ORT_VER=1.31.1
SHIM_VER=0.4.2
OUT=dist/webvoice

mkdir -p "$CACHE"
SYSROOT=$CACHE/sysroot/wasi-sysroot-$SYSROOT_VER
if [ ! -d "$SYSROOT" ]; then
  curl -fsSL -o "$CACHE/wasi-sysroot-$SYSROOT_VER.tar.gz" \
    "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-${SYSROOT_VER%%.*}/wasi-sysroot-$SYSROOT_VER.tar.gz"
  echo "$SYSROOT_SHA  $CACHE/wasi-sysroot-$SYSROOT_VER.tar.gz" | sha256sum -c -
  mkdir -p "$CACHE/sysroot" && tar -xzf "$CACHE/wasi-sysroot-$SYSROOT_VER.tar.gz" -C "$CACHE/sysroot"
fi
for pkg in "onnxruntime-web@$ORT_VER:onnxruntime-web-$ORT_VER" "@bjorn3/browser_wasi_shim@$SHIM_VER:bjorn3-browser_wasi_shim-$SHIM_VER"; do
  spec=${pkg%%:*} dir=$CACHE/${pkg#*:}
  if [ ! -d "$dir" ]; then
    (cd "$CACHE" && npm pack --silent "$spec" >/dev/null)
    mkdir -p "$dir" && tar -xzf "$dir.tgz" -C "$dir"
  fi
done

# eSpeak NG's C code (bsr-espeak/build.rs) compiled for WASI.
export CC_wasm32_wasip1=clang AR_wasm32_wasip1=llvm-ar
export CFLAGS_wasm32_wasip1="--target=wasm32-wasip1 --sysroot=$SYSROOT -D_WASI_EMULATED_SIGNAL"
export RUSTFLAGS="-L $SYSROOT/lib/wasm32-wasip1"
(cd rust && PATH=$HOME/.cargo/bin:$PATH cargo build --release -p bsr-webvoice --target wasm32-wasip1)

rm -rf "$OUT" && mkdir -p "$OUT/ort" "$OUT/wasi"
cp rust/target/wasm32-wasip1/release/bsr_webvoice.wasm "$OUT/"
ORT=$CACHE/onnxruntime-web-$ORT_VER/package
cp "$ORT/dist/ort.wasm.min.mjs" "$ORT/dist/ort-wasm-simd-threaded.mjs" "$ORT/dist/ort-wasm-simd-threaded.wasm" "$OUT/ort/"
# The npm package has no licence file: say what it is (package.json: "license": "MIT").
printf 'ONNX Runtime Web %s (npm onnxruntime-web)\nCopyright (c) Microsoft Corporation. MIT License.\nhttps://github.com/microsoft/onnxruntime\n' "$ORT_VER" > "$OUT/ort/NOTICE.txt"
SHIM=$CACHE/bjorn3-browser_wasi_shim-$SHIM_VER/package
cp "$SHIM"/dist/*.js "$SHIM/LICENSE-MIT" "$SHIM/LICENSE-APACHE" "$OUT/wasi/"
# No build machine paths in what's published.
if grep -rlaF -e "$HOME" "$OUT"; then echo "build paths found in $OUT (above)" >&2; exit 1; fi
du -sh "$OUT"/* "$OUT"/*/* | sort -h | tail -8
echo "Built $OUT/ (tools/build-site.py puts it in the regular website)."
