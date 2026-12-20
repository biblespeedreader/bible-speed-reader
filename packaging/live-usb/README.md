# Bible Speed Reader Live

A small Debian 13 system on a USB stick that starts straight into Bible Speed Reader.

- **No network at all:** no network software is installed, a firewall drops everything except the
  computer talking to itself, Wi-Fi and Bluetooth radios are switched off, and Bluetooth drivers
  are not loaded.
- **Forgets everything:** it runs from memory. Nothing is written to the computer or the stick,
  and everything is gone when the computer is turned off.
- **Everything built in:** every Bible and every voice in the app (English, Hebrew, Greek, Arabic,
  Persian, French and Korean), with fonts for Arabic, Persian, Hebrew, Greek, Ethiopic, Korean and
  emoji.
- **Keyboard:** English, Arabic, Persian and French to start; Alt+Shift switches. The menu (close the app) has "Keyboard layouts" (any layouts from xkb, up to four, `bsr-keyboard`) and "How the keyboard works".
- **Passing it on:** close the app (its window's close, or Alt+F4) for a menu:
  - open the Bible again;
  - copy this USB to another USB stick;
  - restart or turn off the computer.

  The copy is byte for byte the same as the original image, and it is checked after copying.

## Build

`tools/build-release.sh live-usb` → `dist/bible-speed-reader-VERSION-live-amd64.iso`.

It builds the app as a `.deb` on Debian 13 (with all voices), then the live system with Debian's
`live-build` in a privileged Docker container (`packaging/live-usb/Dockerfile`). The files in
`config/` are the whole configuration: package list, the kiosk session (`bsr-session`), the copy
tool (`bsr-copy-usb`), the firewall and the hook that enables them.

## Writing it to a USB stick

Check the ISO against the signed download list first. Then write it to a stick of 2 GB or more
(this erases the stick):

- Windows or Mac: balenaEtcher or Rufus (in Rufus, choose "DD image" mode if asked).
- Linux: `sudo dd if=bible-speed-reader-VERSION-live-amd64.iso of=/dev/sdX bs=4M oflag=direct status=progress conv=fsync`

Start the computer from the stick (usually F12, F11, F9 or Esc at power-on opens the boot menu).
It works on 64-bit PCs. (If the computer refuses to start it, turn off Secure Boot in its settings.)
