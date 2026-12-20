#!/usr/bin/env python3
"""Language packs for the computer editions (Windows, Mac, Linux, Tails, Live USB) and anyone who
wants one language's files: dist/language-packs/

  language-pack-LANG-V.zip     "Language packs/<Language>/" with that language's Bibles (.bsr)
                                and voices (.bsv)
  language-packs-all-V.zip     every language in one
  bible-speed-reader-lang-LANG_V_all.deb
                               the same for Debian, Ubuntu and the Live USB: installs into
                               /usr/share/bible-speed-reader/packs/, where the app looks

Unzip next to the app (the folder that has "Bible Speed Reader.exe", or the Linux AppImage) and
open it: the app lists the packs it finds by language and adds the ones you tick (Settings →
Library → Choose languages). The files are the same signed Bibles and the same voice packs as
everywhere else, so a pack also works on a phone: add its files with "Add from a file".

The six base Bibles and the English, Hebrew and Greek voices are in every edition already, so
they are not in packs. Every Bible must verify as signed by the publisher key.

  python3 -I tools/make-langpacks.py        (after tools/build-release.sh voicepacks)
"""
import io, json, os, re, subprocess, sys, tarfile, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(ROOT)
PUBLISHER_FP = "ce59-9c5a-52fd-422c"
V = re.search(r'^  "version": "([0-9.]+)",$', open("rust/crates/bsr-app/tauri.conf.json", encoding="utf-8").read(), re.M)[1]
BASE = set(json.load(open("tools/editions.json", encoding="utf-8"))["base"])
BUILT_IN_VOICES = {"en", "he", "grc"}
OUT = "dist/language-packs"
T = (2026, 1, 1, 0, 0, 0)

# Language names, from the app's own list (app/js/speech.js), so the folders match the app.
names = dict(re.findall(r"(\w+): '([^']+)'", re.search(r"const LANG_NAMES = \{([^}]*)\}", open("app/js/speech.js", encoding="utf-8").read())[1]))

bibles = {}  # lang -> [path]
for d in ["app/library", "library-reserved"]:
    for p in json.load(open(os.path.join(d, "index.json"), encoding="utf-8"))["packages"]:
        if p["id"] in BASE or any(os.path.basename(x) == p["file"] for xs in bibles.values() for x in xs):
            continue
        path = os.path.join(d, p["file"])
        r = subprocess.run(["rust/target/release/bsr", "verify", path], capture_output=True, text=True)
        if not (r.returncode == 0 and r.stdout.startswith("OK ") and f"({PUBLISHER_FP})" in r.stdout):
            sys.exit(f"{path}: not signed by the publisher key {PUBLISHER_FP}")
        bibles.setdefault(p["lang"], []).append(path)

m = json.load(open("voices/voices.json", encoding="utf-8"))
voices = {}  # lang -> [path]
for v in m["piper"]:
    if v["lang"] in BUILT_IN_VOICES:
        continue
    path = f"dist/voices/voice-{v['lang']}-{v['id']}.bsv"
    if not os.path.isfile(path):
        sys.exit(f"{path} is missing: run tools/build-release.sh voicepacks first")
    voices.setdefault(v["lang"], []).append(path)
if m.get("mandarin"):
    path = "dist/voices/voice-zh.bsv"
    if not os.path.isfile(path):
        sys.exit(f"{path} is missing: run tools/build-release.sh voicepacks first")
    voices.setdefault("zh", []).append(path)

README = """Language packs for Bible Speed Reader {v}

Put the "Language packs" folder next to the app:
  Windows: in the folder with "Bible Speed Reader.exe".
  Linux:   next to the AppImage, or in ~/Persistent/bible-speed-reader on Tails.
  Mac:     open the app, then ⚙ Settings → Library → Add from a file, and choose the files.
Then open the app: ⚙ Settings → Library → 🌐 Choose languages lists the packs it found.
Tick the languages you want; their Bibles and voices are added to the app.

On a phone: ⚙ Settings → Library → ➕ Add from a file, and choose the .bsr and .bsv files.

Every Bible is signed by the publisher and every voice is checked against the app's own list:
anything altered is refused.
"""


def write(out, langs):
    tmp = out + ".part"
    with zipfile.ZipFile(tmp, "w") as z:
        def put(name, data, compress=True):
            zi = zipfile.ZipInfo(name, T)
            zi.compress_type = zipfile.ZIP_DEFLATED if compress else zipfile.ZIP_STORED
            zi.create_system = 0
            zi.external_attr = 0x20
            z.writestr(zi, data, compresslevel=9)
        put("README.txt", README.format(v=V).replace("\n", "\r\n").encode())
        for lang in langs:
            folder = f"Language packs/{names.get(lang, lang)}/"
            for f in bibles.get(lang, []):
                put(folder + os.path.basename(f), open(f, "rb").read())
            for f in voices.get(lang, []):
                # Voice models barely compress: stored, so unzipping is quick.
                put(folder + os.path.basename(f), open(f, "rb").read(), compress=False)
    assert zipfile.ZipFile(tmp).testzip() is None
    os.replace(tmp, out)


EPOCH = 1767225600  # 2026-01-01: the same bytes every build


def tar_gz(members):
    """A .tar.gz of (path, bytes or None for a folder), owned by root, fixed dates."""
    buf = io.BytesIO()
    import gzip
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=EPOCH, compresslevel=9) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.GNU_FORMAT) as t:
            for path, data in members:
                ti = tarfile.TarInfo(path)
                ti.mtime, ti.uid, ti.gid, ti.uname, ti.gname = EPOCH, 0, 0, "root", "root"
                if data is None:
                    ti.type, ti.mode = tarfile.DIRTYPE, 0o755
                    t.addfile(ti)
                else:
                    ti.size, ti.mode = len(data), 0o644
                    t.addfile(ti, io.BytesIO(data))
    return buf.getvalue()


def write_deb(out, lang):
    """A Debian package (an ar archive: debian-binary, control.tar.gz, data.tar.gz)."""
    name = names.get(lang, lang)
    folder = f"./usr/share/bible-speed-reader/packs/{name}/"
    files = [(folder + os.path.basename(f), open(f, "rb").read()) for f in bibles.get(lang, []) + voices.get(lang, [])]
    dirs = ["./", "./usr/", "./usr/share/", "./usr/share/bible-speed-reader/", "./usr/share/bible-speed-reader/packs/", folder]
    data = tar_gz([(d, None) for d in dirs] + files)
    size_kb = sum(len(b) for _, b in files) // 1024 + 1
    control = (f"Package: bible-speed-reader-lang-{lang.lower()}\nVersion: {V}\nArchitecture: all\n"
               "Maintainer: Bible Speed Reader Project\nSection: text\nPriority: optional\n"
               f"Installed-Size: {size_kb}\nEnhances: bible-speed-reader\n"
               # Chinese, Japanese and Korean need fonts most systems lack.
               + ("Depends: fonts-noto-cjk\n" if lang.split("-")[0] in ("zh", "ja", "ko") else "")
               + f"Description: {name} Bibles and voices for Bible Speed Reader\n"
               f" Open Bible Speed Reader, then Settings, Library, Choose languages, and tick {name}.\n").encode()
    ctrl = tar_gz([("./", None), ("./control", control)])
    with open(out + ".part", "wb") as f:
        f.write(b"!<arch>\n")
        for n, b in [("debian-binary", b"2.0\n"), ("control.tar.gz", ctrl), ("data.tar.gz", data)]:
            f.write(f"{n + '/':<16}{EPOCH:<12}{0:<6}{0:<6}{100644:<8}{len(b):<10}`\n".encode())
            f.write(b + (b"\n" if len(b) % 2 else b""))
    os.replace(out + ".part", out)


os.makedirs(OUT, exist_ok=True)
langs = sorted(set(bibles) | set(voices), key=lambda l: names.get(l, l))
for lang in langs:
    out = f"{OUT}/language-pack-{lang}-{V}.zip"
    write(out, [lang])
    write_deb(f"{OUT}/bible-speed-reader-lang-{lang.lower()}_{V}_all.deb", lang)
    print(f"{out}: {names.get(lang, lang)}, {len(bibles.get(lang, []))} Bibles, {len(voices.get(lang, []))} voices, {os.path.getsize(out) / 1e6:.0f} MB")
write(f"{OUT}/language-packs-all-{V}.zip", langs)
print(f"{OUT}/language-packs-all-{V}.zip: {len(langs)} languages, {os.path.getsize(f'{OUT}/language-packs-all-{V}.zip') / 1e6:.0f} MB")
