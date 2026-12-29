// Pure RSVP helpers: tokenizing, optimal-recognition-point (ORP) split, and word timing.
// No DOM access here so it can be unit-tested in Node and reused by any front end.

const graphemer = typeof Intl !== 'undefined' && Intl.Segmenter
  ? new Intl.Segmenter(undefined, { granularity: 'grapheme' })
  : null;

/** Split a string into user-perceived characters (keeps Hebrew points / Greek accents attached). */
export function graphemes(s) {
  return graphemer ? Array.from(graphemer.segment(s), (g) => g.segment) : Array.from(s);
}

const LETTER = /[\p{L}\p{N}]/u;
/** A word that is only a poetry-line mark (the LSV's "||"). */
const POETRY_LINE = /^\|+$/u;

/** Languages written without spaces between words: split with the dictionary in Intl.Segmenter. */
const NO_SPACES = /^(zh|ja|th)\b/i;  // written without spaces between words
const wordSegmenters = new Map();

/**
 * Plain words only: verse text is already stripped of numbers/notes by the importer.
 * Chinese and Japanese have no spaces, so their words come from Intl.Segmenter; punctuation
 * and quote marks stay attached to the word before (an opening mark to the word after),
 * as a space-separated word would carry them.
 */
export function splitWords(text, lang = '') {
  if (!NO_SPACES.test(lang) || typeof Intl === 'undefined' || !Intl.Segmenter) {
    // The LSV marks its poetry lines with a "||" between words: kept in the text (Book Mode shows
    // it), but never flashed on its own in Speed Read (publisher, 2026-12-28).
    return text.split(/[\s\u200B]+/u).filter((w) => w && !POETRY_LINE.test(w));  // U+200B: zero-width word break
  }
  let seg = wordSegmenters.get(lang);
  if (!seg) wordSegmenters.set(lang, (seg = new Intl.Segmenter(lang, { granularity: 'word' })));
  const words = [];
  let open = '';
  // Sources' own zero-width breaks are uneven (Thai KJV); the segmenter does better without them.
  for (const { segment, isWordLike } of seg.segment(text.replace(/\u200B/gu, ''))) {
    const s = segment.replace(/\s+/gu, '');
    if (!s) continue;
    if (isWordLike) { words.push(open + s); open = ''; }
    else if (/^[「『（《〈【“‘(\[]+$/u.test(s) || !words.length) open += s;
    else words[words.length - 1] += s;
  }
  if (open) words.length ? (words[words.length - 1] += open) : words.push(open);
  return words;
}

/** Index (in letters) of the fixation point for a word of `len` letters. */
export function pivotIndex(len) {
  if (len <= 1) return 0;
  if (len <= 5) return 1;
  if (len <= 9) return 2;
  if (len <= 13) return 3;
  return 4;
}

/**
 * Split a word into {before, pivot, after} around its ORP.
 * Leading/trailing punctuation is ignored when choosing the pivot letter.
 */
export function splitAtPivot(word) {
  const g = graphemes(word);
  const letterPos = [];
  g.forEach((ch, i) => { if (LETTER.test(ch)) letterPos.push(i); });
  if (letterPos.length === 0) return { before: '', pivot: word, after: '' };
  const p = letterPos[pivotIndex(letterPos.length)];
  const before = g.slice(0, p), after = g.slice(p + 1);
  // Arabic-script letters join their neighbours, but the three parts are shown as separate boxes,
  // which would break the joins. A zero-width joiner on each side of a cut keeps each letter's
  // joined shape, only where the two letters really connect.
  const left = before.length > 0 && joins(before.at(-1), g[p]);
  const right = after.length > 0 && joins(g[p], after[0]);
  return {
    before: before.join('') + (left ? ZWJ : ''),
    pivot: (left ? ZWJ : '') + g[p] + (right ? ZWJ : ''),
    after: (right ? ZWJ : '') + after.join(''),
  };
}

const ZWJ = '\u200D';
/** Arabic-script letters (Arabic, Persian, Urdu, Pashto…). */
const ARABIC = /^[\u0620-\u064A\u066E-\u06D3\u06D5\u06EE-\u06FF\u0750-\u077F\u08A0-\u08C9]/u;
/** Letters that join only to the letter before them, never to the next (alef, dal, reh, waw…). */
const RIGHT_ONLY = /^[\u0622-\u0625\u0627\u0629\u062F-\u0632\u0648\u0671-\u0673\u0675-\u0677\u0688-\u0699\u06C0\u06C3-\u06CB\u06CD\u06CF\u06D2\u06D3\u06D5\u06EE\u06EF\u0759-\u075B\u076B\u076C\u0771\u0773\u0774\u0778\u0779]/u;
/** Letters that join to neither side (hamza). */
const NON_JOINING = /^[\u0621\u0674]/u;
/** Does the letter cluster `a` connect to the next one, `b` (in reading order)? */
function joins(a, b) {
  return ARABIC.test(a) && ARABIC.test(b) && !RIGHT_ONLY.test(a) && !NON_JOINING.test(a) && !NON_JOINING.test(b);
}

const CLOSERS = /[\s"'”’»)\]›]+$/u;
const SENTENCE_END = /[.!?׃。؟]$/u;   // includes Hebrew sof pasuq
const CLAUSE_END = /[,;:·—–׀،]$/u;    // includes Greek ano teleia

export const DEFAULT_TIMING = {
  wpm: 300,
  punctuationPauses: true,
  sentenceFactor: 2.2,
  clauseFactor: 1.5,
  verseEndFactor: 1.2,
  longWordThreshold: 8,
};

/** Milliseconds to show `word`. `isVerseEnd` adds a small breath at verse boundaries. */
export function wordDuration(word, opts = {}, isVerseEnd = false) {
  const o = { ...DEFAULT_TIMING, ...opts };
  const base = 60000 / Math.max(50, o.wpm);
  const letters = graphemes(word).filter((c) => LETTER.test(c)).length;
  let factor = 1;
  if (letters > o.longWordThreshold) factor += Math.min(0.8, (letters - o.longWordThreshold) * 0.1);
  if (o.punctuationPauses) {
    const tail = word.replace(CLOSERS, '');
    if (SENTENCE_END.test(tail)) factor = Math.max(factor, o.sentenceFactor);
    else if (CLAUSE_END.test(tail)) factor = Math.max(factor, o.clauseFactor);
    if (isVerseEnd) factor = Math.max(factor, o.verseEndFactor);
  }
  return Math.round(base * factor);
}
