#!/usr/bin/env python3
"""Attach a translation's official notes and headings beside its verse text, for Book Mode.

    python3 -I tools/add-notes.py ID --usfm ZIP_OR_DIR            (eBible.org *_usfm.zip)
    python3 -I tools/add-notes.py ID --sword MODULE.zip --canon DIR   (CrossWire SWORD module)
    [--no-xref] [--no-headings] [--xref-tag TAG] [--inline-notes] [--join-headings] [--dry-run]
--join-headings (SWORD): one heading split across the chapter slot and the pre-verse block (Swedish 1917).
--xref-tag TAG: the source also marks cross-references in the verse as \\TAG … \\TAG* (eBible's Hindi IRV
uses \\bdit); the import left those out of the verse text, and they are kept here as cross-references.

Writes data/ID.json:
  books[i].footnotes = [[chapter, verse, "text"], …]        the translators' footnotes
                       [[chapter, verse, "text", "x"], …]   the publisher's cross-references
  books[i].headings  = [[chapter, verse, "text", kind], …]  shown before that verse
      kind: "ms" major section ("BOOK I"), "s" section heading, "s2" sub-heading, "r" parallel
      passages under a heading, "sp" speaker, "qa" acrostic letter (ALEPH), "cd" chapter summary
Printed (source) chapter and verse numbers. The verse text is never changed: the tool stops if it
would be. Book introductions are not included. What's taken from the source is only what the
publisher marked as notes, cross-references and headings; tags (e.g. Strong's numbers) are removed.
"""
import argparse, json, os, re, sys, zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

MAX = 2000
HEAD_KIND = {"ms": "ms", "ms1": "ms", "ms2": "ms", "ms3": "ms", "mr": "r", "s": "s", "s1": "s",
             "s2": "s2", "s3": "s2", "s4": "s2", "sr": "r", "r": "r", "sp": "sp", "qa": "qa", "cd": "cd"}
NOTE_RE = re.compile(r"\\(f|fe|x)\s(.*?)\\\1\*", re.S)
ATTR = re.compile(r'\|[^\\|]*?(?=\\\+?[a-z]+\d*\*)')      # \w word|strong="H123"\w*
MARK = re.compile(r"\\\+?[a-z]+\d*\*?")


def plain(s):
    s = ATTR.sub("", s)
    s = MARK.sub("", s)
    s = " ".join(s.split())
    return s[:MAX] + "…" if len(s) > MAX else s


def note_text(kind, body):
    body = re.sub(r"^\S+\s*", "", body.strip(), count=1)            # the caller: + - or a letter
    body = re.sub(r"^\\(fr|xo)\s+[^\\]*", "", body)                 # "1:3" label
    return plain(body)


def from_usfm(texts, xref_tag=None):
    """[(book, c, v, kind, text)] notes and [(book, c, v, kind, text)] headings from USFM files."""
    notes, heads = [], []
    tok = re.compile(r"\\id\s+([0-9A-Z]{3})|\\c\s+(\d+)|\\v\s+(\d+)|\\(f|fe|x)\s|^\\(" + "|".join(HEAD_KIND) +
                     r"|d)\s+(.*)$", re.M)
    for usfm in texts:
        usfm = usfm.lstrip("\ufeff")
        book, c, v, pending = "", 0, 0, []
        pos = 0
        while True:
            m = tok.search(usfm, pos)
            if not m:
                break
            pos = m.end()
            if m.group(1):
                book, c, v, pending = m.group(1), 0, 0, []
            elif m.group(2):
                c, v = int(m.group(2)), 0
            elif m.group(3):
                v = int(m.group(3))
                if xref_tag:
                    end = re.search(r"\\(?:c|v)\s+\d", usfm[pos:])
                    chunk = usfm[pos:pos + end.start()] if end else usfm[pos:]
                    for x in re.finditer(r"\\" + xref_tag + r"\s(.*?)\\" + xref_tag + r"\*", NOTE_RE.sub("", chunk), re.S):
                        t = plain(x.group(1)).strip("() ")
                        if t and book and c:
                            notes.append((book, c, v, "x", t))
                for kind, text in pending:
                    heads.append((book, c, v, kind, text))
                pending = []
            elif m.group(4):
                n = NOTE_RE.match(usfm, m.start())
                if not n:
                    continue
                pos = n.end()
                if not book or c == 0:
                    continue                                           # book introduction
                t = note_text(n.group(1), n.group(2))
                if t:
                    notes.append((book, c, v or 1, "x" if n.group(1) == "x" else "f", ("On the title: " if v == 0 else "") + t))
            else:
                tag, line = m.group(5), m.group(6)
                for n in NOTE_RE.finditer(line):                       # notes inside a heading or title line
                    t = note_text(n.group(1), n.group(2))
                    if t and book and c:
                        label = "On the title: " if tag == "d" else "On the heading: "
                        notes.append((book, c, v + 1 if tag != "d" and v else max(v, 1), "x" if n.group(1) == "x" else "f", label + t))
                if tag == "d" or not book or c == 0:
                    continue                                           # psalm titles are already verse text
                t = plain(NOTE_RE.sub("", line))
                if t:
                    pending.append((HEAD_KIND[tag], t))
    return notes, heads


def _otext(x):
    x = re.sub(r"<[^>]+>", " ", x)
    return plain(x.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").replace("&quot;", '"'))


def _pieces(zone):
    """The heading pieces of a stretch of OSIS, in order: each title, and loose text between titles."""
    zone = re.sub(r"<title\b[^>]*(canonical=\"true\"|type=\"(?:psalm|main)\")[^>]*>.*?</title>", " ", zone, flags=re.S)
    zone = re.sub(r"<title\b[^>]*/>", " ", zone)
    return [x for x in (_otext(p) for p in re.split(r"</?title\b[^>]*>", zone)) if x]


def from_sword(zpath, canon, inline_notes=False, join=False):
    """Notes and headings from a CrossWire module. Headings: the chapter's heading slot and the
    verse's pre-verse block (joined: some modules split one heading across them), and titles inside
    a verse (placed before the next verse when they follow its text). inline_notes: the module also
    has footnotes as plain text ("ord[1]" … " [1] Hebr. adám" after a later verse; Swedish 1917)."""
    from swordmod import verses, OSIS2USFM
    _, vv = verses(zpath, canon)
    notes, heads, marks, carry = [], [], [], []
    pv = re.compile(r'<div[^>]*subType="x-preverse"[^>]*sID="([^"]+)"[^>]*/>(.*?)<div[^>]*eID="\1"[^>]*/>', re.S)
    for b, c, v, t, _, chead in vv:
        u = OSIS2USFM.get(b)
        if not u:
            continue
        t = t or ""
        for m in re.finditer(r"<note\b([^>]*)>(.*?)</note>", t, re.S):
            x = _otext(m.group(2))
            if x:
                notes.append((u, c, v, "x" if "crossReference" in m.group(1) else "f", x))
        t = re.sub(r"<note\b.*?</note>", "", t, flags=re.S)
        if carry and _otext(pv.sub(" ", re.sub(r"<title\b.*?</title>", " ", t, flags=re.S))):
            heads.extend((u, c, v, k, x) for k, x in carry)   # titles that followed the last verse's text
            carry = []
        pre = " ".join(m.group(2) for m in pv.finditer(t))
        rest = pv.sub(" ", t)
        zone = ((re.sub(r"<note\b.*?</note>", "", chead, flags=re.S) + " ") if chead else "") + pre
        parts = _pieces(zone) if "<title" in zone else []
        for h in ([" ".join(parts)] if join and parts else parts):   # join: one heading split across pieces
            heads.append((u, c, v, "cd" if re.search(r"\d+\s*[-–]\s*\d+", h) and len(h) > 60 else "s", h))
        # Titles inside the verse: before it if nothing precedes them, else before the next verse.
        for m in re.finditer(r"<title\b([^>]*)>(.*?)</title>", rest, re.S):
            if re.search(r'canonical="true"|type="(psalm|main|chapter)"', m.group(1)):
                continue
            x = _otext(m.group(2))
            if not x:
                continue
            before = _otext(re.sub(r"<title\b.*?</title>", " ", rest[:m.start()], flags=re.S))
            after = _otext(re.sub(r"<title\b.*?</title>", " ", rest[m.end():], flags=re.S))
            kind = "s2" if 'level="2"' in m.group(1) else "s"
            if before and not after:
                carry.append((kind, x))
            else:
                heads.append((u, c, v, kind, x))
        if inline_notes:
            text = _otext(re.sub(r"<title\b.*?</title>", " ", rest, flags=re.S))
            blk = re.search(r"(?:^|\s)\[(\d+)\]\s", text)
            body = text[:blk.start()] if blk else text
            for n in re.findall(r"\[(\d+)\]", body):
                marks.append((u, c, v, n))
            if blk:
                for n, x in re.findall(r"\[(\d+)\]\s+(.*?)(?=\s\[\d+\]\s|$)", text[blk.start():].strip()):
                    at = next((mk for mk in reversed(marks) if mk[3] == n), None)
                    if at and x.strip():
                        notes.append((at[0], at[1], at[2], "f", x.strip()))
                marks = []
    return notes, heads


def attach(data, notes, heads, xref=True, headings=True):
    books = data["content"]["books"]
    before = json.dumps([b["chapters"] for b in books], ensure_ascii=False)
    unplaced = {"notes": 0, "headings": 0}
    for b in books:
        start_c = (b.get("start") or {}).get("chapter", 1)
        start_v = (b.get("start") or {}).get("verse", 1)
        def exists(c, v):
            ci = c - start_c
            vi = v - 1 - ((start_v - 1) if ci == 0 else 0)
            return 0 <= ci < len(b["chapters"]) and 0 <= vi < len(b["chapters"][ci])
        fl, hl = [], []
        for bk, c, v, kind, text in notes:
            if bk != b["id"] or (kind == "x" and not xref):
                continue
            if exists(c, v):
                fl.append([c, v, text, "x"] if kind == "x" else [c, v, text])
            else:
                unplaced["notes"] += 1
        for bk, c, v, kind, text in heads if headings else []:
            if bk != b["id"]:
                continue
            if exists(c, v):
                hl.append([c, v, text, kind])
            else:
                unplaced["headings"] += 1
        for key, lst in (("footnotes", fl), ("headings", hl)):
            if lst:
                b[key] = lst
            else:
                b.pop(key, None)
    known = {b["id"] for b in books}
    unplaced["notes"] += sum(1 for n in notes if n[0] not in known and (xref or n[3] != "x"))
    unplaced["headings"] += sum(1 for h in heads if h[0] not in known) if headings else 0
    assert json.dumps([b["chapters"] for b in books], ensure_ascii=False) == before, "verse text changed"
    return unplaced


SENTENCE = "The translators' footnotes, cross-references and section headings are kept separately and shown in Book Mode."
OLD = "Official footnotes are kept separately and shown in Book Mode."


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("id")
    ap.add_argument("--usfm")
    ap.add_argument("--sword")
    ap.add_argument("--canon")
    ap.add_argument("--no-xref", action="store_true")
    ap.add_argument("--no-headings", action="store_true")
    ap.add_argument("--xref-tag")
    ap.add_argument("--inline-notes", action="store_true")
    ap.add_argument("--join-headings", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    path = f"data/{a.id}.json"
    data = json.load(open(path, encoding="utf-8"))
    if a.usfm:
        if os.path.isdir(a.usfm):
            texts = [open(os.path.join(a.usfm, f), encoding="utf-8", errors="replace").read()
                     for f in sorted(os.listdir(a.usfm)) if f.lower().endswith((".usfm", ".sfm"))]
        else:
            z = zipfile.ZipFile(a.usfm)
            texts = [z.read(n).decode("utf-8", "replace") for n in sorted(z.namelist()) if n.lower().endswith((".usfm", ".sfm"))]
        notes, heads = from_usfm(texts, a.xref_tag)
    elif a.sword:
        notes, heads = from_sword(a.sword, a.canon, a.inline_notes, a.join_headings)
    else:
        sys.exit("--usfm or --sword")
    un = attach(data, notes, heads, xref=not a.no_xref, headings=not a.no_headings)
    books = data["content"]["books"]
    nf = sum(1 for b in books for n in b.get("footnotes", []) if len(n) == 3)
    nx = sum(1 for b in books for n in b.get("footnotes", []) if len(n) == 4)
    nh = sum(len(b.get("headings", [])) for b in books)
    m = data["meta"].get("modifications", "")
    m = m.replace(" " + OLD, "").replace(OLD, "").strip()
    if nf or nx or nh:
        m = (m + " " + SENTENCE).strip()
    data["meta"]["modifications"] = m
    if not a.dry_run:
        with open(path, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False)
    print(f"{a.id}: {nf} footnotes, {nx} cross-references, {nh} headings"
          f"{' (dry run)' if a.dry_run else ''}; not placed: {un['notes']} notes, {un['headings']} headings")


if __name__ == "__main__":
    main()
