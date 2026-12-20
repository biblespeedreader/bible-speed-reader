import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Bookmarks, MAX_NAME } from '../app/js/bookmarks.js';

test('add, find, no duplicates, saved on every change', () => {
  const saves = [];
  const bm = new Bookmarks([], (list) => saves.push(list.length));
  const a = bm.add('JHN', 3, 16);
  assert.equal(a.pinned, true);
  assert.equal(bm.add('JHN', 3, 16), a);        // same verse: the existing bookmark
  bm.add('PSA', 23, 1, 'The shepherd');
  assert.equal(bm.find('PSA', 23, 1).name, 'The shepherd');
  assert.equal(bm.find('PSA', 23, 2), null);
  assert.deepEqual(saves, [1, 2]);
});

test('rename, pin, reorder, remove and undo', () => {
  const bm = new Bookmarks();
  const a = bm.add('GEN', 1, 1);
  const b = bm.add('JHN', 1, 1);
  const c = bm.add('REV', 22, 21);
  bm.rename(a.id, '  In   the\nbeginning  ');
  assert.equal(a.name, 'In the beginning');
  bm.rename(a.id, 'x'.repeat(100));
  assert.equal(a.name.length, MAX_NAME);
  bm.setPinned(b.id, false);
  assert.deepEqual(bm.pinned().map((x) => x.book), ['GEN', 'REV']);
  bm.move(c.id, -1);
  bm.move(c.id, -1);
  bm.move(c.id, -1);                              // already first: no-op
  assert.deepEqual(bm.list.map((x) => x.book), ['REV', 'GEN', 'JHN']);
  const gone = bm.remove(a.id);
  assert.deepEqual(bm.list.map((x) => x.book), ['REV', 'JHN']);
  bm.restore(gone, 1);
  assert.deepEqual(bm.list.map((x) => x.book), ['REV', 'GEN', 'JHN']);
});

test('stored data is sanitised', () => {
  const bm = new Bookmarks([
    { id: 'a1', book: 'JHN', chapter: 3, verse: 16, name: 'Love', pinned: false },
    { id: 'a1', book: 'ROM', chapter: 8, verse: 28 },              // duplicate id: gets a new one
    { book: '<img>', chapter: 1, verse: 1 },                        // bad book id
    { book: 'GEN', chapter: -1, verse: 1 },
    { book: 'GEN', chapter: 1.5, verse: 1 },
    null, 'junk',
  ]);
  assert.equal(bm.list.length, 2);
  assert.equal(bm.list[0].pinned, false);
  assert.notEqual(bm.list[1].id, 'a1');
  assert.equal(bm.list[1].pinned, true);
  assert.deepEqual(new Bookmarks('not a list').list, []);
  assert.throws(() => bm.add('xx', 1, 1), /valid/);
});
