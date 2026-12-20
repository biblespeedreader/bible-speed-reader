#!/usr/bin/env python3
"""Bring a translated site up to date with the English changes of 2026-12-13/14 (build 0.3.16).

    tools/site-delta.py extract OUT.txt        write the English pieces to translate
    tools/site-delta.py apply LANG FILE.txt    put a language's translated pieces in place

FILE.txt has the same sections as OUT.txt ("=== NAME" lines), translated. Each piece replaces the
matching place on the language's pages (found by the page's anchors, which translations keep), or
the matching words in site/i18n/LANG.json. Verse quotes are copied in English and then replaced,
word for word, from the language's own Bible by tools/site-quotes.py.
"""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGES = os.path.join(ROOT, "site", "pages")


def read(lang, page):
    return open(os.path.join(PAGES, *([lang] if lang != "en" else []), page), encoding="utf-8").read()


def lines_of(text):
    return text.split("\n")


# ---- where each piece sits: functions (lines) -> (start, end) line indexes, end exclusive

def line_with(marker):
    def find(ls):
        i = next(k for k, l in enumerate(ls) if marker in l)
        return i, i + 1
    return find


def block(start_marker, stop_marker):
    """From the line with start_marker up to (not including) the line with stop_marker, minus trailing blanks."""
    def find(ls):
        i = next(k for k, l in enumerate(ls) if start_marker in l)
        j = next(k for k in range(i + 1, len(ls)) if stop_marker in ls[k])
        while j > i + 1 and not ls[j - 1].strip():
            j -= 1
        return i, j
    return find


def line_and_next(marker):
    def find(ls):
        i = next(k for k, l in enumerate(ls) if marker in l)
        j = i + 1
        while not ls[j].strip():
            j += 1
        return i, j + 1
    return find


def to_end(marker):
    def find(ls):
        i = next(k for k, l in enumerate(ls) if marker in l)
        j = len(ls)
        while j > i + 1 and not ls[j - 1].strip():
            j -= 1
        return i, j
    return find


def nth_li_like_english(page, english_marker):
    """The <li> at the same position (counting <li> lines) as the English one with the marker; to its </li>."""
    eng = lines_of(read("en", page))
    ei = next(k for k, l in enumerate(eng) if english_marker in l)
    n = sum(1 for l in eng[:ei] if l.lstrip().startswith("<li"))
    def find(ls):
        idx = [k for k, l in enumerate(ls) if l.lstrip().startswith("<li")]
        i = idx[n]
        j = i
        while "</li>" not in ls[j]:
            j += 1
        return i, j + 1
    return find


# name: (page, finder, replace-whole-lines?)
PIECES = {
    "tools-braille-card": ("tools.html", line_with('class="card" href="#braille"')),
    "tools-live-card": ("tools.html", line_with('class="card" href="#live"')),
    "tools-braille-section": ("tools.html", block('<h2 id="braille">', '<h2 id="tails">')),
    "tools-tails-languages": ("tools.html", line_with("Persistent/bible-speed-reader</code>")),
    "tools-live-intro": ("tools.html", line_and_next('<h2 id="live">')),
    "tools-live-keyboard": ("tools.html", line_with("{{bible_count}}")),
    "mission-more-languages": ("mission.html", nth_li_like_english("mission.html", "{{language_count}}")),
    "mission-read-the-bible": ("mission.html", nth_li_like_english("mission.html", "<li><strong>Read the Bible.")),
    "mission-thanks-and-giving": ("mission.html", to_end('<h2 id="thanks">')),
    "bsb-title": ("bsb.html", line_and_next("<!-- title:")),
    "corrections-intro": ("corrections.html", line_with("<p>")),
}
I18N = [("platforms", "windows", "steps"), ("platforms", "tails", "req"), ("platforms", "live", "title"),
        ("platforms", "live", "req"), ("platforms", "live", "files"), ("platforms", "bibles"), ("platforms", "torrents")]


def get(d, path):
    for k in path:
        d = d[k]
    return d


def english_pieces():
    out = {}
    for name, (page, find) in PIECES.items():
        ls = lines_of(read("en", page))
        i, j = find(ls)
        out[name] = "\n".join(ls[i:j])
    dl = lines_of(read("en", "download.html"))
    i = next(k for k, l in enumerate(dl) if 'id="mismatch"' in l)
    j = i
    while dl[j].strip():
        j += 1
    out["download-mismatch"] = "\n".join(dl[i:j])
    acc = read("en", "access.html")
    out["access-mismatch-sentence"] = re.search(r" If a checksum doesn't match, first delete.*?</a>\)\.", acc).group(0).strip()
    en = json.load(open(os.path.join(ROOT, "site/i18n/en.json"), encoding="utf-8"))
    out["i18n"] = json.dumps({".".join(p): get(en, p) for p in I18N}, ensure_ascii=False, indent=1)
    return out


def extract(path):
    with open(path, "w", encoding="utf-8") as f:
        for name, text in english_pieces().items():
            f.write(f"=== {name}\n{text}\n")


def parse(path):
    parts = re.split(r"^=== (\S+)\n", open(path, encoding="utf-8").read(), flags=re.M)
    return {k: v.rstrip("\n") for k, v in zip(parts[1::2], parts[2::2])}


def apply(lang, path):
    tr = parse(path)
    missing = set(english_pieces()) - set(tr)
    if missing:
        sys.exit(f"{path}: missing pieces {sorted(missing)}")
    touched = set()
    # Replace from the end of each page backwards, so earlier line numbers stay right.
    by_page = {}
    for name, (page, find) in PIECES.items():
        by_page.setdefault(page, []).append(name)
    for page, names in by_page.items():
        p = os.path.join(PAGES, lang, page)
        ls = lines_of(open(p, encoding="utf-8").read())
        spans = sorted(((PIECES[n][1](ls), n) for n in names), reverse=True)
        for (i, j), n in spans:
            ls[i:j] = tr[n].split("\n")
        open(p, "w", encoding="utf-8").write("\n".join(ls))
        touched.add(page)
    # download: the mismatch section goes before the heading that follows it in English.
    p = os.path.join(PAGES, lang, "download.html")
    t = open(p, encoding="utf-8").read()
    if 'id="mismatch"' not in t:
        eng = read("en", "download.html")
        k = eng[:eng.index('id="mismatch"')].count("<h3")  # h3s before it
        pos = [m.start() for m in re.finditer(r"<h3[ >]", t)][k]
        t = t[:pos] + tr["download-mismatch"] + "\n\n" + t[pos:]
        open(p, "w", encoding="utf-8").write(t)
    # access: the sentence goes at the end of the paragraph with the publisher key.
    p = os.path.join(PAGES, lang, "access.html")
    t = open(p, encoding="utf-8").read()
    if "download.html#mismatch" not in t:
        i = t.index("{{publisher_fp}}")
        j = t.index("</p>", i)
        t = t[:j].rstrip() + " " + tr["access-mismatch-sentence"] + t[j:]
        open(p, "w", encoding="utf-8").write(t)
    # i18n
    f = os.path.join(ROOT, "site/i18n", f"{lang}.json")
    d = json.load(open(f, encoding="utf-8"))
    for key, value in json.loads(tr["i18n"]).items():
        path = key.split(".")
        node = d
        for k in path[:-1]:
            node = node.setdefault(k, {})
        node[path[-1]] = value
    open(f, "w", encoding="utf-8").write(json.dumps(d, ensure_ascii=False, indent=2) + "\n")
    subprocess.run([sys.executable, "-I", os.path.join(ROOT, "tools/site-quotes.py"), lang, "mission.html", "tools.html", "bsb.html"], check=True)
    print(f"{lang}: updated")


if __name__ == "__main__":
    if sys.argv[1:2] == ["extract"]:
        extract(sys.argv[2])
    elif sys.argv[1:2] == ["apply"]:
        apply(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
