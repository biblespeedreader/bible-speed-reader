// Optional lock for the reader's personal data (notes and bookmarks).
//
// Stored as { v: 1, kdf: 'PBKDF2-SHA256', iterations, salt, iv, data } (base64), where
// data = AES-256-GCM(JSON) with the key PBKDF2-SHA256(passphrase, salt). The key is derived once
// per unlock and kept in memory (not extractable) until the app closes or is locked again; each
// save uses a fresh IV. A forgotten passphrase can't be recovered.
import { t } from './i18n.js';

export const VAULT_ITERATIONS = 600_000;
export const MIN_PASSPHRASE = 8;
const AAD = new TextEncoder().encode('bsr-vault-v1');
const subtle = globalThis.crypto.subtle;

const b64 = (bytes) => btoa(String.fromCharCode(...bytes));
const unb64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

/** A key for a new or existing lock: {key, salt, iterations}. */
export async function deriveVaultKey(passphrase, salt = crypto.getRandomValues(new Uint8Array(16)), iterations = VAULT_ITERATIONS) {
  if (typeof passphrase !== 'string' || passphrase.length < MIN_PASSPHRASE) throw new Error(t('Use at least {n} characters.', { n: MIN_PASSPHRASE }));
  const base = await subtle.importKey('raw', new TextEncoder().encode(passphrase.normalize('NFC')), 'PBKDF2', false, ['deriveKey']);
  const key = await subtle.deriveKey({ name: 'PBKDF2', hash: 'SHA-256', salt, iterations }, base, { name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
  return { key, salt, iterations };
}

/** Encrypt `value` (anything JSON) with a key from deriveVaultKey. */
export async function seal(value, k) {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ct = new Uint8Array(await subtle.encrypt({ name: 'AES-GCM', iv, additionalData: AAD }, k.key, new TextEncoder().encode(JSON.stringify(value))));
  return { v: 1, kdf: 'PBKDF2-SHA256', iterations: k.iterations, salt: b64(k.salt), iv: b64(iv), data: b64(ct) };
}

/** Is this a stored lock this version can open? */
export function isVault(blob) {
  return !!blob && blob.v === 1 && blob.kdf === 'PBKDF2-SHA256' && Number.isInteger(blob.iterations)
    && blob.iterations >= 100_000 && blob.iterations <= 10_000_000
    && typeof blob.salt === 'string' && typeof blob.iv === 'string' && typeof blob.data === 'string';
}

/** Open a lock: {value, k} (k encrypts later saves), or throws "Wrong passphrase." */
export async function unseal(blob, passphrase) {
  if (!isVault(blob)) throw new Error(t('The saved notes are damaged or from a newer version.'));
  let k;
  try { k = await deriveVaultKey(passphrase, unb64(blob.salt), blob.iterations); } catch { throw new Error(t('Wrong passphrase.')); }
  try {
    const pt = await subtle.decrypt({ name: 'AES-GCM', iv: unb64(blob.iv), additionalData: AAD }, k.key, unb64(blob.data));
    return { value: JSON.parse(new TextDecoder().decode(pt)), k };
  } catch {
    throw new Error(t('Wrong passphrase.'));
  }
}
