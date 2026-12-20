#!/usr/bin/env python3
"""split.py LANG BUNDLE... : write site/i18n/LANG.json, site/pages/LANG/*.html and the LIMITS notice.

Bundle sections start with a line "=== NAME" (i18n, limits, or a page file name).
In a page, a line "[[VERSE]]" stands for the English page's next verse blockquote and "[[MUTED]]"
for its next "…" (Book c:v, BSB) line; tools/site-quotes.py then puts in the language's verses.
"""
import json, os, re, subprocess, sys

ROOT = os.path.expanduser("~/Projects/Bible-Speed-Reader/build-files")
lang, bundles = sys.argv[1], sys.argv[2:]
text = "".join(open(b, encoding="utf-8").read() for b in bundles)
parts = re.split(r"^=== (\S+)\n", text, flags=re.M)
sections = dict(zip(parts[1::2], parts[2::2]))
BLOCK = re.compile(r'<blockquote class="verse">.*?</blockquote>', re.S)
MUTED = re.compile(r'<p class="muted">“.*?” \(.*?\)</p>')
os.makedirs(f"{ROOT}/site/pages/{lang}", exist_ok=True)
pages = []
for name, body in sections.items():
    body = body.rstrip("\n") + "\n"
    if name == "i18n":
        j = json.loads(body)
        open(f"{ROOT}/site/i18n/{lang}.json", "w", encoding="utf-8").write(json.dumps(j, ensure_ascii=False, indent=2) + "\n")
    elif name == "limits":
        f = f"{ROOT}/app/js/limits.js"
        s = open(f, encoding="utf-8").read()
        line = f'  "{lang}": {json.dumps(body.strip(), ensure_ascii=False)},\n'
        s = re.sub(rf'^  "{lang}": .*\n', "", s, flags=re.M)
        s = s.replace("\n};\nconst RTL", ",\n" + line.rstrip(",\n") + "\n};\nconst RTL", 1) if False else s
        # insert before the closing brace of LIMITS
        i = s.index("\n};\nconst RTL")
        prev = s[:i].rstrip()
        if not prev.endswith(","):
            prev += ","
        s = prev + "\n" + line.rstrip(",\n") + s[i:]
        open(f, "w", encoding="utf-8").write(s)
    else:
        english = open(f"{ROOT}/site/pages/{name}", encoding="utf-8").read()
        blocks, muted = iter(BLOCK.findall(english)), iter(MUTED.findall(english))
        body = re.sub(r"^\[\[VERSE\]\]$", lambda _: next(blocks), body, flags=re.M)
        body = re.sub(r"^(\s*)\[\[MUTED\]\]$", lambda m: m.group(1) + next(muted), body, flags=re.M)
        open(f"{ROOT}/site/pages/{lang}/{name}", "w", encoding="utf-8").write(body)
        pages.append(name)
if pages:
    subprocess.run([sys.executable, f"{ROOT}/tools/site-quotes.py", lang, *pages], check=True)
print("wrote", sorted(sections))
