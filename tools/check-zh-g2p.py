#!/usr/bin/env python3
"""Check the app's Mandarin pronunciation against Kokoro's own (misaki zh) on every verse.

    models/venv/bin/python -I tools/check-zh-g2p.py [BIBLE_ID ...]

For each Chinese Bible in data/ (or those named), every verse goes through misaki's ZHG2P and
through the app's Rust port (bsr-kokoro/src/zh.rs, run by its zh_phonemes example), and the two
must be identical. A verse misaki itself can't say (a character with no reading) is counted
apart. Needs misaki[zh] in models/venv and models/kokoro/zh-g2p.txt (tools/make-zh-g2p.py).
"""
import json
import os
import subprocess
import sys
import tempfile

from misaki import zh as mzh

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, "models/kokoro/zh-g2p.txt")
ids = sys.argv[1:] or [p["id"] for d in ("app/library", "library-reserved")
                       for p in json.load(open(os.path.join(ROOT, d, "index.json"), encoding="utf-8"))["packages"]
                       if p["lang"] == "zh" and os.path.exists(os.path.join(ROOT, "data", p["id"] + ".json"))]
ids = list(dict.fromkeys(ids))

subprocess.run(["cargo", "build", "--release", "-q", "-p", "bsr-kokoro", "--no-default-features", "--example", "zh_phonemes"],
               cwd=os.path.join(ROOT, "rust"), check=True)
exe = os.path.join(ROOT, "rust/target/release/examples/zh_phonemes")
g2p = mzh.ZHG2P()
failed = 0
for pid in ids:
    d = json.load(open(os.path.join(ROOT, "data", pid + ".json"), encoding="utf-8"))
    verses = [(b["id"], c + 1, v + 1, t.replace("\n", " ")) for g in d["content"].values() for b in g
              for c, ch in enumerate(b["chapters"]) for v, t in enumerate(ch) if t.strip()]
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", suffix=".txt", delete=False) as f:
        f.write("\n".join(t for *_, t in verses) + "\n")
    rust = subprocess.run([exe, DATA, f.name], capture_output=True, text=True, check=True).stdout.split("\n")
    os.unlink(f.name)
    same = differ = unsayable = 0
    shown = 0
    for (b, c, v, t), r in zip(verses, rust):
        try:
            p = g2p(t)
            p = p[0] if isinstance(p, tuple) else p
        except (ValueError, AssertionError):
            unsayable += 1
            continue
        if p == r:
            same += 1
        else:
            differ += 1
            if shown < 8:
                shown += 1
                print(f"  {pid} {b} {c}:{v}\n    text:  {t}\n    misaki {p}\n    app    {r}")
    failed += differ
    print(f"{pid}: {same} verses the same, {differ} different, {unsayable} misaki can't say")
sys.exit(1 if failed else 0)
