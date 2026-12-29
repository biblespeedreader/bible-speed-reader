// The app's own bookmark picture (the purple one) wherever text says {bookmark}: tour, pop-up
// messages, Settings titles, build notes. img/bookmark.svg is a drawing of the photo
// (img/bookmark.webp, the tour's large picture) that stays sharp at text size. Text stays text:
// this only ever adds text nodes and <img> elements, never HTML, so it is as safe as textContent.

import { t } from './i18n.js';

// The publisher (2026-12-26): the red bookmark emoji is never used, not even as a stand-in.
export const BOOKMARK = '{bookmark}';
export const BOOKMARK_IMG = 'img/bookmark.svg';

/** A bookmark picture sized to the text around it (styles.css .ic-bm). Screen readers hear "Bookmarks". */
export function bookmarkImg() {
  const img = document.createElement('img');
  img.className = 'ic-bm';
  img.src = BOOKMARK_IMG;
  img.alt = t('Bookmarks');
  return img;
}

/** Like node.textContent = text, with each {bookmark} shown as the picture. */
export function setIconText(node, text) {
  const parts = String(text ?? '').split(BOOKMARK);
  if (parts.length === 1) { node.textContent = parts[0]; return; }
  node.replaceChildren(...parts.flatMap((p, i) => (i ? [bookmarkImg(), p] : [p])).filter((x) => x !== ''));
}

/** Like node.append(text), with each {bookmark} shown as the picture. */
export function appendIconText(node, text) {
  const parts = String(text ?? '').split(BOOKMARK);
  node.append(...parts.flatMap((p, i) => (i ? [bookmarkImg(), p] : [p])).filter((x) => x !== ''));
}

// The complex correction mark (publisher, 2026-12-27): a red flag, a little bigger than the text, drawn
// here (img/flag.svg) so it is the same red on every device. Text says {flag} where it goes.
export const FLAG = '{flag}';

/** The red flag, sized by styles.css .ic-flag. Screen readers hear "Complex correction". */
export function flagImg() {
  const img = document.createElement('img');
  img.className = 'ic-flag';
  img.src = 'img/flag.svg';
  img.alt = t('Complex correction');
  return img;
}
