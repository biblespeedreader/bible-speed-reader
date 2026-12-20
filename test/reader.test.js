import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Bible } from '../app/js/bible.js';
import { Reader } from '../app/js/reader.js';

const bible = new Bible({ id: 't', name: 'T' }, { books: [
  { id: 'GEN', chapters: [['In the beginning.', 'God said.'], ['Second chapter here.']] },
  { id: 'EXO', chapters: [['Now these.']] },
] });

/** Fake clock: collects scheduled callbacks so the test can step through them. */
function fakeTimers() {
  const q = [];
  return { q, setTimeout: (fn, ms) => (q.push({ fn, ms }), q.length), clearTimeout: () => q.splice(0) };
}

test('plays every word across chapter and book boundaries, then stops', () => {
  const t = fakeTimers();
  const seen = [];
  let ended = false;
  const r = new Reader(bible, { ...t, onWord: (w, p) => seen.push(`${p.b}.${p.c}.${p.v}:${w.w}`), onEnd: () => (ended = true) }, { wpm: 600 });
  r.play();
  while (t.q.length) t.q.shift().fn();
  assert.deepEqual(seen, [
    '0.0.0:In', '0.0.0:the', '0.0.0:beginning.', '0.0.1:God', '0.0.1:said.',
    '0.1.0:Second', '0.1.0:chapter', '0.1.0:here.', '1.0.0:Now', '1.0.0:these.',
  ]);
  assert.ok(ended);
  assert.equal(r.playing, false);
});

test('chapter start gets a longer pause', () => {
  const t = fakeTimers();
  const r = new Reader(bible, t, { wpm: 600 });
  r.seek(0, 0, 1); r.i = 4; // on "said." (last word of chapter 1)
  r.play(); t.q.shift().fn();  // advance into chapter 2
  assert.equal(r.c, 1);
  assert.ok(t.q[0].ms >= 400, `chapter pause was ${t.q[0].ms}ms`);
});

test('verse and chapter stepping', () => {
  const r = new Reader(bible, fakeTimers());
  r.seek(0, 0, 0);
  r.stepVerse(1); assert.deepEqual([r.b, r.c, r.current.v], [0, 0, 1]);
  r.stepVerse(1); assert.deepEqual([r.b, r.c, r.current.v], [0, 1, 0]);
  r.stepVerse(-1); assert.deepEqual([r.b, r.c, r.current.v], [0, 0, 1]);
  r.i += 1; r.stepVerse(-1); assert.deepEqual([r.c, r.current.v, r.i], [0, 1, 3]); // restart verse
  r.stepChapter(1); r.stepChapter(1); assert.deepEqual([r.b, r.c], [1, 0]);
  r.stepChapter(1); assert.deepEqual([r.b, r.c], [1, 0]); // end of canon: stays
  r.seek(99, 99, 99); assert.deepEqual([r.b, r.c], [1, 0]); // clamped
});

test('search is case-, punctuation- and accent-insensitive', () => {
  const g = new Bible({ id: 'g' }, { books: [{ id: 'JHN', chapters: [['Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν']] }] });
  assert.equal(g.search('ΛΟΓΟΣ').length, 1);
  assert.equal(g.search('εν αρχη').length, 1);
  assert.equal(bible.search('THE BEGINNING').length, 1);
  assert.equal(bible.search('beginning god').length, 0); // phrases don't span verses
  assert.equal(bible.search('   ').length, 0);
});

test('partial texts (daily readings) label, locate and limit correctly', () => {
  const part = new Bible({ id: 'demo-daily', abbr: 'DEMO', limited: true }, { books: [
    { id: 'JUD', start: { chapter: 1, verse: 10 }, chapters: [['But these people blaspheme.', 'Woe to them!']] },
  ] });
  assert.equal(part.label(0, 0, 0), 'Jude 1:10');
  assert.equal(part.label(0, 0, 1), 'Jude 1:11');
  assert.deepEqual(part.locate('JUD', 1, 11), { b: 0, c: 0, v: 1 });
  assert.equal(part.locate('JUD', 1, 3), null);
  assert.equal(part.locate('JHN', 3, 16), null);
  assert.deepEqual(bible.locate('GEN', 2, null), { b: 0, c: 1, v: 0 });
});

const memo = new Bible({ id: 'm', name: 'M' }, { books: [
  { id: 'JHN', chapters: [['One two.', 'Three four.', 'Five six.', 'Seven.']] },
] });

test('memorization loop repeats a verse range N times, then pauses at its start', () => {
  const t = fakeTimers();
  const seen = [];
  const loops = [];
  const r = new Reader(memo, { ...t, onWord: (w) => seen.push(w.w), onLoop: (l, done) => loops.push(l ? l.rep : `end:${done.completed}`) }, { wpm: 600 });
  r.setLoop({ from: 1, to: 2, times: 3 });
  seen.length = 0;
  r.play();
  while (t.q.length) t.q.shift().fn();
  const pass = ['Three', 'four.', 'Five', 'six.'];
  assert.deepEqual(seen, [...pass, ...pass, ...pass, 'Three']); // ends showing the range start
  assert.deepEqual(loops, [0, 1, 2, 'end:true']);
  assert.equal(r.loop, null);
  assert.equal(r.playing, false);
  assert.equal(r.position().v, 1);
});

test('repetitions get a pause; leaving the range ends the loop', () => {
  const t = fakeTimers();
  const ends = [];
  const r = new Reader(memo, { ...t, onLoop: (l, done) => !l && ends.push(done.completed) }, { wpm: 600 });
  r.setLoop({ from: 0, to: 0, times: 2 });
  r.play();
  t.q.shift().fn(); // "two."
  t.q.shift().fn(); // back to "One" for pass 2
  assert.equal(r.loop.rep, 1);
  assert.ok(t.q[0].ms >= 400, `gap was ${t.q[0].ms}ms`);
  r.stepVerse(1); // verse 2 is outside the range
  assert.equal(r.loop, null);
  assert.deepEqual(ends, [false]);
});

test('setLoop clamps the range and count', () => {
  const r = new Reader(memo, fakeTimers());
  r.setLoop({ from: 2, to: 99, times: 0 });
  assert.deepEqual({ ...r.loop }, { b: 0, c: 0, from: 2, to: 3, times: 1, rep: 0 });
  assert.equal(r.position().v, 2);
});
