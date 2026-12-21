// The app's own words in other languages (menus, buttons, settings, messages, the tour).
// Bible text is never translated here, and neither are older build notes.
//
// app/i18n/index.json lists the languages this copy has ({"en": "English", "fr": "Français", …});
// app/i18n/LANG.json holds {English text: translation}. Anything missing is shown in English, so a
// partly translated language never breaks anything. English is the key, which keeps the code
// readable: t('Bookmarks') reads like the button it makes.
//
// The page (index.html) is marked by tools/i18n-extract.py:
//   data-i18n         the element's whole content (text with inline tags like <strong>) is one entry
//   data-i18n-text    each of the element's own text pieces is an entry (it also holds controls)
//   data-i18n-attr    "title aria-label placeholder alt data-title": those attributes are entries
// A translation may only change the words: its tags must be exactly the English entry's tags.

/** Languages written right to left. */
export const RTL = new Set(['ar', 'fa', 'ur', 'ckb', 'he']);

let dict = {};
let current = 'en';
let names = { en: 'English' };

/** The interface language now in use ('en', 'fr', …). */
export const uiLang = () => current;
/** The languages this copy of the app has: {code: name in that language}. */
export const uiLanguages = () => ({ ...names });

/**
 * The text for `en` in the interface language, with {name} placeholders filled from `vars`.
 * Placeholders that `vars` doesn't name are left as they are.
 */
export function t(en, vars) {
  let s = Object.hasOwn(dict, en) ? dict[en] : en;
  if (typeof s !== 'string') s = s.other ?? en;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (Object.hasOwn(vars, k) ? String(vars[k]) : m));
  return s;
}

/**
 * A count with its words: tn(n, '{n} result', '{n} results', vars). The English "other" form is the
 * entry; a translation may be a string or {one, few, many, other, …} by Intl.PluralRules.
 */
export function tn(n, one, other, vars) {
  const v = { n, ...(vars ?? {}) };
  const tr = Object.hasOwn(dict, other) ? dict[other] : null;
  let s;
  if (tr && typeof tr === 'object') {
    let cat = 'other';
    try { cat = new Intl.PluralRules(current).select(n); } catch { /* old browser: 'other' */ }
    s = tr[cat] ?? tr.other ?? other;
  } else if (typeof tr === 'string') s = tr;
  else s = n === 1 ? one : other;
  return s.replace(/\{(\w+)\}/g, (m, k) => (Object.hasOwn(v, k) ? String(v[k]) : m));
}

/**
 * Marks text for translation where it can't be translated yet: constants made when a module loads,
 * before the language is known. Show it later with t(text).
 */
export const N_ = (s) => s;

/** Languages a native speaker has reviewed; the others say so in Settings and ask for help. */
export const CHECKED = new Set([]);

/** Collapse runs of white space, as the extractor does, so source layout never matters. */
export const norm = (s) => s.replace(/\s+/g, ' ').trim();

/** The tags in a piece of markup, in order (for comparing a translation with its English). */
export const tagsOf = (html) => (html.match(/<[^>]+>/g) ?? []).join('');

/**
 * Which interface language to use: the saved choice, else the page's language (the websites'
 * reader, read/?lang=fr), else the device's languages in order of preference, else English.
 */
export function pickLanguage(saved, pageLang, deviceLangs, available) {
  const has = (c) => c && Object.hasOwn(available, c);
  if (saved && saved !== 'auto' && has(saved)) return saved;
  for (const want of [pageLang, ...(deviceLangs ?? [])]) {
    if (!want) continue;
    const code = String(want).toLowerCase();
    if (has(code)) return code;
    const base = code.split(/[-_]/)[0];
    if (has(base)) return base;
  }
  return 'en';
}

async function getJson(path) {
  const r = await fetch(path);
  if (!r.ok) throw new Error(`${path}: ${r.status}`);
  return r.json();
}

/**
 * Load the language list and the chosen language (before anything is shown). Never throws: with
 * no translations (the English edition) the app simply stays in English.
 */
export async function loadLanguage(saved, pageLang, deviceLangs) {
  try { names = { en: 'English', ...(await getJson('i18n/index.json')) }; } catch { names = { en: 'English' }; }
  current = pickLanguage(saved, pageLang, deviceLangs, names);
  dict = {};
  if (current !== 'en') {
    try { dict = await getJson(`i18n/${current}.json`); } catch { current = 'en'; dict = {}; }
  }
  document.documentElement.lang = current;
  document.documentElement.dir = RTL.has(current) ? 'rtl' : 'ltr';
  return current;
}

/** Translate the page's marked elements (index.html), once at the start. */
export function translatePage(root = document) {
  if (current === 'en') return;
  for (const e of root.querySelectorAll('[data-i18n]')) {
    // Plain text is matched as text (so "&" is just "&"); text with tags as markup.
    const plain = e.children.length === 0;
    const en = norm(plain ? e.textContent : e.innerHTML);
    const tr = Object.hasOwn(dict, en) ? dict[en] : null;
    if (!tr) continue;
    if (plain) e.textContent = tr;
    else if (tagsOf(tr) === tagsOf(en)) e.innerHTML = tr;
  }
  for (const e of root.querySelectorAll('[data-i18n-text]')) {
    for (const n of e.childNodes) {
      if (n.nodeType !== 3) continue;
      const en = norm(n.nodeValue);
      if (!en || !Object.hasOwn(dict, en)) continue;
      // Keep the spaces around the words, which separate them from the controls beside them.
      const lead = /^\s/.test(n.nodeValue) ? ' ' : '';
      const trail = /\s$/.test(n.nodeValue) ? ' ' : '';
      n.nodeValue = lead + dict[en] + trail;
    }
  }
  for (const e of root.querySelectorAll('[data-i18n-attr]')) {
    for (const a of e.dataset.i18nAttr.split(' ')) {
      const en = e.getAttribute(a);
      if (en != null && Object.hasOwn(dict, norm(en))) e.setAttribute(a, dict[norm(en)]);
    }
  }
}
