#!/usr/bin/env node
// Convert an eBible.org "verse per line" text (e.g. eng-kjv2006_vpl.txt) to the app's content JSON.
//   node tools/import-vpl.js <file_vpl.txt> --id kjv --name "King James Version" --abbr KJV \
//        --lang en [--dir ltr] --license "Public Domain" --source URL --out data/kjv.json \
//        [--order tanakh] [--names he | --usfm-names DIR] [--attribution "..."]
//
// --verbatim: keep every character of the verse (spacing normalized only), for "no derivatives"
// licences that forbid changing punctuation. --brace-notes: the source puts translator notes
// inside the verse as "{ … }" with *, + markers on the word (eBible's Danish 1907/1931).
// --name-tag toc1|h|toc2: which USFM line names the books (default: \toc2, or \h when \toc2 is cut short).
// --testament nt|ot: import only that part (e.g. when the other part is still under copyright).
// --drop-usfm-tag TAG (with --usfm-names DIR): leave out what the USFM marks with \TAG … \TAG*, which
// the VPL file prints as plain verse text (eBible's Hindi IRV puts its cross-references in \bdit:
// "(इब्रा. 1:10, इब्रा. 11:3)"). Each marked piece must be found in its verse, or the import stops.
//
// --usfm-names: each book's name in the Bible's own language, from the \toc2 (short name) or \h line
// of the eBible USFM files in DIR (the *_usfm.zip of the same translation).
//
// Lines look like "GEN 1:1 In the beginning ...". Lettered verses ("PRO 24:22a", Septuagint
// additions) are appended to their base verse so numbering stays standard.
import { readFile, writeFile, readdir } from 'node:fs/promises';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { BOOK_BY_ID, TANAKH_ORDER, HEBREW_NAMES } from '../app/js/books.js';
import { cleanVerse } from './clean-text.js';
import { BOOKS } from '../app/js/books.js';

const { values: a, positionals } = parseArgs({ allowPositionals: true, options: {
  id: { type: 'string' }, name: { type: 'string' }, abbr: { type: 'string' },
  lang: { type: 'string', default: 'en' }, dir: { type: 'string', default: 'ltr' },
  license: { type: 'string' }, source: { type: 'string' }, out: { type: 'string' },
  attribution: { type: 'string' }, order: { type: 'string' }, names: { type: 'string' },
  'usfm-names': { type: 'string' },
  verbatim: { type: 'boolean', default: false }, 'brace-notes': { type: 'boolean', default: false },
  testament: { type: 'string' }, 'name-tag': { type: 'string' }, 'drop-usfm-tag': { type: 'string' },
} });
if (!positionals[0] || !a.id || !a.name || !a.out || !a.license) {
  console.error('usage: import-vpl.js <vpl.txt> --id ID --name NAME --license LICENSE --out FILE [--abbr --lang --dir --source --attribution --order tanakh --names he]');
  process.exit(2);
}

// eBible VPL codes that differ from USFM ids.
const VPL_TO_USFM = {
  SOL: 'SNG', EZE: 'EZK', JOE: 'JOL', NAH: 'NAM', MAR: 'MRK', JOH: 'JHN',
  PHI: 'PHP', JAM: 'JAS', '1JO': '1JN', '2JO': '2JN', '3JO': '3JN',
  EPJ: 'LJE', PRM: 'MAN', DNG: 'DAG',
};

/** Book names from USFM headers: {GEN: 'التكوين', …}. */
const usfmNames = {};
if (a['usfm-names']) {
  for (const f of (await readdir(a['usfm-names'])).filter((x) => x.toLowerCase().endsWith('.usfm'))) {
    const t = await readFile(join(a['usfm-names'], f), 'utf8');
    const id = /^\\id\s+(\S+)/m.exec(t)?.[1];
    const tag = (k) => new RegExp(`^\\\\${k}\\s+(.+)$`, 'm').exec(t)?.[1]?.replace(/\u200B/gu, '').trim();
    const toc2 = tag('toc2'), h = tag('h'), toc1 = tag('toc1');
    // toc2 is meant to be a short name, but some sources put an abbreviation there ("യോഹ.", "Gi").
    const abbreviated = toc2 && h && (toc2.endsWith('.') ||
      (h.toLowerCase().startsWith(toc2.toLowerCase()) && h.length > toc2.length && h[toc2.length] !== ' '));
    let name = a['name-tag'] ? tag(a['name-tag']) : abbreviated ? h : (toc2 ?? h);
    if (!a['name-tag'] && abbreviated && name === name.toUpperCase() && toc1 && toc1 !== toc1.toUpperCase() && toc1.length <= name.length + 4) name = toc1;
    if (id && name && BOOK_BY_ID.has(id)) usfmNames[id] = name;
  }
}

/** Pieces of verse text the USFM marks with --drop-usfm-tag, by "BOOK c:v". */
const dropPieces = new Map();
if (a['drop-usfm-tag']) {
  if (!a['usfm-names']) { console.error('--drop-usfm-tag needs --usfm-names DIR'); process.exit(2); }
  const tag = a['drop-usfm-tag'].replace(/[^a-z0-9]/giu, '');
  const piece = new RegExp(`\\\\${tag}\\s(.*?)\\\\${tag}\\*`, 'gsu');
  for (const f of (await readdir(a['usfm-names'])).filter((x) => x.toLowerCase().endsWith('.usfm'))) {
    const t = await readFile(join(a['usfm-names'], f), 'utf8');
    const id = /^\\id\s+(\S+)/m.exec(t)?.[1];
    let c = 0;
    for (const part of t.split(/(?=\\[cv]\s+\d)/u)) {
      const cm = /^\\c\s+(\d+)/u.exec(part);
      if (cm) { c = Number(cm[1]); continue; }
      const vm = /^\\v\s+(\d+)/u.exec(part);
      if (!vm) continue;
      for (const m of part.matchAll(piece)) {
        const text = m[1].replace(/\\[a-z]+\d*\*?/gu, ' ').replace(/\s+/gu, ' ').trim();
        if (!text) continue;
        const key = `${id} ${c}:${Number(vm[1])}`;
        dropPieces.set(key, [...(dropPieces.get(key) ?? []), text]);
      }
    }
  }
}
const notDropped = [];

/** 'ot' for Genesis–Malachi, 'nt' for Matthew–Revelation, '' otherwise (deuterocanon). */
function testamentOf(id) {
  const i = BOOKS.findIndex((b) => b.id === id), mat = BOOKS.findIndex((b) => b.id === 'MAT');
  if (i < 0) return '';
  return i >= mat && i < mat + 27 ? 'nt' : i < 39 ? 'ot' : '';
}

const books = new Map();
const lines = (await readFile(positionals[0], 'utf8')).split(/\r?\n/);
let n = 0;
const skipped = new Set();
const unread = [];
for (const line of lines) {
  // Invisible direction marks can follow the verse number in right-to-left Bibles ("GAL 2:19\u200f …",
  // eBible's Urdu): allow them, or the whole verse would be lost.
  const m = /^(\S+)\s+(\d+):(\d+)([a-z]*)[\u200e\u200f\u061c]*\s(.*)$/u.exec(line);
  if (!m) {
    // Anything that starts like a verse line but can't be read stops the import: never drop text quietly.
    if (/^\S{3}\s+\d+:\d+/u.test(line)) unread.push(line.slice(0, 40));
    continue;
  }
  const id = VPL_TO_USFM[m[1]] ?? m[1];
  if (!BOOK_BY_ID.has(id)) { skipped.add(m[1]); continue; }
  if (a.testament && testamentOf(id) !== a.testament) continue;
  const c = Number(m[2]) - 1, v = Number(m[3]) - 1, suffix = m[4];
  let raw = m[5];
  for (const p of dropPieces.get(`${id} ${Number(m[2])}:${Number(m[3])}`) ?? []) {
    const flat = raw.replace(/\s+/gu, ' ');
    if (!flat.includes(p)) { notDropped.push(`${id} ${m[2]}:${m[3]} ${p.slice(0, 30)}`); continue; }
    raw = flat.replace(p, ' ');
  }
  if (a['brace-notes']) raw = raw.replace(/\{[^}]*\}/gu, ' ').replace(/[*+]+/gu, '');
  const text = a.verbatim ? raw.replace(/\s+/gu, ' ').trim() : cleanVerse(raw, a.lang);
  if (!books.has(id)) books.set(id, []);
  const chs = books.get(id);
  while (chs.length <= c) chs.push([]);
  while (chs[c].length < v) chs[c].push(''); // keep numbering aligned if a verse is absent
  if (suffix && chs[c][v]) chs[c][v] = `${chs[c][v]} ${text}`;
  else { chs[c][v] = text; n++; }
}
if (skipped.size) console.warn(`skipped unknown book codes: ${[...skipped].join(' ')}`);
if (notDropped.length) {
  console.error(`${notDropped.length} marked piece(s) not found in their verse, nothing written:\n  ${notDropped.slice(0, 10).join('\n  ')}`);
  process.exit(1);
}
if (unread.length) {
  console.error(`${unread.length} verse line(s) couldn't be read, nothing written:\n  ${unread.slice(0, 10).join('\n  ')}`);
  process.exit(1);
}

let ids = [...books.keys()];
if (a.order === 'tanakh') ids = TANAKH_ORDER.filter((id) => books.has(id)).concat(ids.filter((id) => !TANAKH_ORDER.includes(id)));

const meta = {
  id: a.id, name: a.name, abbr: a.abbr ?? a.id.toUpperCase(), lang: a.lang, dir: a.dir,
  license: a.license, source: a.source, attribution: a.attribution,
  modifications: a.verbatim
    ? 'Verse text only, every word and punctuation mark as published. Verse numbers, notes, headings and paragraph breaks are not shown, for word-by-word display.'
    : `Verse text only. Verse numbers, notes${a['brace-notes'] ? ' (and their markers)' : ''}, headings, paragraph markers and text-critical signs removed for word-by-word display; wording unchanged.`
      + (a.testament ? ` ${a.testament === 'nt' ? 'New' : 'Old'} Testament only.` : ''),
};
const content = {
  books: ids.map((id) => ({
    id,
    ...(a.names === 'he' && HEBREW_NAMES[id] ? { name: HEBREW_NAMES[id] } : {}),
    ...(usfmNames[id] ? { name: usfmNames[id] } : {}),
    chapters: books.get(id),
  })),
};
const empty = content.books.reduce((k, b) => k + b.chapters.flat().filter((v) => !v).length, 0);
await writeFile(a.out, JSON.stringify({ meta, content }));
console.log(`${a.out}: ${content.books.length} books, ${n} verses${empty ? `, ${empty} empty verse slots` : ''}`);
