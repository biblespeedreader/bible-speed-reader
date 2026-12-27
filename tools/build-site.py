#!/usr/bin/env python3
"""Build the websites (static files only; nothing is uploaded).

    python3 -I tools/build-site.py                    # both sites, version from tauri.conf.json
    python3 -I tools/build-site.py 0.3.6              # another version
    python3 -I tools/build-site.py 0.3.6 onion        # only one: onion, i2p or web

Three variants from the same pages:
  onion → dist/site/      the onion service. The online reader keeps everything in memory only, and
                          its voices are opt-in: downloaded over Tor each visit only if the reader
                          agrees, and never kept.
  i2p   → dist/site-i2p/  the I2P site (eepsite): the same as the onion site, with I2P wording.
  web   → dist/site-web/  the regular website. The online reader saves settings, notes and bookmarks
                          on the device, and keeps the voices once downloaded.
Every site gets the voices (dist/webvoice from tools/build-webvoice.sh, and the voice models).
In site/pages, <!--onion-->…<!--/onion-->, <!--i2p-->…<!--/i2p--> and <!--web-->…<!--/web--> keep
text for one site only.

Pages: site/pages/*.html (the body only; the header, menu and footer are added here).
The download files themselves are NOT copied: put them in files/ on the server. Their sizes and
SHA-256 come from dist/ (the file, or dist/SHA256SUMS), and files/SHA256SUMS is written.
read/ is a copy of app/ (the web version of the reader).
"""
import base64, functools, hashlib, html, json, os, re, shutil, sys, unicodedata

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITE, DIST = os.path.join(ROOT, "site"), os.path.join(ROOT, "dist")
OUTS = {"onion": os.path.join(DIST, "site"), "i2p": os.path.join(DIST, "site-i2p"), "web": os.path.join(DIST, "site-web")}

conf = json.load(open(os.path.join(ROOT, "rust/crates/bsr-app/tauri.conf.json")))
args = sys.argv[1:]
VARIANTS = [a for a in args if a in OUTS] or list(OUTS)
rest = [a for a in args if a not in OUTS]
V = rest[0] if rest else conf["version"]

# Public fingerprints (keys/FINGERPRINTS.txt holds the same values).
APK_CERT = "D6:AF:48:A0:B4:63:CA:D6:3A:F9:27:C6:44:69:D5:44:D5:AA:A2:B0:3E:98:AE:31:AC:28:80:C5:33:DB:44:EE"
PUBLISHER_FP = "ce59-9c5a-52fd-422c"

# The three sites' addresses, shown on every site (access.html). Empty until they are announced:
# the pages then say "address to be announced". Fill these in only when we decide to publish.
ADDRESSES = {
    "web": "https://biblespeedreader.org/",
    "onion": "http://twrzy4jsj2jznz4sz5lzpjaz3iu6vmmcrthanjmctkmwdpcgkk2vnhyd.onion/",
    "i2p": "http://gv4f3wp5icbvow57vijfhpjlzgzeca7q4gu6lipcvdyhuorfoima.b32.i2p/",  # 52 characters .b32.i2p (and a short name.i2p, if registered)
}

# Every edition follows V (the English Android edition too, from 0.3.14).
FILES = {
    "android": f"bible-speed-reader-{V}-arm64.apk",
    "android-intl": f"bible-speed-reader-{V}-arm64-international.apk",
    "windows-setup": f"bible-speed-reader-{V}-windows-x64-setup.exe",
    "windows": f"bible-speed-reader-{V}-windows-x64.zip",
    "mac-dmg": f"bible-speed-reader-{V}-macos-x86_64.dmg",
    "mac-zip": f"bible-speed-reader-{V}-macos-x86_64.app.zip",
    "deb": f"bible-speed-reader_{V}_amd64.deb",
    "rpm": f"bible-speed-reader-{V}-1.x86_64.rpm",
    "arch": None,  # newest pkgrel found in dist/
    "appimage": f"bible-speed-reader-{V}-x86_64.AppImage",
    "tails": f"bible-speed-reader-{V}-tails.tar.gz",
    "live": f"bible-speed-reader-{V}-live-amd64.iso",
    "source": f"bible-speed-reader-{V}-source.tar.gz",
}
# Voice files for the Lite app (tools/build-release.sh voicepacks → dist/voices/), English first.
VOICE_PACKS = sorted((f for f in os.listdir(os.path.join(DIST, "voices")) if f.endswith(".bsv")), key=lambda f: (f != "voice-en.bsv", f))
for f in VOICE_PACKS:
    FILES[f[:-4]] = f
# Speed Reader Lite: one app per region (tools/editions.json), for 64-bit and 32-bit phones.
LITE = [ed for ed in json.load(open(os.path.join(ROOT, "tools/editions.json"), encoding="utf-8"))["editions"] if ed.startswith("lite-")]
for ed in LITE:
    for abi in ("arm64", "armv7"):
        FILES[f"{ed}-{abi}"] = f"speed-reader-{ed}-{V}-{abi}.apk"
# Language packs (tools/make-langpacks.py → dist/language-packs/): the all-in-one zip, each
# language's zip, then the same as Debian packages.
PACKS_DIR = os.path.join(DIST, "language-packs")
_packs = os.listdir(PACKS_DIR) if os.path.isdir(PACKS_DIR) else []
LANG_PACKS = ([f"language-packs-all-{V}.zip"] if f"language-packs-all-{V}.zip" in _packs else []) \
    + sorted(f for f in _packs if re.fullmatch(rf"language-pack-[a-z]+-{re.escape(V)}\.zip", f)) \
    + sorted(f for f in _packs if re.fullmatch(rf"bible-speed-reader-lang-[a-z]+_{re.escape(V)}_all\.deb", f))
for f in LANG_PACKS:
    FILES[f] = f
# The languages' own names, so a reader finds theirs on every site.
AUTONYM = {"ar": "العربية", "fa": "فارسی", "fr": "Français", "ko": "한국어", "es": "Español", "zh": "中文", "ru": "Русский",
    "uk": "Українська", "sr": "Српски", "cs": "Čeština", "de": "Deutsch", "pl": "Polski", "sk": "Slovenčina", "hr": "Hrvatski",
    "pt": "Português", "hi": "हिन्दी", "sw": "Kiswahili", "id": "Bahasa Indonesia", "tl": "Tagalog", "vi": "Tiếng Việt",
    "it": "Italiano", "bn": "বাংলা", "yo": "Yorùbá", "ig": "Igbo", "ha": "Hausa", "ny": "Chichewa", "sn": "chiShona",
    "ln": "Lingála", "so": "Soomaali", "ta": "தமிழ்", "te": "తెలుగు", "ml": "മലയാളം", "mr": "मराठी", "gu": "ગુજરાતી",
    "pa": "ਪੰਜਾਬੀ", "kn": "ಕನ್ನಡ", "or": "ଓଡ଼ିଆ", "ur": "اردو", "my": "မြန်မာ", "nl": "Nederlands", "ht": "Kreyòl ayisyen",
    "ne": "नेपाली", "ckb": "کوردی", "th": "ไทย", "tr": "Türkçe", "hu": "Magyar", "da": "Dansk", "ja": "日本語",
    "sv": "Svenska", "fi": "Suomi", "la": "Latina", "eo": "Esperanto", "ceb": "Cebuano", "om": "Afaan Oromoo", "gmv": "Gamotso", "gof": "Goofatho", "dwr": "Dawurotsuwa", "et": "Eesti", "cop": "ⲘⲉⲧⲢⲉⲙ̀ⲛⲭⲏⲙⲓ",
    "en": "English", "he": "עברית", "grc": "Ἑλληνική"}

# The signed Bibles beyond the six every edition has (app/library, library-reserved), for the
# Bibles page ({{bible_table}}): name, language, and 🔊 when the app has a voice for it.
BASE_BIBLES = set(json.load(open(os.path.join(ROOT, "tools/editions.json"), encoding="utf-8"))["base"])
_vm = json.load(open(os.path.join(ROOT, "voices/voices.json"), encoding="utf-8"))
# Mandarin needs the 0.3.17 apps: 🔊 only once its voice pack is among the downloads.
_voice_langs = {"en"} | ({"zh"} if os.path.isfile(os.path.join(DIST, "voices", "voice-zh.bsv")) else set()) | {v["lang"] for v in _vm["piper"]}
WORLD_BIBLES = []
for _d in ("app/library", "library-reserved"):
    for _p in json.load(open(os.path.join(ROOT, _d, "index.json"), encoding="utf-8"))["packages"]:
        if _p["id"] not in BASE_BIBLES and all(b["id"] != _p["id"] for b in WORLD_BIBLES):
            WORLD_BIBLES.append(_p)
# Every signed Bible (app/library and library-reserved), once each.
ALL_BIBLES = list({p["id"]: p for _d in ("app/library", "library-reserved")
                   for p in json.load(open(os.path.join(ROOT, _d, "index.json"), encoding="utf-8"))["packages"]}.values())
RTL_TEXT = {"ar", "fa", "ur", "ckb", "he"}
# Every Bible as its own download (tools/build-release.sh bibles → dist/bibles/), by language.
BIBLE_FILES = {p["id"]: f"bible-{p['lang']}-{p['id']}.bsr" for p in ALL_BIBLES}
for _f in BIBLE_FILES.values():
    FILES[_f] = _f

def bible_table(t):
    h = t["bible_table"]
    rows = []
    for p in sorted(WORLD_BIBLES, key=lambda p: (AUTONYM.get(p["lang"], p["lang"]).casefold(), p["name"])):
        l = p["lang"]
        d = ' dir="rtl"' if l in RTL_TEXT else ""
        rows.append(f'    <tr><td lang="{e(l)}"{d}>{e(p["name"])}</td><td lang="{e(l)}"{d}>{e(AUTONYM.get(l, l))}</td><td>{"🔊" if l in _voice_langs else ""}</td></tr>')
    return (f'<div class="table-wrap">\n<table>\n  <thead><tr><th>{h["bible"]}</th><th>{h["language"]}</th><th>{h["voice"]}</th></tr></thead>\n'
            f'  <tbody>\n' + "\n".join(rows) + '\n  </tbody>\n</table>\n</div>')

def file_label(pid, key, pt):
    """A download's label: written in site/i18n, or made from the language's own name."""
    if key in pt.get("files", {}):
        return fill(pt["files"][key], FILL)
    if pid == "lite":
        ed, abi = key.rsplit("-", 1)
        return f"{pt['regions'][ed]}: {pt['abi'][abi]}"
    m = re.fullmatch(r"voice-([a-z]+)(?:-.*)?", key)
    if pid == "voices" and m:
        return f"{AUTONYM.get(m[1], m[1])}: {pt['voice']}"
    m = re.fullmatch(r"language-pack-([a-z]+)-.*\.zip", key) or re.fullmatch(r"bible-speed-reader-lang-([a-z]+)_.*\.deb", key)
    if pid == "langpacks" and key.startswith("language-packs-all-"):
        return pt["all"]
    if pid == "langpacks" and m:
        return AUTONYM.get(m[1], m[1]) + (f" ({pt['deb']})" if key.endswith(".deb") else "")
    sys.exit(f"site/i18n: no label for {key} in {pid}")

arch = sorted(f for f in os.listdir(DIST) if re.fullmatch(rf"bible-speed-reader-{re.escape(V)}-\d+-x86_64\.pkg\.tar\.zst", f))
FILES["arch"] = arch[-1] if arch else f"bible-speed-reader-{V}-1-x86_64.pkg.tar.zst"

sums = {}
for line in open(os.path.join(DIST, "SHA256SUMS")):
    if line.strip():
        h, name = line.split(None, 1)
        sums[name.strip()] = h

# Files not built (or not signed) yet: the site is then built as a draft in dist/draft/, so the
# signed site in dist/site*/ is never replaced by an incomplete one.
MISSING = []

@functools.cache
def info(name):
    p = os.path.join(DIST, name)
    for sub in ("voices", "language-packs", "bibles", "torrents", "torrents-i2p"):
        if not os.path.isfile(p) and os.path.isfile(os.path.join(DIST, sub, name)):
            p = os.path.join(DIST, sub, name)
    unsigned = p[:-4] + "-unsigned.apk"
    if p.endswith(".apk") and os.path.isfile(p) and os.path.isfile(unsigned) and os.path.getmtime(p) < os.path.getmtime(unsigned):
        MISSING.append(name + " (the signed file is older than the latest build: sign it again)")
        return "(not signed yet)", None
    if os.path.isfile(p):
        h = hashlib.sha256()
        with open(p, "rb") as f:
            for b in iter(lambda: f.read(1 << 20), b""):
                h.update(b)
        if name in sums and sums[name] != h.hexdigest():
            sys.exit(f"{name}: SHA-256 differs from dist/SHA256SUMS")
        return h.hexdigest(), os.path.getsize(p)
    if name in sums:
        return sums[name], None
    if name not in MISSING:
        MISSING.append(name)
    return "(not built yet)", None

def mb(n):
    """A download's size as it reads best: never "0 MB" (publisher, 2026-12-20)."""
    if not n:
        return ""
    if n < 1e6:
        return f"{max(1, round(n / 1e3))} KB"
    if n < 1e7:
        return f"{n / 1e6:.1f} MB"
    if n < 1e9:
        return f"{round(n / 1e6)} MB"
    return f"{n / 1e9:.1f} GB"

def size(n):
    """An evidence file's real size, in bytes, KB or MB as fits (never "0 MB")."""
    if n < 1000:
        return f"{n:,} bytes"
    return f"{n / 1e3:.1f} KB" if n < 1e6 else f"{n / 1e6:.1f} MB"

e = html.escape

# The site in each language: English (site/pages/*.html) at the top, translations in /<lang>/
# (site/pages/<lang>/*.html). The words around the pages come from site/i18n/<lang>.json.
# A language is on the site once site/i18n/<lang>.json is there (with every page in site/pages/<lang>/).
LANGS = ["en"] + sorted(fn[:-5] for fn in os.listdir(os.path.join(SITE, "i18n")) if fn.endswith(".json") and fn != "en.json")
# Testing only: BSR_SITE_LANGS=en builds just those languages, always as a draft (never the real sites).
if os.environ.get("BSR_SITE_LANGS"):
    LANGS = [l for l in LANGS if l in os.environ["BSR_SITE_LANGS"].split(",")]
T = {l: json.load(open(os.path.join(SITE, "i18n", f"{l}.json"), encoding="utf-8")) for l in LANGS}
RTL = {l for l in LANGS if T[l]["dir"] == "rtl"}
NATIVE = {l: T[l]["name"] for l in LANGS}
for l in LANGS[1:]:
    missing = [k for k in T["en"] if k not in T[l] and not k.startswith("_")]
    if missing:
        sys.exit(f"site/i18n/{l}.json: missing {missing}")

def fill(text, values):
    """Put values into {name} slots (only known names: other braces stay)."""
    return re.sub(r"\{(\w+)\}", lambda m: values.get(m.group(1), m.group(0)), text)

FILL = {"version": e(V), "language_count": str(len({p["lang"] for p in ALL_BIBLES})), **{k: e(v) for k, v in FILES.items()}}
PLATFORMS = [("android", ["android", "android-intl"]), ("lite", [f"{ed}-{abi}" for ed in LITE for abi in ("arm64", "armv7")]),
             ("windows", ["windows-setup", "windows"]), ("mac", ["mac-dmg", "mac-zip"]),
             ("linux", ["deb", "rpm", "arch", "appimage"]), ("tails", ["tails"]), ("live", ["live"]), ("langpacks", LANG_PACKS),
             ("voices", [f[:-4] for f in VOICE_PACKS]), ("source", ["source"])]
# The source code has its own page (source.html, {{source_download}}); everything else is on download.html.
ON_SOURCE_PAGE = {"source"}

listed = []
for pid, keys in PLATFORMS:
    for key in keys:
        listed.append((info(FILES[key])[0], FILES[key]))
for _f in BIBLE_FILES.values():
    listed.append((info(_f)[0], _f))
# Torrents (tools/make-torrents.py), once made: the web site's (public trackers) and I2P's.
TORRENTS = {}
for _kind in ("torrents", "torrents-i2p"):
    _m = os.path.join(DIST, _kind, "magnets.json")
    if os.path.isfile(_m):
        TORRENTS[_kind] = json.load(open(_m, encoding="utf-8"))
        for _n in TORRENTS[_kind]:
            _tf = f"{_n}.i2p.torrent" if _kind == "torrents-i2p" else f"{_n}.torrent"
            listed.append((info(_tf)[0], _tf))

if os.environ.get("BSR_SITE_LANGS"):
    OUTS = {k: os.path.join(DIST, "draft-test", os.path.basename(v)) for k, v in OUTS.items()}
elif MISSING:
    OUTS = {k: os.path.join(DIST, "draft", os.path.basename(v)) for k, v in OUTS.items()}
if MISSING:
    listed = [(h, n) for h, n in listed if not any(m.split(" ")[0] == n for m in MISSING)]

def download_blocks(t, source=False):
    blocks = []
    for pid, keys in PLATFORMS:
        if (pid in ON_SOURCE_PAGE) != source:
            continue
        pt = t["platforms"][pid]
        rows = []
        for key in keys:
            name = FILES[key]
            h, size = info(name)
            direct = f"""<div class="file">
  <div class="row"><a class="name" href="files/{e(name)}" download>{e(file_label(pid, key, pt))}</a><span class="size">{e(mb(size))}</span></div>
  <span class="muted small">{e(name)}</span>
  <span class="hash">SHA-256: {h}</span>
</div>"""
            # Every site offers the direct download (publisher, 2026-12-24: the regular site too, with a
            # bandwidth limit in packaging/web/site.conf). The regular site adds its torrent and magnet link.
            if name in TORRENTS.get("torrents", {}):
                tp = t["platforms"].get("torrents") or T["en"]["platforms"]["torrents"]
                extra = (f'\n  <span class="muted small"><a href="files/{e(name)}.torrent" download>{e(name)}.torrent</a>'
                         f' · <a href="{e(TORRENTS["torrents"][name])}">{tp["magnet"]}</a> · <a href="#torrents">{tp["title"]}</a></span>')
                with_torrent = direct.replace("\n</div>", extra + "\n</div>")
                rows.append(f"<!--web-->{with_torrent}<!--/web--><!--onion-->{direct}<!--/onion--><!--i2p-->{direct}<!--/i2p-->")
            else:
                rows.append(direct)
        blocks.append(f"""<section class="dl" id="{pid}" aria-labelledby="h-{pid}">
<h2 id="h-{pid}">{pt["title"]}</h2>
<p class="req">{pt["req"]}</p>
{f'<div class="file-grid">{"".join(rows)}</div>' if pid == "voices" else "".join(rows)}
<details><summary>{pt.get("summary", t["how_to_install"])}</summary>
{fill(pt["steps"], FILL)}
</details>
</section>""")
        if pid == "android":  # iPhone and iPad: no download yet.
            blocks.append(t["ios"])
        # The voice files sit two to a line (.file-grid in site/site.css; one on narrow screens).
        if pid == "voices":
            blocks.append(each_bible_block(t))
            blocks.append(torrent_block(t))
    return "\n".join(blocks)

def torrent_block(t):
    """Torrents: the safety notice on every site; magnet links on the web site, I2P torrents on the
    I2P site, and on the onion site a pointer to I2P (torrents over Tor are unsafe and slow Tor)."""
    pt = t["platforms"].get("torrents") or T["en"]["platforms"]["torrents"]
    def rows(kind, magnets):
        out = []
        for name, magnet in magnets.items():
            tf = f"{name}.i2p.torrent" if kind == "torrents-i2p" else f"{name}.torrent"
            href = f"files/{e(tf)}"
            label = pt["all"] if name.endswith("-all") else name
            # Magnet links for the regular site's torrents only: they are public (publisher, 2026-12-20).
            # The I2P ones are private (I2P's own network), and a private torrent needs its .torrent file.
            link = f' · <a href="{e(magnet)}">{pt["magnet"]}</a>' if kind == "torrents" else ""
            out.append(f'<div class="file"><div class="row"><a class="name" href="{href}" download>{e(label)}</a></div>'
                       f'<span class="muted small">{e(tf)}{link}</span></div>')
        return "".join(out)
    web = rows("torrents", TORRENTS["torrents"]) if "torrents" in TORRENTS else f'<p class="muted small">{pt["not_yet"]}</p>'
    i2p = rows("torrents-i2p", TORRENTS["torrents-i2p"]) if "torrents-i2p" in TORRENTS else f'<p class="muted small">{pt["not_yet"]}</p>'
    return f"""<section class="dl" id="torrents" aria-labelledby="h-torrents">
<h2 id="h-torrents">{pt["title"]}</h2>
<div class="note warn">{pt["warning"]}</div>
<!--web--><p class="req">{pt["req_web"]}</p>{web}<!--/web-->
<!--i2p--><p class="req">{pt["req_i2p"]}</p>{i2p}<!--/i2p-->
<!--onion--><p class="req">{pt["req_onion"]}</p><!--/onion-->
</section>"""

def file_row(name, label):
    h, size = info(name)
    return f"""<div class="file">
  <div class="row"><a class="name" href="files/{e(name)}" download>{e(label)}</a><span class="size">{e(mb(size))}</span></div>
  <span class="muted small">{e(name)}</span>
  <span class="hash">SHA-256: {h}</span>
</div>"""

def each_bible_block(t):
    """Every Bible as its own file, and "make your own": one fold-out per language with its Bibles
    and its voices. No script: the site has none (Content-Security-Policy default-src 'none')."""
    pt = t["platforms"].get("bibles") or T["en"]["platforms"]["bibles"]
    vt = t["platforms"]["voices"]
    langs = sorted({p["lang"] for p in ALL_BIBLES}, key=lambda l: AUTONYM.get(l, l).casefold())
    parts = []
    for l in langs:
        bibles = sorted((p for p in ALL_BIBLES if p["lang"] == l), key=lambda p: p["name"])
        voices = [f for f in VOICE_PACKS if re.fullmatch(rf"voice-{re.escape(l)}(-.*)?\.bsv", f)]
        d = ' dir="rtl"' if l in RTL_TEXT else ""
        rows = [file_row(BIBLE_FILES[p["id"]], p["name"]) for p in bibles]
        rows += [file_row(f, file_label("voices", f[:-4], vt)) for f in voices]
        count = f'{len(bibles)} 📖' + (f' · {len(voices)} 🔊' if voices else "")
        parts.append(f"""<details class="lang-files"><summary><span lang="{e(l)}"{d}>{e(AUTONYM.get(l, l))}</span> <span class="muted small">{count}</span></summary>
{''.join(rows)}
</details>""")
    return f"""<section class="dl" id="bibles" aria-labelledby="h-bibles">
<h2 id="h-bibles">{pt["title"]}</h2>
<p class="req">{pt["req"]}</p>
{fill(pt["steps"], FILL)}
{''.join(parts)}
</section>"""

NAV = [("index", "index.html"), ("reading", "reading.html"), ("download", "download.html"), ("access", "access.html"), ("tools", "tools.html"), ("read", "read/"),
       ("security", "security.html"), ("bibles", "bibles.html"), ("mission", "mission.html"), ("editions", "editions.html"), ("source", "source.html"), ("request", "request.html")]

def for_site(text, variant):
    """Keep <!--onion-->…<!--/onion-->, <!--i2p-->…<!--/i2p--> and <!--web-->…<!--/web--> text for its own site only."""
    for v in OUTS:
        keep = v == variant
        text = re.sub(rf"<!--{v}-->(.*?)<!--/{v}-->", (lambda m: m.group(1)) if keep else "", text, flags=re.S)
    if re.search(rf"<!--/?({'|'.join(OUTS)})-->", text):
        sys.exit("site/pages: an <!--onion-->, <!--i2p--> or <!--web--> marker isn't closed")
    return text


SHARED = re.compile(r'((?:href|src)=")((?:read/|files/|img/|evidence/|site\.css|favicon\.png)[^"]*")')

# Search engines may list every page except these (error and form-result pages).
NOINDEX = {"404.html", "request-error.html", "thanks.html"}


BUSY = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<meta name="robots" content="noindex">
<title>Busy right now · Bible Speed Reader</title>
<link rel="icon" type="image/png" href="/favicon.png">
<link rel="stylesheet" href="/site.css">
</head>
<body>
<main id="main"><div class="wrap">
<h1>Busy right now</h1>
<p>Many people are downloading at the moment. Please try again in a few minutes.</p>
<p>You can also download the app with the torrent or magnet link on the <a href="/download.html">Download page</a>, or from our onion site in Tor Browser.</p>
</div></main>
</body>
</html>
"""


def sitemap(pages):
    """robots.txt and sitemap.xml for the regular website: every page in every language, each
    linked to its other languages (hreflang) so search engines show the reader's own language."""
    base = ADDRESSES["web"]
    url = lambda l, fn: base + ("" if l == "en" else l + "/") + ("" if fn == "index.html" else fn)
    out = ['<?xml version="1.0" encoding="UTF-8"?>',
           '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">']
    for fn in pages:
        if fn in NOINDEX:
            continue
        alts = [f'    <xhtml:link rel="alternate" hreflang="{l}" href="{url(l, fn)}"/>' for l in LANGS]
        alts.append(f'    <xhtml:link rel="alternate" hreflang="x-default" href="{url("en", fn)}"/>')
        for l in LANGS:
            out += [f"  <url>\n    <loc>{url(l, fn)}</loc>", *alts, "  </url>"]
    out.append("</urlset>")
    robots = ("User-agent: *\nDisallow: /files/\nDisallow: /evidence/\nDisallow: /read/library/\n"
              f"Disallow: /read/webvoice/\n\nSitemap: {base}sitemap.xml\n")
    return robots, "\n".join(out) + "\n"


# English names of the languages (the app's list, app/js/speech.js), shown after each language's own name.
EN_NAMES = dict(re.findall(r"(\w+): '([^']+)'", re.search(r"const LANG_NAMES = \{(.*?)\};",
                open(os.path.join(ROOT, "app", "js", "speech.js"), encoding="utf-8").read()).group(1)))


def lang_label(l):
    own, en = T[l]["name"], EN_NAMES.get(l)
    plain = lambda s: "".join(c for c in unicodedata.normalize("NFD", s) if not unicodedata.combining(c)).casefold()
    return f"{own} ({en})" if en and plain(en) != plain(own) else own  # Yorùbá = Yoruba: once


def page(body, title, desc, current, variant, lang, fn):
    t = T[lang]
    nav = "".join(f'<a href="{href}"{" aria-current=\"page\"" if key == current else ""}>{t["nav"][key]}</a>' for key, href in NAV)
    up = "" if lang == "en" else "../"
    # The languages: a list that opens without JavaScript (<details>), sorted by their own names.
    links = "".join(
        f'<a href="{up}{"" if l == "en" else l + "/"}{fn}" lang="{l}" hreflang="{l}"{" aria-current=\"true\"" if l == lang else ""}>{lang_label(l)}</a>'
        for l in sorted(LANGS, key=lambda l: T[l]["name"].casefold()))
    langs = f'<details class="langs"><summary><span aria-hidden="true">🌐</span> {t["name"]}</summary><div class="lang-list">{links}</div></details>'
    # Only the request page may submit a form (to request on the same site).
    form = "'self'" if current == "request" else "'none'"
    robots = '<meta name="robots" content="noindex">\n' if fn in NOINDEX else ""
    full = "Bible Speed Reader" if title == "Bible Speed Reader" else f"{title} · Bible Speed Reader"
    foot = "\n".join(f"<p>{fill(line, {'here': t['here'][variant]})}</p>" for line in t["foot"])
    out = for_site(f"""<!doctype html>
<html lang="{lang}" dir="{t["dir"]}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self'; style-src 'self'; base-uri 'none'; form-action {form}">
<meta name="referrer" content="no-referrer">
{robots}<title>{e(full)}</title>
<meta name="description" content="{e(desc)}">
<link rel="icon" type="image/png" href="favicon.png">
<link rel="stylesheet" href="site.css">
</head>
<body>
<a class="skip" href="#main">{t["skip"]}</a>
<header class="site-head"><div class="wrap">
<a class="brand" href="index.html"><img src="img/mark.webp" alt="" width="34" height="34">Bible Speed Reader</a>
<nav class="nav" aria-label="{t["site_nav"]}">{nav}</nav>
<nav class="lang-nav" aria-label="{t["languages"]}">{langs}</nav>
</div></header>
<main id="main"><div class="wrap">
{body.strip()}
</div></main>
<footer class="site-foot"><div class="wrap">
{foot}
</div></footer>
</body>
</html>
""", variant)
    # The Bibles pages share a menu under their heading.
    if current == "bibles":
        bm = t["bibles_menu"]
        items = "".join(f'<a href="{p}.html"{" aria-current=\"page\"" if fn == p + ".html" else ""}>{bm[p]}</a>'
                        for p in ("bibles", "authentic", "corrections"))
        out = re.sub(r"(</h1>\n)", lambda m: m.group(1) + f'<nav class="subnav" aria-label="{bm["label"]}">{items}</nav>\n', out, count=1)
    # The reader opens the best Bible for the page's language (app/js/main.js START_BIBLE).
    out = re.sub(r'href="read/"', f'href="read/?lang={lang}"', out)
    # The reader has no way back to the site, so it opens in a new tab.
    out = re.sub(r'href="(read/[^"]*)"', r'href="\1" target="_blank" rel="noopener"', out)
    # Translated pages sit one folder down: the reader, files, images and style sheet are shared.
    if not up:
        return out
    out = SHARED.sub(r"\1../\2", out)
    # srcset lists several image URLs in one attribute.
    return re.sub(r'srcset="([^"]*)"', lambda m: 'srcset="' + re.sub(r"(^|,\s*)img/", r"\1../img/", m.group(1)) + '"', out)


def site_library(path):
    """The online reader can add any signed Bible (main.js, openSiteBibles): those not in
    read/library are fetched from the site's downloads (files/bible-<lang>-<id>.bsr)."""
    lib = json.load(open(path, encoding="utf-8"))
    have = {p["id"] for p in lib["packages"]}
    for p in ALL_BIBLES:
        if p["id"] not in have:
            lib["packages"].append({**p, "path": f"../files/{BIBLE_FILES[p['id']]}"})
    with open(path, "w", encoding="utf-8") as f:
        json.dump(lib, f, ensure_ascii=False, indent=2, sort_keys=True)
        f.write("\n")


EVIDENCE = os.path.join(SITE, "evidence")
# Saved web pages in the evidence are other websites' pages, with their scripts and trackers. The
# sites serve them under a .txt name, so a browser shows them as plain text and nothing in them runs
# (security audit 2026-12-15). The download link saves them under their own name, byte for byte the
# same, so their SHA-256 still matches the signed manifest.
ACTIVE = (".html", ".htm", ".xhtml", ".shtml", ".svg", ".xml", ".js", ".mhtml", ".mht")


def served_name(name):
    """The name an evidence file has on the sites."""
    return name + ".txt" if name.lower().endswith(ACTIVE) else name


def _links(text):
    """Escaped text with its web addresses as links."""
    return re.sub(r"(https?://[^\s<>\"]+?)(?=[.,;)]?(?:\s|$))", r'<a href="\1" rel="noopener">\1</a>', e(text))


def _evidence_rows(fn, x):
    """The evidence files of a correction, checked against the signed manifest SHA-256."""
    ev = x.get("evidence")
    if not ev:
        return []
    folder = os.path.join(EVIDENCE, ev["id"])
    man_path = os.path.join(folder, "manifest.json")
    if not os.path.isfile(man_path):
        sys.exit(f"data/{fn}: {x['ref']}: evidence {ev['id']} is missing from site/evidence/")
    man_bytes = open(man_path, "rb").read()
    if hashlib.sha256(man_bytes).hexdigest() != ev["manifest_sha256"]:
        sys.exit(f"data/{fn}: {x['ref']}: site/evidence/{ev['id']}/manifest.json doesn't match the signed SHA-256")
    files = []
    for f in json.loads(man_bytes)["files"]:
        data = open(os.path.join(folder, f["file"]), "rb").read()
        if hashlib.sha256(data).hexdigest() != f["sha256"]:
            sys.exit(f"site/evidence/{ev['id']}/{f['file']}: doesn't match its SHA-256 in the manifest")
        files.append(f'<li><a href="evidence/{e(ev["id"])}/{e(served_name(f["file"]))}" download="{e(f["file"])}">{e(f["file"])}</a> '
                     f'<span class="size">{e(size(f["bytes"]))}</span> from {_links(f["from"])}<br><span class="hash">SHA-256 {f["sha256"]}</span></li>')
    files.append(f'<li><a href="evidence/{e(ev["id"])}/manifest.json" download>manifest.json</a> (the list above; its SHA-256 is signed with the Bible)<br><span class="hash">SHA-256 {ev["manifest_sha256"]}</span></li>')
    return [("Evidence (download)", '<ul class="evidence">' + "".join(files) + "</ul>")]


def corrections_list():
    """Every correction the publisher made to a Bible (signed meta.edits), with its evidence files
    (site/evidence/, copied onto the sites) for download and their SHA-256s. Corrections that share
    their evidence and reason (one fix applied to many verses) are shown together."""
    items = []
    for fn in sorted(f for f in os.listdir(os.path.join(ROOT, "data")) if f.endswith(".json")):
        meta = json.load(open(os.path.join(ROOT, "data", fn), encoding="utf-8"))["meta"]
        lang = meta.get("lang", "")
        d = ' dir="rtl"' if meta.get("dir") == "rtl" else ""
        span = lambda t: f'<span lang="{e(lang)}"{d}>{e(t)}</span>'
        groups = {}
        for x in meta.get("edits", []):
            key = ((x.get("evidence") or {}).get("id") or x["ref"], x["reason"])
            groups.setdefault(key, []).append(x)
        for xs in groups.values():
            x = xs[0]
            heading = lambda y: y.get("kind") == "heading"
            if len(xs) == 1:
                rows = [
                    ("Original source " + ("heading" if heading(x) else "text"), span(x["before"]) if x["before"] else ("<em>(none: this line was added)</em>" if x.get("added") else "<em>(empty)</em>")),
                    ("Original source", _links(x.get("source") or meta.get("source", ""))),
                    ("Corrected " + ("heading" if heading(x) else "text"), span(x["after"]) if x["after"] else ("<em>(heading removed)</em>" if heading(x) else "<em>(empty: its words are in another verse)</em>")),
                ] + ([("Footnote added", span(x["note_added"]))] if x.get("note_added") else [])
                title = f'{e(x["ref"])}{" (heading)" if heading(x) else ""}'
            else:
                table = "".join(
                    f'<tr><td>{e(y["ref"])}{" (heading)" if heading(y) else ""}{f"<br><small>numbered {e(y['was'])} in the source</small>" if y.get("was") else ""}</td><td>{span(y["before"]) if y["before"] else "<em>(empty)</em>"}</td>'
                    f'<td>{span(y["after"]) if y["after"] else "<em>(removed)</em>"}{f"<br><small>footnote added: {span(y["note_added"])}</small>" if y.get("note_added") else ""}</td></tr>' for y in xs)
                rows = [
                    ("Verses", f'<details><summary>Show all {len(xs)}, with the original source text and the correction</summary>'
                               f'<div class="table-wrap"><table><thead><tr><th>Verse</th><th>Original source text</th><th>Corrected text</th></tr></thead>'
                               f'<tbody>{table}</tbody></table></div></details>'),
                    ("Original source", _links(x.get("source") or meta.get("source", ""))),
                ]
                title = f'{len(xs)} corrections' if len({y["ref"] for y in xs}) > 1 else e(x["ref"])
            rows += [("Why", e(x["reason"])), ("Correction verified from", _links(x["verified_from"])), ("Date", e(x.get("date", "")))]
            rows += _evidence_rows(fn, x)
            body = "".join(f"<dt>{k}</dt><dd>{v}</dd>" for k, v in rows)
            items.append(f'<article class="correction"><h3>✎ {e(meta["name"])}: {title}</h3><dl class="info">{body}</dl></article>')
    # The note "About the links in this list" (approved 2026-12-15) is on each language's corrections.html.
    return "\n".join(items) if items else "<p><em>No corrections have been made to any Bible.</em></p>"


CORRECTIONS_LIST = corrections_list()


def subs_for(lang):
    """The {{name}} values for a language's pages."""
    t = T[lang]
    # The apology in this page's language only (English where it has none yet).
    l = lang if lang in LIMITS and lang != "_comment" else "en"
    limits = f'<p lang="{l}" dir="{"rtl" if l in RTL else "ltr"}"><strong>{e(LIMITS[l])}</strong> <strong class="contact">{e(CORRECTIONS)}</strong></p>'
    out = {"limits": limits, "version": e(V), "downloads": download_blocks(t), "source_download": download_blocks(t, source=True),
           "apk_cert": APK_CERT, "publisher_fp": PUBLISHER_FP, "bible_table": bible_table(t), "corrections": CORRECTIONS_LIST}
    # How many signed Bibles and languages the Full International app and Live USB carry.
    out.update({"bible_count": str(len(ALL_BIBLES)), "language_count": str(len({p["lang"] for p in ALL_BIBLES}))})
    out.update({f"file:{k}": e(v) for k, v in FILES.items()})
    out.update({f"addr:{k}": f'<code class="addr">{e(a)}</code>' if a else f"<em>{t['addr_tba']}</em>" for k, a in ADDRESSES.items()})
    return out


# The apology for the international languages' limitations (app/js/limits.js, shared with the app).
_lj = open(os.path.join(ROOT, "app/js/limits.js"), encoding="utf-8").read()
LIMITS = json.loads(re.search(r"export const LIMITS = (\{.*?\n\});", _lj, re.S).group(1))
CORRECTIONS = re.search(r"export const CORRECTIONS = '([^']*)';", _lj).group(1)
sums_text = "".join(f"{h}  {n}\n" for h, n in listed)

# The publisher's public key as PEM, so anyone can check SHA256SUMS.sig with openssl.
pk = re.search(r"publicKey:\s*'([A-Za-z0-9+/=]{44})'", open(os.path.join(ROOT, "app/js/trusted-keys.js")).read()).group(1)
der = bytes.fromhex("302a300506032b6570032100") + base64.b64decode(pk)
if hashlib.sha256(base64.b64decode(pk)).hexdigest()[:16] != PUBLISHER_FP.replace("-", ""):
    sys.exit("app/js/trusted-keys.js: the trusted key doesn't match PUBLISHER_FP")
PEM = f"-----BEGIN PUBLIC KEY-----\n{base64.b64encode(der).decode()}\n-----END PUBLIC KEY-----\n"


def old_signature():
    """The download list's signature (bsr sign-sums), from either site, if the list is unchanged.
    Both sites list the same files, so one signature serves both."""
    for out in OUTS.values():
        try:
            if open(os.path.join(out, "files/SHA256SUMS")).read() == sums_text:
                return open(os.path.join(out, "files/SHA256SUMS.sig"), "rb").read()
        except OSError:
            pass
    return None


VOICES = os.path.join(ROOT, "rust/crates/bsr-app/voices-bundle/voices")
WEBVOICE = os.path.join(DIST, "webvoice")
# Cloudflare Pages takes files up to 25 MiB: the voice models go up in parts.
PART = 20 * 1024 * 1024
# Cloudflare Pages reads this file for response headers. Cross-origin isolation lets the voices
# use several threads (much faster); the voice files never change under a name (named by hash).
HEADERS = """/read/*
  Cross-Origin-Opener-Policy: same-origin
  Cross-Origin-Embedder-Policy: require-corp
/read/webvoice/models/*
  Cache-Control: public, max-age=31536000, immutable
"""


def add_voices(read):
    """The app's voices for the regular website's reader: read/webvoice/ (see app/js/webvoice.js)."""
    if not os.path.isfile(os.path.join(WEBVOICE, "bsr_webvoice.wasm")):
        sys.exit("dist/webvoice/ is missing: run  bash tools/build-webvoice.sh  first")
    dst = os.path.join(read, "webvoice")
    shutil.copytree(WEBVOICE, dst)
    manifest = json.load(open(os.path.join(ROOT, "voices/voices.json")))
    shutil.copy(os.path.join(ROOT, "voices/voices.json"), dst)
    # Built-in voices come from the app's voice bundle; add-on voices (the international ones, not
    # in the app yet) from models/piper/, checked against the SHA-256 pinned in voices.json.
    names = [(manifest["english"]["model"], VOICES, None), (manifest["english"]["voices"], VOICES, None)]
    for p in manifest["piper"]:
        for key in ("model", "config"):
            if p.get("addon"):
                names.append((p[key], os.path.join(ROOT, "models/piper"), p["sha256"][p[key]]))
            else:
                names.append((p[key], VOICES, None))
    os.makedirs(os.path.join(dst, "models"))
    index = {}
    for name, folder, pinned in names:
        path = os.path.join(folder, name)
        if not os.path.isfile(path):
            sys.exit(f"voice file missing: {path}")
        data = open(path, "rb").read()
        sha = hashlib.sha256(data).hexdigest()
        if pinned and sha != pinned:
            sys.exit(f"{path}: checksum doesn't match voices.json")
        parts = []
        for i in range(0, max(len(data), 1), PART):
            part = f"{sha[:16]}.{i // PART:02d}"
            open(os.path.join(dst, "models", part), "wb").write(data[i:i + PART])
            parts.append(part)
        index[name] = {"size": len(data), "sha256": sha, "parts": parts}
    with open(os.path.join(dst, "models", "index.json"), "w") as f:
        json.dump(index, f, indent=1)


# The Bible each translated site quotes from: every quoted verse must be in it exactly, character
# for character (God's Word unaltered, even in a page quote).
# Verses on a translated page are quoted word for word from one of that language's Bibles
# (tools/site-quotes.py fills them in). Where the language's Bibles don't have the verse (a New
# Testament only), the page keeps the English page's quote.
_bible_text = {}

def bible_text(lang):
    if lang not in _bible_text:
        texts = []
        for p in ALL_BIBLES:
            fn = os.path.join(ROOT, "data", p["id"] + ".json")
            if p["lang"] == lang and os.path.exists(fn):
                d = json.load(open(fn, encoding="utf-8"))
                texts.append(" ".join(v for g in d["content"].values() for b in g for ch in b["chapters"] for v in ch))
        _bible_text[lang] = "\n".join(texts)
    return _bible_text[lang]


def check_translation(fn, lang, english, translated):
    """A translated page must keep what the build and links rely on: the site markers, the {{values}},
    the anchors (id=…) and the page's nav key."""
    where = f"site/pages/{lang}/{fn}"
    for what, pat in (("site markers", r"<!--/?(?:onion|i2p|web)-->"), ("{{values}}", r"\{\{[\w:-]+\}\}"), ("anchors", r'\bid="[^"]+"')):
        a, b = sorted(re.findall(pat, english)), sorted(re.findall(pat, translated))
        if a != b:
            sys.exit(f"{where}: its {what} differ from the English page: missing {sorted(set(a) - set(b))}, extra {sorted(set(b) - set(a))}")
    quotes = re.findall(r'<blockquote class="verse">\s*(.*?)\s*<cite>', translated, re.S)
    quotes += re.findall(r'<p class="muted">[«“"](.*?)[»”"]', translated)
    for q in quotes:
        q = html.unescape(q.strip().lstrip("…").strip())
        if q not in bible_text(lang) and q not in html.unescape(english):
            sys.exit(f"{where}: a quoted verse isn't word for word in any {lang} Bible: {q[:50]}…")
    nav = lambda t: re.search(r"\| nav: (\w+) \|", t).group(1)
    if nav(english) != nav(translated):
        sys.exit(f"{where}: nav key differs from the English page")


def build(variant, old_sig):
    out = OUTS[variant]
    if os.path.isdir(out):
        shutil.rmtree(out)
    os.makedirs(os.path.join(out, "img"))
    os.makedirs(os.path.join(out, "files"))
    english = sorted(fn for fn in os.listdir(os.path.join(SITE, "pages")) if fn.endswith(".html"))
    for lang in LANGS:
        src_dir = os.path.join(SITE, "pages", *([] if lang == "en" else [lang]))
        out_dir = os.path.join(out, *([] if lang == "en" else [lang]))
        os.makedirs(out_dir, exist_ok=True)
        subs = subs_for(lang)
        for fn in english:
            src = open(os.path.join(src_dir, fn), encoding="utf-8").read()
            if lang != "en":
                check_translation(fn, lang, open(os.path.join(SITE, "pages", fn), encoding="utf-8").read(), src)
            m = re.match(r"<!-- title: (.*?) \| nav: (\w+) \| description: (.*?) -->\n", src)
            if not m:
                sys.exit(f"{os.path.relpath(src_dir, ROOT)}/{fn}: first line must be <!-- title: … | nav: … | description: … -->")
            body = re.sub(r"\{\{([\w:-]+)\}\}", lambda x: subs[x.group(1)], src[m.end():])
            open(os.path.join(out_dir, fn), "w", encoding="utf-8").write(page(body, m.group(1), m.group(3), m.group(2), variant, lang, fn))

    shutil.copy(os.path.join(SITE, "site.css"), out)
    for fn in os.listdir(os.path.join(SITE, "img")):
        shutil.copy(os.path.join(SITE, "img", fn), os.path.join(out, "img"))
    shutil.copy(os.path.join(ROOT, "app/img/mark-dark.webp"), os.path.join(out, "img/mark.webp"))
    shutil.copy(os.path.join(ROOT, "app/img/favicon.png"), os.path.join(out, "favicon.png"))
    shutil.copytree(os.path.join(ROOT, "app"), os.path.join(out, "read"))
    site_library(os.path.join(out, "read", "library", "index.json"))
    if os.path.isdir(EVIDENCE):
        shutil.copytree(EVIDENCE, os.path.join(out, "evidence"))
        for d, _, fs in os.walk(os.path.join(out, "evidence")):
            for f in fs:
                if served_name(f) != f:
                    os.rename(os.path.join(d, f), os.path.join(d, served_name(f)))
    # main.js reads these tags. bsr-site: which website this is (links to its download and request
    # pages; the onion and I2P sites grey out what needs the app). bsr-storage memory: their readers
    # keep notes, bookmarks and settings in memory only (main.js, memoryOnly).
    add_voices(os.path.join(out, "read"))
    tags = [f'<meta name="bsr-site" content="{variant}">']
    if variant in ("onion", "i2p"):
        tags.append('<meta name="bsr-storage" content="memory">')
    idx = os.path.join(out, "read", "index.html")
    s = open(idx, encoding="utf-8").read()
    s = s.replace('<meta charset="utf-8">', '<meta charset="utf-8">' + "".join("\n  " + t for t in tags), 1)
    # Dark from the first moment: main.js (theme default 'dark' on the websites) arrives later over Tor.
    if '<html lang="en">' not in s:
        sys.exit("read/index.html: couldn't find <html lang=\"en\">")
    s = s.replace('<html lang="en">', '<html lang="en" data-theme="dark">', 1)
    s = s.replace('<meta charset="utf-8">', '<meta charset="utf-8">\n  <meta name="color-scheme" content="dark">', 1)
    # The voices run as WebAssembly (bsr-webvoice, ONNX Runtime Web), on every site.
    csp = "script-src 'self';"
    if csp not in s:
        sys.exit("read/index.html: couldn't find script-src 'self' in the Content-Security-Policy")
    s = s.replace(csp, "script-src 'self' 'wasm-unsafe-eval';", 1)
    if not all(t in s for t in tags):
        sys.exit("read/index.html: couldn't add the site tags")
    open(idx, "w", encoding="utf-8").write(s)
    with open(os.path.join(out, "files/SHA256SUMS"), "w") as f:
        f.write(sums_text)
    if old_sig:
        open(os.path.join(out, "files/SHA256SUMS.sig"), "wb").write(old_sig)
    with open(os.path.join(out, "files/publisher.pem"), "w") as f:
        f.write(PEM)
    # The BSB page was removed (publisher, 2026-12-25): old links go to the Bibles page. The regular
    # site does it in nginx (packaging/web/site.conf); the onion and I2P sites get a page that moves on.
    if variant != "web":
        for lang in LANGS:
            open(os.path.join(out, *([] if lang == "en" else [lang]), "bsb.html"), "w", encoding="utf-8").write(
                '<!doctype html>\n<html><head><meta charset="utf-8"><meta http-equiv="refresh" content="0; url=bibles.html">'
                '<meta name="robots" content="noindex"><title>Bible Speed Reader</title></head>'
                '<body><p><a href="bibles.html">bibles.html</a></p></body></html>\n')
    if variant == "web":
        open(os.path.join(out, "_headers"), "w").write(HEADERS)
        # Shown by nginx when the download limit is reached (packaging/web/site.conf). English only.
        open(os.path.join(out, "busy.html"), "w", encoding="utf-8").write(BUSY)
        robots, smap = sitemap(english)
        open(os.path.join(out, "robots.txt"), "w").write(robots)
        open(os.path.join(out, "sitemap.xml"), "w", encoding="utf-8").write(smap)
    print(f"Built {os.path.relpath(out, ROOT)}/ ({variant}) for version {V}.")


old_sig = old_signature()
for variant in VARIANTS:
    build(variant, old_sig)
if MISSING:
    print("DRAFT ONLY (in dist/draft/, the signed sites are untouched). Not built or signed yet:")
    for n in MISSING:
        print(f"  {n}")
    sys.exit(0)
if not old_sig:
    print("Sign the download list (in your own terminal; asks for the key's passphrase):")
    print(f"  rust/target/release/bsr sign-sums {os.path.relpath(OUTS[VARIANTS[0]], ROOT)}/files/SHA256SUMS --key keys/publisher.bsrkey")
    if len(VARIANTS) > 1:
        print("then copy the signature to the other site (the lists are the same):")
        for v in VARIANTS[1:]:
            print(f"  cp {os.path.relpath(OUTS[VARIANTS[0]], ROOT)}/files/SHA256SUMS.sig {os.path.relpath(OUTS[v], ROOT)}/files/")
print("Put these download files in files/ on each server:")
for h, n in listed:
    print(f"  {n}")
