#!/usr/bin/env bash
# Set the app version everywhere it's recorded, so each new build installs as an update.
#
#   tools/bump-version.sh            # next patch version: 0.3.0 → 0.3.1
#   tools/bump-version.sh minor      # 0.3.4 → 0.4.0
#   tools/bump-version.sh 1.0.0      # an exact version
#
# Android's versionCode comes from it (major·1 000 000 + minor·1 000 + patch), and Android only
# installs an APK over the existing app when that number is higher, so bump before every APK.
set -euo pipefail
cd "$(dirname "$0")/.."

CONF=rust/crates/bsr-app/tauri.conf.json
cur=$(sed -nE 's/^  "version": "([0-9]+\.[0-9]+\.[0-9]+)",$/\1/p' "$CONF")
[[ -n $cur ]] || { echo "Can't read the version in $CONF" >&2; exit 1; }
IFS=. read -r ma mi pa <<<"$cur"
case "${1:-patch}" in
  patch) new="$ma.$mi.$((pa + 1))" ;;
  minor) new="$ma.$((mi + 1)).0" ;;
  major) new="$((ma + 1)).0.0" ;;
  [0-9]*.[0-9]*.[0-9]*) new=$1 ;;
  *) echo "usage: $0 [patch|minor|major|X.Y.Z]" >&2; exit 1 ;;
esac
[[ $new =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Bad version: $new" >&2; exit 1; }

sed -i -E "s/^  \"version\": \"$cur\",$/  \"version\": \"$new\",/" "$CONF"
sed -i -E "0,/^version = \"[0-9.]+\"$/s//version = \"$new\"/" rust/Cargo.toml
sed -i -E "s/^(bsr-core = \{ version = \")[0-9.]+(\")/\1$new\2/" rust/crates/bsr-net/Cargo.toml
sed -i -E "s/^pkgver=.*/pkgver=$new/; s/^pkgrel=.*/pkgrel=1/" packaging/aur/PKGBUILD
sed -i -E "0,/\"version\": \"[0-9.]+\"/s//\"version\": \"$new\"/" package.json
sed -i -E "s/^export const VERSION = '[0-9.]+';$/export const VERSION = '$new';/" app/js/version.js

# Build notes: a new, empty entry at the top of app/js/build-notes.js. The tests fail until it says
# what's new (it's shown in Settings → About).
NOTES=app/js/build-notes.js
if ! grep -q "version: '$new'" "$NOTES"; then
  sed -i "0,/^export const BUILD_NOTES = \[$/s//export const BUILD_NOTES = [\n  {\n    version: '$new',\n    date: '$(date +%F)',\n    notes: [\n      \/\/ What's new in $new (required: npm test fails while this is empty).\n    ],\n  },/" "$NOTES"
  echo "Added an empty $new entry to $NOTES: write the build notes."
fi

IFS=. read -r ma mi pa <<<"$new"
echo "Version $cur → $new (Android versionCode $((ma * 1000000 + mi * 1000 + pa)))"
grep -HnE "VERSION = '$new'|\"version\": \"$new\"|^version = \"$new\"|^pkgver=$new|version = \"$new\", path" \
  "$CONF" rust/Cargo.toml rust/crates/bsr-net/Cargo.toml packaging/aur/PKGBUILD package.json app/js/version.js
