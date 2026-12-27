// .bsr package format — signed (Ed25519), compressed (gzip), optionally encrypted (AES-256-GCM).
// Uses only Web Crypto + CompressionStream so the same code runs in browsers, Tauri, and Node.
//
// Layout:  "BSR1" | uint32 BE header length | header JSON (UTF-8) | payload
// payload: gzip(content JSON)               when header.encryption == null
//          AES-GCM(gzip(content JSON))      otherwise (key = PBKDF2-SHA256(passphrase, salt))
//
// The signature covers the metadata and SHA-256 of the *uncompressed content JSON*, so it proves
// who published the text no matter how the file was transported or (re)encrypted. Encryption hides
// the text from casual inspection; it is the signature that makes tampering detectable.
import { t } from './i18n.js';

const MAGIC = 'BSR1';
const SIG_CONTEXT = 'BSR1-SIGNATURE\n';
export const PBKDF2_ITERATIONS = 600_000;

const subtle = globalThis.crypto.subtle;
const enc = new TextEncoder();
const dec = new TextDecoder();

export class PackageError extends Error {
  constructor(code, message) { super(message); this.code = code; }
}

// ---------- encoding helpers ----------
export function toB64(bytes) {
  bytes = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
export function fromB64(b64) {
  const s = atob(b64);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}
const hex = (bytes) => Array.from(bytes, (x) => x.toString(16).padStart(2, '0')).join('');

async function sha256(bytes) { return new Uint8Array(await subtle.digest('SHA-256', bytes)); }

async function pipe(bytes, stream) {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
}
const gzip = (b) => pipe(b, new CompressionStream('gzip'));
const gunzip = (b) => pipe(b, new DecompressionStream('gzip'));

/** Deterministic JSON (sorted keys) so signatures are stable. */
export function canonicalJSON(v) {
  if (Array.isArray(v)) return `[${v.map(canonicalJSON).join(',')}]`;
  if (v && typeof v === 'object') {
    return `{${Object.keys(v).sort().filter((k) => v[k] !== undefined)
      .map((k) => `${JSON.stringify(k)}:${canonicalJSON(v[k])}`).join(',')}}`;
  }
  return JSON.stringify(v);
}

function signedMessage(meta, contentHashB64) {
  return enc.encode(`${SIG_CONTEXT}${canonicalJSON(meta)}\n${contentHashB64}`);
}

/** Short human-checkable fingerprint of a raw Ed25519 public key. */
export async function keyFingerprint(publicKeyB64) {
  const h = hex(await sha256(fromB64(publicKeyB64)));
  return h.slice(0, 16).match(/.{4}/g).join('-');
}

async function deriveKey(passphrase, salt, iterations, usage) {
  const base = await subtle.importKey('raw', enc.encode(passphrase.normalize('NFC')), 'PBKDF2', false, ['deriveKey']);
  return subtle.deriveKey(
    { name: 'PBKDF2', hash: 'SHA-256', salt, iterations },
    base, { name: 'AES-GCM', length: 256 }, false, [usage],
  );
}

// ---------- keys ----------
export async function generateSigningKey() {
  const kp = await subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify']);
  return {
    privateJwk: await subtle.exportKey('jwk', kp.privateKey),
    publicKey: toB64(await subtle.exportKey('raw', kp.publicKey)),
  };
}

export async function importSigningKey(privateJwk) {
  const priv = await subtle.importKey('jwk', privateJwk, { name: 'Ed25519' }, false, ['sign']);
  const x = privateJwk.x.replace(/-/g, '+').replace(/_/g, '/');
  return { privateKey: priv, publicKey: x + '='.repeat((4 - (x.length % 4)) % 4) };
}

// ---------- pack ----------
/**
 * @param {object} meta     {id, name, abbr, lang, dir, license, source, ...}
 * @param {object} content  {books:[{id, name?, chapters:[[verse,...],...]}]}
 * @param {{privateKey:CryptoKey, publicKey:string}} signer
 * @param {{passphrase?:string, iterations?:number}} [opts]
 */
export async function pack(meta, content, signer, opts = {}) {
  const json = enc.encode(canonicalJSON(content));
  const contentSha256 = toB64(await sha256(json));
  const signature = toB64(await subtle.sign({ name: 'Ed25519' }, signer.privateKey, signedMessage(meta, contentSha256)));

  const header = { format: 1, meta, encryption: null, contentSha256, publicKey: signer.publicKey, signature };
  let payload = await gzip(json);

  if (opts.passphrase) {
    // Encrypted packages reveal nothing but the format: the metadata, hash, signature and
    // publisher key are sealed alongside the text with the same derived key.
    const salt = crypto.getRandomValues(new Uint8Array(16));
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const metaIv = crypto.getRandomValues(new Uint8Array(12));
    const iterations = opts.iterations ?? PBKDF2_ITERATIONS;
    const key = await deriveKey(opts.passphrase, salt, iterations, 'encrypt');
    payload = new Uint8Array(await subtle.encrypt({ name: 'AES-GCM', iv }, key, payload));
    const inner = enc.encode(JSON.stringify({ meta, contentSha256, signature, publicKey: signer.publicKey }));
    header.sealedMeta = toB64(await subtle.encrypt({ name: 'AES-GCM', iv: metaIv }, key, inner));
    header.encryption = {
      alg: 'AES-256-GCM', kdf: 'PBKDF2-SHA256', iterations,
      salt: toB64(salt), iv: toB64(iv), metaIv: toB64(metaIv),
    };
    header.meta = header.contentSha256 = header.signature = header.publicKey = null;
  }

  const headerBytes = enc.encode(JSON.stringify(header));
  const out = new Uint8Array(8 + headerBytes.length + payload.length);
  out.set(enc.encode(MAGIC), 0);
  new DataView(out.buffer).setUint32(4, headerBytes.length);
  out.set(headerBytes, 8);
  out.set(payload, 8 + headerBytes.length);
  return out;
}

// ---------- unpack ----------
export function readHeader(bytes) {
  bytes = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  if (bytes.length < 8 || dec.decode(bytes.subarray(0, 4)) !== MAGIC) {
    throw new PackageError('format', t('Not a Bible Speed Reader package (.bsr).'));
  }
  const len = new DataView(bytes.buffer, bytes.byteOffset).getUint32(4);
  if (8 + len > bytes.length) throw new PackageError('format', t('Package is truncated.'));
  let header;
  try { header = JSON.parse(dec.decode(bytes.subarray(8, 8 + len))); } catch { header = null; }
  // A damaged header is refused like any other damage (found by test/fuzz.test.js).
  if (!header || typeof header !== 'object' || Array.isArray(header)) throw new PackageError('format', t('Package content is corrupted.'));
  if (header.format !== 1) throw new PackageError('format', t('Unsupported package format {format}.', { format: header.format }));
  return { header, payload: bytes.subarray(8 + len) };
}

export function isEncrypted(bytes) { return !!readHeader(bytes).header.encryption; }

/**
 * @param {Uint8Array|ArrayBuffer} bytes
 * @param {{passphrase?:string, trustedKeys?:{name:string, publicKey:string}[]}} opts
 * @returns {Promise<{meta:object, content:object, verification:{status:'trusted'|'untrusted', publisher:string|null, fingerprint:string}}>}
 *  Throws PackageError with code 'format' | 'passphrase' | 'tampered'.
 */
export async function unpack(bytes, opts = {}) {
  const { header, payload } = readHeader(bytes);
  let { meta, contentSha256, signature, publicKey } = header;
  let compressed = payload;

  if (header.encryption) {
    const e = header.encryption;
    if (!opts.passphrase) throw new PackageError('passphrase', t('This package is encrypted. A passphrase is required.'));
    let key;
    try {
      key = await deriveKey(opts.passphrase, fromB64(e.salt), e.iterations, 'decrypt');
      const inner = await subtle.decrypt({ name: 'AES-GCM', iv: fromB64(e.metaIv) }, key, fromB64(header.sealedMeta));
      ({ meta, contentSha256, signature, publicKey } = JSON.parse(dec.decode(inner)));
      compressed = new Uint8Array(await subtle.decrypt({ name: 'AES-GCM', iv: fromB64(e.iv) }, key, payload));
    } catch {
      throw new PackageError('passphrase', t('Wrong passphrase, or the file is damaged.'));
    }
  }

  let json;
  try { json = await gunzip(compressed); } catch { throw new PackageError('tampered', t('Package content is corrupted.')); }

  const actual = toB64(await sha256(json));
  if (actual !== contentSha256) throw new PackageError('tampered', t('Text does not match its signature — it has been modified.'));

  let ok = false;
  try {
    const pub = await subtle.importKey('raw', fromB64(publicKey), { name: 'Ed25519' }, false, ['verify']);
    ok = await subtle.verify({ name: 'Ed25519' }, pub, fromB64(signature), signedMessage(meta, contentSha256));
  } catch { ok = false; }
  if (!ok) throw new PackageError('tampered', t('Signature is invalid — the text or its details have been modified.'));

  const trusted = (opts.trustedKeys ?? []).find((k) => k.publicKey === publicKey);
  return {
    meta,
    content: JSON.parse(dec.decode(json)),
    verification: {
      status: trusted ? 'trusted' : 'untrusted',
      publisher: trusted?.name ?? null,
      fingerprint: await keyFingerprint(publicKey),
    },
  };
}
