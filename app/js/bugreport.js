// Anonymous bug report: plain text the user reads, edits and copies, then pastes into the
// request form on the onion site. The app never sends it anywhere itself.
//
// It holds only: app version, kind of system (Android, Windows, macOS, Linux, or the online
// reader), the reading mode, the translation, rough screen size, and the last few error messages
// with personal folder names removed. No reading place, notes, bookmarks, device model or
// anything else that could identify the user.

export const FORM_LIMIT = 1000; // the onion site's message field

/** Coarse system name from a user agent string. */
export function systemName(ua = '', web = false) {
  const os = /Android/i.test(ua) ? 'Android'
    : /iPhone|iPad|iPod/i.test(ua) ? 'iOS'
    : /Windows/i.test(ua) ? 'Windows'
    : /Mac OS X|Macintosh/i.test(ua) ? 'macOS'
    : /Linux|X11/i.test(ua) ? 'Linux' : 'other';
  return web ? `online reader (${os})` : os;
}

/** Remove personal folder names, addresses and long numbers from an error message. */
export function scrub(text) {
  return String(text)
    .replace(/[A-Za-z]:\\(?:Users|Documents and Settings)\\[^\\/\s"']+/gi, '~')
    .replace(/\/(?:home|Users|var\/home)\/[^/\s"']+/g, '~')
    .replace(/\/(?:data\/user\/\d+|data\/data|storage\/emulated\/\d+)\/[^\s"']*/g, '<app data>')
    .replace(/[\w.+-]+@[\w-]+\.[\w.-]+/g, '<email>')
    .replace(/\b[a-z2-7]{56}\.onion\b/gi, '<onion>')
    .replace(/\b[\w-]+(?:\.[\w-]+)*\.i2p\b/gi, '<i2p>')
    .replace(/\b(?:\d{1,3}\.){3}\d{1,3}\b/g, '<ip>')
    .replace(/\d{7,}/g, '<number>')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Keeps the last few error messages, in memory only. */
export function errorLog(max = 3, each = 160) {
  const items = [];
  return {
    add(msg) {
      const m = scrub(msg).slice(0, each);
      if (!m || items.at(-1) === m) return;
      items.push(m);
      if (items.length > max) items.shift();
    },
    list: () => items.slice(),
  };
}

/** The report text. `what` is the user's own description. */
export function buildReport({ version, system, mode, translation, screen, errors = [], what = '' }) {
  const lines = [
    `Bug report, Bible Speed Reader ${version}`,
    `System: ${system}`,
    `Mode: ${mode}`,
    translation ? `Translation: ${translation}` : null,
    screen ? `Screen: ${screen}` : null,
    errors.length ? `Recent errors: ${errors.join(' | ')}` : 'Recent errors: none',
    '',
    'What happened:',
    what.trim() || '(describe what you did and what went wrong)',
  ];
  return lines.filter((l) => l !== null).join('\n');
}

/** "phone", "tablet" or "large", from the shorter side in CSS pixels. */
export function screenSize(w, h) {
  const s = Math.min(w, h);
  return s < 600 ? 'phone-size' : s < 900 ? 'tablet-size' : 'large';
}
