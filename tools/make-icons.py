#!/usr/bin/env python3
"""Every icon the app has had, from one folder (publisher, 2026-12-21: "organize all the icons into one
folder"). icons/ holds one full-size master of each; this makes every copy the builds use from them:

    icons/storm.png        Cross in the storm   the top bar's picture, the sites' mark ('default')
    icons/bible-dark.png   Bible and cross, dark   the installed icon (English app, computers)
    icons/bible-light.png  Bible and cross, light
    icons/dove.png         Dove                 Speed Reader Lite's Android icon
    icons/globe.png        Globe and cross      Full International's Android icon

Made from them (Settings → Appearance → App icon lists all five):
    app/img/mark-dark.webp, app/img/icon-<name>.webp      128 px, in the app
    rust/crates/bsr-app/icons/alt/<name>-256.png           the window and taskbar icon (Linux, Windows)
    rust/crates/bsr-app/gen/android/.../mipmap-*/ic_launcher_intl*.png, ic_launcher_lite*.png
The installed icon's own set (rust/crates/bsr-app/icons/*.png, icon.ico, icon.icns and Android's
ic_launcher) is Tauri's: from icons/bible-dark.png with  npx tauri icon ../../../icons/bible-dark.png
(run in rust/crates/bsr-app), only when that icon changes.

Nothing it writes carries metadata (no EXIF, no text chunks). Needs Pillow; tools/make-icons.sh runs
it in a throw-away container, so nothing is installed on this computer.
    python3 tools/make-icons.py [--check]     --check: say what would change, write nothing
"""
import io
import os
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "icons")
APP_IMG = os.path.join(ROOT, "app", "img")
ALT = os.path.join(ROOT, "rust", "crates", "bsr-app", "icons", "alt")
RES = os.path.join(ROOT, "rust", "crates", "bsr-app", "gen", "android", "app", "src", "main", "res")
CHECK = sys.argv[1:] == ["--check"]

# name: (in-app picture, window icon or None, Android launcher name or None, inset of the adaptive icon's
# foreground: how much of the 108 dp square the picture fills, inside Android's round mask)
ICONS = {
    "storm": ("mark-dark.webp", None, None, None),
    "bible-dark": ("icon-bible-dark.webp", None, None, None),  # window: Tauri's 128x128@2x.png
    "bible-light": ("icon-bible-light.webp", "light-256.png", None, None),
    "dove": ("icon-dove.webp", "dove-256.png", "ic_launcher_lite", 0.78),
    "globe": ("icon-globe.webp", "globe-256.png", "ic_launcher_intl", 0.72),
}
DENSITIES = {"mdpi": 1, "hdpi": 1.5, "xhdpi": 2, "xxhdpi": 3, "xxxhdpi": 4}
changed = []


def save(im, path, **kw):
    buf = io.BytesIO()
    fmt = "WEBP" if path.endswith(".webp") else "PNG"
    im.save(buf, fmt, **kw)
    data = buf.getvalue()
    if os.path.isfile(path) and open(path, "rb").read() == data:
        return
    changed.append(os.path.relpath(path, ROOT))
    if not CHECK:
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(data)


def fit(im, n):
    return im.resize((n, n), Image.LANCZOS)


for name, (webp, window, launcher, inset) in ICONS.items():
    path = os.path.join(SRC, f"{name}.png")
    if not os.path.isfile(path):
        sys.exit(f"missing {os.path.relpath(path, ROOT)}")
    im = Image.open(path)
    im.load()
    if im.width != im.height:
        sys.exit(f"{name}.png isn't square ({im.width}x{im.height})")
    # Pixels only: a fresh image leaves behind any EXIF, colour profile or text the master had.
    im = Image.frombytes("RGBA", im.size, im.convert("RGBA").tobytes())
    save(fit(im, 128).convert("RGB"), os.path.join(APP_IMG, webp), quality=85, method=6)
    if window:
        save(fit(im, 256), os.path.join(ALT, window), optimize=True)
    if launcher:
        for d, k in DENSITIES.items():
            n = round(48 * k)
            save(fit(im, n), os.path.join(RES, f"mipmap-{d}", f"{launcher}.png"), optimize=True)
            f, s = round(108 * k), round(108 * k * inset)
            fg = Image.new("RGBA", (f, f), (0, 0, 0, 0))
            fg.paste(fit(im, s), ((f - s) // 2, (f - s) // 2))
            save(fg, os.path.join(RES, f"mipmap-{d}", f"{launcher}_foreground.png"), optimize=True)

print(("Would change:" if CHECK else "Changed:") if changed else "All icons up to date.")
for p in changed:
    print("  " + p)
