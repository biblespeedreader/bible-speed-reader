#!/usr/bin/env python3
"""Audition Kokoro voice blends on a Bible passage (development tool, nothing here ships).

A Kokoro voice is a style table (510 x 1 x 256 floats); a blend is the weighted average of
several tables. The app will store a blend as a recipe like "af_heart:60,af_nicole:40" and do
the same averaging, so what you hear here is what the app will say.

Setup (once, outside the project):
    python3 -m venv VENV && VENV/bin/pip install kokoro-onnx soundfile
    model files kokoro-v1.0.int8.onnx (or kokoro-v1.0.onnx) and voices-v1.0.bin in MODELS

Examples:
    VENV/bin/python -I tools/kokoro-mix.py --models MODELS --list
    VENV/bin/python -I tools/kokoro-mix.py --models MODELS --speed 0.85 \\
        --voice af_heart:60,af_nicole:40 --voice am_michael --out OUTDIR
    VENV/bin/python -I tools/kokoro-mix.py --models MODELS --preset all --out OUTDIR

Presets follow "Narrator Samples/voice-specs.md" (blend, speed, clause/sentence pauses, a light
pitch shift, loudness -16 LUFS). am_fenrir was rejected by ear, so its parts are am_liam/am_eric.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro

HERE = os.path.dirname(os.path.abspath(__file__))
BOOKS = {'GEN': 0, 'PSA': 18, 'ISA': 22, 'MAT': 39, 'JHN': 42, 'ROM': 44}


# Speeds calibrated by --measure to the middle of each spec's WPM range (pauses included).
# name: (recipe, speed, clause pause s, sentence pause s, pitch %, sample line)
PRESETS = {
    'punchy-preacher': ('am_liam:60,am_eric:40', 0.86, 0.08, 0.22, +4,
                        'You can have a calendar full of good intentions — and still miss the one thing that actually mattered.'),
    'gravel-instructor': ('am_puck:65,am_onyx:35', 0.75, 0.18, 0.45, 0,
                          'Slow is smooth. Smooth is fast. Don’t skip the step that keeps you alive.'),
    'southern-preacher': ('am_michael:70,am_liam:30', 0.80, 0.14, 0.40, 0,
                          'You don’t have to pretend you’re fine. Come as you are — and don’t leave the same.'),
    'bright-teacher': ('am_liam:60,am_eric:20,am_michael:20', 0.84, 0.10, 0.22, +3,
                       'Write this down: the point isn’t that you already know it. The point is that you can actually live it.'),
    'deep-gravitas': ('am_puck:70,am_onyx:30', 0.62, 0.22, 0.60, -4,
                      'A man can talk all day about what he believes. The truth shows up in what he does when it costs him.'),
    'everyman': ('am_michael', 0.86, 0.12, 0.30, +5,
                 'Yeah — it’s a simple idea. That doesn’t make it easy. It just means you can start today.'),
    'polished-motivator': ('am_michael:60,am_liam:40', 0.83, 0.14, 0.28, 0,
                           'You prepare when nobody’s watching. You stay ready. And when the moment comes, you take it.'),
    'texas-drawl': ('am_puck:70,am_michael:30', 0.66, 0.20, 0.55, -2,
                    'Alright. Here’s the deal. You already know the right thing. The question is whether you’re gonna live like you do.'),
}


def sentences(text):
    out = re.findall(r'[^.!?]+[.!?]+[”"’)]*|[^.!?]+$', text)
    return [t.strip() for t in out if t.strip()]


def frames_rms(x, n):
    k = len(x) // n
    return np.sqrt(np.mean(x[:k * n].reshape(k, n) ** 2, axis=1)) if k else np.zeros(0)


def set_pauses(x, rate, clause):
    """Trim the edges; make each inner pause (a silence of 100 ms or more) last `clause` seconds."""
    n = rate // 100
    rms = frames_rms(x, n)
    loud = rms > max(0.004, 0.06 * rms.max(initial=0))
    if not loud.any():
        return x
    first, last = int(np.argmax(loud)), len(loud) - int(np.argmax(loud[::-1]))
    out, i = [], first
    while i < last:
        j = i
        while j < last and loud[j] == loud[i]:
            j += 1
        seg = x[i * n:j * n]
        if not loud[i] and (j - i) >= 10:
            want = max(int(rate * clause), int(rate * 0.06))
            half = min(len(seg) // 2, want // 2)
            seg = np.concatenate([seg[:half], np.zeros(max(0, want - 2 * half), np.float32), seg[len(seg) - half:]])
        out.append(seg)
        i = j
    return np.concatenate(out)


def post(audio, rate, pitch):
    """Pitch shift (keeping the length) and loudness -16 LUFS, peaks under -3 dBFS, with ffmpeg."""
    f = 1 + pitch / 100
    chain = (f'asetrate={rate}*{f},aresample={rate},atempo={1 / f},' if pitch else '') + 'loudnorm=I=-16:TP=-3:LRA=11'
    with tempfile.TemporaryDirectory() as d:
        src, dst = os.path.join(d, 'in.wav'), os.path.join(d, 'out.wav')
        sf.write(src, audio, rate)
        subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', src, '-af', chain, '-ar', str(rate), dst], check=True)
        y, _ = sf.read(dst, dtype='float32')
    return y


def parse_recipe(recipe, names):
    """'af_heart:60,af_nicole:40' -> [('af_heart', 0.6), ('af_nicole', 0.4)] (weights normalized)."""
    parts = []
    for item in recipe.split(','):
        name, _, w = item.strip().partition(':')
        if name not in names:
            sys.exit(f'Unknown voice {name!r} (see --list).')
        parts.append((name, float(w) if w else 1.0))
    total = sum(w for _, w in parts)
    if total <= 0:
        sys.exit(f'Weights must add up to more than 0: {recipe}')
    return [(n, w / total) for n, w in parts]


def blend(voices, parts):
    return sum(voices[n].astype(np.float64) * w for n, w in parts).astype(np.float32)


def median_f0(x, rate):
    """Median speaking pitch in Hz (autocorrelation over voiced 40 ms frames, 60-300 Hz)."""
    n, hop = int(rate * 0.04), int(rate * 0.01)
    lo, hi = int(rate / 300), int(rate / 60)
    gate = 0.1 * np.sqrt(np.mean(x ** 2)) * 3
    f0 = []
    for i in range(0, len(x) - n, hop):
        fr = x[i:i + n] - x[i:i + n].mean()
        if np.sqrt(np.mean(fr ** 2)) < gate:
            continue
        ac = np.correlate(fr, fr, 'full')[n - 1:]
        if ac[0] <= 0:
            continue
        ac = ac / ac[0]
        k = lo + int(np.argmax(ac[lo:hi]))
        if ac[k] > 0.5:
            f0.append(rate / k)
    return float(np.median(f0)) if f0 else 0.0


def passage(ref, translation):
    """'PSA.23.1-3' -> list of verse texts."""
    m = re.fullmatch(r'([A-Z]{3})\.(\d+)\.(\d+)(?:-(\d+))?', ref)
    if not m or m[1] not in BOOKS:
        sys.exit(f'Passage like PSA.23.1-3 (books: {", ".join(BOOKS)}).')
    with open(os.path.join(HERE, '..', 'data', f'{translation}.json'), encoding='utf-8') as f:
        books = json.load(f)['content']['books']
    ch = books[BOOKS[m[1]]]['chapters'][int(m[2]) - 1]
    first = int(m[3])
    last = int(m[4] or first)
    return ch[first - 1:last]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--models', required=True, help='folder with the .onnx model and voices-v1.0.bin')
    ap.add_argument('--full', action='store_true', help='use the full-precision model (default: int8)')
    ap.add_argument('--list', action='store_true', help='list the English voices')
    ap.add_argument('--voice', action='append', default=[], help='recipe, e.g. af_heart:60,af_nicole:40 (repeatable)')
    ap.add_argument('--speed', type=float, default=0.9)
    ap.add_argument('--pause', type=float, default=0.7, help='seconds between verses')
    ap.add_argument('--ref', default='PSA.23.1-3')
    ap.add_argument('--translation', default='bsb', choices=['bsb', 'kjv'])
    ap.add_argument('--text', help='read this instead of a passage')
    ap.add_argument('--out', default='.')
    ap.add_argument('--measure', action='store_true', help='print median pitch (Hz) and pace (WPM)')
    ap.add_argument('--preset', action='append', default=[], help=f'all, or one of {", ".join(PRESETS)} (repeatable)')
    ap.add_argument('--no-line', action='store_true', help='presets: skip the sample line, read only the passage')
    a = ap.parse_args()

    model = os.path.join(a.models, 'kokoro-v1.0.onnx' if a.full else 'kokoro-v1.0.int8.onnx')
    tts = Kokoro(model, os.path.join(a.models, 'voices-v1.0.bin'))
    names = set(tts.voices.files)
    if a.list:
        print(' '.join(sorted(n for n in names if n[:2] in ('af', 'am', 'bf', 'bm'))))
        return
    verses = [a.text] if a.text else passage(a.ref, a.translation)
    os.makedirs(a.out, exist_ok=True)
    jobs = []  # (file name, recipe, speed, clause, sentence, pitch, texts)
    for recipe in a.voice:
        parts = parse_recipe(recipe, names)
        name = '+'.join(f'{n}{round(w * 100)}' for n, w in parts) if len(parts) > 1 else parts[0][0]
        jobs.append((name, recipe, a.speed, None, None, 0, verses))
    for p in (list(PRESETS) if 'all' in a.preset else a.preset):
        if p not in PRESETS:
            sys.exit(f'Unknown preset {p!r}: {", ".join(PRESETS)}')
        recipe, speed, clause, sentence, pitch, line = PRESETS[p]
        n = list(PRESETS).index(p) + 1
        jobs.append((f'{n:02d}-{p}', recipe, speed, clause, sentence, pitch, ([] if a.no_line else [line]) + verses))
    for name, recipe, speed, clause, sentence, pitch, texts in jobs:
        parts = parse_recipe(recipe, names)
        style = blend(tts.voices, parts)
        lang = 'en-gb' if parts[0][0][0] == 'b' else 'en-us'
        audio, rate = [], 24000
        for t in texts:
            if clause is None:
                samples, rate = tts.create(t, voice=style, speed=speed, lang=lang)
                audio += [samples, np.zeros(int(rate * a.pause), np.float32)]
                continue
            for s_ in sentences(t):
                samples, rate = tts.create(s_, voice=style, speed=speed, lang=lang)
                audio += [set_pauses(samples, rate, clause), np.zeros(int(rate * sentence), np.float32)]
            audio.append(np.zeros(int(rate * max(0.0, a.pause - sentence)), np.float32))
        audio = np.concatenate(audio)
        if clause is not None:
            audio = post(audio, rate, pitch)
        path = os.path.join(a.out, f'{name}.wav')
        sf.write(path, audio, rate)
        if a.measure:
            words = sum(len(t.split()) for t in texts)
            print(f'{name:40s} {median_f0(audio, rate):6.1f} Hz {words / (len(audio) / rate) * 60:6.0f} WPM  {path}')
        else:
            print(path)

if __name__ == '__main__':
    main()
