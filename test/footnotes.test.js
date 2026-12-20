import { test } from 'node:test';
import assert from 'node:assert/strict';
import { findRefs, isCrossRef, noteParts } from '../app/js/footnotes.js';
import { Bible } from '../app/js/bible.js';

const refs = (t) => findRefs(t).map((r) => `${r.bookId} ${r.chapter}:${r.verse}${r.verseEnd ? `-${r.verseEnd}` : ''}`);

test('finds verse references in BSB and KJV notes', () => {
  assert.deepEqual(refs('Cited in 2 Corinthians 4:6'), ['2CO 4:6']);
  assert.deepEqual(refs('Cited in Matthew 19:4 and Mark 10:6'), ['MAT 19:4', 'MRK 10:6']);
  assert.deepEqual(refs('Greek Aram, a variant of Ram; also in verse 4; see 1 Chronicles 2:9–10.'), ['1CH 2:9-10']);
  assert.deepEqual(refs('Cited in Psalm 110:1; see also Song of Songs 2:1'), ['PSA 110:1', 'SNG 2:1']);
  assert.deepEqual(refs('See Isaiah 1:9; 2:3–4'), ['ISA 1:9', 'ISA 2:3-4']);
  assert.deepEqual(refs('1ch 11:11 he lift…: from whom he…: Heb. slain'), ['1CH 11:11']);
});

test('plain footnotes are not cross-references', () => {
  for (const t of ['Literally day one', 'firmament: Heb. expansion', 'Or a canopy; also in verses 7, 8, 14', 'Heb. 70 years', 'chapter 3:2 of the scroll']) {
    assert.equal(isCrossRef(t), false, t);
  }
  assert.equal(isCrossRef('Cited in Romans 4:3'), true);
});

test('noteParts keeps all the text and marks the links', () => {
  const t = 'Cited in Matthew 19:4 and Mark 10:6';
  const parts = noteParts(t);
  assert.equal(parts.map((p) => p.text).join(''), t);
  assert.deepEqual(parts.filter((p) => p.ref).map((p) => p.text), ['Matthew 19:4', 'Mark 10:6']);
});

test('Bible exposes footnotes by verse, ignoring bad entries', () => {
  const bible = new Bible({ id: 't', lang: 'en' }, { books: [
    { id: 'GEN', chapters: [['a', 'b', 'c'], ['d']], footnotes: [[1, 3, 'Cited in John 1:1'], [1, 3, 'second'], [2, 1, 'x'], [9, 1, 'no chapter'], [1, 9, 'no verse'], 'junk', [1, 1, 42]] },
    { id: 'EXO', chapters: [['e']] },
  ] });
  assert.deepEqual(bible.footnotes(0, 0, 2), ['Cited in John 1:1', 'second']);
  assert.deepEqual(bible.footnotes(0, 1, 0), ['x']);
  assert.deepEqual(bible.footnotes(0, 0, 0), []);
  assert.deepEqual(bible.footnotes(1, 0, 0), []);
  assert.equal(bible.hasFootnotes, true);
});

test('Bible keeps marked cross-references and headings, placed by printed numbers', () => {
  const bible = new Bible({ id: 't', lang: 'sv' }, { books: [
    { id: 'GEN', chapters: [['a', 'b', 'c'], ['d', 'e']],
      footnotes: [[1, 2, 'Hebr. adám'], [1, 2, 'Joh 1:1', 'x'], [9, 1, 'no such chapter']],
      headings: [[1, 1, 'Skapelsen.', 's'], [1, 1, '(Joh 1:1–5)', 'r'], [2, 2, 'Del två', 's2'], [2, 9, 'gone', 's'], [1, 1, 42]] },
    { id: 'JUD', chapters: [['x', 'y']], start: { chapter: 1, verse: 2 }, headings: [[1, 3, 'Late start']] },
  ] });
  assert.deepEqual(bible.notes(0, 0, 1), [{ t: 'Hebr. adám', x: undefined }, { t: 'Joh 1:1', x: true }]);
  assert.deepEqual(bible.footnotes(0, 0, 1), ['Hebr. adám', 'Joh 1:1']);
  assert.deepEqual(bible.headings(0, 0, 0), [{ t: 'Skapelsen.', k: 's' }, { t: '(Joh 1:1–5)', k: 'r' }]);
  assert.deepEqual(bible.headings(0, 1, 1), [{ t: 'Del två', k: 's2' }]);
  assert.deepEqual(bible.headings(0, 1, 0), []);
  assert.deepEqual(bible.headings(1, 0, 1), [{ t: 'Late start', k: 's' }]);  // verse 3 of a book starting at 1:2
  assert.ok(bible.hasHeadings && bible.hasFootnotes);
  assert.equal(new Bible({ id: 'u' }, { books: [{ id: 'GEN', chapters: [['a']] }] }).hasHeadings, false);
});

test('Bible keeps each book\'s section (the Apocrypha), ignoring bad values', () => {
  const bible = new Bible({ id: 't', sections: { apocrypha: { name: 'Apokryfiset kirjat', context: 'x' } } }, { books: [
    { id: 'MAL', chapters: [['a']] }, { id: 'TOB', chapters: [['b']], section: 'apocrypha' }, { id: 'MAT', chapters: [['c']], section: 7 },
  ] });
  assert.deepEqual(bible.books.map((b) => b.section), [null, 'apocrypha', null]);
});
