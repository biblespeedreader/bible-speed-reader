// Daily rotation for licensed translations that may only be shown in limited portions.
//
// Everyone gets the same reading on the same UTC day, worked out from the date alone. That keeps
// a relay to ~1 upstream request per day no matter how many people read, and lets the relay
// refuse anything that isn't today's reading (so it can't be used to pull a whole Bible).
//
// Each reading is at most one chapter, never more than LIMITS.maxVerses verses, and never more
// than LIMITS.maxBookShare of its book; long-enough chapters of short books are split in parts.
import { BOOKS } from './books.js';
import { EN_VERSES } from './versification-en.js';

/** Strictest of the publisher terms we follow (≤500 verses and ≤½ of a book stored). */
export const LIMITS = { maxVerses: 500, maxBookShare: 0.45 };
export const PLAN_EPOCH = '2026-01-01'; // day 0 = first reading

/** @typedef {{book:string, chapter:number, from:number, to:number, whole:boolean}} Reading (1-based, inclusive) */

/** @returns {Reading[]} the whole rotation, in canonical order. */
export function buildPlan(versification = EN_VERSES, limits = LIMITS) {
  const plan = [];
  for (const { id } of BOOKS) {
    const chapters = versification[id];
    if (!chapters) continue;
    const bookTotal = chapters.reduce((a, b) => a + b, 0);
    const maxPart = Math.min(limits.maxVerses, Math.floor(bookTotal * limits.maxBookShare));
    chapters.forEach((n, i) => {
      const parts = Math.ceil(n / maxPart);
      const size = Math.ceil(n / parts);
      for (let from = 1; from <= n; from += size) {
        plan.push({ book: id, chapter: i + 1, from, to: Math.min(n, from + size - 1), whole: parts === 1 });
      }
    });
  }
  return plan;
}

export const PLAN = buildPlan();

/** "YYYY-MM-DD" for the given instant, in UTC. */
export function utcDate(d = new Date()) {
  return d.toISOString().slice(0, 10);
}

function dayIndex(dateStr) {
  const ms = Date.parse(`${dateStr}T00:00:00Z`) - Date.parse(`${PLAN_EPOCH}T00:00:00Z`);
  if (!Number.isFinite(ms)) throw new RangeError(`bad date ${dateStr}`);
  return Math.floor(ms / 86_400_000);
}

/** The reading for a UTC date string. */
export function readingFor(dateStr, plan = PLAN) {
  const i = ((dayIndex(dateStr) % plan.length) + plan.length) % plan.length;
  return { index: i, ...plan[i] };
}

/** Passage query understood by publisher APIs, e.g. "Genesis 1" or "Jude 1:1-12". */
export function readingQuery(r) {
  const name = BOOKS.find((b) => b.id === r.book)?.name ?? r.book;
  return r.whole ? `${name} ${r.chapter}` : `${name} ${r.chapter}:${r.from}-${r.to}`;
}

/** Milliseconds until the next UTC midnight (when the reading changes). */
export function msUntilNextReading(now = new Date()) {
  const next = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1);
  return next - now.getTime();
}
