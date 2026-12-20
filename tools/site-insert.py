#!/usr/bin/env python3
"""Put the 0.3.17 site additions into one language's pages (run again to replace them).

    tools/site-insert.py LANG FILE.txt

FILE.txt has two sections, "=== apocrypha" (the Bibles page section, from <h2 id="apocrypha">)
and "=== links_note" (the corrections page note, <p class="note" id="links-note">). The section
goes just before <h2 id="limits"> on bibles.html; the note just before {{corrections}}.
English: Docs/site-translation-bundles/0.3.17-delta/en.txt (LANG en).
"""
import os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
lang, src = sys.argv[1], sys.argv[2]
parts = re.split(r"^=== (\S+)\n", open(src, encoding="utf-8").read(), flags=re.M)
sec = {k: v.strip() + "\n" for k, v in zip(parts[1::2], parts[2::2])}
if set(sec) != {"apocrypha", "links_note"}:
    sys.exit(f"{src}: expected sections apocrypha and links_note, found {sorted(sec)}")
if not sec["apocrypha"].startswith('<h2 id="apocrypha">') or not sec["links_note"].startswith('<p class="note" id="links-note">'):
    sys.exit(f"{src}: a section doesn't start with its anchor")
d = os.path.join(ROOT, "site", "pages", *([] if lang == "en" else [lang]))


def edit(page, fn):
    p = os.path.join(d, page)
    s = open(p, encoding="utf-8").read()
    t = fn(s)
    if t != s:
        open(p, "w", encoding="utf-8").write(t)


def bibles(s):
    s = re.sub(r'<h2 id="apocrypha">.*?(?=<h2 id="limits">)', "", s, flags=re.S)
    if s.count('<h2 id="limits">') != 1:
        sys.exit(f"{lang}/bibles.html: no single <h2 id=\"limits\">")
    return s.replace('<h2 id="limits">', sec["apocrypha"] + "\n" + '<h2 id="limits">')


def corrections(s):
    s = re.sub(r'<p class="note" id="links-note">.*?</p>\n', "", s, flags=re.S)
    if s.count("{{corrections}}") != 1:
        sys.exit(f"{lang}/corrections.html: no single {{{{corrections}}}}")
    return s.replace("{{corrections}}", sec["links_note"] + "{{corrections}}")


edit("bibles.html", bibles)
edit("corrections.html", corrections)
print(f"{lang}: Apocrypha section and links note in place")
