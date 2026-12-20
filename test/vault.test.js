import { test } from 'node:test';
import assert from 'node:assert/strict';
import { deriveVaultKey, seal, unseal, isVault } from '../app/js/vault.js';

const FAST = 100_000; // the minimum the reader accepts; real locks use 600,000

test('notes and bookmarks lock with a passphrase and open only with it', async () => {
  const data = { notes: [{ id: 'a', text: 'Private thought on John 3:16' }], bookmarks: [{ id: 'b', name: 'Home' }] };
  const k = await deriveVaultKey('correct horse', undefined, FAST);
  const blob = await seal(data, k);
  assert.ok(isVault(blob));
  assert.ok(!JSON.stringify(blob).includes('Private'), 'nothing readable is stored');
  const { value, k: k2 } = await unseal(blob, 'correct horse');
  assert.deepEqual(value, data);
  await assert.rejects(unseal(blob, 'wrong horse!'), /Wrong passphrase/);
  // Each save has a fresh IV; the same key still opens it.
  const again = await seal(data, k2);
  assert.notEqual(again.iv, blob.iv);
  assert.equal(again.salt, blob.salt);
  assert.deepEqual((await unseal(again, 'correct horse')).value, data);
  // Tampering is detected.
  const bytes = Uint8Array.from(atob(blob.data), (c) => c.charCodeAt(0));
  bytes[0] ^= 1;
  await assert.rejects(unseal({ ...blob, data: btoa(String.fromCharCode(...bytes)) }, 'correct horse'), /Wrong passphrase/);
});

test('weak passphrases and odd blobs are refused', async () => {
  await assert.rejects(deriveVaultKey('short'), /at least 8/);
  assert.ok(!isVault({ v: 1, kdf: 'PBKDF2-SHA256', iterations: 10, salt: '', iv: '', data: '' }));
  assert.ok(!isVault(null));
  await assert.rejects(unseal({ v: 2 }, 'whatever123'), /damaged or from a newer version/);
});
