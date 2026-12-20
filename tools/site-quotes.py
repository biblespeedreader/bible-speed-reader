#!/usr/bin/env python3
"""Fill in the Bible verses quoted on a translated site page, word for word from that language's Bible.

    tools/site-quotes.py LANG [PAGE.html ...]

A translated page (site/pages/LANG/*.html) keeps the English page's quotes where it is written:
each <blockquote class="verse"> and the "…" (Matthew 10:8, BSB) line. This replaces each one, in
order, with the same verses from the language's Bible (app/js/start-bible.js first, then its other
Bibles), and the reference in that Bible's own book names. Nobody types Scripture. Where none of
the language's Bibles has the verse (a New Testament only), the English quote stays as it is.
"""
import html
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGES = os.path.join(ROOT, "site", "pages")

START = json.loads(re.search(r"START_BIBLE = (\{.*?\});", open(os.path.join(ROOT, "app/js/start-bible.js"), encoding="utf-8").read(), re.S).group(1))
PACKAGES = list({p["id"]: p for d in ("app/library", "library-reserved")
                 for p in json.load(open(os.path.join(ROOT, d, "index.json"), encoding="utf-8"))["packages"]}.values())
_data = {}


def bible(pid):
    if pid not in _data:
        d = json.load(open(os.path.join(ROOT, "data", pid + ".json"), encoding="utf-8"))
        # The name without its English label: "圣经 和合本 (Chinese Union Version, simplified)" → "圣经 和合本".
        _data[pid] = (re.sub(r" \([\x20-\x7e]+\)$", "", d["meta"]["name"]), {b["id"]: b for g in d["content"].values() for b in g})
    return _data[pid]


# English book names (as the English pages write them) → book codes.
_books = open(os.path.join(ROOT, "app/js/books.js"), encoding="utf-8").read()
ENGLISH = {name: code for code, name in re.findall(r"\['([1-4A-Z]{3})', '([^']+)'", _books)}
ENGLISH.update({"Psalm": "PSA"})
NAME = {code: name for name, code in ENGLISH.items() if name != "Psalm"}

# Quotation marks for a verse inside a sentence.
MARKS = {"de": "„“", "cs": "„“", "sk": "„“", "hr": "„“", "sr": "„“", "et": "„“", "da": "»«", "pl": "„”",
         "hu": "„”", "ru": "«»", "uk": "«»", "es": "«»", "it": "«»", "fr": "«»", 
 "fi": "””", "sv": "””", "tr": "“”", "nl": "‘’", "ja": "「」"}
BLOCK = re.compile(r'<blockquote class="verse">\s*(.*?)\s*<cite>(.*?)</cite>\s*</blockquote>', re.S)
INLINE = re.compile(r'<p class="muted">“(.*?)” \((.*?)\)</p>')
REF = re.compile(r"^(.+?) (\d+):(\d+)(?:[–-](\d+))?,? \(?([A-Z0-9]+)\)?$")


OPENERS = "“„«「『‘‚‹"
CLOSERS = "”“»」』’‘›"


def wrap(text, o, c):
    """Put the verse in quotation marks. If the verse itself opens a quotation that it doesn't
    close (the speech goes on into the next verse), its own mark stands for ours, so there is
    no doubled mark and the verse's text is left exactly as it is."""
    if text[:1] in OPENERS and sum(text.count(ch) for ch in CLOSERS if ch != text[0]) == 0:
        return f"{text}{c}"
    return f"{o}{text}{c}"


def ref_of(cite):
    m = REF.match(html.unescape(cite).strip())
    if not m or m.group(1) not in ENGLISH:
        sys.exit(f"can't read the reference {cite!r}")
    first = int(m.group(3))
    return ENGLISH[m.group(1)], int(m.group(2)), first, int(m.group(4) or first)


def verses(lang, book, ch, v1, v2):
    """(text, cite) from the first of the language's Bibles that has every verse, else None."""
    ids = [START[lang]] if lang in START else []
    ids += [p["id"] for p in PACKAGES if p["lang"] == lang and p["id"] not in ids]
    for pid in ids:
        if not os.path.exists(os.path.join(ROOT, "data", pid + ".json")):
            continue
        name, books = bible(pid)
        b = books.get(book)
        if not b or ch > len(b["chapters"]) or v2 > len(b["chapters"][ch - 1]):
            continue
        text = " ".join(b["chapters"][ch - 1][v - 1] for v in range(v1, v2 + 1)).strip()
        if not text:
            continue
        nums = f"{ch}:{v1}" + (f"–{v2}" if v2 != v1 else "")
        return text, f"{b.get('name') or NAME[book]} {nums}", name
    return None


def fill(lang, fn):
    english = open(os.path.join(PAGES, fn), encoding="utf-8").read()
    path = os.path.join(PAGES, lang, fn)
    page = open(path, encoding="utf-8").read()
    for pat, kind in ((BLOCK, "block"), (INLINE, "inline")):
        want = pat.findall(english)
        found = list(pat.finditer(page))
        if len(want) != len(found):
            sys.exit(f"{lang}/{fn}: {len(found)} {kind} quotes, the English page has {len(want)}")
        for (etext, ecite), m in reversed(list(zip(want, found))):
            got = verses(lang, *ref_of(ecite))
            if not got:
                # Keep the English quote word for word.
                orig = next(x for x in pat.finditer(english) if x.group(1) == etext).group(0)
                page = page[:m.start()] + orig + page[m.end():]
                print(f"  {lang}/{fn}: kept the English quote ({html.unescape(ecite)}): no {lang} Bible has it")
                continue
            text, ref, name = got
            dots = "…" if etext.lstrip().startswith("…") else ""
            body = dots + html.escape(text, quote=False)
            if kind == "block":
                new = f'<blockquote class="verse">\n  {body}\n  <cite>{html.escape(ref)} ({html.escape(name)})</cite>\n</blockquote>'
            else:
                new = f'<p class="muted">{wrap(body, "“", "”")} ({html.escape(ref)}, {html.escape(name)})</p>'
            page = page[:m.start()] + new + page[m.end():]
    # A verse quoted inside a sentence: ⟦John 3:16⟧ becomes the whole verse in quotation marks,
    # with its reference.
    def inline(m):
        got = verses(lang, *ref_of(m.group(1) + " (BSB)"))
        if not got:
            sys.exit(f"{lang}/{fn}: no {lang} Bible has {m.group(1)}")
        text, ref, _ = got
        o, c = MARKS.get(lang, "“”")
        return f"{wrap(html.escape(text, quote=False), o, c)} ({html.escape(ref)})"
    page = re.sub(r"⟦(.+?)⟧", inline, page)
    open(path, "w", encoding="utf-8").write(page)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    lang = sys.argv[1]
    pages = sys.argv[2:] or sorted(f for f in os.listdir(os.path.join(PAGES, lang)) if f.endswith(".html"))
    for fn in pages:
        fill(lang, fn)
    print(f"Filled the quotes in {len(pages)} {lang} pages.")
