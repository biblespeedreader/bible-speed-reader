import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { extname, relative } from 'node:path';
import { strip, projectImages } from '../tools/strip-metadata.mjs';

// Images must carry no metadata (EXIF, XMP, C2PA "Content Credentials", text chunks): they can
// name the software, device or people that made them. Fix: node tools/strip-metadata.mjs
test('no image in the project carries metadata', () => {
  const dirty = projectImages().filter((f) => !strip(readFileSync(f), extname(f)).equals(readFileSync(f)));
  assert.deepEqual(dirty.map((f) => relative(process.cwd(), f)), []);
});

test('the stripper removes metadata and keeps the image', () => {
  // A PNG: signature, IHDR, a tEXt chunk, IDAT, IEND (CRCs aren't checked by the stripper).
  const chunk = (type, data) => {
    const b = Buffer.alloc(12 + data.length);
    b.writeUInt32BE(data.length, 0);
    b.write(type, 4, 'latin1');
    data.copy(b, 8);
    return b;
  };
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = chunk('IHDR', Buffer.alloc(13, 1));
  const idat = chunk('IDAT', Buffer.from('pixels'));
  const iend = chunk('IEND', Buffer.alloc(0));
  const png = Buffer.concat([sig, ihdr, chunk('tEXt', Buffer.from('Software\0Some generator')), chunk('caBX', Buffer.from('c2pa')), idat, iend]);
  assert.deepEqual(strip(png, '.png'), Buffer.concat([sig, ihdr, idat, iend]));
  // A JPEG: SOI, APP0 JFIF, APP1 Exif, COM, APP11 (C2PA), SOS…EOI.
  const seg = (m, body) => Buffer.concat([Buffer.from([0xff, m]), Buffer.from([0, body.length + 2]), body]);
  const jfif = seg(0xe0, Buffer.from('JFIF\0\x01\x01'));
  const scan = Buffer.from([0xff, 0xda, 0, 2, 1, 2, 3, 0xff, 0xd9]);
  const jpg = Buffer.concat([Buffer.from([0xff, 0xd8]), jfif, seg(0xe1, Buffer.from('Exif\0\0data')), seg(0xfe, Buffer.from('comment')), seg(0xeb, Buffer.from('JP c2pa')), scan]);
  assert.deepEqual(strip(jpg, '.jpg'), Buffer.concat([Buffer.from([0xff, 0xd8]), jfif, scan]));
});
