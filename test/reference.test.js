import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseReference, resolveBook } from '../app/js/reference.js';

const cases = [
  ['John 3:16', ['JHN', 3, 16]],
  ['jn 3', ['JHN', 3, null]],
  ['john3:16', ['JHN', 3, 16]],
  ['1 Cor 13.4', ['1CO', 13, 4]],
  ['1cor 13', ['1CO', 13, null]],
  ['II Kings 2', ['2KI', 2, null]],
  ['Second Samuel 7:12', ['2SA', 7, 12]],
  ['Ps 23', ['PSA', 23, null]],
  ['psalm 119:105', ['PSA', 119, 105]],
  ['Song of Solomon 2', ['SNG', 2, null]],
  ['Jude 5', ['JUD', 1, 5]],
  ['Jude 1:5', ['JUD', 1, 5]],
  ['Philemon', ['PHM', null, null]],
  ['rev', ['REV', null, null]],
  ['Isaiah 53', ['ISA', 53, null]],
  ['1 John 4:8', ['1JN', 4, 8]],
  ['III John 2', ['3JN', 1, 2]],
  ['gene 1', ['GEN', 1, null]],
];
for (const [input, [bookId, chapter, verse]] of cases) {
  test(`parses "${input}"`, () => assert.deepEqual(parseReference(input), { bookId, chapter, verse }));
}

test('ambiguous or unknown books return null', () => {
  assert.equal(parseReference('jo 3'), null);   // Job / Joel / John / Jonah / Joshua
  assert.equal(parseReference('Hezekiah 1'), null);
  assert.equal(parseReference(''), null);
  assert.equal(parseReference('3:16'), null);
});

test('translation-supplied book names resolve', () => {
  assert.equal(resolveBook('Bereshit', [{ id: 'GEN', name: 'Bereshit' }]), 'GEN');
  assert.equal(resolveBook('בראשית', [{ id: 'GEN', name: 'בראשית' }]), 'GEN');
});
