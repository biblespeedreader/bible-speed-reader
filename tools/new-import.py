#!/usr/bin/env python3
"""A new edition of a Bible from its publisher's USFM text (or a first import of a new Bible).

    python3 -I tools/new-import.py ID --usfm ZIP [--reason "why"] [--skip "NEH 7,..."] [--drop-tag bdit] [--dry-run]
    python3 -I tools/new-import.py ID --usfm ZIP --new --name NAME --abbr ABBR --lang LANG [--dir rtl]
                                      --license LICENSE --source URL [--attribution TEXT] [--lock-authentic]

When: a better text of a Bible becomes available, or the import tools improve so that it needs fewer
corrections (publisher, 2026-12-27). Corrections to the new edition are made after import, as usual.

What it does:
  1. Verse text from the USFM with `bsr import-usfm` (keeps chapter openings and every line of text;
     each opening put into a verse 1 is listed in the report).
  2. The old edition is the template: name, abbreviation, licence, book names and book order, the
     context statement and the Apocrypha section text. New books (not in the old edition) are named
     from the USFM and placed where the source has them.
  3. Notes and headings from the same USFM (tools/add-notes.py), as the old edition had them.
  4. Corrections are NOT carried over. The earlier edition's corrections are listed in the report with
     what the new source has at each place, for the publisher to make again by hand with the correction
     tool and review (publisher, 2026-12-27).
  5. The edition number goes up by one (a first import is edition 1), with the date and the reason.
  6. The old edition (data file and signed .bsr files) is archived with checksums in
     ARCHIVE/archived-translations/ID/edition-N/ before the new one is written.
Nothing is signed here: the publisher signs every new edition.
"""
import argparse, ast, datetime, difflib, unicodedata, glob, hashlib, json, os, re, shutil, subprocess, sys, tempfile, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "data")
BSR = os.path.join(ROOT, "rust/target/release/bsr")
ARCHIVE = os.environ.get("BSR_ARCHIVE", "/mnt/data/Bible-Speed-Reader-Archive")
# Licences that forbid changes (No Derivatives): the wording the library already uses for them.
LOCKED_MODS = ("Verse text only, every word and punctuation mark as published. Verse numbers, notes, headings and "
               "paragraph breaks are not shown, for word-by-word display.")
NT = {"MAT", "MRK", "LUK", "JHN", "ACT", "ROM", "1CO", "2CO", "GAL", "EPH", "PHP", "COL", "1TH", "2TH", "1TI", "2TI",
      "TIT", "PHM", "HEB", "JAS", "1PE", "2PE", "1JN", "2JN", "3JN", "JUD", "REV"}
BASE_MODS = ("Verse text only. Verse numbers, notes, headings, paragraph markers and text-critical signs "
             "removed for word-by-word display; wording unchanged.")


def die(msg):
    print(f"new-import: {msg}", file=sys.stderr)
    sys.exit(1)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def usfm_names(folder):
    """Each book's own name: \\toc2 (short name), or \\h when \\toc2 is an abbreviation."""
    names = {}
    for p in glob.glob(os.path.join(folder, "*.usfm")) + glob.glob(os.path.join(folder, "*.SFM")):
        t = open(p, encoding="utf-8-sig").read()
        bid = re.search(r"^\\id\s+(\S+)", t, re.M)
        tag = lambda k: (re.search(rf"^\\{k}\s+(.+)$", t, re.M) or [None, None])[1]
        toc2, h = tag("toc2"), tag("h")
        name = h if (toc2 and h and toc2.strip().endswith(".")) else (toc2 or h)
        if bid and name:
            names[bid.group(1).upper()] = name.replace("​", "").strip()
    return names


def source_order(folder):
    order = []
    for p in sorted(glob.glob(os.path.join(folder, "*.usfm")) + glob.glob(os.path.join(folder, "*.SFM"))):
        m = re.search(r"^\\id\s+(\S+)", open(p, encoding="utf-8-sig").read(2000), re.M)
        if m:
            order.append(m.group(1).upper())
    return order


def verse_slot(data, ref):
    bk, cv = ref.split()
    c, v = (int(x) for x in cv.split(":"))
    b = next((b for b in data["content"]["books"] if b["id"] == bk), None)
    if not b:
        return None, c, v
    sc = (b.get("start") or {}).get("chapter", 1)
    return b, c - sc + 1, v


def usfm_verses(zpath):
    out = {}
    z = zipfile.ZipFile(zpath)
    for n in z.namelist():
        if not n.lower().endswith((".usfm", ".sfm")):
            continue
        t = z.read(n).decode("utf-8-sig")
        b = re.search(r"^\\id\s+(\S+)", t, re.M).group(1).upper()
        for c, body in re.findall(r"\\c (\d+)(.*?)(?=\\c \d+|$)", t, re.S):
            for v, txt in re.findall(r"\\v (\d+)\s(.*?)(?=\\v \d+|$)", body, re.S):
                out[(b, int(c), int(v))] = txt
    return out


QERE_NOTE = "{k}: קְרִי {q}"            # "<written form>: read <read form>"   (wording for the publisher's approval)
QERE_SENTENCE = ("Where the Hebrew is read differently from how it is written, the verse gives the written form "
                 "(ketiv), as in this edition, and a note gives the read form (qere), taken from eBible's earlier "
                 "edition of the same Leningrad Codex text.")   # approved by the publisher, 2026-12-27
QERE_ONLY_NOTE = "קְרִי וְלֹא כְתִיב: {q}"  # "read but not written: <word>"


def holam_male(w):
    """Older eBible Hebrew put the holam of holam-vav before the vav (עִירֹ֔ו); the current edition puts it
    on the vav (עִיר֔וֹ). Tested on the whole Old Testament (2026-12-27): it gives the current edition's
    spelling for 31,391 words and never changes a word that was already right."""
    return re.sub("\u05b9([\u0591-\u05af\u05bd]*)\u05d5(?![\u05b0-\u05bc\u05c1\u05c2\u05c7])",
                  lambda m: m.group(1) + "\u05d5\u05b9", w)


def add_read_forms(data, zpath):
    """Hebrew: where the written form (ketiv) is in the verse text, add its read form (qere) as a note,
    taken from an older edition that printed both as *KETIV (QERE). Returns (added, unmatched)."""
    letters = lambda w: "".join(ch for ch in unicodedata.normalize("NFD", w) if "\u05d0" <= ch <= "\u05ea")
    books = {b["id"]: b for b in data["content"]["books"]}
    added, unmatched = 0, []
    # Vowel points and accents only: not maqaf (05BE), paseq (05C0), sof pasuq (05C3), nun hafukha (05C6).
    pointed = re.compile("[\u0591-\u05bd\u05bf\u05c1\u05c2\u05c4\u05c5\u05c7]")
    for (bid, c, v), txt in sorted(usfm_verses(zpath).items()):
        pairs = re.findall(r"\*(\S*)\s*\(([^)]*)\)", txt)
        if not pairs:
            continue
        b = books.get(bid)
        verse = b["chapters"][c - 1][v - 1] if b and c <= len(b["chapters"]) and v <= len(b["chapters"][c - 1]) else ""
        # The written forms as this edition prints them: its unpointed words, in order.
        # Neighbouring unpointed words (across spaces and maqaf) are one written form: "כי טוב", "הוא־והיא".
        parts = re.split(r"(\s+|־)", verse)
        unp, run = [], ""
        for x in parts:
            w = x.strip("׃׀ ")
            if re.fullmatch(r"\s+|־", x):
                run += x if run else ""
            elif w and not pointed.search(w):
                run += w
            else:
                if run.strip(" ־"):
                    unp.append(run.strip(" ־"))
                run = ""
        if run.strip(" ־"):
            unp.append(run.strip(" ־"))
        words = [w.strip("׃׀ ") for w in re.split(r"[\s־]+", verse)]
        written = [(k, q) for k, q in pairs if letters(k)]
        for k, q in pairs:
            if not letters(k):   # read but not written: nothing in the verse to attach it to
                b.setdefault("footnotes", []).append([c, v, QERE_ONLY_NOTE.format(q=holam_male(q.strip()))])
                added += 1
        if len(unp) == len(written):
            hits = unp
        else:   # spellings differ between editions: the closest unpointed word, each used once
            hits, free = [], list(unp)
            for k, _ in written:
                best, score = None, 0.0   # the first closest word, its likeness worked out once
                for w in free:
                    r = difflib.SequenceMatcher(None, letters(w), letters(k)).ratio()
                    if best is None or r > score:
                        best, score = w, r
                ok = best and score >= 0.6
                if not ok:   # printed with the read vowels on the written letters (Daniel 2:29 אַ֣נְתְּה)
                    best = next((w for w in words if letters(w) == letters(k)), None)
                    ok = bool(best)
                elif best in free:
                    free.remove(best)
                hits.append(best if ok else None)
        for (k, q), hit in zip(written, hits):
            if not hit:
                unmatched.append(f"{bid} {c}:{v} {k} ({q})")
                continue
            b.setdefault("footnotes", []).append([c, v, QERE_NOTE.format(k=hit, q=holam_male(q.strip()))])
            added += 1
    return added, unmatched


def review(data, edits):
    """The earlier edition's corrections, compared with the new text. NOTHING is applied: every correction
    is made again by hand with the publisher's correction tool and reviewed, as before (publisher,
    2026-12-27). Each entry says what the new source has at that place, so a correction that would now
    change a different outcome is seen and documented."""
    out = []
    for e in edits:
        b, c, v = verse_slot(data, e["ref"])
        item = {"ref": e["ref"], "kind": e.get("kind", "verse"), "before": e.get("before"), "after": e.get("after"),
                "reason": e.get("reason"), "date": e.get("date")}
        if b is None:
            item["new_source"], item["status"] = None, "book not in the new edition"
        elif e.get("kind") == "heading":
            hs = [h for h in b.get("headings", []) if (h[0], h[1]) == (c, v)]
            item["new_source"] = [h[2] for h in hs]
            item["status"] = ("new source already has the corrected heading" if e.get("after") in item["new_source"]
                              else "new source has the heading as before the correction" if e.get("before") in item["new_source"]
                              else "new source differs from both: review")
        elif e.get("kind") == "renumber":
            item["new_source"], item["status"] = None, "renumbering: review by hand"
        else:
            chs = b["chapters"]
            cur = chs[c - 1][v - 1] if c - 1 < len(chs) and v - 1 < len(chs[c - 1]) else None
            item["new_source"] = cur
            if e.get("note_added"):
                item["note_added"] = e["note_added"]
                has_note = any((f[0], f[1]) == (c, v) and f[2] == e["note_added"] for f in b.get("footnotes", []))
                if not has_note:
                    item["status"] = "correction added a note; the new edition doesn't have it: review"
                    out.append(item)
                    continue
            item["status"] = ("verse not in the new edition" if cur is None
                              else "new source already reads as corrected" if cur == e.get("after")
                              else "same source text as before the correction" if cur == e.get("before")
                              else "new source differs from both: review")
        out.append(item)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("id")
    ap.add_argument("--usfm", required=True, help="the publisher's *_usfm.zip")
    ap.add_argument("--reason", default="")
    ap.add_argument("--skip", default="", help='chapter openings that are editors\' notes: "NEH 7,..."')
    ap.add_argument("--drop-tag", default="", help="a character style that is not verse text (Hindi IRV: bdit)")
    ap.add_argument("--new", action="store_true")
    for k in ("name", "abbr", "lang", "dir", "license", "source", "attribution"):
        ap.add_argument("--" + k)
    ap.add_argument("--lock-authentic", action="store_true",
                    help="licence forbids changes: corrections only to restore the authentic wording")
    ap.add_argument("--read-forms-from", help="Hebrew: older USFM zip with *KETIV (QERE); adds each read form as a note")
    ap.add_argument("--already-archived", action="store_true",
                    help="the current edition is archived already (checked: same checksum); don't archive it again")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    # The ID becomes part of file and folder names (security audit 2026-12-28): letters and digits only.
    if not re.fullmatch(r"[a-z0-9]+", a.id):
        die(f"Bible ID {a.id!r}: only lowercase letters and digits (like kjv or rv1909)")

    path = os.path.join(DATA, f"{a.id}.json")
    old = None
    if a.new:
        if os.path.exists(path):
            die(f"{path} exists: leave out --new to make the next edition")
        for k in ("name", "lang", "license", "source"):
            if not getattr(a, k):
                die(f"--new needs --{k}")
    else:
        if not os.path.exists(path):
            die(f"{path} not found (a first import needs --new)")
        old = json.load(open(path, encoding="utf-8"))
    if not os.path.exists(BSR):
        die(f"{BSR} not built: cargo build --release -p bsr (in rust/)")

    tmp = tempfile.mkdtemp(prefix="new-import-")
    try:
        src = os.path.join(tmp, "usfm")
        # A size limit before unpacking (security audit 2026-12-28): a whole Bible's USFM is about 5-20 MB.
        z = zipfile.ZipFile(a.usfm)
        total = sum(i.file_size for i in z.infolist())
        if total > 500 * 2**20 or len(z.infolist()) > 5000:
            die(f"{a.usfm}: unpacks to {total / 2**20:.0f} MB in {len(z.infolist())} files: too large for a Bible, not imported")
        z.extractall(src)
        lang = a.lang or old["meta"]["lang"]
        cmd = [BSR, "import-usfm", src, "--lang", lang, "--out", os.path.join(tmp, "text.json")]
        if a.skip:
            cmd += ["--skip", a.skip]
        if a.drop_tag:
            cmd += ["--drop-tag", a.drop_tag]
        r = subprocess.run(cmd, capture_output=True, text=True)
        print(r.stdout.strip())
        if r.returncode:
            die(r.stderr.strip())
        got = json.load(open(os.path.join(tmp, "text.json"), encoding="utf-8"))
        # Front matter, introductions, glossaries etc. are not Bible text; any other unknown book is.
        PERIPHERAL = {"FRT", "INT", "BAK", "OTH", "GLO", "TDX", "NDX", "CNC", "XXA", "XXB", "XXC", "XXD", "XXE", "XXF", "XXG"}
        lost = [b for b in got["report"].get("unknown_books", []) if b not in PERIPHERAL]
        if lost:
            die(f"books in the source that the app doesn't know (their text would be lost): {lost}. "
                "Add them to app/js/books.js and rust/crates/bsr-core/src/books.rs first.")
        books = {b["id"]: b["chapters"] for b in got["content"]["books"]}
        names, src_order = usfm_names(src), source_order(src)

        # Book order: the old edition's, new books where the source has them.
        order = [b["id"] for b in old["content"]["books"] if b["id"] in books] if old else []
        for bid in [x for x in src_order if x in books]:
            if bid in order:
                continue
            prev = [x for x in src_order[:src_order.index(bid)] if x in order]
            order.insert(order.index(prev[-1]) + 1 if prev else 0, bid)
        # Apocrypha policy (publisher, 2026-12-17): apocryphal books form one separate block after Malachi.
        # The list lives in tools/check-apocrypha.py (one source); read it without running that script.
        chk = open(os.path.join(ROOT, "tools/check-apocrypha.py"), encoding="utf-8").read()
        APOCRYPHAL = ast.literal_eval(re.search(r"^APOCRYPHAL = (\{.*?\})", chk, re.M | re.S).group(1))
        canon = [b for b in order if b not in APOCRYPHAL]
        block = [b for b in order if b in APOCRYPHAL]
        if block:
            at = canon.index("MAL") + 1 if "MAL" in canon else len([b for b in canon if b not in NT])
            order = canon[:at] + block + canon[at:]
        old_books = {b["id"]: b for b in old["content"]["books"]} if old else {}
        dropped_books = [b for b in old_books if b not in books]
        out_books = []
        for bid in order:
            chs = books[bid]
            ob = old_books.get(bid, {})
            nb = {"id": bid}
            # Old books keep the old edition's naming (often none: the app names them in the reader's
            # language); only books new to this edition are named from the source.
            if ob.get("name"):
                nb["name"] = ob["name"]
            elif bid not in old_books and names.get(bid):
                nb["name"] = names[bid]
            if ob.get("section") or bid in APOCRYPHAL:
                nb["section"] = ob.get("section") or "apocrypha"
            # A book printed from a later chapter (old edition's "start"): leading empty chapters go.
            start = 1
            while len(chs) > 1 and not chs[0]:
                chs = chs[1:]
                start += 1
            if start > 1:
                nb["start"] = {"chapter": start}
            nb["chapters"] = chs
            out_books.append(nb)

        today = datetime.date.today().isoformat()
        if old:
            meta = {k: v for k, v in old["meta"].items() if k not in ("edits", "separation", "edition", "editions")}
            edition = int(old["meta"].get("edition", 1)) + 1
            m = re.search(r"\.org/(?:Scriptures/)?([\w-]+)_usfm\.zip$", a.usfm) or re.search(r"([\w-]+)_usfm\.zip$", os.path.basename(a.usfm))
            if a.source:
                meta["source"] = a.source
            elif m and "ebible.org" in meta.get("source", ""):
                meta["source"] = f"https://ebible.org/details.php?id={m.group(1)}"
            editions = list(old["meta"].get("editions") or [{"edition": edition - 1, "source": old["meta"].get("source", "")}])
        else:
            meta = {"id": a.id, "name": a.name, "abbr": a.abbr or a.id.upper(), "lang": a.lang, "dir": a.dir or "ltr",
                    "license": a.license, "source": a.source}
            if a.attribution:
                meta["attribution"] = a.attribution
            edition, editions = 1, []
        meta["modifications"] = LOCKED_MODS if a.lock_authentic else BASE_MODS
        meta["edition"] = edition
        editions.append({"edition": edition, "date": today, "source": meta.get("source", ""),
                         "reason": a.reason or ("first import" if edition == 1 else "")})
        meta["editions"] = editions
        if a.lock_authentic:
            meta["corrections"] = "authentic-only"
        if any(b.get("section") == "apocrypha" for b in out_books) and "apocrypha" not in (meta.get("sections") or {}):
            # The approved Apocrypha statement, as every other Bible with apocryphal books carries it.
            ref = json.load(open(os.path.join(DATA, "lxx.json"), encoding="utf-8"))["meta"]["sections"]["apocrypha"]
            meta.setdefault("sections", {})["apocrypha"] = ref
        data = {"meta": meta, "content": {"books": out_books}}

        # Notes and headings, as the old edition had them (all of them for a first import).
        def had(kind):
            if not old:
                return True
            bs = old["content"]["books"]
            if kind == "x":
                return any(len(f) > 3 and f[3] == "x" for b in bs for f in b.get("footnotes", []))
            if kind == "notes":
                return any(b.get("footnotes") for b in bs)
            return any(b.get("headings") for b in bs)
        report_notes = ""
        if had("notes") or had("headings"):
            probe = os.path.join(tmp, "data")
            os.makedirs(probe)
            json.dump(data, open(os.path.join(probe, f"{a.id}.json"), "w", encoding="utf-8"), ensure_ascii=False)
            cmd = [sys.executable, "-I", os.path.join(ROOT, "tools/add-notes.py"), a.id, "--usfm", a.usfm]
            if not had("x"):
                cmd.append("--no-xref")
            if not had("headings"):
                cmd.append("--no-headings")
            if a.drop_tag:
                cmd += ["--xref-tag", a.drop_tag]
            # add-notes.py writes data/ID.json relative to its working folder: run it in the staging
            # folder so the live data file is never touched before the archive step.
            r = subprocess.run(cmd, capture_output=True, text=True, cwd=tmp)
            report_notes = (r.stdout + r.stderr).strip()
            if r.returncode:
                die("add-notes.py failed:\n" + report_notes)
            data = json.load(open(os.path.join(probe, f"{a.id}.json"), encoding="utf-8"))

        qere = (0, [])
        if a.read_forms_from:
            qere = add_read_forms(data, a.read_forms_from)
            print(f"read forms added as notes: {qere[0]}; not matched: {len(qere[1])}")
            for line in qere[1][:20]:
                print("  not matched:", line)
        to_review = review(data, old["meta"].get("edits") or []) if old else []
        if old:
            # The old edition's "Changes" note, without its sentences about corrections: the new edition
            # has none until the publisher makes and reviews them.
            m = old["meta"].get("modifications", BASE_MODS)
            m = re.sub(r" The publisher made [^.]*? corrections? to the source text;.*?verified from\.", "", m)
            m = m.replace("; wording unchanged except for the corrections noted below.", "; wording unchanged.")
            data["meta"]["modifications"] = m
        if qere[0] and QERE_SENTENCE not in data["meta"]["modifications"]:
            data["meta"]["modifications"] = (data["meta"]["modifications"] + " " + QERE_SENTENCE).strip()
        if old and old["meta"].get("context") and "context" not in data["meta"]:
            data["meta"]["context"] = old["meta"]["context"]

        verses = sum(1 for b in out_books for ch in b["chapters"] for t in ch if t)
        report = {
            "id": a.id, "edition": edition, "date": today, "source_zip": os.path.basename(a.usfm),
            "source_zip_sha256": sha256(a.usfm), "source": meta.get("source"), "reason": a.reason,
            "books": len(out_books), "verses": verses,
            "new_books": [b for b in order if b not in old_books] if old else order,
            "books_not_in_new_source": dropped_books,
            "chapter_openings_put_in_verse_1": got["report"]["opening"],
            "chapter_openings_skipped": got["report"]["skipped"],
            "dropped_by_tag": got["report"]["dropped"], "not_bible_text": got["report"].get("unknown_books", []), "unknown_markers": got["report"]["unknown_markers"],
            "corrections_applied": 0, "earlier_corrections_to_review": to_review,
            "notes_and_headings": report_notes,
            "read_forms_added": qere[0], "read_forms_not_matched": qere[1],
            # Listed, never removed (the wording is the source's): characters that aren't text.
            "control_characters": [f"{b['id']} {ci}:{vi} U+{ord(ch):04X}" for b in out_books
                                   for ci, chap in enumerate(b["chapters"], 1) for vi, t in enumerate(chap, 1)
                                   for ch in t if re.match(r"[\x00-\x08\x0b-\x1f\x7f-\x9f]", ch)],
        }
        print(f"{a.id} edition {edition}: {len(out_books)} books, {verses} verses; "
              f"{len(report['chapter_openings_put_in_verse_1'])} chapter openings; "
              f"corrections applied: none; earlier corrections listed for review: {len(to_review)}")
        if report["control_characters"]:
            print(f"  {len(report['control_characters'])} control character(s) in the source text, kept as published "
                  f"(listed in the report): {', '.join(report['control_characters'][:5])}")
        for st in sorted({i["status"] for i in to_review}):
            print(f"  {sum(1 for i in to_review if i['status'] == st):4}  {st}")
        if a.dry_run:
            out = os.path.join(os.environ.get("BSR_SCRATCH") or tempfile.gettempdir(), f"new-import-{a.id}-dry.json")
            json.dump({"data": data, "report": report}, open(out, "w", encoding="utf-8"), ensure_ascii=False)
            print(f"dry run: nothing changed; result in {os.path.abspath(out)}")
            return

        # Archive the old edition (data + signed files) before writing the new one.
        if old:
            dest = os.path.join(ARCHIVE, "archived-translations", a.id, f"edition-{edition - 1}")
            files = [path] + glob.glob(os.path.join(ROOT, f"dist/bibles/bible-*-{a.id}.bsr")) + \
                [p for p in (os.path.join(ROOT, f"app/library/{a.id}.bsr"), os.path.join(ROOT, f"library-reserved/{a.id}.bsr")) if os.path.exists(p)]
            if os.path.exists(dest) and a.already_archived:
                # The archive must hold this edition whole and undamaged before the data is replaced
                # (security audit 2026-12-28): the data and every signed file that exists are listed
                # with matching checksums, and each archived copy is read and checked against its line.
                kept = {}
                for l in open(os.path.join(dest, "SHA256SUMS")).read().splitlines():
                    if l:
                        h, n = l.split("  ", 1)
                        kept[n] = h
                for f in files:
                    rel = os.path.relpath(f, ROOT).replace("/", "__")
                    if rel not in kept:
                        die(f"{dest}: {f} isn't in the archive's SHA256SUMS: the archive is incomplete")
                    if sha256(f) != kept[rel]:
                        what = "the current data" if f == path else f
                        die(f"{dest}: its copy of {f} doesn't match {what}: not the same edition")
                for rel, h in kept.items():
                    copy = os.path.join(dest, rel)
                    if os.path.basename(rel) != rel or not os.path.isfile(copy):
                        die(f"{dest}: {rel} is listed in SHA256SUMS but missing from the archive")
                    if sha256(copy) != h:
                        die(f"{dest}: the archived {rel} is damaged (checksum doesn't match SHA256SUMS)")
                print(f"edition {edition - 1} already archived in {dest} (checksum matches)")
            elif os.path.exists(dest):
                die(f"{dest} exists already: this edition was archived before")
            else:
                os.makedirs(dest)
                sums = []
                for f in files:
                    rel = os.path.relpath(f, ROOT).replace("/", "__")
                    sha = sha256(f)   # once per file (efficiency audit 2026-12-28), then the copy is checked
                    shutil.copy2(f, os.path.join(dest, rel))
                    if sha != sha256(os.path.join(dest, rel)):
                        die(f"archive copy of {f} doesn't match")
                    sums.append(f"{sha}  {rel}")
                open(os.path.join(dest, "SHA256SUMS"), "w").write("\n".join(sums) + "\n")
                json.dump(report, open(os.path.join(dest, f"new-import-report-edition-{edition}.json"), "w", encoding="utf-8"),
                          ensure_ascii=False, indent=1)
                print(f"archived edition {edition - 1}: {dest} ({len(files)} files, checksums match)")
        json.dump(data, open(path, "w", encoding="utf-8"), ensure_ascii=False)
        rep_dir = os.path.join(ARCHIVE, "archived-translations", a.id)
        os.makedirs(rep_dir, exist_ok=True)
        json.dump(report, open(os.path.join(rep_dir, f"new-import-report-edition-{edition}.json"), "w", encoding="utf-8"),
                  ensure_ascii=False, indent=1)
        print(f"wrote {path} (edition {edition}). Not signed: the publisher signs it.")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
