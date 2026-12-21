#!/usr/bin/env python3
"""The app's interface text for translation (app/js/i18n.js explains how it's shown).

  python3 -I tools/i18n-extract.py annotate   mark the text in app/index.html (data-i18n…); safe to rerun
  python3 -I tools/i18n-extract.py build      write app/i18n/en.json: every entry, with where it's used
  python3 -I tools/i18n-extract.py check      stop if en.json is out of date, or a translation is broken
  python3 -I tools/i18n-extract.py missing LANG   the entries LANG.json doesn't have yet (as JSON)
  python3 -I tools/i18n-extract.py apply LANG FILE   apply corrections sent in by readers (see below)

Corrections (apply): FILE is either JSON, {English: new translation} (a contributor's LANG.json works
too: only the entries that differ count), or text from the issue form / Requests form, one per line:
"English → what the app says now → what it should say" (-> works too; the middle part may be left
out). Each correction is checked like a translation; anything that doesn't pass, or whose "now" isn't
what the file says, is listed and left alone. Nothing is written unless something passes.

Entries come from the marked page and from t('…') calls in app/js/*.js (only plain string literals:
t(`…${x}…`) is refused, use t('… {x} …', { x })). N_('…') marks text that is
translated later with t() (module constants). The newest version's notes in app/js/build-notes.js
are entries too (older ones stay English). A translation file app/i18n/LANG.json is
{English: translation}; app/i18n/index.json names the languages: {"fr": "Français", …}.
"""
import html, json, os, re, sys
from html.parser import HTMLParser

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGE = os.path.join(ROOT, "app/index.html")
JS = os.path.join(ROOT, "app/js")
OUT = os.path.join(ROOT, "app/i18n")

SKIP = {"script", "style", "head", "svg", "textarea", "output", "title", "code"}
INLINE = {"span", "strong", "em", "b", "i", "kbd", "img", "br"}
VOID = {"img", "br", "input", "meta", "link", "hr", "source"}
ATTRS = ["title", "aria-label", "placeholder", "alt", "data-title"]
NOT_OURS = {"brand-name", "brand"}  # the app's name is never translated
WORDS = re.compile(r"[^\W\d_]{2,}")


def norm(s):
    return re.sub(r"\s+", " ", s).strip()


class Node:
    def __init__(self, tag, attrs, start, end, parent):
        self.tag, self.attrs, self.start, self.end, self.parent = tag, dict(attrs), start, end, parent
        self.attr_list = attrs
        self.kids = []  # Node or str (text)


class Tree(HTMLParser):
    """The page as a tree, with each start tag's place in the source (to add attributes there)."""

    def __init__(self, src):
        super().__init__(convert_charrefs=False)
        self.src = src
        self.lines = [0]
        for m in re.finditer("\n", src):
            self.lines.append(m.end())
        self.root = Node("#root", [], 0, 0, None)
        self.cur = self.root

    def off(self):
        line, col = self.getpos()
        return self.lines[line - 1] + col

    def handle_starttag(self, tag, attrs):
        start = self.off()
        text = self.get_starttag_text()
        n = Node(tag, attrs, start, start + len(text), self.cur)
        self.cur.kids.append(n)
        if tag not in VOID:
            self.cur = n

    def handle_startendtag(self, tag, attrs):
        start = self.off()
        n = Node(tag, attrs, start, start + len(self.get_starttag_text()), self.cur)
        self.cur.kids.append(n)

    def handle_endtag(self, tag):
        n = self.cur
        while n is not self.root and n.tag != tag:
            n = n.parent
        if n is not self.root:
            self.cur = n.parent

    def handle_data(self, data):
        self.cur.kids.append(data)

    def handle_entityref(self, name):
        self.cur.kids.append(html.unescape(f"&{name};"))

    def handle_charref(self, name):
        self.cur.kids.append(html.unescape(f"&#{name};"))


def parse():
    src = open(PAGE, encoding="utf-8").read()
    t = Tree(src)
    t.feed(src)
    t.close()
    return src, t.root


def esc_text(s):
    return s.replace("&", "&amp;").replace("\u00a0", "&nbsp;").replace("<", "&lt;").replace(">", "&gt;")


def esc_attr(s):
    return s.replace("&", "&amp;").replace("\u00a0", "&nbsp;").replace('"', "&quot;")


def inner_html(n):
    """The element's content as a browser serializes it (innerHTML), for the key."""
    out = []
    for k in n.kids:
        if isinstance(k, str):
            out.append(esc_text(k))
        else:
            attrs = "".join(f' {a}="{esc_attr(v or "")}"' for a, v in k.attr_list)
            out.append(f"<{k.tag}{attrs}>")
            if k.tag not in VOID:
                out.append(inner_html(k) + f"</{k.tag}>")
    return "".join(out)


def text_of(n):
    return "".join(k if isinstance(k, str) else text_of(k) for k in n.kids)


def elements(n):
    return [k for k in n.kids if isinstance(k, Node)]


def inline_only(n):
    return all(k.tag in INLINE and "id" not in k.attrs and inline_only(k) for k in elements(n))


def ours(n):
    return not (set((n.attrs.get("class") or "").split()) & NOT_OURS) and n.tag not in SKIP


def mark(n, marks):
    """marks: [(node, kind)] with kind 'whole' or 'text'; attribute marks are found separately."""
    for k in elements(n):
        if not ours(k):
            continue
        if k.tag in ("select",):
            mark(k, marks)
            continue
        has_words = WORDS.search(text_of(k))
        own_words = any(isinstance(c, str) and WORDS.search(c) for c in k.kids)
        if has_words and inline_only(k) and k.tag not in ("fieldset", "div", "section", "nav", "form", "dialog", "ol", "ul", "dl", "header", "footer", "main", "article", "aside", "body", "html"):
            marks.append((k, "whole"))
            continue
        if own_words:
            marks.append((k, "text"))
        mark(k, marks)


def attr_marks(n, out):
    for k in elements(n):
        if not ours(k):
            continue
        names = [a for a in ATTRS if WORDS.search(k.attrs.get(a) or "")]
        if names:
            out.append((k, names))
        attr_marks(k, out)


def page_entries():
    """(key, where) for every marked piece of the page."""
    _, root = parse()
    out = []
    marks = []
    mark(root, marks)
    for n, kind in marks:
        where = "page " + (("#" + n.attrs["id"]) if "id" in n.attrs else f"<{n.tag}>")
        if kind == "whole":
            key = norm(text_of(n)) if not elements(n) else norm(inner_html(n))
            out.append((key, where))
        else:
            for c in n.kids:
                if isinstance(c, str) and WORDS.search(c):
                    out.append((norm(c), where))
    am = []
    attr_marks(root, am)
    for n, names in am:
        where = "page " + (("#" + n.attrs["id"]) if "id" in n.attrs else f"<{n.tag}>")
        for a in names:
            out.append((norm(n.attrs[a]), f"{where} {a}"))
    return out


def annotate():
    src, root = parse()
    marks = []
    mark(root, marks)
    am = []
    attr_marks(root, am)
    adds = {}
    for n, kind in marks:
        adds.setdefault(n.start, (n, []))[1].append("data-i18n" if kind == "whole" else "data-i18n-text")
    for n, names in am:
        adds.setdefault(n.start, (n, []))[1].append(f'data-i18n-attr="{" ".join(names)}"')
    # Remove old marks first (rerunning after the page changed), then add, from the end backwards.
    out = src
    for start in sorted(adds, reverse=True):
        n, new = adds[start]
        tag_src = out[n.start:n.end]
        clean = re.sub(r'\s+data-i18n(?:-text|-attr="[^"]*")?(?=[\s>/])', "", tag_src)
        close = "/>" if clean.endswith("/>") else ">"
        body = clean[: -len(close)].rstrip()
        out = out[: n.start] + body + " " + " ".join(new) + close + out[n.end:]
    open(PAGE, "w", encoding="utf-8").write(out)
    print(f"Marked {len(marks)} pieces of text and {len(am)} elements' attributes in app/index.html.")


T_CALL = re.compile(r"""\b(?:t|N_)\(\s*(?:'((?:[^'\\\n]|\\.)*)'|"((?:[^"\\\n]|\\.)*)"|`((?:[^`\\]|\\.)*)`)""")


def js_unescape(s):
    return re.sub(r"\\(u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|.)", lambda m: {
        "n": "\n", "t": "\t", "'": "'", '"': '"', "\\": "\\", "`": "`"}.get(m.group(1), None) or (
        chr(int(m.group(1)[2:-1], 16)) if m.group(1).startswith("u{") else
        chr(int(m.group(1)[1:], 16)) if m.group(1)[0] in "ux" else m.group(1)), s)


def js_entries():
    out, bad = [], []
    for name in sorted(os.listdir(JS)):
        if not name.endswith(".js"):
            continue
        src = open(os.path.join(JS, name), encoding="utf-8").read()
        for m in T_CALL.finditer(src):
            line = src.count("\n", 0, m.start()) + 1
            if m.group(3) is not None and "${" in m.group(3):
                bad.append(f"{name}:{line}: t(`…${{}}…`): use t('… {{name}} …', {{ name }})")
                continue
            s = js_unescape(next(g for g in m.groups() if g is not None))
            out.append((s, f"{name}:{line}"))
    return out, bad


TN_CALL = re.compile(r"""\btn\([^,()]+,\s*'((?:[^'\\\n]|\\.)*)'\s*,\s*'((?:[^'\\\n]|\\.)*)'""")


def plural_entries():
    """tn(n, 'one form', 'other form', …): the other form is the entry."""
    out = {}
    for name in sorted(os.listdir(JS)):
        if name.endswith(".js"):
            src = open(os.path.join(JS, name), encoding="utf-8").read()
            for m in TN_CALL.finditer(src):
                out[js_unescape(m.group(2))] = (js_unescape(m.group(1)), f"{name}:{src.count(chr(10), 0, m.start()) + 1}")
    return out


def note_entries():
    """The newest version's build notes (Settings → About shows them in the app's language)."""
    src = open(os.path.join(JS, "build-notes.js"), encoding="utf-8").read()
    m = re.search(r"version: '([^']+)',\s*date: '[^']*',\s*notes: \[(.*?)\n    \],", src, re.S)
    if not m:
        return []
    return [(js_unescape(n), f"build-notes.js ({m.group(1)} build note)") for n in re.findall(r"^\s*'((?:[^'\\\n]|\\.)*)',$", m.group(2), re.M)]


def entries():
    js, bad = js_entries()
    js += [(k, f"{w} (plural; one: {one})") for k, (one, w) in plural_entries().items()]
    js += note_entries()
    found = {}
    for key, where in page_entries() + js:
        if key:
            found.setdefault(key, []).append(where)
    return found, bad


def build():
    found, bad = entries()
    if bad:
        sys.exit("\n".join(bad))
    os.makedirs(OUT, exist_ok=True)
    data = {k: "; ".join(dict.fromkeys(v)) for k, v in sorted(found.items(), key=lambda kv: kv[0].lower())}
    with open(os.path.join(OUT, "en.json"), "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print(f"app/i18n/en.json: {len(data)} entries.")


TAGS = re.compile(r"<[^>]+>")
PH = re.compile(r"\{(\w+)\}")


def problems(lang, tr, en):
    out = []
    for k, v in tr.items():
        if k not in en:
            continue  # an entry the app no longer uses: harmless, removed on the next update
        if isinstance(v, dict):
            if "other" not in v or not all(isinstance(x, str) and x.strip() for x in v.values()):
                out.append(f"{lang}: a plural entry needs an 'other' form, none empty: {k!r}")
                continue
            for cat, form in v.items():
                # A form for one number may write it as a word ("one correction"): leaving a
                # placeholder out is fine there, but never adding one the English lacks.
                if cat != "other" and set(PH.findall(form)) <= set(PH.findall(k)):
                    form_k = PH.sub(lambda m: m.group(0) if m.group(0) in form else "", k)
                    out += problems(lang, {form_k: form}, {form_k: ""})
                else:
                    out += problems(lang, {k: form}, en)
            continue
        if not isinstance(v, str) or not v.strip():
            out.append(f"{lang}: empty translation for {k!r}")
            continue
        if "".join(TAGS.findall(v)) != "".join(TAGS.findall(k)):
            out.append(f"{lang}: tags differ from the English in {k!r}")
        if re.search(r"[<>]", TAGS.sub("", v)) and not re.search(r"[<>]", TAGS.sub("", k)):
            out.append(f"{lang}: a stray < or > in {k!r}")
        if sorted(PH.findall(v)) != sorted(PH.findall(k)):
            out.append(f"{lang}: placeholders differ from the English in {k!r}")
    return out


def check():
    found, bad = entries()
    errs = list(bad)
    try:
        en = json.load(open(os.path.join(OUT, "en.json"), encoding="utf-8"))
    except FileNotFoundError:
        en = {}
    if set(en) != set(found):
        new, gone = sorted(set(found) - set(en)), sorted(set(en) - set(found))
        errs.append(f"app/i18n/en.json is out of date ({len(new)} new, {len(gone)} unused): run tools/i18n-extract.py build")
    idx_path = os.path.join(OUT, "index.json")
    idx = json.load(open(idx_path, encoding="utf-8")) if os.path.exists(idx_path) else {}
    for lang in idx:
        p = os.path.join(OUT, f"{lang}.json")
        if not os.path.exists(p):
            errs.append(f"index.json names {lang}, but {lang}.json is missing")
            continue
        errs += problems(lang, json.load(open(p, encoding="utf-8")), found)
    if errs:
        sys.exit("\n".join(errs))
    langs = ", ".join(f"{l} {sum(1 for k in found if k in json.load(open(os.path.join(OUT, l + '.json'), encoding='utf-8')))}/{len(found)}" for l in idx)
    print(f"OK: {len(found)} entries" + (f"; {langs}" if langs else ""))


def missing(lang):
    found, _ = entries()
    p = os.path.join(OUT, f"{lang}.json")
    have = json.load(open(p, encoding="utf-8")) if os.path.exists(p) else {}
    json.dump({k: v[0] for k, v in found.items() if k not in have}, sys.stdout, ensure_ascii=False, indent=1)
    print()


def apply(lang, path):
    p = os.path.join(OUT, f"{lang}.json")
    if not os.path.exists(p):
        sys.exit(f"no app/i18n/{lang}.json")
    tr = json.load(open(p, encoding="utf-8"))
    en = json.load(open(os.path.join(OUT, "en.json"), encoding="utf-8"))
    raw = open(path, encoding="utf-8").read()
    fixes = []  # (english, now or None, new)
    try:
        data = json.loads(raw)
        fixes = [(k, None, v) for k, v in data.items() if tr.get(k) != v]
    except ValueError:
        for line in raw.splitlines():
            parts = [x.strip() for x in re.split(r"\s*(?:→|->)\s*", line.strip())]
            if len(parts) == 3:
                fixes.append((parts[0], parts[1], parts[2]))
            elif len(parts) == 2:
                fixes.append((parts[0], None, parts[1]))
            elif line.strip():
                print(f"  skipped (not 'English → now → new'): {line.strip()[:80]}")
    done = 0
    for k, now, new in fixes:
        if k not in en:
            print(f"  skipped, no such English text: {k[:80]!r}")
            continue
        cur = tr.get(k)
        cur_s = cur.get("other") if isinstance(cur, dict) else cur
        if now is not None and now != cur_s and not (isinstance(cur, dict) and now in cur.values()):
            print(f"  skipped, the app doesn't say {now[:60]!r} there (it says {str(cur_s)[:60]!r}): {k[:60]!r}")
            continue
        if isinstance(cur, dict) and isinstance(new, str) and now is not None:
            new = {c: (new if v == now else v) for c, v in cur.items()}  # one plural form corrected
        bad = problems(lang, {k: new}, en)
        if bad:
            print("  skipped:", "; ".join(bad))
            continue
        tr[k] = new
        done += 1
        print(f"  ✓ {k[:50]!r} → {json.dumps(new, ensure_ascii=False)[:70]}")
    if done:
        with open(p, "w", encoding="utf-8") as f:
            json.dump(tr, f, ensure_ascii=False, indent=1)
            f.write("\n")
    print(f"{done} of {len(fixes)} corrections applied to app/i18n/{lang}.json")


if __name__ == "__main__":
    cmd = sys.argv[1:2]
    if cmd == ["annotate"]:
        annotate()
    elif cmd == ["build"]:
        build()
    elif cmd == ["check"]:
        check()
    elif cmd == ["apply"] and len(sys.argv) == 4:
        apply(sys.argv[2], sys.argv[3])
    elif cmd == ["missing"] and len(sys.argv) == 3:
        missing(sys.argv[2])
    else:
        sys.exit(__doc__)
