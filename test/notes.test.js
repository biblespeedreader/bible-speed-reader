import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Notes, MAX_TEXT } from '../app/js/notes.js';

test('add, edit, delete by emptying, undo', () => {
  const saves = [];
  const notes = new Notes([], () => saves.push(1));
  const a = notes.add('JHN', 3, 18, 16, '  For God so loved…\r\nMy thoughts  ');
  assert.deepEqual([a.from, a.to], [16, 18]);            // reversed range is put in order
  assert.equal(a.text, 'For God so loved…\nMy thoughts'); // line breaks kept, ends trimmed
  assert.equal(notes.add('JHN', 3, 1, 1, '   '), null);   // nothing to save
  notes.update(a.id, 'Edited');
  assert.equal(notes.get(a.id).text, 'Edited');
  assert.equal(notes.update(a.id, ''), null);            // emptied: deleted
  assert.equal(notes.list.length, 0);
  notes.restore(a);
  assert.equal(notes.list.length, 1);
  assert.ok(saves.length >= 4);
});

test('chapter lookup and Bible order', () => {
  const notes = new Notes();
  notes.add('REV', 22, 21, 21, 'last');
  notes.add('GEN', 1, 3, 5, 'light');
  notes.add('GEN', 1, 1, 1, 'first');
  notes.add('JHN', 1, 1, 1, 'word');
  assert.deepEqual(notes.inChapter('GEN', 1).map((n) => n.text), ['light', 'first']);
  assert.deepEqual(notes.sorted().map((n) => n.text), ['first', 'light', 'word', 'last']);
});

test('stored notes are sanitised and capped', () => {
  const notes = new Notes([
    { id: 'x1', book: 'PSA', chapter: 23, from: 1, to: 6, text: 'Shepherd' },
    { book: 'PSA', chapter: 23, from: 4, to: 2, text: 'backwards' },
    { book: 'PSA', chapter: 0, from: 1, to: 1, text: 'no chapter' },
    { book: 'bad', chapter: 1, from: 1, to: 1, text: 'bad book' },
    { book: 'PSA', chapter: 1, from: 1, to: 1, text: '' },
    { book: 'PSA', chapter: 1, from: 1, to: 1, text: 'x'.repeat(MAX_TEXT + 50) },
  ]);
  assert.deepEqual(notes.list.map((n) => n.text.length), [8, MAX_TEXT]);
  assert.deepEqual(new Notes({}).list, []);
});
