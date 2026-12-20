Bible Speed Reader for Tails
============================

Tails forgets everything when it shuts down, except what you keep in its encrypted
Persistent Storage. This puts the app there, so it is ready every time you start Tails.

Before you start
- Check this download against the signed list on our website (SHA256SUMS), as the
  "Check a download" instructions explain.
- In Tails: Applications → Tails → Persistent Storage. Turn on "Persistent Folder"
  and "Dotfiles". Restart Tails and unlock your Persistent Storage.

Install
1. Copy this folder into ~/Persistent (or any folder you like).
2. Open a terminal in the folder (right-click → Open in Terminal) and run:
       sh install.sh
3. Open the app from Applications → Education → Bible Speed Reader.

No administration password and no internet are needed. The app makes no connections.
Your notes, bookmarks and settings stay in your encrypted Persistent Storage.

To update: do the same with the newer version. Your notes and bookmarks are kept.
To remove: delete the folder ~/Persistent/bible-speed-reader, and the file
bible-speed-reader.desktop in /live/persistence/TailsData_unlocked/dotfiles/.local/share/applications.

This app is free to everyone, always. If you paid for it, you were misled.

Other languages
---------------
The app has the English edition: KJV, BSB, the Hebrew and Greek texts (WLC, LXX, SBLGNT, BYZ)
and English, Hebrew and Greek voices. The "Language packs" folder in this download adds the
languages of nations where believers are persecuted (Arabic, Persian, Chinese, Korean, Urdu,
Hindi, Bengali and more) and major world languages (Spanish, French, Portuguese, Swahili).
install.sh asks which to keep in your Persistent Storage: these are ticked; untick any you don't
need to save space. For other languages, download a language pack, unzip it into this folder so its
"Language packs" folder merges with this one, and run install.sh again. Then open the app:
⚙ Settings → Library → 🌐 Choose languages adds them.
