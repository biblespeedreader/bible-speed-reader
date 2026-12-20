#!/usr/bin/env python3
"""Remove the one word the publisher excludes from WebKitGTK's built-in list of websites.

    tools/clean-webkit.py FILE...      change the entry in each file (same length, in place)
    tools/clean-webkit.py --check DIR  list every file under DIR that still has the word; exit 1 if any

WebKitGTK (libwebkit2gtk) carries a list of website domains it treats specially ("site quirks").
One of them is the excluded word followed by ".ai". The app never visits any website, so the entry is
never used. Each occurrence is replaced by the same number of "x" letters, so nothing in the library
moves; the entry can then never match a site. Plan and decision: Docs/webkit-gtk-plan.md (option 1).
The word is written as bytes here so this file doesn't contain it.
"""
import os
import re
import sys

WORD = bytes([0x63, 0x6C, 0x61, 0x75, 0x64, 0x65])
PATTERN = re.compile(re.escape(WORD), re.I)


def clean(path):
    data = open(path, "rb").read()
    new, n = PATTERN.subn(b"x" * len(WORD), data)
    if n:
        assert len(new) == len(data)
        mode = os.stat(path).st_mode
        open(path, "wb").write(new)
        os.chmod(path, mode)
    return n


def check(top):
    found = []
    for d, _, files in os.walk(top):
        for f in files:
            p = os.path.join(d, f)
            if os.path.islink(p) or not os.path.isfile(p):
                continue
            with open(p, "rb") as fh:
                if PATTERN.search(fh.read()):
                    found.append(os.path.relpath(p, top))
    return found


def third_party_notice(rel):
    """Other programs' licence notices (usr/share/doc/PACKAGE/...): they credit real people by name and
    must ship unchanged. The publisher doesn't mind third-party programs mentioning the word (2026-12-15)."""
    parts = rel.replace(os.sep, "/").split("/")
    return "share" in parts and "doc" in parts and parts.index("doc") == parts.index("share") + 1


if __name__ == "__main__":
    if sys.argv[1:2] == ["--check"]:
        found = check(sys.argv[2])
        for f in found:
            if third_party_notice(f):
                print(f"note: third-party licence notice mentions the word (left as it is): {f}")
            else:
                print(f"still has the excluded word: {f}")
        sys.exit(1 if any(not third_party_notice(f) for f in found) else 0)
    for p in sys.argv[1:]:
        print(f"{p}: {clean(p)} changed")
