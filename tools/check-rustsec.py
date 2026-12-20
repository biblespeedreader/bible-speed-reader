#!/usr/bin/env python3
"""RustSec check without cargo-audit: which advisories match the versions in Cargo.lock.

    git clone --depth 1 https://github.com/rustsec/advisory-db.git /some/dir/advisory-db
    python3 -I tools/check-rustsec.py rust/Cargo.lock /some/dir/advisory-db

Prints kind | id | crate | version | title | patched versions. Withdrawn advisories are skipped.
"""
import os, re, sys, tomllib
LOCK, DB = sys.argv[1], sys.argv[2]
def ver(s):
    s = s.split('+')[0]; core, _, pre = s.partition('-')
    p = [int(x) for x in (core.split('.') + ['0','0'])[:3]]
    return (p[0], p[1], p[2], 0 if pre else 1, pre)
def one(v, req):
    req = req.strip(); m = re.match(r'(>=|<=|>|<|=|\^|~)?\s*(.+)', req); op, r = m.group(1) or '^', m.group(2)
    parts = r.split('.'); rv = ver(r)
    if op == '>=': return v >= rv
    if op == '>': return v > rv
    if op == '<=': return v <= rv
    if op == '<': return v < rv
    if op == '=': return v[:3] == rv[:3] and v[4] == rv[4]
    if op == '~':
        hi = (rv[0], rv[1] + 1, 0, 0, '') if len(parts) >= 2 else (rv[0] + 1, 0, 0, 0, '')
        return rv <= v < hi
    # caret
    if rv[0] > 0: hi = (rv[0] + 1, 0, 0, 0, '')
    elif rv[1] > 0 or len(parts) < 3: hi = (0, rv[1] + 1, 0, 0, '')
    else: hi = (0, 0, rv[2] + 1, 0, '')
    return rv <= v < hi
def match(v, reqs): return any(all(one(v, r) for r in req.split(',')) for req in reqs)
lock = tomllib.load(open(LOCK, 'rb'))
pk = {}
for p in lock['package']: pk.setdefault(p['name'], set()).add(p['version'])
out = []
for d, _, fs in os.walk(os.path.join(DB, 'crates')):
    for f in fs:
        if not f.endswith('.md'): continue
        t = open(os.path.join(d, f), encoding='utf-8').read()
        m = re.search(r'```toml\n(.*?)\n```', t, re.S)
        if not m: continue
        a = tomllib.loads(m.group(1)); adv = a['advisory']; name = adv['package']
        if name not in pk or adv.get('withdrawn'): continue
        vs = a.get('versions', {}); patched = vs.get('patched', []); unaff = vs.get('unaffected', [])
        title = re.search(r'^# (.+)$', t, re.M); title = title.group(1) if title else ''
        for v in pk[name]:
            V = ver(v)
            if match(V, patched) or match(V, unaff): continue
            out.append((adv.get('informational') or 'VULNERABILITY', adv['id'], name, v, title, ','.join(patched) or 'none'))
for o in sorted(out): print(' | '.join(o))
print(len(out), 'advisories match')
