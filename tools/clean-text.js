// Text cleanup for RSVP: leaves only words and their attached punctuation.
// Every rule here is a *display* change (markers, sigla, layout) — never a change of wording —
// and each package records that formatting was removed, as CC BY sources require.

const SIGLA = /[⸀⸁⸂⸃⸄⸅⟦⟧[\]{}]/gu;        // text-critical signs, doubtful-text brackets, KJV italics brackets, stray braces
const MARKUP = /‘p\s*\/’|‘\/book’/gu;       // stray paragraph/book tags in eBible's SBLGNT export

/** Rules shared by every language. */
export function cleanCommon(t) {
  return t
    .replace(MARKUP, ' ')
    .replace(/\[\d+:\d+[a-z]?\]\s*/gu, ' ')  // "[32:1]": the other numbering's verse number (eBible's Luther 1912), not text
    .replace(/¶/gu, ' ')
    .replace(SIGLA, '')
    .replace(/\s+([,.;:·?!])/gu, '$1')        // "Jerubbesheth ?" -> "Jerubbesheth?"
    .replace(/\s+([—–])\s*/gu, '$1 ')        // stand-alone dashes attach to the word before
    .replace(/\s+/gu, ' ')
    .trim();
}

/**
 * Masoretic text (eBible "hbo" / WLC):
 *  - ketiv/qere: "*written (read)" -> read form; "*written ()" (written, not read) -> dropped
 *  - paragraph markers ס / פ, paseq ׀ and inverted nun ׆ standing alone are layout, not words
 */
export function cleanHebrew(t) {
  t = t.replace(/\*(\S+)\s+\(([^)]*)\)/gu, (_, _ketiv, qere) => qere);
  t = t.replace(/\*/gu, '').replace(/[()]/gu, '');
  t = t.split(/\s+/u).filter((w) => !/^[ספ׀׆]$/u.test(w)).join(' ');
  return cleanCommon(t);
}

export function cleanVerse(t, lang) {
  return lang === 'he' || lang === 'hbo' ? cleanHebrew(t) : cleanCommon(t);
}
