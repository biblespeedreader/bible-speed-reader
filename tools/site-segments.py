#!/usr/bin/env python3
"""Translate the site as a plain list of sentences, instead of whole pages.

    tools/site-segments.py extract EN_DIR OUT.txt
        EN_DIR holds the English bundles en-{a,b,c}.txt (tools/site-bundle.py). Writes every piece of
        text to translate once ("ID<TAB>English"), with no page markup around it.
    tools/site-segments.py apply EN_DIR LANG SEGMENTS.txt OUT_DIR [--split]
        SEGMENTS.txt: the same lines, translated ("ID translation", a TAB or space after the ID; lines starting # are ignored).
        Rebuilds OUT_DIR/LANG-{a,b,c}.txt from the English bundles, checks every translation kept its
        tags, links, {values}, {{values}} and <!--site--> markers, and with --split runs
        tools/site-split.py (which writes the pages and fills in the verses).

A piece is a run of text with its inline tags (a, strong, em, code, span, ...) between block tags,
an alt= or placeholder= value, a page's title and description, or a text value of the site words
(i18n). <pre> blocks, [[VERSE]] and [[MUTED]] lines and {{values}} stay as they are. In a piece,
a line break is written \\n. The ID "name" is the language's own name for itself.
"""
import hashlib, json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GROUPS = "abc"
INLINE = {"a", "strong", "em", "code", "span", "br", "b", "i", "small", "abbr", "kbd", "sup", "sub"}
TOKEN = re.compile(r"(<!--.*?-->|<[^>]+>)", re.S)
HEAD = re.compile(r"^<!-- title: (.*?) \| nav: (\S+) \| description: (.*?) -->$", re.M)
ATTR = re.compile(r'\b(alt|placeholder)="([^"]*)"')
LETTER = re.compile(r"[^\W\d_]", re.U)


def sid(text):
    return hashlib.sha1(text.encode()).hexdigest()[:7]


def esc(s):
    return s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n")


def unesc(s):
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t", "\\": "\\"}.get(m.group(1), m.group(0)), s)


def has_text(run):
    t = TOKEN.sub("", run)
    t = re.sub(r"\{\{[^}]*\}\}|\[\[[A-Z]+\]\]|\{\w+\}", "", t)
    return bool(LETTER.search(t))


def html(text, tr):
    """Each translatable piece of an HTML fragment passed through tr(english) -> text."""
    text = HEAD.sub(lambda m: f"<!-- title: {tr(m.group(1))} | nav: {m.group(2)} | description: {tr(m.group(3))} -->", text)
    out, run, in_pre = [], [], False

    def flush():
        s = "".join(run)
        run.clear()
        if not has_text(s) or in_pre:
            out.append(s)
            return
        a, b = len(s) - len(s.lstrip()), len(s.rstrip())
        out.append(s[:a] + tr(s[a:b]) + s[b:])

    for tok in TOKEN.split(text):
        if not tok:
            continue
        if tok.startswith("<!--"):
            if HEAD.match(tok) or tok.startswith("<!-- title:"):
                flush(); out.append(tok)
            else:
                run.append(tok)          # <!--onion--> etc. travel with their sentence
            continue
        if tok.startswith("<"):
            name = re.match(r"</?([a-zA-Z0-9]+)", tok)
            name = name.group(1).lower() if name else ""
            if name in INLINE and not in_pre:
                run.append(ATTR.sub(lambda m: f'{m.group(1)}="{tr(m.group(2))}"', tok))
                continue
            flush()
            if name == "pre":
                in_pre = not tok.startswith("</")
            out.append(ATTR.sub(lambda m: f'{m.group(1)}="{tr(m.group(2))}"', tok))
            continue
        # [[VERSE]] / [[MUTED]] lines are blocks of their own
        parts = re.split(r"(^[ \t]*\[\[[A-Z]+\]\][ \t]*$)", tok, flags=re.M)
        for p in parts:
            if re.fullmatch(r"[ \t]*\[\[[A-Z]+\]\][ \t]*", p):
                flush(); out.append(p)
            elif in_pre:
                out.append(p)
            else:
                run.append(p)
    flush()
    return "".join(out)


def json_walk(v, tr, path=()):
    if isinstance(v, dict):
        return {k: json_walk(x, tr, path + (k,)) for k, x in v.items()}
    if isinstance(v, list):
        return [json_walk(x, tr, path + (str(i),)) for i, x in enumerate(v)]
    if not isinstance(v, str) or path in (("_comment",), ("dir",)):
        return v
    if path == ("name",):
        return tr.name()
    return html(v, tr) if "<" in v else (tr(v) if has_text(v) else v)


def sections(path):
    parts = re.split(r"^=== (\S+)\n", open(path, encoding="utf-8").read(), flags=re.M)
    return list(zip(parts[1::2], parts[2::2]))


def walk_all(en_dir, tr):
    """Every bundle with tr applied: {group: text}."""
    out = {}
    for g in GROUPS:
        chunks = []
        for name, body in sections(os.path.join(en_dir, f"en-{g}.txt")):
            if name == "i18n":
                body = json.dumps(json_walk(json.loads(body), tr), ensure_ascii=False, indent=2) + "\n"
            elif name == "limits":
                body = tr(body.strip()) + "\n"
            else:
                body = html(body, tr)
            chunks.append(f"=== {name}\n{body}")
        out[g] = "".join(chunks)
    return out


class Collect:
    def __init__(self):
        self.seen = {}

    def __call__(self, s):
        self.seen.setdefault(sid(s), s)
        return s

    def name(self):
        return "English"


def marks(s):
    """What a translation must keep: tags (links with their href), comments and {values}."""
    tags = [re.sub(r'\s+(alt|placeholder|title)="[^"]*"', "", t) for t in re.findall(r"<[^>]+>", re.sub(r"<!--.*?-->", "", s, flags=re.S))]
    return sorted(tags + re.findall(r"<!--.*?-->", s, re.S) + re.findall(r"\{\{[^}]*\}\}|\{\w+\}", s))


def main():
    a = sys.argv[1:]
    if len(a) == 3 and a[0] == "extract":
        c = Collect()
        walk_all(a[1], c)
        with open(a[2], "w", encoding="utf-8") as f:
            f.write("# Translate the text after each TAB; keep the ID, tags, {values} and <!--markers-->.\n")
            f.write("name\tEnglish\n")
            for k, s in c.seen.items():
                f.write(f"{k}\t{esc(s)}\n")
        print(f"{len(c.seen)} pieces, {sum(len(s) for s in c.seen.values())} characters → {a[2]}")
        return
    if len(a) in (5, 6) and a[0] == "apply":
        en_dir, lang, segf, out_dir = a[1:5]
        c = Collect()
        walk_all(en_dir, c)
        t, errs = {}, []
        for n, line in enumerate(open(segf, encoding="utf-8"), 1):
            line = line.rstrip("\n")
            if not line.strip() or line.startswith("#"):
                continue
            m = re.match(r"(\S+)[\t ]+(.*)$", line)
            if not m:
                errs.append(f"line {n}: no text after the ID"); continue
            k, v = m.groups()
            t[k] = unesc(v)
        missing = [k for k in c.seen if k not in t] + ([] if "name" in t else ["name"])
        unknown = [k for k in t if k not in c.seen and k != "name"]
        for k, en in c.seen.items():
            if k in t and marks(en) != marks(t[k]):
                errs.append(f"{k}: tags/values differ\n    en: {en[:160]}\n    {lang}: {t[k][:160]}")
            elif k in t and t[k].strip() == "":
                errs.append(f"{k}: empty")
        if missing: errs.append(f"missing {len(missing)}: {' '.join(missing[:30])}")
        if unknown: errs.append(f"unknown (English changed?): {' '.join(unknown[:30])}")
        if errs:
            sys.exit("NOT written:\n" + "\n".join(errs))

        class Put:
            def __call__(self, s):
                return t[sid(s)]

            def name(self):
                return t["name"]

        name = t["name"]
        for g, text in walk_all(en_dir, Put()).items():
            text = re.sub(r'("_comment": )"[^"]*"', lambda m: m.group(1) + json.dumps(
                f"Site words in {name}: see en.json. Please have a native-speaking believer check this.", ensure_ascii=False), text, count=1)
            open(os.path.join(out_dir, f"{lang}-{g}.txt"), "w", encoding="utf-8").write(text)
        print(f"{lang}: {len(c.seen)} pieces → {out_dir}/{lang}-{{a,b,c}}.txt")
        if a[5:] == ["--split"]:
            subprocess.run([sys.executable, "-I", os.path.join(ROOT, "tools/site-split.py"), lang,
                            *[os.path.join(out_dir, f"{lang}-{g}.txt") for g in GROUPS]], check=True)
        return
    sys.exit(__doc__)


if __name__ == "__main__":
    main()
