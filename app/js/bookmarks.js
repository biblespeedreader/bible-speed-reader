// Bookmarks: saved verses, kept on this device only.
//
// A bookmark stores the printed reference (book id + chapter + verse numbers), not positions in a
// file, so it works in every translation that contains the verse. `pinned` ones appear on the
// bookmarks toolbar, in list order.
import { t } from './i18n.js';

export const MAX_BOOKMARKS = 500;
export const MAX_NAME = 40;

/** @typedef {{id:string, book:string, chapter:number, verse:number, name:string, pinned:boolean, created:number}} Bookmark */

const BOOK_ID = /^[1-4A-Z][A-Z0-9]{2}$/;
const posInt = (n) => Number.isInteger(n) && n >= 0 && n < 10000;
const cleanName = (s) => String(s ?? '').replace(/[\u0000-\u001f\u007f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, MAX_NAME);

/** Drop anything malformed (stored data may be old, edited or corrupt). */
function sanitize(list) {
  if (!Array.isArray(list)) return [];
  const seen = new Set();
  const out = [];
  for (const x of list) {
    if (!x || typeof x !== 'object' || !BOOK_ID.test(x.book) || !posInt(x.chapter) || !posInt(x.verse)) continue;
    const id = typeof x.id === 'string' && /^[a-z0-9]{1,24}$/.test(x.id) && !seen.has(x.id) ? x.id : newId(seen);
    seen.add(id);
    out.push({
      id, book: x.book, chapter: x.chapter, verse: x.verse,
      name: cleanName(x.name), pinned: x.pinned !== false, created: Number(x.created) || 0,
    });
    if (out.length >= MAX_BOOKMARKS) break;
  }
  return out;
}

function newId(taken) {
  let id;
  do id = Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
  while (taken.has(id));
  return id;
}

export class Bookmarks {
  /** @param {unknown} stored  @param {(list:Bookmark[]) => void} [onChange] */
  constructor(stored = [], onChange = () => {}) {
    /** @type {Bookmark[]} */ this.list = sanitize(stored);
    this.onChange = onChange;
  }

  _changed() { this.onChange(this.list); }

  /** Replace the whole list (after unlocking or locking), without saving. */
  replaceAll(stored = []) { this.list = sanitize(stored); }

  get(id) { return this.list.find((x) => x.id === id) ?? null; }

  /** The bookmark at this reference, if any. */
  find(book, chapter, verse) {
    return this.list.find((x) => x.book === book && x.chapter === chapter && x.verse === verse) ?? null;
  }

  /** Bookmark a reference (pinned to the toolbar). Returns the existing one if already saved. */
  add(book, chapter, verse, name = '') {
    const existing = this.find(book, chapter, verse);
    if (existing) return existing;
    if (this.list.length >= MAX_BOOKMARKS) throw new Error(t('You can keep up to {n} bookmarks.', { n: MAX_BOOKMARKS }));
    const [b] = sanitize([{ book, chapter, verse, name, pinned: true, created: Date.now(), id: newId(new Set(this.list.map((x) => x.id))) }]);
    if (!b) throw new Error(t('Not a valid reference.'));
    this.list.push(b);
    this._changed();
    return b;
  }

  remove(id) {
    const i = this.list.findIndex((x) => x.id === id);
    if (i < 0) return null;
    const [gone] = this.list.splice(i, 1);
    this._changed();
    return gone;
  }

  /** Put a removed bookmark back where it was (undo). */
  restore(b, index = this.list.length) {
    if (this.get(b.id) || this.find(b.book, b.chapter, b.verse)) return;
    this.list.splice(Math.max(0, Math.min(index, this.list.length)), 0, ...sanitize([b]));
    this._changed();
  }

  rename(id, name) {
    const b = this.get(id);
    if (!b) return;
    b.name = cleanName(name);
    this._changed();
  }

  setPinned(id, pinned) {
    const b = this.get(id);
    if (!b) return;
    b.pinned = !!pinned;
    this._changed();
  }

  /** Move up (-1) or down (+1) in the list, which is also the toolbar order. */
  move(id, delta) {
    const i = this.list.findIndex((x) => x.id === id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= this.list.length) return;
    [this.list[i], this.list[j]] = [this.list[j], this.list[i]];
    this._changed();
  }

  pinned() { return this.list.filter((x) => x.pinned); }

  toJSON() { return this.list; }
}
