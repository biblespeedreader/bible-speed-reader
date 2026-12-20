// Official footnotes of a translation (packaged beside the verse text: books[i].footnotes =
// [[chapter, verse, "text"], …]). A note that cites another verse ("Cited in Matthew 19:4") is a
// cross-reference; the rest ("Literally day one", "Heb. expansion") are footnotes. Settings can
// show or hide each kind.

import { resolveBook } from './reference.js';

// "2 Corinthians 4:6", "Psalm 110:1", "Song of Songs 2:1", "1ch 11:11" (KJV margins), "9:10–12".
const REF = /\b(?:([1-3])\s?)?([A-Za-z][a-z]+(?:\s(?:of\s)?[A-Z][a-z]+)?)\.?\s(\d{1,3}):(\d{1,3})(?:\s?[–-]\s?(\d{1,3}))?/g;
// A following "; 5:3" in the same book.
const MORE = /^\s*;\s*(\d{1,3}):(\d{1,3})(?:\s?[–-]\s?(\d{1,3}))?/;

/**
 * Verse references in a note: [{start, end, bookId, chapter, verse, verseEnd}] in text order.
 * @param {string} text  @param {{id:string, name:string}[]} [books] the translation's own book names
 */
export function findRefs(text, books) {
  const out = [];
  REF.lastIndex = 0;
  for (let m; (m = REF.exec(text));) {
    // "Song of Songs" is a two-word name; "in Matthew" isn't: try the whole phrase, then its last word.
    let bookId = resolveBook(`${m[1] ? `${m[1]} ` : ''}${m[2]}`, books);
    let start = m.index;
    if (!bookId && !m[1] && m[2].includes(' ')) {
      const last = m[2].split(' ').at(-1);
      bookId = resolveBook(last, books);
      start = m.index + m[0].indexOf(last);
    }
    if (!bookId) continue;
    const ref = (s, end, c, v, e) => ({ start: s, end, bookId, chapter: Number(c), verse: Number(v), verseEnd: e ? Number(e) : null });
    out.push(ref(start, m.index + m[0].length, m[3], m[4], m[5]));
    // Chained "Isaiah 1:9; 2:3" keeps the book.
    let at = REF.lastIndex;
    for (let n; (n = MORE.exec(text.slice(at)));) {
      const s = at + n[0].search(/\d/);
      at += n[0].length;
      out.push(ref(s, at, n[1], n[2], n[3]));
    }
    REF.lastIndex = at;
  }
  return out;
}

/** Is this note a cross-reference (does it cite another verse)? */
export const isCrossRef = (text, books) => findRefs(text, books).length > 0;

/**
 * Split a note into text and reference parts for display: [{text} | {text, ref}].
 * @param {string} text @param {{id:string, name:string}[]} [books]
 */
export function noteParts(text, books) {
  const parts = [];
  let at = 0;
  for (const r of findRefs(text, books)) {
    if (r.start > at) parts.push({ text: text.slice(at, r.start) });
    parts.push({ text: text.slice(r.start, r.end), ref: r });
    at = r.end;
  }
  if (at < text.length) parts.push({ text: text.slice(at) });
  return parts;
}
