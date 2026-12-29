import { test } from 'node:test';
import assert from 'node:assert/strict';
import { splitAtPivot, wordDuration, splitWords, pivotIndex } from '../app/js/rsvp.js';

test('pivot positions follow word length', () => {
  assert.deepEqual([1, 2, 5, 6, 9, 10, 13, 14].map(pivotIndex), [0, 1, 1, 2, 2, 3, 3, 4]);
});

test('splitAtPivot ignores surrounding punctuation', () => {
  assert.deepEqual(splitAtPivot('God'), { before: 'G', pivot: 'o', after: 'd' });
  assert.deepEqual(splitAtPivot('"Behold,'), { before: '"Be', pivot: 'h', after: 'old,' });
  assert.deepEqual(splitAtPivot('a'), { before: '', pivot: 'a', after: '' });
  assert.deepEqual(splitAtPivot('—'), { before: '', pivot: '—', after: '' });
});

test('splitAtPivot keeps Hebrew points and Greek accents attached', () => {
  const heb = splitAtPivot('בְּרֵאשִׁית');       // bereshit, 6 letters -> pivot index 2
  assert.equal(heb.before + heb.pivot + heb.after, 'בְּרֵאשִׁית');
  assert.equal(heb.pivot, 'א');
  const grk = splitAtPivot('λόγος');
  assert.deepEqual(grk, { before: 'λ', pivot: 'ό', after: 'γος' });
});

test('timing: punctuation and long words take longer', () => {
  const o = { wpm: 300 };              // 200 ms base
  assert.equal(wordDuration('and', o), 200);
  assert.equal(wordDuration('waters,', o), 300);
  assert.equal(wordDuration('day.', o), 440);
  assert.equal(wordDuration('day."', o), 440);
  assert.ok(wordDuration('righteousness', o) > 200);
  assert.equal(wordDuration('day.', { ...o, punctuationPauses: false }), 200);
  assert.equal(wordDuration('and', o, true), 240); // verse end breath
});

test('splitWords leaves out the LSV poetry-line mark "||" (Book Mode keeps it in the text)', () => {
  assert.deepEqual(splitWords('for my wound, || Even a young man'), ['for', 'my', 'wound,', 'Even', 'a', 'young', 'man']);
  assert.deepEqual(splitWords('a|b x'), ['a|b', 'x']);
});

test('splitWords drops empty tokens', () => {
  assert.deepEqual(splitWords('  In the  beginning '), ['In', 'the', 'beginning']);
});

test('splitAtPivot keeps Arabic and Persian letters joined across the cuts', () => {
  const Z = '\u200D';
  // Seen-lam join across the first cut.
  const w = splitAtPivot('سلام');
  assert.equal([w.before, w.pivot, w.after].join('').replaceAll(Z, ''), 'سلام');
  assert.ok(w.before.endsWith(Z) && w.pivot.startsWith(Z), JSON.stringify(w));
  // Alef never joins to the next letter: no joiner after it.
  const d = splitAtPivot('دارد'); // dal, alef, reh, dal: none join forward
  assert.ok(![d.before, d.pivot, d.after].join('').includes(Z), JSON.stringify(d));
  // Other scripts are unchanged.
  assert.deepEqual(splitAtPivot('God'), { before: 'G', pivot: 'o', after: 'd' });
});

test('splitWords splits Chinese with the word segmenter, keeping punctuation with its word', () => {
  const w = splitWords('起初，上帝創造天地。', 'zh-Hant');
  assert.equal(w.join(''), '起初，上帝創造天地。');
  assert.ok(w.length >= 3, w.join('|'));
  assert.ok(w.every((x) => /[\p{L}]/u.test(x)), 'no punctuation-only words');
  assert.deepEqual(splitWords('In the beginning', 'en'), ['In', 'the', 'beginning']);
});

test('splitWords splits Thai with the segmenter, ignoring uneven zero-width breaks', () => {
  const w = splitWords('เพราะว่า​พระเจ้าทรง​รักโลก', 'th');
  assert.equal(w.join(''), 'เพราะว่าพระเจ้าทรงรักโลก');
  assert.ok(w.length >= 4, w.join('|'));
  assert.deepEqual(splitWords('ဘုရားသခင် ၏သား​တော်', 'my'), ['ဘုရားသခင်', '၏သား', 'တော်']);
});
