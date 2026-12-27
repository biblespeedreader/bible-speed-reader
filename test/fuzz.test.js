import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pack, unpack, generateSigningKey, importSigningKey, PackageError } from '../app/js/package.js';

// Damaged and random .bsr files: each must be refused with a PackageError (never another kind of
// error, a hang, or wrong text accepted). A fixed seed, so a failure can be repeated.
let seed = 0x9e3779b9;
const rnd = () => { seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5; return (seed >>> 0) / 2 ** 32; };
const int = (n) => Math.floor(rnd() * n);

const meta = { id: 'f', name: 'Fuzz', abbr: 'FZ', lang: 'en', dir: 'ltr', license: 'Public Domain' };
const content = { books: [{ id: 'GEN', chapters: [['In the beginning God created the heaven and the earth.', 'And the earth was without form, and void.']] }] };

function mutate(good) {
  const b = Uint8Array.from(good);
  switch (int(6)) {
    case 0: for (let i = 1 + int(4); i--;) b[int(b.length)] ^= 1 << int(8); return b; // bit flips
    case 1: return b.slice(0, int(b.length)); // cut short
    case 2: { const r = new Uint8Array(int(4096)); for (let i = 0; i < r.length; i++) r[i] = int(256); return r; } // noise
    case 3: { const r = Uint8Array.from(b); for (let i = 8 + int(40); i--;) r[int(Math.min(r.length, 600))] = int(256); return r; } // the header area
    case 4: { const extra = new Uint8Array(1 + int(64)).map(() => int(256)); const r = new Uint8Array(b.length + extra.length); r.set(b); r.set(extra, b.length); return r; } // junk after
    default: { const r = Uint8Array.from(b); const at = int(r.length - 4); new DataView(r.buffer).setUint32(at, int(2 ** 32)); return r; } // a length or size field
  }
}

test('fuzz: damaged and random .bsr files are refused cleanly', async () => {
  const { privateJwk } = await generateSigningKey();
  const s = await importSigningKey(privateJwk);
  const good = await pack(meta, content, s);
  const trustedKeys = [{ name: 'Me', publicKey: s.publicKey }];
  let refused = 0;
  for (let n = 0; n < 1500; n++) {
    const bad = mutate(good);
    try {
      const r = await unpack(bad, { trustedKeys });
      // Accepted: only if what it holds is exactly the signed text (e.g. junk after the end ignored).
      assert.deepEqual(r.content, content, `case ${n}: changed text was accepted`);
      assert.equal(r.verification.status, 'trusted', `case ${n}`);
    } catch (e) {
      if (e?.code === 'ERR_ASSERTION') throw e;
      assert.ok(e instanceof PackageError, `case ${n}: ${e?.name}: ${e?.message}`);
      refused++;
    }
  }
  assert.ok(refused > 1000, `only ${refused} refused`);
});
