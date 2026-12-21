#!/usr/bin/env python3
"""Make the app's files for one edition: rust/crates/bsr-app/edition-app/ is app/ with only that
edition's Bibles in library/ (tools/editions.json). Builds point Tauri at it with
  --config '{"build":{"frontendDist":"edition-app"}}'
app/ itself is never changed. Files are hard links, so staging is instant and takes no space.

  python3 -I tools/stage-edition.py EDITION        (english, international, lite-africa, …)
  python3 -I tools/stage-edition.py --list         the editions and their Bibles

Every Bible must verify as signed by the publisher key (PUBLISHER_FP); an unsigned or changed one
stops the build.
"""
import json, os, shutil, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(ROOT)
PUBLISHER_FP = "ce59-9c5a-52fd-422c"
SOURCES = ["app/library", "library-reserved"]
OUT = "rust/crates/bsr-app/edition-app"
BSR = "rust/target/release/bsr"

cfg = json.load(open("tools/editions.json", encoding="utf-8"))
entries = {}                       # id -> (dir, index entry), app/library first
for d in SOURCES:
    idx = os.path.join(d, "index.json")
    if os.path.isfile(idx):
        for p in json.load(open(idx, encoding="utf-8"))["packages"]:
            entries.setdefault(p["id"], (d, p))


def bibles(edition):
    extra = cfg["editions"][edition]
    ids = list(entries) if extra == "all" else cfg["base"] + [i for i in extra if i not in cfg["base"]]
    return list(dict.fromkeys(ids))


if sys.argv[1:] == ["--list"]:
    for ed in cfg["editions"]:
        ids = bibles(ed)
        print(f"{ed:22} {len(ids):3} Bibles  {' '.join(ids)}")
    sys.exit(0)
if len(sys.argv) != 2 or sys.argv[1] not in cfg["editions"]:
    sys.exit(f"usage: stage-edition.py {'|'.join(cfg['editions'])}|--list")
edition = sys.argv[1]
ids = bibles(edition)
missing = [i for i in ids if i not in entries]
if missing:
    sys.exit(f"{edition}: not signed yet / not in {' or '.join(SOURCES)}: {' '.join(missing)}")

bad = []
for i in ids:
    d, p = entries[i]
    r = subprocess.run([BSR, "verify", os.path.join(d, p["file"])], capture_output=True, text=True)
    if not (r.returncode == 0 and r.stdout.startswith("OK ") and f"({PUBLISHER_FP})" in r.stdout):
        bad.append(i)
if bad:
    sys.exit(f"{edition}: not signed by the publisher key {PUBLISHER_FP}: {' '.join(bad)}")

if os.path.isdir(OUT):
    shutil.rmtree(OUT)
# The English edition's screens are English only (app/i18n/ left out); every other edition has all
# the interface languages.
skip = ["library"] + (["i18n"] if edition == "english" else [])
shutil.copytree("app", OUT, copy_function=os.link, ignore=shutil.ignore_patterns(*skip))
os.makedirs(os.path.join(OUT, "library"))
for i in ids:
    d, p = entries[i]
    os.link(os.path.join(d, p["file"]), os.path.join(OUT, "library", p["file"]))
with open(os.path.join(OUT, "library", "index.json"), "w", encoding="utf-8") as f:
    # With each file's size, for Settings → Library → Choose languages.
    packages = [dict(entries[i][1], size=os.path.getsize(os.path.join(entries[i][0], entries[i][1]["file"]))) for i in ids]
    json.dump({"packages": packages}, f, ensure_ascii=False, indent=2)
    f.write("\n")
print(f"{OUT}: {edition}, {len(ids)} Bibles")
