#!/usr/bin/env node
// Build a signed (optionally encrypted) .bsr package from content JSON produced by an importer.
//   node tools/pack.js data/kjv.json --key keys/publisher.private.jwk --out app/library/kjv.bsr [--library]
//   BSR_PASSPHRASE='...' node tools/pack.js data/kjv.json --key ... --out kjv-sealed.bsr --encrypt
// --library also lists the package in app/library/index.json so the app offers it at startup.
import { readFile, writeFile } from 'node:fs/promises';
import { basename, dirname, join } from 'node:path';
import { parseArgs } from 'node:util';
import { pack, importSigningKey, keyFingerprint } from '../app/js/package.js';

const { values: a, positionals } = parseArgs({ allowPositionals: true, options: {
  key: { type: 'string', default: 'keys/publisher.private.jwk' },
  out: { type: 'string' },
  encrypt: { type: 'boolean', default: false },
  library: { type: 'boolean', default: false },
} });
if (!positionals[0] || !a.out) {
  console.error('usage: pack.js <content.json> --out FILE.bsr [--key JWK] [--encrypt] [--library]');
  process.exit(2);
}

const { meta, content } = JSON.parse(await readFile(positionals[0], 'utf8'));
const signer = await importSigningKey(JSON.parse(await readFile(a.key, 'utf8')));

let passphrase;
if (a.encrypt) {
  passphrase = process.env.BSR_PASSPHRASE;
  if (!passphrase || passphrase.length < 8) {
    console.error('--encrypt needs BSR_PASSPHRASE set to a passphrase of at least 8 characters.');
    process.exit(2);
  }
}

const bytes = await pack(meta, content, signer, { passphrase });
await writeFile(a.out, bytes);
console.log(`${a.out}: ${(bytes.length / 1024).toFixed(0)} KiB, signed by ${await keyFingerprint(signer.publicKey)}${passphrase ? ', encrypted' : ''}`);

if (a.library) {
  const indexPath = join(dirname(a.out), 'index.json');
  let index = { packages: [] };
  try { index = JSON.parse(await readFile(indexPath, 'utf8')); } catch {}
  const entry = { file: basename(a.out), id: meta.id, name: meta.name, abbr: meta.abbr, lang: meta.lang, encrypted: !!passphrase };
  index.packages = index.packages.filter((p) => p.file !== entry.file).concat(entry);
  await writeFile(indexPath, JSON.stringify(index, null, 2) + '\n');
  console.log(`listed in ${indexPath}`);
}
