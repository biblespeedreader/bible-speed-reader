#!/usr/bin/env bash
# Build the release downloads into dist/ (run tools/bump-version.sh and write build notes first).
#
#   tools/build-release.sh linux     # .deb, .rpm, AppImage (tauri build)
#   tools/build-release.sh arch      # Arch package, made from the .deb
#   tools/build-release.sh windows   # portable zip (cross-built with cargo-xwin)
#   tools/build-release.sh android   # unsigned arm64 APK (the publisher signs it)
#   tools/build-release.sh android-lite  # the International "Lite" APK: no voices inside
#   tools/build-release.sh android-international  # the Full International APK: every voice inside
#   tools/build-release.sh tails         # AppImage built on Debian 13 (Tails 7), plus the Tails installer
#   tools/build-release.sh live-usb      # Bible Speed Reader Live: a bootable, offline USB image (ISO)
#   tools/build-release.sh voicepacks    # every voice as a .bsv pack for the Lite app (dist/voices/)
#   tools/build-release.sh bibles        # every signed Bible as its own download (dist/bibles/)
#   tools/build-release.sh mac-src   # source bundle for tools/build-macos.sh on a Mac
#   tools/build-release.sh source    # the complete source code for the download page (GPL-3)
#
# Nothing here signs anything or uploads anything.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
V=$(sed -nE 's/^  "version": "([0-9.]+)",$/\1/p' rust/crates/bsr-app/tauri.conf.json)
NDK=$HOME/Android/Sdk/ndk/30.0.16248370
mkdir -p dist
# The computer editions are the English edition (the six base Bibles, the ASV, FBV, WEB, LSV, MSB, OEB and WMB; English, Hebrew and Greek voices).
# Other languages come as language packs (tools/make-langpacks.py) chosen in the app.
ED='{"build":{"frontendDist":"edition-app"}}'
english() { python3 -I tools/stage-edition.py english >/dev/null; }

linux() {
  # deb/rpm install a hidden alias launcher plus the real one; the AppImage gets the real one
  # (linuxdeploy refuses a launcher without Categories=).
  english
  (cd rust/crates/bsr-app && touch src/lib.rs && npm run tauri -- build --bundles deb,rpm --config "$ED" \
    && npm run tauri -- build --bundles appimage --config "$ED" \
      --config '{"bundle":{"linux":{"deb":{"desktopTemplate":"../../../packaging/linux/bible-speed-reader.desktop"}}}}')
  local B=rust/target/release/bundle
  cp "$B/deb/Bible Speed Reader_${V}_amd64.deb" "dist/bible-speed-reader_${V}_amd64.deb"
  cp "$B/rpm/Bible Speed Reader-${V}-1.x86_64.rpm" "dist/bible-speed-reader-${V}-1.x86_64.rpm"
  cp "$B/appimage/Bible Speed Reader_${V}_amd64.AppImage" "dist/bible-speed-reader-${V}-x86_64.AppImage"
  clean_appimage "dist/bible-speed-reader-${V}-x86_64.AppImage"
}

arch() {
  # The same files as the .deb. makepkg records the build folder and the host's installed
  # packages in .BUILDINFO, so those lines are removed and the package is put back together.
  local W; W=$(mktemp -d)
  cp "dist/bible-speed-reader_${V}_amd64.deb" "$W/"
  local S; S=$(sha256sum "$W/bible-speed-reader_${V}_amd64.deb" | cut -d' ' -f1)
  cat > "$W/PKGBUILD" <<EOF
# Bible Speed Reader $V for Arch Linux: the same files as the .deb.
pkgname=bible-speed-reader
pkgver=$V
pkgrel=1
pkgdesc='Read the Bible one word at a time (RSVP), or as a page with built-in offline voices'
arch=('x86_64')
license=('GPL-3.0-or-later')
depends=('webkit2gtk-4.1' 'gtk3' 'glib2' 'cairo' 'pango' 'gdk-pixbuf2' 'libsoup3' 'hicolor-icon-theme' 'gcc-libs' 'glibc')
optdepends=('noto-fonts-cjk: Chinese, Japanese and Korean Bibles')
options=('!debug' '!strip')
source=('bible-speed-reader_${V}_amd64.deb')
noextract=('bible-speed-reader_${V}_amd64.deb')
sha256sums=('$S')

package() {
  cd "\$srcdir"
  bsdtar -xOf bible-speed-reader_${V}_amd64.deb data.tar.gz | bsdtar -xzf - -C "\$pkgdir"
  chmod -R u=rwX,go=rX "\$pkgdir/usr"
  chmod 755 "\$pkgdir/usr/bin/bible-speed-reader"
}
EOF
  (cd "$W" && makepkg -d -f >/dev/null 2>&1 && mkdir repack && fakeroot -- sh -c '
    set -e; cd repack
    bsdtar -xpf ../bible-speed-reader-'"$V"'-1-x86_64.pkg.tar.zst
    grep -v "^installed = " .BUILDINFO | grep -v "^builddir = \|^startdir = " > b; cat b > .BUILDINFO; rm b .MTREE
    find usr -print | LC_ALL=C sort > ../list
    LANG=C bsdtar -czf .MTREE --format=mtree --options="!all,use-set,type,uid,gid,mode,time,size,md5,sha256,link" .BUILDINFO .PKGINFO usr
    { printf "%s\n" .MTREE .BUILDINFO .PKGINFO; cat ../list; } | LANG=C bsdtar --no-fflags -cnf - -T - | zstd -q -c -T0 -19 > ../out.pkg.tar.zst')
  cp "$W/out.pkg.tar.zst" "dist/bible-speed-reader-${V}-1-x86_64.pkg.tar.zst"
  rm -rf "$W"
  # grep -c, not -q: with pipefail an early grep exit would make this check pass wrongly.
  if (( $(bsdtar -xOf "dist/bible-speed-reader-${V}-1-x86_64.pkg.tar.zst" .BUILDINFO .PKGINFO | grep -ciE "installed = |$USER|/home/") > 0 )); then
    echo "The Arch package still names this computer: check .BUILDINFO" >&2; exit 1
  fi
}

windows() {
  # cargo-xwin with clang-cl from the Android NDK. Don't add +crt-static (Tauri links vcruntime statically).
  local SH=$HOME/.cache/bsr-winbin N=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
  mkdir -p "$SH"
  for t in clang-cl clang clang++; do ln -sf "$N/clang-21" "$SH/$t"; done
  ln -sf "$N/lld" "$SH/lld-link"; for t in llvm-lib llvm-ar llvm-rc; do ln -sf "$N/$t" "$SH/$t"; done
  [[ -f rust/crates/bsr-app/windows-native/onnxruntime.dll ]] || tools/fetch-onnxruntime.sh windows
  english
  (cd rust/crates/bsr-app && touch src/lib.rs && PATH=$SH:$HOME/.cargo/bin:$PATH \
    npx @tauri-apps/cli@2.13.1 build --runner cargo-xwin --target x86_64-pc-windows-msvc --no-bundle --config "$ED")
  local OUT=dist/bible-speed-reader-${V}-windows-x64.zip
  rm -f "$OUT"
  python3 -I - "$V" rust/target/x86_64-pc-windows-msvc/release/bible-speed-reader.exe \
    rust/crates/bsr-app/voices-bundle/voices rust/crates/bsr-app/windows-native/onnxruntime.dll LICENSE NOTICE.md "$OUT" <<'PY'
import os, sys, zipfile
v, exe, voices, dll, lic, notice, out = sys.argv[1:]
top = f'Bible Speed Reader {v}/'
T = (2026, 1, 1, 0, 0, 0)
README = f'''Bible Speed Reader {v} for Windows (portable)

1. Unzip this folder anywhere you like (for example Documents or the Desktop).
2. Open "Bible Speed Reader.exe". Keep the "voices" and "onnxruntime" folders next to it.

Other languages: this is the English edition (KJV, BSB, the Hebrew and Greek texts; English,
Hebrew and Greek voices). Unzip a language pack so its "Language packs" folder sits next to
"Bible Speed Reader.exe", then in the app: Settings → Library → Choose languages.
Or use the setup program (…-setup.exe) instead of this zip: it installs the app for you and,
from a "Language packs" folder next to it, the languages you tick.

Windows may warn that the app is from an unknown publisher, because this build is not code-signed.
Choose "More info" and then "Run anyway" if you got it from our onion site and its checksum matches.

Needs Windows 10 or 11 (64-bit). The app uses Microsoft Edge WebView2, which Windows 10/11 already include.

The built-in voices use ONNX Runtime, which needs the Microsoft Visual C++ Redistributable (x64).
Most PCs already have it. If reading aloud says the voices can't start, install "Microsoft Visual C++
Redistributable for Visual Studio 2015-2022 (x64)" from Microsoft, then open the app again.

Your notes, bookmarks and settings are stored in your Windows user profile, not in this folder,
so you can replace this folder with a newer version without losing them.

This app is free to everyone, always. If you paid for it, you were misled (see NOTICE.txt).
Licence: GPL-3.0-or-later (see LICENSE.txt). Bible texts: see "About this translation" in the app.
'''
def put(z, name, data, compress=True):
    zi = zipfile.ZipInfo(top + name, T)
    zi.compress_type = zipfile.ZIP_DEFLATED if compress else zipfile.ZIP_STORED
    zi.create_system = 0; zi.external_attr = 0x20
    z.writestr(zi, data, compresslevel=9)
crlf = lambda s: s.replace('\r\n', '\n').replace('\n', '\r\n').encode()
with zipfile.ZipFile(out, 'w') as z:
    put(z, 'Bible Speed Reader.exe', open(exe, 'rb').read())
    put(z, 'onnxruntime/onnxruntime.dll', open(dll, 'rb').read())
    for n in sorted(os.listdir(voices)):
        put(z, 'voices/' + n, open(os.path.join(voices, n), 'rb').read(), compress=not n.endswith('.onnx'))
    put(z, 'LICENSE.txt', crlf(open(lic, encoding='utf-8').read()))
    put(z, 'NOTICE.txt', crlf(open(notice, encoding='utf-8').read()))
    put(z, 'README.txt', crlf(README))
assert zipfile.ZipFile(out).testzip() is None
PY
  # The same files as a setup program (rust/crates/bsr-setup): installs for this user without
  # administrator rights, lets the user tick languages from a "Language packs" folder next to it, and opens the app's
  # language picker. The app is appended after the setup code; the zip stays for portable use.
  # The C runtime linked in, so setup runs on a PC without the Visual C++ Redistributable.
  (cd rust && PATH=$SH:$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-feature=+crt-static" cargo xwin build -q --release -p bsr-setup --target x86_64-pc-windows-msvc)
  python3 -I - rust/target/x86_64-pc-windows-msvc/release/bsr-setup.exe "$OUT" "dist/bible-speed-reader-${V}-windows-x64-setup.exe" <<'PY'
import os, struct, sys, zipfile
stub, z, out = sys.argv[1:]
with open(out + ".part", "wb") as f:
    f.write(open(stub, "rb").read())
    start = f.tell()
    zf = zipfile.ZipFile(z)
    for i in zf.infolist():
        if i.is_dir():
            continue
        name = i.filename.split("/", 1)[1].encode()
        data = zf.read(i)
        f.write(struct.pack("<H", len(name)) + name + struct.pack("<Q", len(data)) + data)
    f.write(struct.pack("<Q", start) + b"BSRSETUP")
os.replace(out + ".part", out)
print(f"{out}: {os.path.getsize(out) / 1e6:.0f} MB")
PY
}

# Android editions (tools/editions.json says which Bibles each carries; tools/stage-edition.py
# puts them in rust/crates/bsr-app/edition-app/, and the build points Tauri at that copy):
#   english          9 Bibles (6 + ASV, FBV, WEB); English, Hebrew and Greek voices        bible-speed-reader-V-arm64.apk
#   international    every Bible and every voice                       bible-speed-reader-V-arm64-international.apk
#                    own app id (org.biblespeedreader.international): installs next to English, never over it
#   lite-REGION      6 Bibles + the region's; no voices; own app id and a discreet name, side by side
#                    with the others; 64-bit and 32-bit ARM            speed-reader-lite-REGION-V-arm64|armv7.apk
android() {
  local ed=${1:-english} abi=${2:-aarch64}
  export JAVA_HOME=$HOME/.local/jdk/jdk-21.0.13.1+2 ANDROID_HOME=$HOME/Android/Sdk NDK_HOME=$NDK
  export PATH=$JAVA_HOME/bin:$HOME/.cargo/bin:$PATH
  tools/fetch-onnxruntime.sh android >/dev/null
  python3 -I tools/stage-edition.py "$ed"
  local voices=english id="" label="" name
  case $ed in
    # Names on the phone say which edition each is (0.3.19); Lite still never says "Bible".
    english) label="English Bible Speed Reader"; name="bible-speed-reader-${V}-arm64" ;;
    international) voices=international; stage_international_voices; id=org.biblespeedreader.international; label="Full International Bible Speed Reader"
                   name="bible-speed-reader-${V}-arm64-international" ;;
    lite-*) voices=lite; id=org.rsvpreader.lite
            case $ed in
              lite-africa) label="Lite Africa Speed Reader" ;;
              lite-south-asia) label="Lite South Asia Speed Reader" ;;
              lite-east-asia) label="Lite East Asia Speed Reader" ;;
              lite-middle-east) label="Lite Middle East Speed Reader" ;;
              lite-europe-americas) label="Lite Europe and Americas Speed Reader" ;;
              *) echo "no name for $ed" >&2; exit 1 ;;
            esac
            name="speed-reader-${ed}-${V}-$([[ $abi == armv7 ]] && echo armv7 || echo arm64)" ;;
    *) echo "unknown Android edition $ed" >&2; exit 1 ;;
  esac
  [[ $ed == lite-* || $abi == aarch64 ]] || { echo "only the Lite editions are built for $abi" >&2; exit 1; }
  (cd rust/crates/bsr-app && touch src/lib.rs build.rs && \
    BSR_EDITION=$voices BSR_APP_ID=$id BSR_APP_LABEL=$label \
    npx @tauri-apps/cli@2.13.1 android build --apk --target "$abi" --config '{"build":{"frontendDist":"edition-app"}}')
    local out="dist/${name}-unsigned.apk"
  cp rust/crates/bsr-app/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk "$out"
  # Each edition must have exactly its voice files (Lite none, English 6, International every one),
  # its Bibles, and only the native code for its own processor.
  python3 -I - "$out" "$voices" "$abi" <<'PY'
import json, sys, zipfile
apk, voices, abi = sys.argv[1:]
z = zipfile.ZipFile(apk)
names = z.namelist()
# The app reads voice files in place (openFd): a compressed one would break every voice.
packed = [i.filename for i in z.infolist() if i.filename.startswith("assets/voices/") and i.compress_type != zipfile.ZIP_STORED]
if packed: sys.exit(f"{apk}: voice files compressed (add their extension to noCompress): {packed}")
m = json.load(open("voices/voices.json", encoding="utf-8"))
want = {"lite": 0, "english": 2 + 2 * sum(1 for v in m["piper"] if not v.get("addon")), "international": 2 + 2 * len(m["piper"]) + 2}[voices]  # + Mandarin's table and data
n = sum(x.startswith("assets/voices/") for x in names)
libs = {x.split("/")[1] for x in names if x.startswith("lib/")}
want_lib = {"aarch64": "arm64-v8a", "armv7": "armeabi-v7a"}[abi]
if n != want: sys.exit(f"{apk}: {n} voice files, not {want}: wrong build")
if libs != {want_lib}: sys.exit(f"{apk}: native code for {sorted(libs)}, not just {want_lib}")
print(f"{apk}: {n} voice files, {want_lib}")
PY
}

android_lite() {
  # Every regional Lite edition, for 64-bit and 32-bit phones.
  local r
  for r in $(python3 -I -c 'import json; print(" ".join(e for e in json.load(open("tools/editions.json"))["editions"] if e.startswith("lite-")))'); do
    android "$r" aarch64; android "$r" armv7
  done
}

stage_international_voices() {
  # The international voices (checked against voices.json) go into voices-international/voices/,
  # linked rather than copied, for the Full International APK and the Live USB.
  python3 -I - <<'PY'
import hashlib, json, os
m = json.load(open('voices/voices.json', encoding='utf-8'))
out = 'rust/crates/bsr-app/voices-international/voices'
os.makedirs(out, exist_ok=True)
for v in m['piper']:
    if not v.get('addon'):
        continue
    for k in ('model', 'config'):
        name = v[k]
        src, dst = os.path.join('models/piper', name), os.path.join(out, name)
        if hashlib.sha256(open(src, 'rb').read()).hexdigest() != v['sha256'][name]:
            raise SystemExit(f'{src}: checksum differs from voices.json')
        if os.path.exists(dst):
            os.remove(dst)
        os.link(src, dst)
# The Mandarin voices: their voice table and pronunciation data (the model is the English one).
z = m['mandarin']
for k in ('voices', 'g2p'):
    name = z[k]
    src, dst = os.path.join('models/kokoro', name), os.path.join(out, name)
    if hashlib.sha256(open(src, 'rb').read()).hexdigest() != z['sha256'][name]:
        raise SystemExit(f'{src}: checksum differs from voices.json (run tools/fetch-voices.sh)')
    if os.path.exists(dst):
        os.remove(dst)
    os.link(src, dst)
PY
}

android_international() {
  android international aarch64
}

# The excluded word in the AppImage's bundled WebKitGTK: changed and checked (Docs/webkit-gtk-plan.md).
clean_appimage() {
  docker image inspect bsr-tails-build:trixie-2 >/dev/null 2>&1 || docker build -t bsr-tails-build:trixie-2 packaging/tails
  docker run --rm --user "$(id -u):$(id -g)" -v "$ROOT:/src" -w /src bsr-tails-build:trixie-2 tools/clean-appimage.sh "$1"
}

tails() {
  # Built inside Debian 13 (packaging/tails/Dockerfile), so it runs with Tails 7's older system
  # libraries. Its own target folder and cargo cache; files are written as this user, not root.
  english
  docker image inspect bsr-tails-build:trixie-2 >/dev/null 2>&1 || docker build -t bsr-tails-build:trixie-2 packaging/tails
  mkdir -p "$HOME/.cache/bsr-trixie/registry" "$HOME/.cache/bsr-trixie/home"
  docker run --rm --user "$(id -u):$(id -g)" \
    -e HOME=/home/builder -e CARGO_TARGET_DIR=/src/rust/target-trixie -e APPIMAGE_EXTRACT_AND_RUN=1 \
    -v "$ROOT:/src" -v "$HOME/.cache/bsr-trixie/registry:/opt/cargo/registry" \
    -v "$HOME/.cache/bsr-trixie/home:/home/builder" -v "$HOME/.cache/tauri:/home/builder/.cache/tauri:ro" \
    -w /src/rust/crates/bsr-app bsr-tails-build:trixie-2 \
    sh -c 'touch src/lib.rs && npm run tauri -- build --bundles appimage --config "{\"build\":{\"frontendDist\":\"edition-app\"}}" --config "{\"bundle\":{\"linux\":{\"deb\":{\"desktopTemplate\":\"../../../packaging/linux/bible-speed-reader.desktop\"}}}}"'
  local IMG="rust/target-trixie/release/bundle/appimage/Bible Speed Reader_${V}_amd64.AppImage"
  clean_appimage "$IMG"
  local OUT=dist/bible-speed-reader-${V}-tails
  rm -rf "$OUT" "$OUT.tar.gz"; mkdir -p "$OUT"
  cp "$IMG" "$OUT/bible-speed-reader.AppImage"
  cp packaging/tails/install.sh packaging/tails/README.txt "$OUT/"
  chmod 755 "$OUT/install.sh" "$OUT/bible-speed-reader.AppImage"
  # The languages built into the Tails package (app/js/language-priority.js TAILS_DEFAULT: persecuted
  # nations first, then major world languages), from the language packs (run langpacks first).
  # install.sh offers them ticked; every other language stays an optional download.
  python3 -I - "$V" "$OUT" <<'PY'
import re, sys, zipfile, os
v, out = sys.argv[1:]
js = open('app/js/language-priority.js', encoding='utf-8').read()
want = re.findall(r"'([a-z]+)'", re.search(r"TAILS_DEFAULT = \[([^\]]*)\]", js)[1])
names = []
for l in want:
    z = f'dist/language-packs/language-pack-{l}-{v}.zip'
    if not os.path.isfile(z):
        continue  # no Bible in this language yet
    with zipfile.ZipFile(z) as f:
        for m in f.namelist():
            if m.startswith('Language packs/') and not m.endswith('/'):
                f.extract(m, out)
                names.append(m.split('/')[1])
names = list(dict.fromkeys(names))
open(os.path.join(out, 'Language packs', 'default-languages.txt'), 'w').write('\n'.join(names) + '\n')
print(f"Tails package: {len(names)} languages built in: {', '.join(names)}")
PY
  tar --owner=0 --group=0 --numeric-owner --sort=name --mtime=2026-01-01 -C dist -czf "$OUT.tar.gz" "$(basename "$OUT")"
  rm -rf "$OUT"
}

live_usb() {
  # 1. The app as a .deb made on Debian 13, with every Bible and every voice built in (the first
  #    screen asks which languages to show).
  stage_international_voices
  python3 -I tools/stage-edition.py international >/dev/null
  docker image inspect bsr-tails-build:trixie-2 >/dev/null 2>&1 || docker build -t bsr-tails-build:trixie-2 packaging/tails
  mkdir -p "$HOME/.cache/bsr-trixie/registry" "$HOME/.cache/bsr-trixie/home"
  docker run --rm --user "$(id -u):$(id -g)" \
    -e HOME=/home/builder -e CARGO_TARGET_DIR=/src/rust/target-trixie \
    -v "$ROOT:/src" -v "$HOME/.cache/bsr-trixie/registry:/opt/cargo/registry" -v "$HOME/.cache/bsr-trixie/home:/home/builder" \
    -w /src/rust/crates/bsr-app bsr-tails-build:trixie-2 \
    sh -c 'touch src/lib.rs && npm run tauri -- build --bundles deb --config "{\"build\":{\"frontendDist\":\"edition-app\"}}" --config "{\"bundle\":{\"resources\":{\"voices-international/voices/*\":\"voices/\"}}}"'
  # 2. The live system around it, with Debian's live-build (needs a privileged container).
  local W=$HOME/.cache/bsr-live/work
  docker image inspect bsr-live-build:trixie >/dev/null 2>&1 || docker build -t bsr-live-build:trixie packaging/live-usb
  mkdir -p "$HOME/.cache/bsr-live"; docker run --rm -v "$HOME/.cache/bsr-live:/cache" bsr-live-build:trixie rm -rf /cache/work
  mkdir -p "$W"
  cp -r packaging/live-usb/auto packaging/live-usb/config "$W/"
  mkdir -p "$W/config/packages.chroot"
  cp "rust/target-trixie/release/bundle/deb/Bible Speed Reader_${V}_amd64.deb" "$W/config/packages.chroot/bible-speed-reader_${V}_amd64.deb"
  docker run --rm --privileged -e SOURCE_DATE_EPOCH=1767225600 -v "$W:/work" -w /work bsr-live-build:trixie \
    sh -c "lb config && lb build; r=\$?; chown -R $(id -u):$(id -g) /work; exit \$r"
  cp "$W/live-image-amd64.hybrid.iso" "dist/bible-speed-reader-${V}-live-amd64.iso"
}

bibles() {
  # Every signed Bible as its own download (the site lists them by language): copied unchanged
  # from app/library and library-reserved, so each keeps its signature.
  mkdir -p dist/bibles
  python3 -I - <<'PY' | while read -r src out; do
import json
seen = set()
for d in ('app/library', 'library-reserved'):
    for p in json.load(open(f'{d}/index.json', encoding='utf-8'))['packages']:
        if p['id'] not in seen:
            seen.add(p['id'])
            print(f"{d}/{p['file']} dist/bibles/bible-{p['lang']}-{p['id']}.bsr")
PY
    cp -f "$src" "$out"
  done
  echo "$(ls dist/bibles | wc -l) Bibles in dist/bibles/"
}

voicepacks() {
  # Every voice as a pack the app checks against its own voice list (no signature needed: the
  # checksums are inside the signed app). Same files each time, so they're only remade if missing.
  (cd rust && cargo build --release -q -p bsr)
  mkdir -p dist/voices
  python3 -I - <<'PY' | while read -r id lang; do
import json
m = json.load(open('voices/voices.json', encoding='utf-8'))
print('english en')
print('mandarin zh')
for v in m['piper']:
    print(v['id'], v['lang'])
PY
    local out=dist/voices/voice-${lang}-${id}.bsv
    [[ $id == english ]] && out=dist/voices/voice-en.bsv
    [[ $id == mandarin ]] && out=dist/voices/voice-zh.bsv
    [[ -f $out ]] || rust/target/release/bsr voicepack "$id" --out "$out"
  done
}

# The complete source code (GPL-3) for the download page: everything needed to build every edition,
# without build output, keys, downloaded binaries or voice models (those are in the voice files).
# Also without the publisher's own server and publishing files, listed (one path per line, relative
# to build-files) in a private file that isn't part of the source (publisher, 2026-12-20).
PRIVATE_LIST="$HOME/Projects/bsr-private-tools/source-excludes.txt"
PRIVATE_OPS=()
if [ -f "$PRIVATE_LIST" ]; then mapfile -t PRIVATE_OPS < <(grep -v '^[[:space:]]*\(#\|$\)' "$PRIVATE_LIST"); fi
ops_excludes() { local f; for f in "${PRIVATE_OPS[@]}"; do printf -- '--exclude=build-files/%s\n' "$f"; done; }
ops_check() {  # none of them may be in the bundle
  [ ${#PRIVATE_OPS[@]} -gt 0 ] || return 0
  local hits; hits=$(tar -tzf "$1" | sed 's|^[^/]*/||' | grep -xE "$(printf '%s(/.*)?|' "${PRIVATE_OPS[@]}" | sed 's/|$//')" || true)
  [ -z "$hits" ] || { echo "source: server setup files got into $1:" >&2; echo "$hits" >&2; exit 1; }
}
source_bundle() {
  mapfile -t OPS < <(ops_excludes)
  (cd .. && tar --owner=0 --group=0 --numeric-owner --sort=name "${OPS[@]}" \
    --exclude=build-files/keys --exclude=build-files/models --exclude=build-files/dist --exclude=build-files/data \
    --exclude=build-files/rust/target --exclude=build-files/rust/target-trixie --exclude=node_modules \
    --exclude=build-files/rust/crates/bsr-app/voices-bundle --exclude=build-files/rust/crates/bsr-app/voices-international --exclude=build-files/rust/crates/bsr-app/edition-app \
    --exclude="build-files/rust/crates/bsr-app/*-native" --exclude=jniLibs --exclude=.gradle --exclude=.kotlin \
    --exclude=build-files/rust/crates/bsr-app/gen/android/build --exclude=build-files/rust/crates/bsr-app/gen/android/app/build \
    --exclude=build-files/rust/crates/bsr-app/gen/android/buildSrc/build \
    --exclude=build-files/rust/crates/bsr-app/gen/android/tauri.settings.gradle \
    --exclude=.git --exclude=__pycache__ --exclude="*.pyc" --exclude="*.jks" --exclude="*.bsrkey" --exclude=local.properties \
    --transform "s|^build-files|bible-speed-reader-$V|" -czf "build-files/dist/bible-speed-reader-$V-source.tar.gz" build-files)
  # grep -c reads to the end: with pipefail, grep -q would stop early, tar would die of SIGPIPE and
  # the check would pass exactly when it found something. Nothing may name this computer or the one
  # other word the publisher excludes (written as hex, so this script doesn't contain it).
  local who; who=$(printf '\x63\x6c\x61\x75\x64\x65')
  if (( $(tar -xzOf "dist/bible-speed-reader-$V-source.tar.gz" | grep -a -i -c "/home/$(id -un)\|$(id -gn)\|$who") > 0 )); then
    echo "source: the bundle names this computer or contains the excluded word" >&2; exit 1
  fi
  ops_check "dist/bible-speed-reader-$V-source.tar.gz"
}

mac_src() {
  mapfile -t OPS < <(ops_excludes)
  (cd .. && tar --owner=0 --group=0 --numeric-owner --sort=name "${OPS[@]}" \
    --exclude=build-files/keys --exclude=build-files/models --exclude=build-files/dist --exclude=build-files/data \
    --exclude=build-files/rust/target --exclude=build-files/rust/target-trixie --exclude=node_modules --exclude=build-files/rust/crates/bsr-app/gen \
    --exclude=build-files/rust/crates/bsr-app/voices-international --exclude=build-files/rust/crates/bsr-app/edition-app --exclude=build-files/rust/crates/bsr-app/android-native --exclude=build-files/rust/crates/bsr-app/linux-native \
    --exclude=build-files/rust/crates/bsr-app/windows-native --exclude=.git --exclude=__pycache__ --exclude="*.pyc" \
    --transform "s|^build-files|bible-speed-reader-$V|" -czf "build-files/dist/bible-speed-reader-$V-macos-source.tar.gz" build-files)
  local who; who=$(printf '\x63\x6c\x61\x75\x64\x65')
  if (( $(tar -xzOf "dist/bible-speed-reader-$V-macos-source.tar.gz" | grep -a -i -c "/home/$(id -un)\|$(id -gn)\|$who") > 0 )); then
    echo "mac-src: the bundle names this computer or contains the excluded word" >&2; exit 1
  fi
  ops_check "dist/bible-speed-reader-$V-macos-source.tar.gz"
}

for step in "$@"; do
  case $step in
    linux) linux ;; arch) arch ;; windows) windows ;; android) android ;; mac-src) mac_src ;; source) source_bundle ;;
    langpacks) python3 -I tools/make-langpacks.py ;;
    android-lite) android_lite ;; android-lite-*) android "${step#android-}" aarch64; android "${step#android-}" armv7 ;; android-international) android_international ;; live-usb) live_usb ;; voicepacks) voicepacks ;; bibles) bibles ;; tails) tails ;;
    *) echo "usage: $0 linux|arch|windows|android|android-lite|android-lite-REGION|android-international|voicepacks|bibles|langpacks|tails|live-usb|mac-src|source ..." >&2; exit 1 ;;
  esac
  echo "== $step done (version $V)"
done
