#!/bin/sh
# Bible Speed Reader for Tails: puts the app in Tails' encrypted Persistent Storage, with a menu
# entry, so it's there every time Tails starts. Needs no administration password and no internet.
#
#   1. Unlock your Persistent Storage when Tails starts.
#   2. Open a terminal in this folder and run:  sh install.sh
#
# Run it again to update to a newer version (your notes and bookmarks are kept), or to add languages.
#
# Languages: this package comes with the languages of nations where believers are persecuted, and
# the major world languages, in its "Language packs" folder; add others by unzipping more language
# packs into that folder. The script asks which to keep in your Persistent Storage (the ones that
# came with the package are ticked), and the app then offers them in ⚙ Settings → Library → 🌐 Choose languages.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dest="$HOME/Persistent/bible-speed-reader"
dotfiles=/live/persistence/TailsData_unlocked/dotfiles

say() { printf '%s\n' "$*"; }
stop() { say ""; say "Not installed: $*"; exit 1; }

if ! grep -qi '^NAME="\?Tails' /etc/os-release 2>/dev/null; then
  say "This doesn't look like Tails. The installer is made for Tails; continuing anyway."
fi
[ -f "$here/bible-speed-reader.AppImage" ] || stop "bible-speed-reader.AppImage isn't next to this script."
if [ ! -d "$HOME/Persistent" ] || [ ! -w "$HOME/Persistent" ]; then
  stop "the Persistent Folder isn't available. In Tails, open Applications → Tails → Persistent Storage, turn on \"Persistent Folder\" (and \"Dotfiles\" for a menu entry that stays), restart Tails, unlock your Persistent Storage, then run this again."
fi

say "Installing Bible Speed Reader into your Persistent Storage…"
tmp=$(mktemp -d "$HOME/Persistent/.bsr-install.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
# Unpacked once here, so the app doesn't need FUSE (which Tails doesn't offer) to start.
(cd "$tmp" && "$here/bible-speed-reader.AppImage" --appimage-extract >/dev/null) || stop "the app file is damaged. Download it again and check its checksum."
mkdir -p "$dest/data"
rm -rf "$dest/app.old"
[ -d "$dest/app" ] && mv "$dest/app" "$dest/app.old"
mv "$tmp/squashfs-root" "$dest/app"
rm -rf "$dest/app.old"

# Notes, bookmarks and settings are kept in the Persistent Storage too (encrypted by Tails).
cat > "$dest/start.sh" <<'RUN'
#!/bin/sh
d="$HOME/Persistent/bible-speed-reader"
export XDG_DATA_HOME="$d/data/share" XDG_CONFIG_HOME="$d/data/config" XDG_CACHE_HOME="$d/data/cache"
# Language packs chosen when installing; the app lists them to add.
export BSR_PACKS="$d/packs"
mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
exec "$d/app/AppRun" "$@"
RUN
chmod 755 "$dest/start.sh"
# Language packs: choose which languages to keep (a window if zenity is there, else the terminal).
packs="$here/Language packs"
if [ -d "$packs" ]; then
  langs=$(cd "$packs" && ls -1d */ 2>/dev/null | sed 's|/$||')
  if [ -n "$langs" ]; then
    chosen=""
    if command -v zenity >/dev/null 2>&1 && [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
      chosen=$(printf '%s\n' "$langs" | while IFS= read -r l; do
          size=$(du -sm "$packs/$l" | cut -f1)
          on=FALSE; grep -qxF "$l" "$packs/default-languages.txt" 2>/dev/null && on=TRUE
          printf '%s\n%s\n%s MB\n' "$on" "$l" "$size"
        done | zenity --list --checklist --title="Bible Speed Reader: languages" \
          --text="Which languages should be kept in your Persistent Storage? Each one takes the space shown." \
          --column=Keep --column=Language --column=Size --separator='\n' --width=460 --height=520 2>/dev/null) || chosen=""
    else
      say ""; say "Language packs found:"; printf '%s\n' "$langs" | sed 's/^/  /'
      printf 'Type the languages to keep, separated by commas (Enter: the ones that came with this package, all to keep every one, none for none): '
      read -r answer || answer=""
      case $answer in
        "") chosen=$(cat "$packs/default-languages.txt" 2>/dev/null || true) ;;
        all) chosen=$langs ;;
        none) chosen="" ;;
        *) chosen=$(printf '%s\n' "$answer" | tr ',' '\n' | sed 's/^ *//; s/ *$//' | grep -v '^$' || true) ;;
      esac
    fi
    if [ -n "$chosen" ]; then
      mkdir -p "$dest/packs"
      printf '%s\n' "$chosen" | while IFS= read -r l; do
        # Only a name from the list above: never ".", "..", or a path (it's deleted and replaced below).
        ok=$l; case $l in */* | . | ..) ok="" ;; esac
        if [ -n "$ok" ] && printf '%s\n' "$langs" | grep -qxF -- "$ok" && [ -d "$packs/$ok" ]; then
          say "Keeping $l…"; rm -rf "$dest/packs/$l"; cp -r "$packs/$l" "$dest/packs/$l"
        else
          say "No language pack called \"$l\": skipped."
        fi
      done
      say "Open the app, then ⚙ Settings → Library → 🌐 Choose languages to add them."
    fi
  fi
fi

icon=$(ls "$dest/app"/*.png 2>/dev/null | head -n 1 || true)
cp "$icon" "$dest/icon.png" 2>/dev/null || true

entry="[Desktop Entry]
Type=Application
Name=Bible Speed Reader
Comment=Read the Bible one word at a time, or as a page, offline
Exec=$dest/start.sh
Icon=$dest/icon.png
Terminal=false
Categories=Education;"
mkdir -p "$HOME/.local/share/applications"
printf '%s\n' "$entry" > "$HOME/.local/share/applications/bible-speed-reader.desktop"
if [ -d "$dotfiles" ] && [ -w "$dotfiles" ]; then
  mkdir -p "$dotfiles/.local/share/applications"
  printf '%s\n' "$entry" > "$dotfiles/.local/share/applications/bible-speed-reader.desktop"
  kept="The menu entry is kept for next time (Dotfiles is on)."
else
  kept="Turn on \"Dotfiles\" in Persistent Storage to keep the menu entry after a restart; until then, start the app with: sh ~/Persistent/bible-speed-reader/start.sh"
fi

say ""
say "Done. Open it from Applications → Education → Bible Speed Reader."
say "$kept"
say "Your notes, bookmarks and settings are saved in your encrypted Persistent Storage."
