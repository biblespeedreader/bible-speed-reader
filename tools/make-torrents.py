#!/usr/bin/env python3
"""Torrents for a release (prepared only: nothing is shared until the publisher says so).

    tools/build-site.py; tools/make-torrents.py [--web-seed https://SITE/files/]; tools/build-site.py

Writes, from the files in dist/ that the download page lists:
  dist/torrents/<file>.torrent        one per large download (the apps, Live USB, Tails)
  dist/torrents/magnets.json          name → magnet link, for the download page
  dist/torrents-i2p/<file>.i2p.torrent  the same for I2P (I2P trackers only, no web seed), for I2PSnark
Plus one for the archived editions (no web seed: torrent only, publisher 2026-12-28), in archived.json.
Publisher, 2026-12-18: only the large downloads (Bibles, voices, Lite apps and language packs stay
plain downloads), no all-in-one torrent. 2026-12-20: the regular website's torrents are public
(magnet links, DHT and peer exchange); the I2P site's stay "private" (I2P's own network). None on the
onion site: torrents over Tor are unsafe. The two kinds get a
different "source", so their info-hashes differ and the I2P and regular swarms can't be linked. Each
file is checked against its SHA-256 in the download list before its torrents are made.

Normal torrents use public trackers (publisher, 2026-12-13) and, with --web-seed, our website as a
web seed (BEP 19), so a download still finishes when nobody is sharing. The .torrent files are put in
the signed download list by tools/build-site.py like every other download. Version 1 torrents
(SHA-1 pieces): every client and I2PSnark read them; the signed SHA-256 list is what proves a file
is ours, and the download page says to check it.
"""
import hashlib
import json
import os
import re
import sys
import urllib.parse

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIST = os.environ.get("BSR_DIST") or os.path.join(ROOT, "dist")
V = re.search(r'^  "version": "([0-9.]+)",$', open(os.path.join(ROOT, "rust/crates/bsr-app/tauri.conf.json"), encoding="utf-8").read(), re.M)[1]

# Public trackers (open, no account). Checked 2026-12; replace any that stop answering.
PUBLIC_TRACKERS = [
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://exodus.desync.com:6969/announce",
    "https://tracker.opentrackr.org:443/announce",
]
# The large downloads (publisher, 2026-12-18): the apps and systems, not Bibles, voices, Lite or packs.
LARGE = re.compile(r"bible-speed-reader(?:-[0-9.]+-(?:arm64|arm64-international|live-amd64)\.(?:apk|iso)"
                   r"|-[0-9.]+-tails\.tar\.gz|-[0-9.]+-windows-x64(?:-setup\.exe|\.zip)|_[0-9.]+_amd64\.deb"
                   r"|-[0-9.]+-1\.x86_64\.rpm|-[0-9.]+-1-x86_64\.pkg\.tar\.zst|-[0-9.]+-x86_64\.AppImage"
                   r"|-[0-9.]+-macos-x86_64\.(?:dmg|app\.zip))")
# The archived editions' file: shared by torrent only (publisher, 2026-12-28).
ARCHIVED = re.compile(r"bible-speed-reader-[0-9.]+-archived-editions\.tar")
# I2P's own open trackers (reachable only inside I2P).
I2P_TRACKERS = [
    "http://tracker2.postman.i2p/announce.php",
    "http://opentracker.dg2.i2p/a",
    "http://opentracker.simp.i2p/a",
]


def bencode(x):
    if isinstance(x, int):
        return b"i%de" % x
    if isinstance(x, str):
        x = x.encode()
    if isinstance(x, bytes):
        return b"%d:%s" % (len(x), x)
    if isinstance(x, list):
        return b"l" + b"".join(bencode(i) for i in x) + b"e"
    if isinstance(x, dict):
        items = sorted((k.encode() if isinstance(k, str) else k, v) for k, v in x.items())
        return b"d" + b"".join(bencode(k) + bencode(v) for k, v in items) + b"e"
    raise TypeError(type(x))


def piece_length(total):
    """About 1000-2000 pieces, between 256 KiB and 8 MiB."""
    n = 256 * 1024
    while total / n > 2000 and n < 8 * 1024 * 1024:
        n *= 2
    return n


def pieces(paths, plen):
    """SHA-1 of each piece, the files read one after another as one stream."""
    out, buf = [], b""
    for p in paths:
        with open(p, "rb") as f:
            while chunk := f.read(1 << 20):
                buf += chunk
                while len(buf) >= plen:
                    out.append(hashlib.sha1(buf[:plen]).digest())
                    buf = buf[plen:]
    if buf:
        out.append(hashlib.sha1(buf).digest())
    return b"".join(out)


def make(name, files, trackers, web_seed, comment, source, private):
    """files: [(path in the torrent, path on disk)]. One file: a single-file torrent."""
    total = sum(os.path.getsize(p) for _, p in files)
    plen = piece_length(total)
    info = {"name": name, "piece length": plen, "pieces": pieces([p for _, p in files], plen), "source": source}
    # The regular site's torrents are public (publisher, 2026-12-20): magnet links, DHT and peer
    # exchange work, so they keep going if the trackers are blocked. The I2P ones stay private (I2P's
    # own network). Changing this changes every torrent's identity: rebuild and republish the sites afterwards.
    if private:
        info["private"] = 1
    if len(files) == 1:
        info["length"] = total
    else:
        info["files"] = [{"length": os.path.getsize(p), "path": rel.split("/")} for rel, p in files]
    t = {"info": info, "announce": trackers[0], "announce-list": [[u] for u in trackers],
         "comment": comment, "created by": "Bible Speed Reader"}
    # A web seed only for one-file torrents: the website keeps the files side by side, not in the
    # all-in-one torrent's folder.
    if web_seed and len(files) == 1:
        t["url-list"] = [web_seed]
    ih = hashlib.sha1(bencode(info)).hexdigest()
    magnet = f"magnet:?xt=urn:btih:{ih}&dn={urllib.parse.quote(name)}" + "".join(f"&tr={urllib.parse.quote(u, safe='')}" for u in trackers)
    if web_seed and len(files) == 1:
        magnet += f"&ws={urllib.parse.quote(web_seed + name, safe='')}"
    return bencode(t), magnet, total


def main():
    web_seed = None
    if "--web-seed" in sys.argv:
        web_seed = sys.argv[sys.argv.index("--web-seed") + 1]
        if not web_seed.endswith("/"):
            web_seed += "/"
    # The download list the site build wrote (the newer of the finished site and the draft). Order:
    # build-site.py, then this, then build-site.py again (it then lists the torrents), then signing.
    lists = [p for p in (os.path.join(DIST, "site-web/files/SHA256SUMS"), os.path.join(DIST, "draft/site-web/files/SHA256SUMS"), os.path.join(DIST, "SHA256SUMS")) if os.path.isfile(p)]
    if not lists:
        sys.exit("No download list: run tools/build-site.py first.")
    sums = max(lists[:2] or lists, key=os.path.getmtime)
    listed = [l.split(None, 1)[1].strip().lstrip("*") for l in open(sums) if l.strip()]
    want = {l.split(None, 1)[1].strip().lstrip("*"): l.split(None, 1)[0].lower() for l in open(sums) if l.strip()}
    def where(n):
        for sub in ("", "voices", "language-packs", "bibles", "archived"):
            p = os.path.join(DIST, sub, n)
            if os.path.isfile(p):
                return p
        return None
    present = [(n, where(n)) for n in listed if where(n) and not n.endswith((".torrent", ".sig"))]
    main_files = [(n, p) for n, p in present if LARGE.fullmatch(n)]
    if not main_files:
        sys.exit("No large downloads in the download list.")
    # The archived editions (tools/build-site.py ARCHIVE_TAR): torrent only, so never a web seed.
    archived = [(n, p) for n, p in present if ARCHIVED.fullmatch(n)]
    for n, p in main_files + archived:
        h = hashlib.sha256()
        with open(p, "rb") as f:
            for b in iter(lambda: f.read(1 << 20), b""):
                h.update(b)
        if h.hexdigest() != want[n]:
            sys.exit(f"{n}: doesn't match its SHA-256 in {sums}; no torrents made")
    for kind, trackers, seed in (("torrents", PUBLIC_TRACKERS, web_seed), ("torrents-i2p", I2P_TRACKERS, None)):
        out = os.path.join(DIST, kind)
        # The I2P ones get their own names, so both kinds can sit in one download list.
        ext = ".i2p.torrent" if kind == "torrents-i2p" else ".torrent"
        os.makedirs(out, exist_ok=True)
        for old in os.listdir(out):   # the previous release's
            if old.endswith(".torrent"):
                os.remove(os.path.join(out, old))
        magnets, total = {}, 0
        for n, p in main_files:
            data, magnet, size = make(n, [(n, p)], trackers, seed, f"Bible Speed Reader {V}. Check the file against the signed SHA256SUMS.",
                                      "bsr-i2p" if kind == "torrents-i2p" else "bsr-web", kind == "torrents-i2p")
            open(os.path.join(out, n + ext), "wb").write(data)
            magnets[n] = magnet
            total += size
        json.dump(magnets, open(os.path.join(out, "magnets.json"), "w"), indent=1)
        print(f"{kind}: {len(main_files)} torrents ({total / 1e9:.1f} GB)")
        amag = {}
        for n, p in archived:
            data, magnet, _ = make(n, [(n, p)], trackers, None, f"Bible Speed Reader: archived editions. Check the file against the signed SHA256SUMS.",
                                   "bsr-i2p" if kind == "torrents-i2p" else "bsr-web", kind == "torrents-i2p")
            open(os.path.join(out, n + ext), "wb").write(data)
            amag[n] = magnet
        json.dump(amag, open(os.path.join(out, "archived.json"), "w"), indent=1)
        print(f"{kind}: {len(amag)} archived-editions torrent")


if __name__ == "__main__":
    main()
