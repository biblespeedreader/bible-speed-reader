// Which languages come first (publisher, 2026-12-13): the languages of nations where believers are
// persecuted or the Bible is restricted, then the major world languages; every other language after
// these, by name. Used for the order of the language list in the app (the first screen of Full
// International and the Live USB) and for the languages built into the Tails package
// (tools/build-release.sh reads TAILS_DEFAULT from this file).
export const PERSECUTED = ['ar', 'fa', 'zh', 'ko', 'ur', 'hi', 'bn', 'vi', 'tr', 'ckb', 'so', 'ha', 'my', 'ne', 'id', 'ru', 'uz', 'am', 'ti', 'ps'];
export const MAJOR = ['es', 'fr', 'pt', 'sw', 'de', 'ja', 'it', 'uk', 'pl', 'tl', 'yo', 'ig', 'ta', 'te', 'mr'];
/** Built into the Tails package (the rest are optional language packs). */
export const TAILS_DEFAULT = ['ar', 'fa', 'zh', 'ko', 'ur', 'hi', 'bn', 'vi', 'tr', 'ckb', 'so', 'ha', 'my', 'ne', 'id', 'ru', 'es', 'fr', 'pt', 'sw'];
const ORDER = [...PERSECUTED, ...MAJOR];
/** English, Hebrew and Greek first (every edition has them), then by priority, then by name. */
export function byPriority(langs, nameOf = (l) => l) {
  const rank = (l) => (['en', 'he', 'grc'].includes(l) ? -1 : ORDER.includes(l) ? ORDER.indexOf(l) : ORDER.length);
  return [...langs].sort((a, b) => rank(a) - rank(b) || nameOf(a).localeCompare(nameOf(b)));
}
