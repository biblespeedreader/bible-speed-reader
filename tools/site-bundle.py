#!/usr/bin/env python3
"""site-bundle.py OUTDIR : write the English site as translation bundles OUTDIR/en-{a,b,c}.txt.

The opposite of tools/site-split.py. Sections start with "=== NAME" (i18n, limits, or a page).
Each verse blockquote becomes a line "[[VERSE]]" and each muted “…” (Book c:v, BSB) line becomes
"[[MUTED]]" (keeping its indent): site-split.py puts the English ones back and site-quotes.py then
fills in the new language's own verses. Translate everything else; keep the {{values}}, ids,
hrefs, the "<!-- title: … | nav: KEY | description: … -->" layout (translate title and description,
keep nav) and the app's menu names in English.
"""
import json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GROUPS = {
    "a": ["i18n", "limits", "index.html", "download.html", "access.html", "source.html", "request.html",
          "request-error.html", "thanks.html", "404.html"],
    "b": ["reading.html", "security.html", "editions.html", "mission.html"],
    "c": ["bibles.html", "authentic.html", "corrections.html", "bsb.html", "tools.html"],
}
BLOCK = re.compile(r'<blockquote class="verse">.*?</blockquote>', re.S)
MUTED = re.compile(r'<p class="muted">“.*?” \(.*?\)</p>')


def section(name):
    if name == "i18n":
        return open(f"{ROOT}/site/i18n/en.json", encoding="utf-8").read()
    if name == "limits":
        s = open(f"{ROOT}/app/js/limits.js", encoding="utf-8").read()
        return json.loads(re.search(r'^  "en": (".*"),?$', s, re.M).group(1)) + "\n"
    page = open(f"{ROOT}/site/pages/{name}", encoding="utf-8").read()
    return MUTED.sub("[[MUTED]]", BLOCK.sub("[[VERSE]]", page))


def main(out):
    pages = sorted(f for f in os.listdir(f"{ROOT}/site/pages") if f.endswith(".html"))
    listed = [n for g in GROUPS.values() for n in g if n.endswith(".html")]
    missing = sorted(set(pages) - set(listed))
    if missing:
        sys.exit(f"pages not in any bundle group: {missing}")
    os.makedirs(out, exist_ok=True)
    for g, names in GROUPS.items():
        text = "".join(f"=== {n}\n{section(n).rstrip(chr(10))}\n" for n in names)
        open(f"{out}/en-{g}.txt", "w", encoding="utf-8").write(text)
        print(f"{out}/en-{g}.txt: {len(text):,} characters")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
