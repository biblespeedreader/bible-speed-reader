import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

// The JavaScript importer (tools/import-vpl.js) and the Rust one (bsr import-vpl) must make the
// same Bible from the same file. Each line below is a case where they once differed (2026-12-26,
// found by comparing both on all 85 eBible files in the archive).
const SAMPLE = [
  'GEN 1:1 ¶ In the beginning [God] created',               // paragraph mark, KJV italics brackets
  'GEN 1:3 son of Jerubbesheth ? Was it — those prepared',   // spaces before punctuation, dashes
  'GEN 31:55 [32:1] Des Morgens aber stand Laban früh auf',  // the other numbering's verse number
  'GEN 50:26 en men leide hem in een kist in Egypte.﻿', // a byte-order mark inside the text
  'ROM 16:20 A graça de nosso Senhor Jesus} Cristo { seja',  // stray braces
  'GAL 2:19‏ ”شَریعت کے اِعتبار سے',                   // a direction mark after the verse number
  'ACT 13:38‎ text after a left-to-right mark',
  'PRO 24:22 First part.', 'PRO 24:22a Added part.',         // a lettered verse joins its base verse
  'SOL 1:1 Song', 'JOH 3:16 For God so loved',               // eBible's own book codes
  'XYZ 1:1 an unknown book is skipped',
  'LUK 9:9 ἐν τῷ ἱερῷ ⸀εὐλογοῦντες ‘p /’ ⟦καὶ⟧',             // Greek sigla and stray markup
].join('\n') + '\n';

const BSR = new URL('../rust/target/release/bsr', import.meta.url).pathname;

test('the JavaScript and Rust importers make the same Bible', { skip: !existsSync(BSR) && 'bsr not built (cargo build --release)' }, () => {
  const dir = mkdtempSync(join(tmpdir(), 'bsr-import-'));
  try {
    const src = join(dir, 'x_vpl.txt');
    writeFileSync(src, SAMPLE);
    const args = ['--id', 't', '--name', 'T', '--license', 'PD', '--lang', 'en', '--source', 'https://example.org/'];
    execFileSync(process.execPath, [new URL('../tools/import-vpl.js', import.meta.url).pathname, src, ...args, '--out', join(dir, 'js.json')], { stdio: 'pipe' });
    execFileSync(BSR, ['import-vpl', src, ...args, '--out', join(dir, 'rs.json')], { stdio: 'pipe' });
    const js = JSON.parse(readFileSync(join(dir, 'js.json'), 'utf8'));
    const rs = JSON.parse(readFileSync(join(dir, 'rs.json'), 'utf8'));
    assert.deepEqual(rs, js);
    assert.ok(js.content.books.length >= 6);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('both importers stop on a verse line they can\'t read (never drop text quietly)', { skip: !existsSync(BSR) && 'bsr not built' }, () => {
  const dir = mkdtempSync(join(tmpdir(), 'bsr-import-'));
  try {
    const src = join(dir, 'x_vpl.txt');
    writeFileSync(src, 'GEN 1:1 In the beginning\nGEN 1:2\nGEN 1:3 And God said\n'); // 1:2 has no text: unreadable
    const args = ['--id', 't', '--name', 'T', '--license', 'PD'];
    assert.throws(() => execFileSync(process.execPath, [new URL('../tools/import-vpl.js', import.meta.url).pathname, src, ...args, '--out', join(dir, 'js.json')], { stdio: 'pipe' }));
    assert.throws(() => execFileSync(BSR, ['import-vpl', src, ...args, '--out', join(dir, 'rs.json')], { stdio: 'pipe' }));
    assert.ok(!existsSync(join(dir, 'js.json')) && !existsSync(join(dir, 'rs.json')), 'nothing written');
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
