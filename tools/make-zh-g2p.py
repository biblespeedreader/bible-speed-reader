#!/usr/bin/env python3
"""Make the Mandarin pronunciation data for the Kokoro voices (models/kokoro/zh-g2p.txt).

    models/venv/bin/python -I tools/make-zh-g2p.py [OUT]

Kokoro's own Chinese pronunciation (misaki zh, Apache-2.0) is: jieba (MIT) splits the text
into words, pypinyin (MIT) gives each word's pinyin with tones, and misaki turns each syllable
into the phonemes the voices were trained on. The app does the same in Rust
(bsr-kokoro/src/zh.rs) from this file, which holds:

  - jieba's word list with frequencies, and its HMM tables for words not in the list;
  - pypinyin's first reading of every character and of every phrase;
  - every syllable's phonemes, made by misaki itself (so the app needs no pinyin rules).

Needs misaki[zh] in models/venv (pip install "misaki[zh]"). The file is plain UTF-8 text, one
entry per line, so it can be read and checked by hand; tools/check-zh-g2p.py compares the app's
result with misaki's on every verse of the Chinese Bibles.
"""
import importlib.metadata as md
import os
import sys

import jieba
import jieba.finalseg as finalseg
from misaki import zh as mzh
from pypinyin import Style
from pypinyin.constants import PHRASES_DICT, PINYIN_DICT
from pypinyin.converter import UltimateConverter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "models/kokoro/zh-g2p.txt")

# The same converter lazy_pinyin(w, style=Style.TONE3, neutral_tone_with_five=True) uses.
conv = UltimateConverter(neutral_tone_with_five=True)


def tone3(han, marked):
    return conv.convert_style(han, orig_pinyin=marked, style=Style.TONE3, strict=True)


syllables = {}   # tone3 pinyin → number
ipa = []         # number → phonemes ("" where misaki can't say it)


def syllable(han, marked):
    p = tone3(han, marked)
    if p not in syllables:
        syllables[p] = len(ipa)
        try:
            ipa.append(mzh.ZHG2P.py2ipa(p).replace(chr(815), ""))
        except (ValueError, AssertionError, KeyError):
            ipa.append("")
    return syllables[p]


chars = sorted((chr(k), syllable(chr(k), v.split(",")[0])) for k, v in PINYIN_DICT.items())
phrases = sorted((w, [syllable(h, r[0]) for h, r in zip(w, rs)]) for w, rs in PHRASES_DICT.items()
                 if len(rs) == len(w))

jieba.initialize()
dt = jieba.dt
words = sorted((w, f) for w, f in dt.FREQ.items() if f)  # prefixes (frequency 0) are implied

for name in ("jieba", "pypinyin", "misaki"):
    md.version(name)

with open(OUT + ".new", "w", encoding="utf-8", newline="\n") as o:
    w = o.write
    w("BSR-ZH-G2P 1\n")
    w(f"# jieba {md.version('jieba')} (MIT), pypinyin {md.version('pypinyin')} (MIT), "
      f"misaki {md.version('misaki')} (Apache-2.0). Made by tools/make-zh-g2p.py.\n")
    w(f"syllables {len(ipa)}\n")
    for p in ipa:
        w(p + "\n")
    w(f"chars {len(chars)}\n")
    for c, n in chars:
        w(f"{c}\t{n}\n")
    w(f"phrases {len(phrases)}\n")
    for p, ns in phrases:
        w(f"{p}\t{','.join(map(str, ns))}\n")
    w(f"words {len(words)} {dt.total}\n")
    for word, f in words:
        w(f"{word}\t{f}\n")
    w("start " + " ".join(repr(finalseg.start_P[s]) for s in "BMES") + "\n")
    for a in "BMES":
        w("trans " + a + " " + " ".join(f"{b}:{finalseg.trans_P[a][b]!r}" for b in sorted(finalseg.trans_P[a])) + "\n")
    for a in "BMES":
        em = sorted(finalseg.emit_P[a].items())
        w(f"emit {a} {len(em)}\n")
        for c, p in em:
            w(f"{c}\t{p!r}\n")
    w("end\n")
os.replace(OUT + ".new", OUT)
bad = [p for p, n in syllables.items() if not ipa[n]]
print(f"wrote {OUT}: {len(ipa)} syllables ({len(bad)} unsayable: {' '.join(bad[:12])}), "
      f"{len(chars)} characters, {len(phrases)} phrases, {len(words)} words")
