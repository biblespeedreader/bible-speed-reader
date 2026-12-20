// In-memory Bible model: books -> chapters -> verses (plain strings), plus word streams and search.
import { bookName } from './books.js';
import { splitWords } from './rsvp.js';

export class Bible {
  /**
   * @param {object} meta  package metadata ({id, name, abbr, lang, dir, ...})
   * @param {{books: {id:string, name?:string, chapters:string[][]}[]}} content
   */
  constructor(meta, content) {
    this.meta = meta;
    this.dir = meta.dir === 'rtl' ? 'rtl' : 'ltr';
    this.books = content.books.map((b) => ({
      id: b.id,
      name: b.name || bookName(b.id),
      chapters: b.chapters,
      // Partial texts (e.g. a daily reading of "Jude 1:10-18") start part-way into a book.
      start: { chapter: b.start?.chapter ?? 1, verse: b.start?.verse ?? 1 },
      // A separate part of this edition (e.g. "apocrypha"), named and explained in meta.sections.
      section: typeof b.section === 'string' ? b.section : null,
    }));
    /** True when only part of the Bible is present (daily readings of licensed translations). */
    this.limited = !!meta.limited;
    this._index = new Map(this.books.map((b, i) => [b.id, i]));
    // Official notes and section headings, by verse: "b:c:v" (indices). Printed numbers in the package:
    // footnotes [[c, v, text]] or [[c, v, text, "x"]] (a cross-reference); headings [[c, v, text, kind]],
    // shown before that verse (kind: "ms" major section, "s" heading, "s2" sub-heading, "r" parallel
    // passages, "sp" speaker, "qa" acrostic letter, "cd" chapter summary).
    this._notes = new Map();
    this._heads = new Map();
    const place = (list, b, into, make) => {
      if (!Array.isArray(list)) return;
      const { start } = this.books[b];
      for (const n of list) {
        if (!Array.isArray(n) || typeof n[2] !== 'string') continue;
        const c = Number(n[0]) - start.chapter;
        const v = Number(n[1]) - 1 - (c === 0 ? start.verse - 1 : 0);
        if (!(c >= 0 && v >= 0 && v < this.verseCount(b, c))) continue;
        const key = `${b}:${c}:${v}`;
        if (!into.has(key)) into.set(key, []);
        into.get(key).push(make(n));
      }
    };
    content.books.forEach((book, b) => {
      place(book.footnotes, b, this._notes, (n) => ({ t: n[2], x: n[3] === 'x' ? true : undefined }));
      place(book.headings, b, this._heads, (n) => ({ t: n[2], k: typeof n[3] === 'string' ? n[3] : 's' }));
    });
    this._tokCache = new Map();
    this._searchText = null;
  }

  bookIndex(id) { return this._index.get(id) ?? -1; }
  bookNames() { return this.books.map((b) => ({ id: b.id, name: b.name })); }
  chapterCount(b) { return this.books[b]?.chapters.length ?? 0; }
  verseCount(b, c) { return this.books[b]?.chapters[c]?.length ?? 0; }
  verseText(b, c, v) { return this.books[b]?.chapters[c]?.[v] ?? ''; }
  /** The translation's official footnotes on a verse (plain text). */
  footnotes(b, c, v) { return this.notes(b, c, v).map((n) => n.t); }
  /** The same, with each note's kind when the package says it: [{t, x}] (x: true for a cross-reference). */
  notes(b, c, v) { return this._notes.get(`${b}:${c}:${v}`) ?? []; }
  get hasFootnotes() { return this._notes.size > 0; }
  /** The publisher's headings printed before a verse: [{t, k}] (k: the kind, see above). */
  headings(b, c, v) { return this._heads.get(`${b}:${c}:${v}`) ?? []; }
  get hasHeadings() { return this._heads.size > 0; }

  /** Printed chapter / verse numbers for 0-based indices. */
  chapterNumber(b, c) { return c + (this.books[b]?.start.chapter ?? 1); }
  verseNumber(b, c, v) { return v + 1 + (c === 0 ? (this.books[b]?.start.verse ?? 1) - 1 : 0); }

  /** "John 3:16" style label; indices are 0-based. */
  label(b, c, v) {
    const book = this.books[b];
    if (!book) return '';
    const ch = this.chapterNumber(b, c);
    return v == null ? `${book.name} ${ch}` : `${book.name} ${ch}:${this.verseNumber(b, c, v)}`;
  }

  /**
   * Indices for a printed reference (1-based chapter/verse, either may be null).
   * Returns null if the book is absent or — for limited texts — the reference isn't included.
   */
  locate(bookId, chapter, verse) {
    const b = this.bookIndex(bookId);
    if (b < 0) return null;
    const { start } = this.books[b];
    const c = (chapter ?? start.chapter) - start.chapter;
    const v = (verse ?? (c === 0 ? start.verse : 1)) - 1 - (c === 0 ? start.verse - 1 : 0);
    if (this.limited && (c < 0 || c >= this.chapterCount(b) || v < 0 || v >= this.verseCount(b, c))) return null;
    return this.clamp(b, c, v);
  }

  /**
   * Word stream for one chapter: [{w, v, last}] where v is the 0-based verse and `last`
   * marks the final word of a verse. Cached (small LRU) since chapters are re-entered often.
   */
  chapterWords(b, c) {
    const key = `${b}:${c}`;
    let toks = this._tokCache.get(key);
    if (toks) return toks;
    toks = [];
    const verses = this.books[b]?.chapters[c] ?? [];
    verses.forEach((text, v) => {
      const words = splitWords(text, this.meta.lang);
      words.forEach((w, i) => toks.push({ w, v, last: i === words.length - 1 }));
    });
    this._tokCache.set(key, toks);
    if (this._tokCache.size > 8) this._tokCache.delete(this._tokCache.keys().next().value);
    return toks;
  }

  /** Index of the first word of verse v in chapterWords(b, c). */
  wordIndexOfVerse(b, c, v) {
    const toks = this.chapterWords(b, c);
    const i = toks.findIndex((t) => t.v >= v);
    return i < 0 ? Math.max(0, toks.length - 1) : i;
  }

  /** Clamp a (book, chapter, verse) triple into range. */
  clamp(b, c = 0, v = 0) {
    b = Math.min(Math.max(0, b), this.books.length - 1);
    c = Math.min(Math.max(0, c), this.chapterCount(b) - 1);
    v = Math.min(Math.max(0, v), Math.max(0, this.verseCount(b, c) - 1));
    return { b, c, v };
  }

  /** Next / previous chapter across book boundaries; null at either end of the canon. */
  stepChapter(b, c, dir) {
    c += dir;
    if (c >= this.chapterCount(b)) { b += 1; c = 0; }
    else if (c < 0) { b -= 1; c = b >= 0 ? this.chapterCount(b) - 1 : 0; }
    if (b < 0 || b >= this.books.length) return null;
    return { b, c };
  }

  /**
   * Case-, accent- and pointing-insensitive phrase search.
   * @returns {{b:number,c:number,v:number,text:string}[]}
   */
  search(query, limit = 500) {
    const q = normalizeForSearch(query).trim();
    if (!q) return [];
    if (!this._searchText) {
      this._searchText = this.books.map((bk) => bk.chapters.map((ch) => ch.map(normalizeForSearch)));
    }
    const out = [];
    for (let b = 0; b < this.books.length; b++) {
      const chs = this._searchText[b];
      for (let c = 0; c < chs.length; c++) {
        for (let v = 0; v < chs[c].length; v++) {
          if (chs[c][v].includes(q)) {
            out.push({ b, c, v, text: this.books[b].chapters[c][v] });
            if (out.length >= limit) return out;
          }
        }
      }
    }
    return out;
  }
}

/** Lowercase, strip combining marks (accents, Hebrew niqqud/cantillation), collapse whitespace. */
export function normalizeForSearch(s) {
  return s.normalize('NFD').replace(/\p{M}+/gu, '').toLowerCase()
    .replace(/[ς]/g, 'σ')
    .replace(/[^\p{L}\p{N}\s]+/gu, '')
    .replace(/\s+/g, ' ');
}
