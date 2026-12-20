// The app's own bookmark picture in place of the 🔖 emoji, everywhere text is shown: tour, pop-up
// messages, Settings titles, build notes. img/bookmark.svg is a drawing of the photo
// (img/bookmark.webp, the tour's large picture) that stays sharp at text size. Text stays text:
// this only ever adds text nodes and <img> elements, never HTML, so it is as safe as textContent.

export const BOOKMARK = '🔖';
export const BOOKMARK_IMG = 'img/bookmark.svg';

/** A bookmark picture sized to the text around it (styles.css .ic-bm). Screen readers hear 🔖's name. */
export function bookmarkImg() {
  const img = document.createElement('img');
  img.className = 'ic-bm';
  img.src = BOOKMARK_IMG;
  img.alt = BOOKMARK;
  return img;
}

/** Like node.textContent = text, with each 🔖 shown as the picture. */
export function setIconText(node, text) {
  const parts = String(text ?? '').split(BOOKMARK);
  if (parts.length === 1) { node.textContent = parts[0]; return; }
  node.replaceChildren(...parts.flatMap((p, i) => (i ? [bookmarkImg(), p] : [p])).filter((x) => x !== ''));
}

/** Like node.append(text), with each 🔖 shown as the picture. */
export function appendIconText(node, text) {
  const parts = String(text ?? '').split(BOOKMARK);
  node.append(...parts.flatMap((p, i) => (i ? [bookmarkImg(), p] : [p])).filter((x) => x !== ''));
}
