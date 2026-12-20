#!/usr/bin/env python3
"""Compare one of our Bibles (data/ID.json) verse by verse with an independent copy (a CrossWire
SWORD module), for the authenticity check. Reports how many verses are identical, identical apart from
punctuation/spacing/brackets, or different in their words, with samples.
  python3 -I tools/compare-bible.py ID MODULE.zip --canon DIR [--show N] [--json OUT]"""
import argparse, json, re, html, sys, os, unicodedata as U
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from swordmod import verses, OSIS2USFM

def osis_plain(t):
    t = re.sub(r"<note\b.*?</note>", "", t or "", flags=re.S)
    t = re.sub(r'<div[^>]*subType="x-preverse"[^>]*sID="([^"]+)"[^>]*/>.*?<div[^>]*eID="\1"[^>]*/>', " ", t, flags=re.S)
    # Psalm titles are verse text (ours keep them at the start of verse 1): keep canonical/psalm titles.
    t = re.sub(r"<title\b(?![^>]*(?:canonical=\"true\"|type=\"psalm\"))[^>]*>.*?</title>", " ", t, flags=re.S)
    t = re.sub(r"<[^>]+>", "", t)
    return " ".join(html.unescape(t).split())

def words(s):
    s = U.normalize("NFC", s)
    return [w for w in re.split(r"[\W_]+", s.lower()) if w]

ap = argparse.ArgumentParser()
ap.add_argument("id"); ap.add_argument("module"); ap.add_argument("--canon", required=True)
ap.add_argument("--show", type=int, default=12); ap.add_argument("--json")
a = ap.parse_args()
d = json.load(open(f"data/{a.id}.json", encoding="utf-8"))
_, vv = verses(a.module, a.canon)
M = {(OSIS2USFM.get(b), c, v): osis_plain(t) for b, c, v, t, *_ in vv}
same = punct = diff = missing = 0; out = []
for b in d["content"]["books"]:
    sc = (b.get("start") or {}).get("chapter", 1)
    for ci, ch in enumerate(b["chapters"]):
        for vi, ours in enumerate(ch):
            k = (b["id"], ci + sc, vi + 1)
            other = M.get(k)
            if other is None or (not other and ours):
                missing += 1; continue
            if " ".join(ours.split()) == other: same += 1
            elif words(ours) == words(other): punct += 1
            else: diff += 1; out.append((k, ours, other))
tot = same + punct + diff
print(f"{a.id} vs {os.path.basename(a.module)}: {tot} verses compared; identical {same} ({100*same/max(tot,1):.1f}%), "
      f"punctuation/spacing only {punct}, words differ {diff}; not in the other copy {missing}")
import difflib
for k, x, y in out[: a.show]:
    wx, wy = words(x), words(y)
    ops = [(" ".join(wx[i1:i2]), " ".join(wy[j1:j2])) for op, i1, i2, j1, j2 in difflib.SequenceMatcher(None, wx, wy, autojunk=False).get_opcodes() if op != "equal"]
    print(f"  {k[0]} {k[1]}:{k[2]}  ours→other: {ops[:4]}")
if a.json: json.dump([[list(k), x, y] for k, x, y in out], open(a.json, "w", encoding="utf-8"), ensure_ascii=False)
