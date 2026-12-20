// Parse human references like "John 3:16", "jn 3", "1 Cor 13.4", "II Kings 2", "Jude 5".
import { BOOKS, SINGLE_CHAPTER } from './books.js';

const ORDINALS = [
  [/^(iii|third|3rd)\s*/, '3'],
  [/^(ii|second|2nd)\s*/, '2'],
  [/^(i|first|1st)\s+/, '1'],
];

function normBook(s) {
  let t = s.toLowerCase().normalize('NFKC').trim();
  for (const [re, n] of ORDINALS) {
    if (re.test(t)) { t = t.replace(re, n); break; }
  }
  return t.replace(/[\s.]+/g, '');
}

/** Build a lookup of normalized name -> book id. `extra` = [{id, name}] from the loaded translation. */
function buildIndex(extra = []) {
  const exact = new Map();
  const names = [];
  const add = (key, id) => {
    const k = normBook(key);
    if (k && !exact.has(k)) exact.set(k, id);
    names.push([k, id]);
  };
  for (const b of BOOKS) {
    add(b.name, b.id);
    add(b.id, b.id);
    for (const a of b.aliases) add(a, b.id);
  }
  for (const e of extra) if (e.name) add(e.name, e.id);
  return { exact, names };
}

const defaultIndex = buildIndex();

/** Resolve a book string to a USFM id, or null. Unique-prefix matching is allowed. */
export function resolveBook(str, extra) {
  const idx = extra?.length ? buildIndex(extra) : defaultIndex;
  const k = normBook(str);
  if (!k) return null;
  if (idx.exact.has(k)) return idx.exact.get(k);
  const hits = new Set(idx.names.filter(([n]) => n.startsWith(k)).map(([, id]) => id));
  return hits.size === 1 ? [...hits][0] : null;
}

const REF_RE = /^\s*(.*?[^\d\s.:])\s*(?:(\d+)\s*(?:[:.,]\s*(\d+))?)?\s*$/u;

/**
 * @returns {{bookId:string, chapter:number|null, verse:number|null} | null}
 * chapter/verse are 1-based as typed by the user.
 */
export function parseReference(input, extra) {
  const m = REF_RE.exec(String(input ?? ''));
  if (!m) return null;
  const bookId = resolveBook(m[1], extra);
  if (!bookId) return null;
  let chapter = m[2] ? Number(m[2]) : null;
  let verse = m[3] ? Number(m[3]) : null;
  if (SINGLE_CHAPTER.has(bookId) && chapter !== null && verse === null && chapter > 1) {
    verse = chapter;
    chapter = 1;
  }
  return { bookId, chapter, verse };
}
