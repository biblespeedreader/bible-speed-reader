#!/usr/bin/env python3
"""Change the number of voice languages in the site's "22 English voices (…), plus voices in N more
languages" sentence, in every site language, in whatever digits that language writes it with.

    FROM=31 TO=32 python3 -I tools/site-voice-count.py FILE...

Only a number written after "22" on the same line (within 250 characters) is changed, so other
numbers are left alone. Run it on the pages (site/pages/reading.html, site/pages/*/reading.html)
and on the translation sources (Docs/site-translation-bundles/*-[abc].txt, segments/*.txt,
en-source-*/), so a later re-apply of a translation doesn't put the old number back.
"""
import os
import re
import sys

FROM, TO = os.environ["FROM"], os.environ["TO"]
if not (FROM.isdigit() and TO.isdigit() and len(FROM) == len(TO) == 2):
    sys.exit("FROM and TO must be two-digit numbers")
# ASCII digits and each native script's 0-9 (Arabic, Persian, Devanagari, Bengali, Gurmukhi,
# Gujarati, Odia, Tamil, Telugu, Kannada, Malayalam, Myanmar, Thai).
SCRIPTS = ["0123456789"] + ["".join(chr(z + i) for i in range(10)) for z in
                            (0x660, 0x6F0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66, 0x1040, 0xE50)]
pats = []
for d in SCRIPTS:
    say = lambda n: "".join(d[int(c)] for c in n)
    pats.append((re.compile(rf"(?<![{d}])({say('22')}(?![{d}])[^\n]{{0,250}}?)(?<![{d}]){say(FROM)}(?![{d}])"), say(TO)))
changed = 0
for f in sys.argv[1:]:
    s = open(f, encoding="utf-8").read()
    t = s
    for p, new in pats:
        t = p.sub(lambda m: m.group(1) + new, t)
    if t != s:
        open(f, "w", encoding="utf-8").write(t)
        changed += 1
        lines = sum(1 for a, b in zip(s.split("\n"), t.split("\n")) if a != b)
        if lines != 1:
            print(f"note: {f}: {lines} lines changed")
print(f"{changed} files changed")
