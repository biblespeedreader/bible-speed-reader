#!/usr/bin/env node
// Generate an Ed25519 publisher key. The private key signs packages; the public key goes into
// app/js/trusted-keys.js so the app shows packages signed by it as "Verified".
//   node tools/keygen.js [--name "Publisher name"] [--out keys/publisher.private.jwk] [--trust]
import { writeFile, readFile, access } from 'node:fs/promises';
import { parseArgs } from 'node:util';
import { generateSigningKey, keyFingerprint } from '../app/js/package.js';

const { values: a } = parseArgs({ options: {
  name: { type: 'string', default: 'Bible Speed Reader (development key)' },
  out: { type: 'string', default: 'keys/publisher.private.jwk' },
  trust: { type: 'boolean', default: false },
  force: { type: 'boolean', default: false },
} });

if (!a.force) {
  try { await access(a.out); console.error(`${a.out} already exists (use --force to replace it).`); process.exit(1); } catch {}
}
const { privateJwk, publicKey } = await generateSigningKey();
await writeFile(a.out, JSON.stringify(privateJwk, null, 2) + '\n', { mode: 0o600 });
console.log(`Private key: ${a.out}  (keep secret, back it up)`);
console.log(`Public key:  ${publicKey}`);
console.log(`Fingerprint: ${await keyFingerprint(publicKey)}`);

if (a.trust) {
  const file = 'app/js/trusted-keys.js';
  const src = await readFile(file, 'utf8');
  const entry = `  { name: ${JSON.stringify(a.name)}, publicKey: '${publicKey}' },\n`;
  await writeFile(file, src.replace(/(export const TRUSTED_KEYS = \[\n)/, `$1${entry}`));
  console.log(`Added to ${file}`);
}
