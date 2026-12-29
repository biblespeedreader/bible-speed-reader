#!/usr/bin/env python3
"""List each Bible's source files, exactly as downloaded, for the sites (site/sources.json).

    python3 -I tools/sources-index.py

For every Bible in data/: the file(s) its current edition was imported from, with SHA-256, size, the
link it came from and the date it was downloaded. tools/build-site.py copies the files from the source
archive ($BSR_SOURCES) onto the sites and lists them under each Bible ("Source" submenu), checking
every SHA-256. Files are never changed: they are served exactly as they were downloaded.
"""
import datetime, glob, hashlib, json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.environ.get("BSR_SOURCES", "/mnt/data/Bible-Speed-Reader-Archive/bible-sources")
REPORTS = os.environ.get("BSR_ARCHIVE", "/mnt/data/Bible-Speed-Reader-Archive") + "/archived-translations"
EBIBLE = "https://ebible.org/Scriptures/"
CROSSWIRE = "https://crosswire.org/ftpmirror/pub/sword/packages/rawzip/"
# Sources that are not eBible.org or CrossWire: (file in the archive, where it came from).
OTHER = {
    "byz": [("byztxt/bmt.tar.gz", "https://github.com/byztxt/byzantine-majority-text (the repository, as an archive)")],
    "sblgnt": [("sblgnt/sblgnt-master.tar.gz", "https://github.com/LogosBible/SBLGNT (the repository, as an archive)")],
    "dan1871": [("emg-da1871/DA_OT1871.OSIS.xml", "https://github.com/emg/Danish-Bible-OT-1871"),
                ("emg-da1871/DA_NT1907.OSIS.xml", "https://github.com/emg/Danish-Bible-NT-1907")],
    "krv": [("krv-thiagobodruk/ko_krv.json", "https://github.com/thiagobodruk/bible/blob/master/json/ko_krv.json")],
    "bsb": [("engbsb/engbsb_usfm.zip", EBIBLE + "engbsb_usfm.zip")],
}
# Extra files an edition was made with (Hebrew WLC: the read forms in its notes).
EXTRA = {"wlc": ["hbo/hbo_usfm.zip"]}


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


_by_name = None


def archive_copies(name):
    """Every file called `name` in the source archive (the archive is listed once per run, not once
    per Bible: efficiency audit 2026-12-28)."""
    global _by_name
    if _by_name is None:
        _by_name = {}
        for d, _, fs in os.walk(SRC):
            for f in fs:
                _by_name.setdefault(f, []).append(os.path.join(d, f))
    return sorted(_by_name.get(name, []))


# Only an untouched download may be listed as one (security audit 2026-12-28): eBible's own file
# names, never a file made here (such as the Croatian "accents-restored" zips).
DOWNLOAD_NAME = re.compile(r"[A-Za-z0-9-]+_(usfm|vpl|usfx|osis|html|readaloud)\.zip")


def bible_meta(f):
    """A Bible's meta, from the site build's cache (dist/.bible-meta-cache.json) while the file is
    unchanged; otherwise read from the file."""
    try:
        c = json.load(open(os.path.join(ROOT, "dist", ".bible-meta-cache.json"), encoding="utf-8")).get(os.path.basename(f))
        st = os.stat(f)
        if c and c["key"] == f"{st.st_size}:{st.st_mtime_ns}":
            return c["meta"]
    except (OSError, ValueError):
        pass
    return json.load(open(f, encoding="utf-8"))["meta"]


def entry(rel, origin):
    p = os.path.join(SRC, rel)
    if not os.path.isfile(p):
        sys.exit(f"sources-index: {p} not found")
    return {"file": os.path.basename(rel), "archive": rel, "sha256": sha256(p), "size": os.path.getsize(p),
            "origin": origin, "downloaded": datetime.date.fromtimestamp(os.path.getmtime(p)).isoformat()}


def ebible_origin(rel):
    return EBIBLE + os.path.basename(rel)


out = {}
for f in sorted(glob.glob(os.path.join(ROOT, "data", "*.json"))):
    meta = bible_meta(f)
    bid, src = meta["id"], meta.get("source", "")
    files = []
    rep = os.path.join(REPORTS, bid, f"new-import-report-edition-{meta.get('edition', 1)}.json")
    if bid in OTHER:
        files = [entry(r, o) for r, o in OTHER[bid]]
    elif os.path.exists(rep):  # imported with tools/new-import.py: the exact file it recorded
        r = json.load(open(rep, encoding="utf-8"))
        if not DOWNLOAD_NAME.fullmatch(r["source_zip"]):
            sys.exit(f"sources-index: {bid}: {r['source_zip']} isn't an eBible download name: a file made here can't be "
                     "listed as the source exactly as downloaded")
        hits = [p for p in archive_copies(r["source_zip"]) if sha256(p) == r["source_zip_sha256"]]
        if not hits:
            sys.exit(f"sources-index: {bid}: no copy of {r['source_zip']} with SHA-256 {r['source_zip_sha256']} in {SRC}")
        files = [entry(os.path.relpath(hits[0], SRC), ebible_origin(hits[0]))]
        files += [entry(x, ebible_origin(x)) for x in EXTRA.get(bid, [])]
    elif "crosswire" in src.lower():
        mod = re.search(r"modName=(\w+)", src)[1].lower()
        files = [entry(f"crosswire/{mod}.zip", CROSSWIRE + f"{mod}.zip")]
    elif (m := re.search(r"id=([\w-]+)", src)) and os.path.isdir(os.path.join(SRC, m[1])):
        files = [entry(os.path.relpath(p, SRC), ebible_origin(p)) for p in sorted(glob.glob(os.path.join(SRC, m[1], "*.zip")))]
        # The first import (9-10 December 2026) used a download that was not kept (bible-sources/README.txt).
        if all(x["downloaded"] == "2026-12-10" for x in files) and int(meta.get("edition", 1)) == 1:
            for x in files:
                x["earlier_download_not_kept"] = True
    if not files:
        sys.exit(f"sources-index: {bid}: no source files found (source: {src[:80]})")
    out[bid] = files

json.dump(out, open(os.path.join(ROOT, "site", "sources.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
n = sum(len(v) for v in out.values())
mb = sum(x["size"] for v in out.values() for x in v) / 2**20
flag = sum(1 for v in out.values() if v[0].get("earlier_download_not_kept"))
print(f"site/sources.json: {len(out)} Bibles, {n} files, {mb:.0f} MB; {flag} Bibles noted as first imported from an earlier download")
