#!/usr/bin/env node
// Remove metadata from the project's images: EXIF, XMP, IPTC, comments, text chunks and C2PA
// "Content Credentials" (which image generators stamp on their output). Pixels are untouched.
//
//   node tools/strip-metadata.mjs            # strip every image in the project, in place
//   node tools/strip-metadata.mjs --check    # list images that still carry metadata (exit 1)
//   node tools/strip-metadata.mjs FILE…      # just these files
//
// JPEG keeps JFIF, Adobe and ICC colour segments; PNG keeps the chunks that affect how it looks;
// WebP keeps image, animation and ICC chunks; ICO has its embedded PNGs cleaned. No dependencies.

import { readFileSync, writeFileSync, readdirSync, lstatSync } from 'node:fs';
import { join, extname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(fileURLToPath(new URL('.', import.meta.url)), '..');
const SKIP_DIRS = new Set(['node_modules', 'target', 'models', 'dist', '.gradle', 'build', '.git']);
export const IMAGE_EXT = new Set(['.jpg', '.jpeg', '.png', '.webp', '.ico']);

// ---------- JPEG ----------
function stripJpeg(buf) {
  if (buf[0] !== 0xff || buf[1] !== 0xd8) throw new Error('not a JPEG');
  const out = [buf.subarray(0, 2)];
  let i = 2;
  while (i + 4 <= buf.length) {
    if (buf[i] !== 0xff) throw new Error('bad JPEG segment');
    const marker = buf[i + 1];
    if (marker === 0xff) { i++; continue; } // fill byte
    if (marker === 0xda) { out.push(buf.subarray(i)); break; } // start of scan: the rest is image data
    if (marker === 0xd9) { out.push(buf.subarray(i, i + 2)); break; }
    const len = buf.readUInt16BE(i + 2);
    const seg = buf.subarray(i, i + 2 + len);
    const id = buf.subarray(i + 4, i + 4 + 14).toString('latin1');
    const keep = (marker < 0xe0 || marker > 0xef) && marker !== 0xfe // not APPn, not COM
      || marker === 0xe0 && id.startsWith('JFIF')
      || marker === 0xe2 && id.startsWith('ICC_PROFILE')
      || marker === 0xee && id.startsWith('Adobe');
    if (keep) out.push(seg);
    i += 2 + len;
  }
  return Buffer.concat(out);
}

// ---------- PNG ----------
const PNG_SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const PNG_KEEP = new Set(['IHDR', 'PLTE', 'IDAT', 'IEND', 'tRNS', 'gAMA', 'cHRM', 'sRGB', 'iCCP', 'sBIT', 'pHYs', 'acTL', 'fcTL', 'fdAT']);
function stripPng(buf) {
  if (!buf.subarray(0, 8).equals(PNG_SIG)) throw new Error('not a PNG');
  const out = [PNG_SIG];
  let i = 8;
  while (i + 12 <= buf.length) {
    const len = buf.readUInt32BE(i);
    const type = buf.subarray(i + 4, i + 8).toString('latin1');
    if (PNG_KEEP.has(type)) out.push(buf.subarray(i, i + 12 + len));
    i += 12 + len;
    if (type === 'IEND') break;
  }
  return Buffer.concat(out);
}

// ---------- WebP ----------
const WEBP_KEEP = new Set(['VP8 ', 'VP8L', 'VP8X', 'ALPH', 'ANIM', 'ANMF', 'ICCP']);
function stripWebp(buf) {
  if (buf.subarray(0, 4).toString('latin1') !== 'RIFF' || buf.subarray(8, 12).toString('latin1') !== 'WEBP') throw new Error('not a WebP');
  const chunks = [];
  let i = 12;
  while (i + 8 <= buf.length) {
    const type = buf.subarray(i, i + 4).toString('latin1');
    const len = buf.readUInt32LE(i + 4);
    const end = i + 8 + len + (len & 1);
    if (WEBP_KEEP.has(type)) chunks.push(Buffer.from(buf.subarray(i, Math.min(end, buf.length))));
    i = end;
  }
  // VP8X flags say whether EXIF (bit 3) and XMP (bit 2) chunks follow: clear them.
  for (const c of chunks) if (c.subarray(0, 4).toString('latin1') === 'VP8X') c[8] &= ~0x0c;
  const body = Buffer.concat(chunks);
  const head = Buffer.alloc(12);
  head.write('RIFF', 0, 'latin1');
  head.writeUInt32LE(body.length + 4, 4);
  head.write('WEBP', 8, 'latin1');
  return Buffer.concat([head, body]);
}

// ---------- ICO (embedded PNGs cleaned; BMP entries carry no metadata) ----------
function stripIco(buf) {
  if (buf.readUInt16LE(0) !== 0 || buf.readUInt16LE(2) !== 1) throw new Error('not an ICO');
  const n = buf.readUInt16LE(4);
  const images = [];
  for (let k = 0; k < n; k++) {
    const e = 6 + 16 * k;
    const size = buf.readUInt32LE(e + 8);
    const off = buf.readUInt32LE(e + 12);
    let data = buf.subarray(off, off + size);
    if (data.subarray(0, 8).equals(PNG_SIG)) data = stripPng(data);
    images.push({ entry: Buffer.from(buf.subarray(e, e + 16)), data });
  }
  let off = 6 + 16 * n;
  for (const im of images) {
    im.entry.writeUInt32LE(im.data.length, 8);
    im.entry.writeUInt32LE(off, 12);
    off += im.data.length;
  }
  return Buffer.concat([buf.subarray(0, 6), ...images.map((im) => im.entry), ...images.map((im) => im.data)]);
}

/** The image without metadata (unchanged if it had none). */
export function strip(buf, ext) {
  switch (ext.toLowerCase()) {
    case '.jpg': case '.jpeg': return stripJpeg(buf);
    case '.png': return stripPng(buf);
    case '.webp': return stripWebp(buf);
    case '.ico': return stripIco(buf);
    default: throw new Error(`unsupported image type ${ext}`);
  }
}

/** Every image file in the project (outside build output and downloads). */
export function projectImages(dir = ROOT) {
  const out = [];
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue;
    const p = join(dir, name);
    const st = lstatSync(p);
    if (st.isSymbolicLink()) continue;
    if (st.isDirectory()) out.push(...projectImages(p));
    else if (IMAGE_EXT.has(extname(name).toLowerCase())) out.push(p);
  }
  return out;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const args = process.argv.slice(2);
  const check = args.includes('--check');
  const files = args.filter((a) => a !== '--check');
  const list = files.length ? files : projectImages();
  let dirty = 0;
  for (const f of list) {
    const buf = readFileSync(f);
    const clean = strip(buf, extname(f));
    if (clean.equals(buf)) continue;
    dirty++;
    const rel = relative(ROOT, f);
    if (check) console.log(`metadata: ${rel} (${buf.length - clean.length} bytes)`);
    else { writeFileSync(f, clean); console.log(`stripped: ${rel} (${buf.length - clean.length} bytes removed)`); }
  }
  if (check && dirty) process.exit(1);
  if (!dirty) console.log(`${list.length} images, no metadata.`);
}
