#!/usr/bin/env python3
"""Check that apocryphal books and passages are completely separate from the Old Testament.

    python3 -I tools/check-apocrypha.py [data/xxx.json ...]     (default: every data/*.json)

Rules (publisher, 2026-12-17; Docs/apocrypha-separation.md):
  1. Every apocryphal book is marked section "apocrypha", and the edition defines meta.sections.apocrypha.
  2. The apocryphal books form ONE block (no Old Testament book between them).
  3. No apocryphal chapters or verses inside canonical books: Esther at most 10 chapters (10:1-3),
     Daniel at most 12 chapters with no Prayer of Azariah in chapter 3, Psalms at most 150.
  4. No mixed Greek books (ESG, DAG): their canonical and apocryphal parts must be split. Exception
     (publisher, 2026-12-27): a whole Greek book may stay whole in the Apocrypha section when the canon
     has its own complete book as well (ESG beside EST, DAG beside DAN), as in itafb and rusfb.
Read-only: it changes nothing. Exit 1 if any Bible breaks a rule.
"""
import glob, json, os, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APOCRYPHAL = {"TOB", "JDT", "ESG", "WIS", "SIR", "BAR", "LJE", "S3Y", "SUS", "BEL", "1MA", "2MA", "3MA", "4MA",
              "1ES", "2ES", "MAN", "PS2", "ODA", "PSS", "DAG", "EZA", "5EZ", "6EZ", "LAO", "ADE"}
MIXED = {"ESG": "Greek Esther (canonical text with Additions A-F)", "DAG": "Greek Daniel (with the Prayer of Azariah and Song of the Three)"}
# Daniel 3: 30 verses (English numbering) or 33 (Hebrew numbering, 3:31-33 = English 4:1-3).
LIMITS = {"EST": (10, {10: 3}), "DAN": (12, {3: 33}), "PSA": (150, {})}


def check(path):
    d = json.load(open(path, encoding="utf-8"))
    books = d["content"]["books"]
    problems = []
    apoc_at = [i for i, b in enumerate(books) if b["id"] in APOCRYPHAL]
    for i in apoc_at:
        if books[i].get("section") != "apocrypha":
            problems.append(f"{books[i]['id']} is not marked as Apocrypha")
    if apoc_at and "apocrypha" not in (d["meta"].get("sections") or {}):
        problems.append("no meta.sections.apocrypha (heading and statement)")
    if apoc_at and apoc_at != list(range(apoc_at[0], apoc_at[-1] + 1)):
        between = sorted({books[i]["id"] for i in range(apoc_at[0], apoc_at[-1]) if i not in apoc_at})
        problems.append(f"apocryphal books are mixed in with other books ({', '.join(between)})")
    canon_ids = {b["id"] for b in books if b.get("section") != "apocrypha"}
    for b in books:
        whole_beside_canon = b.get("section") == "apocrypha" and {"ESG": "EST", "DAG": "DAN"}.get(b["id"]) in canon_ids
        if b["id"] in MIXED and not whole_beside_canon:
            problems.append(f"{b['id']}: {MIXED[b['id']]} must be split")
        if b["id"] in LIMITS:
            most, verses = LIMITS[b["id"]]
            ch = b["chapters"]
            if len(ch) > most:
                problems.append(f"{b['id']} has {len(ch)} chapters (at most {most}): chapters {most + 1}-{len(ch)} are extra")
            for c, n in verses.items():
                if len(ch) >= c and len(ch[c - 1]) > n:
                    problems.append(f"{b['id']} {c} has {len(ch[c - 1])} verses (at most {n})")
    return problems


paths = sys.argv[1:] or sorted(glob.glob(os.path.join(ROOT, "data", "*.json")))
bad = 0
for p in paths:
    try:
        problems = check(p)
    except (KeyError, TypeError, ValueError):
        continue  # not a Bible
    if problems:
        bad += 1
        print(f"{os.path.basename(p)[:-5]}:")
        for x in problems:
            print("  -", x)
print(f"\n{len(paths)} checked, {bad} need separating." if bad else f"{len(paths)} checked: all separate.")
sys.exit(1 if bad else 0)
