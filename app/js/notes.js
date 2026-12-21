// Personal notes on a verse or a range of verses, kept on this device only (not encrypted).
//
// Like bookmarks, a note stores the printed reference (book id, chapter, first and last verse),
// so it shows in every translation that has those verses.

import { t } from './i18n.js';
import { BOOKS } from './books.js';

export const MAX_NOTES = 2000;
export const MAX_TEXT = 10_000;

/** @typedef {{id:string, book:string, chapter:number, from:number, to:number, text:string, created:number, updated:number}} Note */

const BOOK_ID = /^[1-4A-Z][A-Z0-9]{2}$/;
const ORDER = new Map(BOOKS.map((b, i) => [b.id, i]));
const posInt = (n) => Number.isInteger(n) && n > 0 && n < 10000;
// Keep line breaks; drop other control characters.
const cleanText = (s) => String(s ?? '').replace(/\r\n?/g, '\n').replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, '').trim().slice(0, MAX_TEXT);

function newId(taken) {
  let id;
  do id = Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
  while (taken.has(id));
  return id;
}

function sanitize(list) {
  if (!Array.isArray(list)) return [];
  const seen = new Set();
  const out = [];
  for (const x of list) {
    if (!x || typeof x !== 'object' || !BOOK_ID.test(x.book) || !posInt(x.chapter) || !posInt(x.from) || !posInt(x.to) || x.to < x.from) continue;
    const text = cleanText(x.text);
    if (!text) continue;
    const id = typeof x.id === 'string' && /^[a-z0-9]{1,24}$/.test(x.id) && !seen.has(x.id) ? x.id : newId(seen);
    seen.add(id);
    out.push({ id, book: x.book, chapter: x.chapter, from: x.from, to: x.to, text, created: Number(x.created) || 0, updated: Number(x.updated) || 0 });
    if (out.length >= MAX_NOTES) break;
  }
  return out;
}

export class Notes {
  /** @param {unknown} stored  @param {(list:Note[]) => void} [onChange] */
  constructor(stored = [], onChange = () => {}) {
    /** @type {Note[]} */ this.list = sanitize(stored);
    this.onChange = onChange;
  }

  _changed() { this.onChange(this.list); }

  /** Replace the whole list (after unlocking or locking), without saving. */
  replaceAll(stored = []) { this.list = sanitize(stored); }

  get(id) { return this.list.find((n) => n.id === id) ?? null; }

  /** Add a note on verses from..to (printed numbers) of one chapter. Empty text adds nothing. */
  add(book, chapter, from, to, text) {
    if (this.list.length >= MAX_NOTES) throw new Error(t('You can keep up to {n} notes.', { n: MAX_NOTES }));
    const now = Date.now();
    const [n] = sanitize([{ id: newId(new Set(this.list.map((x) => x.id))), book, chapter, from: Math.min(from, to), to: Math.max(from, to), text, created: now, updated: now }]);
    if (!n) return null;
    this.list.push(n);
    this._changed();
    return n;
  }

  /** Change a note's text; empty text deletes it. Returns the note, or null if deleted. */
  update(id, text) {
    const n = this.get(id);
    if (!n) return null;
    const t = cleanText(text);
    if (!t) { this.remove(id); return null; }
    n.text = t;
    n.updated = Date.now();
    this._changed();
    return n;
  }

  remove(id) {
    const i = this.list.findIndex((n) => n.id === id);
    if (i < 0) return null;
    const [gone] = this.list.splice(i, 1);
    this._changed();
    return gone;
  }

  restore(n) {
    if (this.get(n.id)) return;
    const [ok] = sanitize([n]);
    if (!ok) return;
    this.list.push(ok);
    this._changed();
  }

  /** Notes touching a chapter, for Book Mode markers. */
  inChapter(book, chapter) { return this.list.filter((n) => n.book === book && n.chapter === chapter); }

  /** All notes in Bible order (then by verse), for the notes list. */
  sorted() {
    return [...this.list].sort((a, b) => (ORDER.get(a.book) ?? 999) - (ORDER.get(b.book) ?? 999)
      || a.chapter - b.chapter || a.from - b.from || a.to - b.to || a.created - b.created);
  }

  toJSON() { return this.list; }
}
