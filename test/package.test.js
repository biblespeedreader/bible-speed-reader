import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pack, unpack, generateSigningKey, importSigningKey, readHeader, isEncrypted, PackageError } from '../app/js/package.js';

const meta = { id: 't', name: 'Test', abbr: 'TST', lang: 'en', dir: 'ltr', license: 'Public Domain' };
const content = { books: [{ id: 'GEN', chapters: [['In the beginning God created the heaven and the earth.', 'And the earth was without form.']] }] };

async function signer() {
  const { privateJwk, publicKey } = await generateSigningKey();
  const s = await importSigningKey(privateJwk);
  assert.equal(s.publicKey, publicKey);
  return s;
}

test('round-trips a signed package and reports trust', async () => {
  const s = await signer();
  const bytes = await pack(meta, content, s);
  const trusted = await unpack(bytes, { trustedKeys: [{ name: 'Me', publicKey: s.publicKey }] });
  assert.deepEqual(trusted.content, content);
  assert.deepEqual(trusted.meta, meta);
  assert.equal(trusted.verification.status, 'trusted');
  assert.equal(trusted.verification.publisher, 'Me');
  const stranger = await unpack(bytes, { trustedKeys: [] });
  assert.equal(stranger.verification.status, 'untrusted');
});

test('detects a modified word in the compressed payload', async () => {
  const s = await signer();
  // Build a "forged" package: same header (signature), different content.
  const good = await pack(meta, content, s);
  const forgedContent = structuredClone(content);
  forgedContent.books[0].chapters[0][0] = 'In the beginning nobody created anything.';
  const forged = await pack(meta, forgedContent, s);
  const { header } = readHeader(good);
  const { payload } = readHeader(forged);
  const hb = new TextEncoder().encode(JSON.stringify(header));
  const spliced = new Uint8Array(8 + hb.length + payload.length);
  spliced.set(good.subarray(0, 4)); new DataView(spliced.buffer).setUint32(4, hb.length);
  spliced.set(hb, 8); spliced.set(payload, 8 + hb.length);
  await assert.rejects(unpack(spliced), (e) => e instanceof PackageError && e.code === 'tampered');
});

test('detects metadata edits and re-hashed content without a new signature', async () => {
  const s = await signer();
  const bytes = await pack(meta, content, s);
  const { header, payload } = readHeader(bytes);
  header.meta = { ...header.meta, name: 'Altered' };
  const hb = new TextEncoder().encode(JSON.stringify(header));
  const out = new Uint8Array(8 + hb.length + payload.length);
  out.set(bytes.subarray(0, 4)); new DataView(out.buffer).setUint32(4, hb.length);
  out.set(hb, 8); out.set(payload, 8 + hb.length);
  await assert.rejects(unpack(out), (e) => e.code === 'tampered');
});

test('flipping a ciphertext/compressed byte is rejected', async () => {
  const s = await signer();
  const bytes = await pack(meta, content, s);
  bytes[bytes.length - 20] ^= 0xff;
  await assert.rejects(unpack(bytes), (e) => e.code === 'tampered');
});

test('encrypted packages hide metadata and need the passphrase', async () => {
  const s = await signer();
  const bytes = await pack(meta, content, s, { passphrase: 'correct horse battery', iterations: 1000 });
  assert.ok(isEncrypted(bytes));
  const raw = new TextDecoder('latin1').decode(bytes);
  for (const leak of ['Test', 'TST', 'beginning', s.publicKey]) assert.ok(!raw.includes(leak), `leaks ${leak}`);
  await assert.rejects(unpack(bytes), (e) => e.code === 'passphrase');
  await assert.rejects(unpack(bytes, { passphrase: 'wrong' }), (e) => e.code === 'passphrase');
  const ok = await unpack(bytes, { passphrase: 'correct horse battery', trustedKeys: [{ name: 'Me', publicKey: s.publicKey }] });
  assert.deepEqual(ok.content, content);
  assert.equal(ok.verification.status, 'trusted');
});

test('rejects non-package files', async () => {
  await assert.rejects(unpack(new TextEncoder().encode('hello world')), (e) => e.code === 'format');
});
