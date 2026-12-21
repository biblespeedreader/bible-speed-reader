#!/usr/bin/env bash
# Assemble the voices built into the app (rust/crates/bsr-app/voices-bundle/voices/, gitignored) from
# the model files in models/ (downloaded once, also gitignored). Every file is checked against a
# pinned SHA-256, so a changed download can't slip into a build.
#
#   tools/fetch-voices.sh            # check models/, build kokoro.kvx, copy into voices-bundle/
#
# Sources (download into models/ by hand, from the projects' own pages):
#   models/kokoro/kokoro-v1.0.int8.onnx, models/kokoro/voices-v1.0.bin   (kokoro-onnx v1.0 release)
#   models/piper/he_IL-saspeech-medium.onnx(.json), models/piper/el_GR-joy-medium.onnx(.json),
#   models/piper/en_US-joe-medium.onnx(.json) (the fast English voice, 0.3.19)
#                                                                        (huggingface rhasspy/piper-voices)
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=rust/crates/bsr-app/voices-bundle/voices
BSR=rust/target/release/bsr

declare -A PIN=(
  [models/kokoro/kokoro-v1.0.int8.onnx]=6e742170d309016e5891a994e1ce1559c702a2ccd0075e67ef7157974f6406cb
  [models/kokoro/voices-v1.0.bin]=bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d
  [models/piper/he_IL-saspeech-medium.onnx]=45a5fe1f4dc027fdd39d3a2ce80242580f234ae6319b6e8c67f6966e4cc4fe23
  [models/piper/he_IL-saspeech-medium.onnx.json]=8890c2f49f9deb82ec8bc8f4a4df36abeb0fc31383be638bbb0977ed96457cbe
  [models/piper/el_GR-joy-medium.onnx]=31b1d51dc72dd43a5429b67798e27599f8cdcfce8a80265bc6f50d932bf144bc
  [models/piper/el_GR-joy-medium.onnx.json]=451a8885a0ea72e4432fffe22e65a75bbd2e65f6757273d1a5a9ed8a3419852e
  [models/piper/en_US-joe-medium.onnx]=abf4b998e34045cbd00eaf050de2de620f81ded6eb8b85a24b022a1c2b3f08d2
  [models/piper/en_US-joe-medium.onnx.json]=9b91a652090ffa8a49e36569afa9acc8ead2b3a22a950e8e6ca11914f3e85d56
)
for f in "${!PIN[@]}"; do
  [[ -f $f ]] || { echo "missing $f (see the top of this script)" >&2; exit 1; }
  got=$(sha256sum "$f" | cut -d' ' -f1)
  [[ $got == "${PIN[$f]}" ]] || { echo "checksum mismatch: $f ($got)" >&2; exit 1; }
done

[[ -x $BSR ]] || (cd rust && cargo build --release -p bsr)
rm -rf "$OUT.new"
mkdir -p "$OUT.new"
cp models/kokoro/kokoro-v1.0.int8.onnx "$OUT.new/kokoro.onnx"
"$BSR" kvx voices/voices.json --voices models/kokoro/voices-v1.0.bin --out "$OUT.new/kokoro.kvx"
# The Mandarin voice table (Full International, Live USB and the Mandarin voice pack only; with
# models/kokoro/zh-g2p.txt from tools/make-zh-g2p.py). Checked against voices.json when staged.
"$BSR" kvx voices/voices.json --section mandarin --voices models/kokoro/voices-v1.0.bin --out models/kokoro/kokoro-zh.kvx
cp models/piper/he_IL-saspeech-medium.onnx models/piper/he_IL-saspeech-medium.onnx.json \
   models/piper/el_GR-joy-medium.onnx models/piper/el_GR-joy-medium.onnx.json \
   models/piper/en_US-joe-medium.onnx models/piper/en_US-joe-medium.onnx.json "$OUT.new/"
rm -rf "$OUT"
mv "$OUT.new" "$OUT"
du -sh "$OUT"
