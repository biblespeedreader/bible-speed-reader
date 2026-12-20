#!/usr/bin/env python3
"""An offline copy of the website as one PDF, to send to people.

    python3 -I tools/site-pdf.py [LANG] [OUT.pdf]        (default: en, dist/site-pdf/bible-speed-reader-site-LANG.pdf)

Reads the built site (dist/site, from tools/build-site.py) and joins its pages, in the site menu's
order, into one document printed by headless Chromium. Links between pages become links inside the
PDF; links to other websites still work; things a PDF can't do (the online reader, the request
form, the download files, the evidence files) are kept as plain text without a link.
"""
import html, os, re, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SITE = os.path.join(ROOT, "dist", "site")
LANG = sys.argv[1] if len(sys.argv) > 1 else "en"
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "dist", "site-pdf", f"bible-speed-reader-site-{LANG}.pdf")
BASE = SITE if LANG == "en" else os.path.join(SITE, LANG)
# The site menu's order, then the pages linked from inside it. Left out: the request form and its
# answer pages, and the 404 page.
PAGES = ["index", "reading", "download", "access", "tools", "security", "bibles", "corrections", "bsb",
         "authentic", "mission", "editions", "source"]

if not os.path.isfile(os.path.join(BASE, "index.html")):
    sys.exit(f"{BASE}/index.html is missing: build the site first (tools/sign-release.sh site)")

first = open(os.path.join(BASE, "index.html"), encoding="utf-8").read()
html_tag = re.search(r"<html[^>]*>", first).group(0)


def resolve(page, href):
    """Where a link goes in the PDF: '#anchor', an outside address, or None (no link)."""
    if re.match(r"(https?:|mailto:)", href):
        return href
    if href.startswith("#"):
        return f"#{page}--{href[1:]}" if len(href) > 1 else f"#{page}"
    path, _, frag = href.partition("#")
    target = os.path.normpath(os.path.join(BASE, path))
    name = os.path.basename(target)
    if os.path.dirname(target) == os.path.normpath(BASE) and name.endswith(".html") and name[:-5] in PAGES:
        return f"#{name[:-5]}--{frag}" if frag else f"#{name[:-5]}"
    return None


def file_url(page_dir, src):
    if re.match(r"(https?:|data:)", src):
        return src
    return "file://" + os.path.normpath(os.path.join(page_dir, src))


sections, contents = [], []
for p in PAGES:
    f = os.path.join(BASE, p + ".html")
    if not os.path.isfile(f):
        continue
    s = open(f, encoding="utf-8").read()
    main = re.search(r'<main id="main">(.*?)</main>', s, re.S).group(1)
    main = re.sub(r'\bid="([^"]+)"', lambda m: f'id="{p}--{m.group(1)}"', main)

    def link(m):
        attrs = m.group(1)
        h = re.search(r'href="([^"]*)"', attrs)
        if not h:
            return m.group(0)
        to = resolve(p, html.unescape(h.group(1)))
        attrs = re.sub(r'\s(download|target|rel)(="[^"]*")?', "", attrs)
        if to is None:
            return "<a" + attrs.replace(h.group(0), "") + ">"
        return "<a" + attrs.replace(h.group(0), f'href="{html.escape(to, quote=True)}"') + ">"
    main = re.sub(r"<a(\s[^>]*)>", link, main)
    main = re.sub(r'\s(srcset|sizes|loading)="[^"]*"', "", main)  # one picture, loaded now
    main = re.sub(r'(<img[^>]*\ssrc=")([^"]+)"', lambda m: m.group(1) + file_url(BASE, m.group(2)) + '"', main)
    h1 = re.search(r"<h1[^>]*>(.*?)</h1>", main, re.S)
    title = re.sub(r"<[^>]+>", "", h1.group(1)).strip() if h1 else p
    contents.append(f'<li><a href="#{p}">{title}</a></li>')
    sections.append(f'<section class="page" id="{p}">{main}</section>')

css = "file://" + os.path.join(SITE, "site.css")
doc = f"""<!DOCTYPE html>
{html_tag}
<head>
<meta charset="utf-8">
<title>Bible Speed Reader</title>
<link rel="stylesheet" href="{css}">
<style>
  @page {{ size: A4; margin: 16mm 14mm; }}
  html, body {{ background: #fff !important; color: #111 !important; }}
  :root {{ color-scheme: light; }}
  .page {{ break-before: page; }}
  .contents {{ break-after: page; }}
  .contents ol {{ font-size: 1.1em; line-height: 1.9; }}
  a {{ color: #0b57a4 !important; }}
  details > summary {{ list-style: none; }}
  pre, code, .hash {{ white-space: pre-wrap; word-break: break-all; }}
</style>
</head>
<body>
<main id="main">
<section class="contents"><h1>Bible Speed Reader</h1><ol>{''.join(contents)}</ol></section>
{''.join(sections)}
</main>
</body>
</html>
"""

os.makedirs(os.path.dirname(os.path.abspath(OUT)), exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    src = os.path.join(tmp, "site.html")
    open(src, "w", encoding="utf-8").write(doc)
    subprocess.run(["chromium", "--headless", "--disable-gpu", "--no-sandbox" if os.geteuid() == 0 else "--headless",
                    f"--user-data-dir={tmp}/profile", "--no-pdf-header-footer", "--allow-file-access-from-files",
                    f"--print-to-pdf={os.path.abspath(OUT)}", "file://" + src],
                   check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
print(f"{OUT}: {len(sections)} pages of the site, {os.path.getsize(OUT) // 1024} KB")
