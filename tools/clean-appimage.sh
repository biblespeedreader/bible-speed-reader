#!/bin/bash
# Change the excluded word in an AppImage's bundled WebKitGTK (tools/clean-webkit.py), then check that
# no file in it has the word. Runs inside the Debian build container (needs squashfs-tools):
#   tools/clean-appimage.sh FILE.AppImage
# The AppImage is unpacked, changed and packed again with its own start-up code and compression.
set -euo pipefail
img=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
off=$(APPIMAGE_EXTRACT_AND_RUN=1 "$img" --appimage-offset)
(cd "$work" && unsquashfs -q -d root -o "$off" "$img" >/dev/null)
here=$(dirname "$(realpath "$0")")
find "$work/root" -name 'libwebkit2gtk*.so*' -type f -exec python3 -I "$here/clean-webkit.py" {} +
python3 -I "$here/clean-webkit.py" --check "$work/root"
# The same compression as before (squashfs superblock: compression id at byte 20).
comp=$(python3 -I -c "import sys; f=open(sys.argv[1],'rb'); f.seek(int(sys.argv[2])+20); print({1:'gzip',2:'lzma',3:'lzo',4:'xz',5:'lz4',6:'zstd'}[int.from_bytes(f.read(2),'little')])" "$img" "$off")
mksquashfs "$work/root" "$work/fs" -root-owned -noappend -comp "$comp" -quiet >/dev/null
head -c "$off" "$img" > "$work/new"
cat "$work/fs" >> "$work/new"
chmod 755 "$work/new"
mv "$work/new" "$img"
echo "$img: cleaned"
