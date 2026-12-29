// UI controller: wires the DOM to the Bible model, RSVP reader, and package loader.
// All scripture text is inserted with textContent (packages are untrusted input).
import { Bible } from './bible.js';
import { Reader } from './reader.js';
import { Narrator } from './narrator.js';
import { nativeEngine, langName, withEnglishName } from './speech.js';
import { webEngine } from './webvoice.js';
import { Bookmarks } from './bookmarks.js';
import { setIconText, FLAG, flagImg } from './icons.js';
import { isCrossRef, noteParts } from './footnotes.js';
import { Notes } from './notes.js';
import { deriveVaultKey, seal, unseal, isVault, MIN_PASSPHRASE } from './vault.js';
import { LIMITS, PRESETS, DEFAULT_PRESET, normalize, presetOf, presetValues, LANG_SPEED_LIMITS, langSpeed, spokenRate, wordHighlightDefault } from './voice.js';
import { splitAtPivot, splitWords } from './rsvp.js';
import { parseReference } from './reference.js';
import { unpack, PackageError } from './package.js';
import { TRUSTED_KEYS } from './trusted-keys.js';
import { LICENSED, CONTACT } from './site-config.js';
import { START_BIBLE } from './start-bible.js';
import { initAddons, addFile } from './addons.js';
import { BOOKS, BOOK_BY_ID } from './books.js';
import { utcDate } from './daily.js';
import { initStorage } from './storage.js';
import { VERSION } from './version.js';
// Loaded when first needed, not at start (efficiency audit 2026-12-28): the walkthrough (tour.js),
// ⚡ Find your speed (speedcheck.js), the build notes (build-notes.js) and the apology for the
// international languages (limits.js, 41 KB).
const lazy = (load) => { let p; return () => (p ??= load().catch((e) => { p = undefined; throw e; })); };
const limitsModule = lazy(() => import('./limits.js'));
const buildNotesModule = lazy(() => import('./build-notes.js'));
/** The apology for a text language ([] while it can't be loaded: the dialog still opens). */
const limitsNotice = async (lang) => (await limitsModule().catch(() => null))?.limitsNotice(lang) ?? [];
import { buildReport, errorLog, screenSize, systemName, FORM_LIMIT } from './bugreport.js';
import { t, tn, loadLanguage, translatePage, uiLanguages, uiLang, CHECKED } from './i18n.js';

/**
 * Present when running inside the Tauri app. Package verification and all networking then happen
 * in Rust; this page only renders. In a plain browser the JavaScript fallbacks below are used.
 */
const native = globalThis.__TAURI__?.core ?? null;

const $ = (id) => document.getElementById(id);
const el = {
  translation: $('translation'), language: $('language'), openFile: $('openFile'), fileInput: $('fileInput'), verify: $('verify'),
  refBtn: $('refBtn'), refDialog: $('refDialog'), refTitle: $('refTitle'), refBack: $('refBack'), refClose: $('refClose'),
  refBooks: $('refBooks'), refTabs: $('refTabs'), setBookPicker: $('setBookPicker'), refChapters: $('refChapters'), gotoForm: $('gotoForm'), goto: $('goto'),
  searchBtn: $('searchBtn'), translationShort: $('translationShort'), menuBtn: $('menuBtn'), menuDialog: $('menuDialog'), menuBookmarks: $('menuBookmarks'), menuInfo: $('menuInfo'),
  controls: $('controls'), transport: $('transport'),
  setBack: $('setBack'), setTitle: $('setTitle'), setSearch: $('setSearch'), setDone: $('setDone'), setNav: $('setNav'),
  setAutoHide: $('setAutoHide'), setBarsStyle: $('setBarsStyle'), barGrip: $('barGrip'), dockGrip: $('dockGrip'), topbar: document.querySelector('.topbar'), navbar: document.querySelector('.navbar'), setBmBar: $('setBmBar'), setInfo: $('setInfo'), setOpenFile: $('setOpenFile'), setNotes: $('setNotes'),
  searchForm: $('searchForm'), search: $('search'), searchPanel: $('searchPanel'),
  searchSummary: $('searchSummary'), results: $('results'), closeSearch: $('closeSearch'),
  stage: $('stage'), overlay: $('overlay'), word: $('word'), status: $('status'), progressBar: $('progressBar'),
  context: $('context'), play: $('play'), wpm: $('wpm'), wpmOut: $('wpmOut'),
  settings: $('settings'), settingsBtn: $('settingsBtn'), setWpm: $('setWpm'), setFont: $('setFont'),
  setTheme: $('setTheme'), setCandle: $('setCandle'), setCandleFrom: $('setCandleFrom'), setCandleTo: $('setCandleTo'), setAppIcon: $('setAppIcon'), brandMark: document.querySelector('.brand .mark'), setPunct: $('setPunct'), setChapterPause: $('setChapterPause'), setContext: $('setContext'),
  voiceAskDialog: $('voiceAskDialog'), voiceAskTitle: $('voiceAskTitle'), voiceAskBody: $('voiceAskBody'), voiceAskAgree: $('voiceAskAgree'),
  voiceAskAgreeRow: $('voiceAskAgreeRow'), voiceAskOk: $('voiceAskOk'), voiceAskCancel: $('voiceAskCancel'),
  passDialog: $('passDialog'), passForm: $('passForm'), passInput: $('passInput'), passMsg: $('passMsg'),
  passTitle: $('passTitle'), passOk: $('passOk'), privacyBox: $('privacyBox'),
  toast: $('toast'), attribution: $('attribution'),
  infoDialog: $('infoDialog'), infoTitle: $('infoTitle'), infoList: $('infoList'),
  contextDialog: $('contextDialog'), contextTitle: $('contextTitle'), contextText: $('contextText'),
  getDialog: $('getDialog'), getTitle: $('getTitle'), getWhy: $('getWhy'), getLinks: $('getLinks'), getContact: $('getContact'),
  modeRsvp: $('modeRsvp'), modePage: $('modePage'), modeListen: $('modeListen'), page: $('page'), pageText: $('pageText'),
  speedRsvp: $('speedRsvp'), rate: $('rate'), rateOut: $('rateOut'), setPageSize: $('setPageSize'),
  memorize: $('memorize'), loopBar: $('loopBar'), loopText: $('loopText'), loopStop: $('loopStop'),
  memoDialog: $('memoDialog'), memoForm: $('memoForm'), memoChapter: $('memoChapter'), memoFrom: $('memoFrom'), memoTo: $('memoTo'),
  memoTimes: $('memoTimes'), memoVoice: $('memoVoice'), memoPreview: $('memoPreview'),
  setPreset: $('setPreset'), setVoice: $('setVoice'), setRate: $('setRate'), setRateOut: $('setRateOut'),
  setPitch: $('setPitch'), setPitchOut: $('setPitchOut'), setPause: $('setPause'), setPauseOut: $('setPauseOut'),
  voiceNote: $('voiceNote'), voicePreview: $('voicePreview'),
  listenBar: $('listenBar'), listenVoice: $('listenVoice'),
  listenPitch: $('listenPitch'), listenPitchOut: $('listenPitchOut'), listenStatus: $('listenStatus'), listenClose: $('listenClose'), listenTune: $('listenTune'),
  bookmarkBtn: $('bookmarkBtn'), bmBar: $('bmBar'), bmChips: $('bmChips'), bmManage: $('bmManage'), bmDialog: $('bmDialog'),
  setFootnotes: $('setFootnotes'), setCrossRefs: $('setCrossRefs'), setHeadings: $('setHeadings'),
  ccDialog: $('ccDialog'), ccHead: $('ccHead'), ccTitle: $('ccTitle'), ccText: $('ccText'), ccClose: $('ccClose'),
  fnDialog: $('fnDialog'), fnTitle: $('fnTitle'), fnList: $('fnList'), fnSource: $('fnSource'), fnHead: $('fnHead'), fnClose: $('fnClose'), fnBack: $('fnBack'),
  notesBtn: $('notesBtn'), selectBtn: $('selectBtn'), featuresOff: $('featuresOff'), featuresOn: $('featuresOn'), marquee: $('marquee'), selBar: $('selBar'), selText: $('selText'), selNote: $('selNote'),
  selMemo: $('selMemo'), selClear: $('selClear'), noteDialog: $('noteDialog'), noteTitle: $('noteTitle'),
  notePassage: $('notePassage'), noteText: $('noteText'), noteDelete: $('noteDelete'),
  notesDialog: $('notesDialog'), notesList: $('notesList'), notesEmpty: $('notesEmpty'),
  setLangRateRow: $('setLangRateRow'), setLangRateLabel: $('setLangRateLabel'), setLangRate: $('setLangRate'), setLangRateOut: $('setLangRateOut'),
  setWordHighlight: $('setWordHighlight'), setWordHighlightLabel: $('setWordHighlightLabel'), setListenCenter: $('setListenCenter'),
  setFindSpeed: $('setFindSpeed'), speedCheck: $('speedCheck'), setListenScroll: $('setListenScroll'), backToReading: $('backToReading'), backToReadingUp: $('backToReadingUp'),
  setVoiceSetup: $('setVoiceSetup'),
  aboutVersion: $('aboutVersion'), tourAgain: $('tourAgain'), buildNotes: $('buildNotes'),
  bugDialog: $('bugDialog'), bugText: $('bugText'), bugCount: $('bugCount'), bugWhere: $('bugWhere'), bugCopy: $('bugCopy'),
  menuBug: $('menuBug'), setBug: $('setBug'),
  tour: $('tour'), tourArt: $('tourArt'), tourTitle: $('tourTitle'), tourText: $('tourText'), tourControls: $('tourControls'),
  tourLater: $('tourLater'), tourDots: $('tourDots'), tourSkip: $('tourSkip'), tourBack: $('tourBack'), tourNext: $('tourNext'),
  bmList: $('bmList'), bmEmpty: $('bmEmpty'), bmShowBar: $('bmShowBar'), bmAddHere: $('bmAddHere'), setBookmarks: $('setBookmarks'),
};

// Recent error messages, in memory only, for the bug report (personal folder names removed).
const errLog = errorLog();
window.addEventListener('error', (e) => errLog.add(e.message || String(e.error ?? 'error')));
window.addEventListener('unhandledrejection', (e) => errLog.add(e.reason?.message ?? String(e.reason)));
const [wBefore, wPivot, wAfter] = el.word.children;

// ---------- persisted preferences (best-effort: storage may be unavailable) ----------
// Memory-only mode: the website copy (tools/build-site.py adds <meta name="bsr-storage" content="memory">)
// keeps settings, notes and bookmarks in this page's memory only. Nothing is written to the device,
// and everything is gone when the page is closed or reloaded.
const memoryOnly = !native && document.querySelector('meta[name="bsr-storage"]')?.content === 'memory';
/** Which website this reader is on ('onion', 'i2p' or 'web', from tools/build-site.py), or null in the app. */
const site = native ? null : (document.querySelector('meta[name="bsr-site"]')?.content ?? null);
// The websites' reader starts with every Bible in the page's language (read/?lang=fr; English
// without one) plus the Hebrew and Greek texts: on the English pages, the English app's eight.
// The reader can add any other signed Bible: ➕ Add translations… (openSiteBibles).
const SITE_ORIGINALS = ['wlc', 'lxx', 'sblgnt', 'byz'];
const pageLang = site ? new URLSearchParams(location.search).get('lang') : null;
const memory = new Map();
/** Notes or bookmarks exist only in memory: warn before the page is closed. */
let unsavedPersonal = false;
const store = memoryOnly ? {
  get(key, fallback) { return memory.has(key) ? JSON.parse(memory.get(key)) : fallback; },
  set(key, value) {
    memory.set(key, JSON.stringify(value));
    if (['bsr.notes', 'bsr.bookmarks', 'bsr.vault'].includes(key)) unsavedPersonal = !(Array.isArray(value) && value.length === 0);
  },
  remove(key) { memory.delete(key); },
  keys() { return [...memory.keys()]; },
} : {
  get(key, fallback) { try { const v = localStorage.getItem(key); return v == null ? fallback : JSON.parse(v); } catch { return fallback; } },
  set(key, value) { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* private mode etc. */ } },
  remove(key) { try { localStorage.removeItem(key); } catch { /* unavailable */ } },
  keys() { try { return Object.keys(localStorage); } catch { return []; } },
};
if (memoryOnly) {
  addEventListener('beforeunload', (e) => { if (unsavedPersonal) e.preventDefault(); });
}

// The optional lock on notes and bookmarks (vault.js): `blob` is what's stored, `k` the key while
// unlocked. While locked, notes and bookmarks are hidden and nothing about them is saved.
const vault = { blob: store.get('bsr.vault', null), k: null };
// With the lock on, where you are reading in each translation is kept inside it too ({'bsr.pos.kjv': {...}}):
// it says what someone has been reading. While locked, positions are not saved at all.
let vaultPositions = {};
/** The open translation was opened while locked, so its saved place wasn't known yet. */
let openedLocked = false;
const personalLocked = () => !!vault.blob && !vault.k;
const DEFAULTS = {
  // Theme: every build starts dark (publisher, 2026-12-20); Settings → Appearance can change it.
  // 🕯 Candlelight (red light for night reading): 'off', 'on' or 'schedule' (from candleFrom to candleTo).
  candle: 'off', candleFrom: '21:00', candleTo: '06:00',
  // Go to: the books under Old/New Testament headings ('headings') or on two tabs ('tabs').
  bookPicker: 'headings',
  wpm: 300, fontSize: 64, theme: 'dark', punctuationPauses: true, chapterPause: true, showContext: true, lastPackage: null,
  // mode: 'rsvp' = ⚡ Speed Read, 'page' = 📖 Book Mode (stored as 'page' for saved settings).
  mode: 'rsvp', pageSize: 20, memoTimes: 5, bookmarkBar: true,
  // Hide the bars while reading (Settings → Appearance); the Settings section last opened.
  autoHide: true, settingsSection: 'reading',
  // How the bars hide in Book Mode: 'scroll' (down hides, up or a tap shows),
  // 'doubletap' (scrolling hides, a double-tap shows) or 'handles' (grip handles, swipe or tap).
  barsStyle: 'handles',
  // The app's icon (Settings → Appearance): 'default' = the cross in the storm in the bar and the
  // installed Bible-and-cross for the window; or 'bible-dark', 'bible-light', 'dove' for both.
  appIcon: 'default',
  // Layout version: 3 = the bookmarks toolbar on (0.3.4 to 0.3.21 started with it hidden).
  ui: 3,
  // The translation's official notes in Book Mode (on unless switched off in Settings).
  showFootnotes: true, showCrossRefs: true, showHeadings: true,
  // Optional features; any can be switched off in Settings → Features for a simpler screen.
  features: { listen: true, bookmarks: true, notes: true, select: true, memorize: true },
  // Listening: a voice style (see voice.js) and the chosen voice per translation ({'en:kjv': id}).
  voicePreset: DEFAULT_PRESET, ...presetValues(DEFAULT_PRESET), voices: {},
  // Per text language: a factor on the voice speed ({he: 0.8}) and word-by-word highlighting ({he: true}).
  langRate: {}, wordHighlight: {},
  // While listening in Book Mode, keep the line being read in the middle of the screen.
  listenCenter: true,
  // Scrolling away while listening: 'return' (back to the line being read after a few seconds)
  // or 'stay' (stays where the reader scrolled, ahead or back, until ⤓ Back to reading, ▶ or a tap on a verse).
  listenScroll: 'return',
  // The first-run walkthrough has been seen (or skipped).
  tourDone: false,
  // Languages whose Bibles are left out of the translation menu (Settings → Library), and whether
  // the reader has been asked (Full International asks at the start).
  hiddenLangs: [], langsChosen: false,
  // The websites' reader: the Bible ids in the translation menu (null: siteBibleIds' default).
  siteBibles: null,
  // The language chosen in the Language menu (shown when the Bible menu has many languages).
  menuLang: null,
  // Context statements (meta.context) the reader has read and accepted: "id:hash of the wording",
  // so a statement shows again if its wording ever changes.
  contextSeen: [],
  // Android: no screenshots, and a blank screen in the recent-apps view.
  privacyScreen: false,
  // Lock notes, bookmarks and reading positions again after this many minutes away from the app (0 = never).
  autoLock: 5,
  // Book Mode sound controls: show voice, speed and pitch under ⏮ ⏪ ▶ ⏩ ⏭ (🎚️ hides them).
  dockTuning: true,
  // The app's own language (menus, buttons, messages): 'auto' follows the device, or a code ('fr').
  uiLang: 'auto',
  // The apps and the regular website: the voice last listened with ({lang, voice}), got ready a few
  // seconds after start (on the website only if it's already kept in the browser: webvoice.js warm).
  // Never set on the onion and I2P sites, which keep nothing.
  warmVoice: null,
};
const storedPrefs = store.get('bsr.prefs', {});
const prefs = { ...DEFAULTS, ...storedPrefs };
// The bookmarks toolbar is on (shown once there is a bookmark), once for everyone: 0.3.4 to 0.3.21
// switched it off. Settings → Features → Show the bookmarks toolbar turns it off.
if (storedPrefs.ui !== 3) Object.assign(prefs, { ui: 3, bookmarkBar: true });
prefs.features = { ...DEFAULTS.features, ...(storedPrefs.features ?? {}) };
/** Is this optional feature switched on? */
const on = (feature) => prefs.features[feature] !== false && !(personalLocked() && (feature === 'notes' || feature === 'bookmarks'));
/** Selecting verses is only offered when there's something to do with them. */
const canSelect = () => on('select') && (on('notes') || on('memorize'));
// Saved before voice styles existed: start from the default style rather than a half-set one.
if (!('voicePreset' in storedPrefs)) Object.assign(prefs, { voicePreset: DEFAULT_PRESET, ...presetValues(DEFAULT_PRESET) });
else prefs.voicePreset = presetOf(prefs); // a style that no longer exists (Restful) shows as Custom
const savePrefs = () => store.set('bsr.prefs', prefs);
// The app's own language, before anything is shown (i18n.js). The websites' reader may name one
// (read/?ui=fr, after a change in Settings), else follows its page's language (read/?lang=fr).
await loadLanguage((site && new URLSearchParams(location.search).get('ui')) || prefs.uiLang, pageLang, navigator.languages);
translatePage();

/** @type {Bible|null} */ let bible = null;
/** @type {Reader|null} */ let reader = null;
/** Reads Book Mode aloud (🔊 Listen). Shares its position with `reader`. @type {Narrator|null} */ let narrator = null;
/** Offline speech engine: the app's own (Rust/Android) or the browser's on-device voices. */
// Reading aloud only in the app, with its own voices: never a browser or system speech service.
// The websites have the same voices, run in the browser (webvoice.js). On the onion and I2P sites they
// are opt-in: nothing is downloaded until the reader agrees, and nothing is kept (voicesOptIn).
/** 'Tor' or 'I2P' on the onion and I2P sites, where the voices are opt-in; else null. */
const anonNet = site === 'onion' ? 'Tor' : site === 'i2p' ? 'I2P' : null;
/** The voices need WebAssembly, which Tor Browser turns off at its Safer and Safest levels. */
const wasmOk = typeof WebAssembly === 'object' && typeof WebAssembly.instantiate === 'function';
const webVoices = (persist) => webEngine(new URL('webvoice/', location.href).href, { progress: showVoiceDownload, persist });
const speech = native ? nativeEngine(native)
  : site === 'web' ? webVoices(true)
  : anonNet && wasmOk ? voicesOptIn(webVoices(false)) : null;
/** The voice is being downloaded: show how far it has got. */
function showVoiceDownload(what, done, total) {
  if (!narrator?.playing && !previewing && !el.listenStatus.textContent) return;
  const mb = (n) => Math.round(n / 1e6);
  el.listenStatus.textContent = done < total
    ? (anonNet ? t('Downloading the voice: {done} of {total} MB…', { done: mb(done), total: mb(total) })
      : t('Downloading the voice (once): {done} of {total} MB…', { done: mb(done), total: mb(total) }))
    : t('Loading the voice…');
}

/**
 * The onion and I2P sites: the voices only after the reader agrees (agree(), from ▶ or Preview), once
 * per visit. Until then nothing is downloaded, and the voices look absent (check says why).
 */
function voicesOptIn(engine) {
  let agreed = false;
  return {
    ...engine,
    get agreed() { return agreed; },
    /** Ask, once per visit. true = the reader agreed. */
    async agree() {
      if (!agreed) agreed = await askVoiceRisks();
      return agreed;
    },
    async check(lang) {
      return agreed ? engine.check(lang) : { ok: false, reason: t('Open 🔊 Listen and tap ▶ first: you\'ll be asked before the voice is downloaded.') };
    },
    async voices(lang) { return agreed ? engine.voices(lang) : []; },
    async setup() { return agreed ? engine.setup() : { langs: [], defaults: {}, credits: [] }; },
    async preload(...a) { return (await this.agree()) ? engine.preload(...a) : false; },
    // Warm-up only after the reader has agreed (this visit): never a download before that.
    async warm(lang, voice) { return agreed ? engine.warm(lang, voice, { download: true }) : false; },
  };
}
/** The risks of listening on the onion and I2P sites (the first screen of askVoiceRisks). */
const VOICE_RISKS = [
  t('It\'s a large download, repeated on every visit: about 110 MB for English, or 80 MB for Hebrew or Greek. On mobile data it can cost a lot, and over {net} it can take a long time.', { net: anonNet }),
  t('Anyone watching your connection can\'t see what you download, but they can see that a lot of data is moving through {net}.', { net: anonNet }),
  site === 'onion'
    ? t('Listening needs JavaScript and WebAssembly, which make a browser easier to attack. Tor Browser\'s Safest level turns them off for that reason. If you are at high risk, use the app instead: its voices are built in and need no download.')
    : t('Listening needs JavaScript and WebAssembly, which make a browser easier to attack. If you are at high risk, use the app instead: its voices are built in and need no download.'),
  t('People near you can hear the voice. Use headphones.'),
  t('The voice stays in this browser\'s memory until you close it. Close the browser when you have finished.'),
];

/**
 * Ask before the voice is downloaded over Tor or I2P: first the risks (with "I understand these
 * risks" to tick), then "Are you sure?". The safe button has the focus, Enter and Esc cancel, and the
 * button that goes ahead only works after a short pause, so a stray tap or double tap can't start it.
 * Resolves true only if the reader went through both.
 */
function askVoiceRisks() {
  const d = el.voiceAskDialog;
  const show = ({ title, paras, list, agree, ok, cancel }) => new Promise((resolve) => {
    el.voiceAskTitle.textContent = title;
    const body = [];
    for (const text of paras) { const p = document.createElement('p'); p.textContent = text; body.push(p); }
    if (list) {
      const ul = document.createElement('ul');
      ul.className = 'voice-ask-risks';
      ul.append(...list.map((text) => { const li = document.createElement('li'); li.textContent = text; return li; }));
      body.splice(1, 0, ul);
    }
    el.voiceAskBody.replaceChildren(...body);
    el.voiceAskAgreeRow.hidden = !agree;
    el.voiceAskAgree.checked = false;
    el.voiceAskOk.textContent = ok;
    el.voiceAskCancel.textContent = cancel;
    el.voiceAskOk.disabled = true;
    let waited = false;
    const update = () => { el.voiceAskOk.disabled = !waited || (agree && !el.voiceAskAgree.checked); };
    const timer = setTimeout(() => { waited = true; update(); }, 1500);
    el.voiceAskAgree.onchange = update;
    d.returnValue = '';
    d.addEventListener('close', () => { clearTimeout(timer); el.voiceAskAgree.onchange = null; resolve(d.returnValue === 'ok'); }, { once: true });
    d.showModal();
    el.voiceAskCancel.focus();
  });
  return show({
    title: site === 'i2p' ? t('Listen on the I2P site?') : t('Listen on the onion site?'),
    paras: [
      t('The app\'s own voices can read aloud here, in this browser. What you read is never sent anywhere. But please think about the risks first:'),
      t('The free app is the safer way to listen.'),
    ],
    list: VOICE_RISKS,
    agree: true,
    ok: t('Continue'),
    cancel: t('Cancel'),
  }).then((go) => go && show({
    title: t('Are you sure?'),
    paras: [t('The voice will now be downloaded over {net}. Only go ahead if it is safe for you to do so where you are.', { net: anonNet })],
    agree: false,
    ok: t('Yes, download the voice'),
    cancel: t('No, cancel'),
  }));
}
/** Verse range picked in Book Mode for memorizing or a note: {b, c, from, to}. */
let selection = null;
// select value -> {kind:'library', file} | {kind:'file', bytes, name} | {kind:'daily'|'licensed', item}
const sources = new Map();
/** Details of the open translation for the "About" dialog. */
let currentInfo = null;

// ---------- rendering ----------
function renderWord(token) {
  const { before, pivot, after } = splitAtPivot(token.w);
  wBefore.textContent = before;
  wPivot.textContent = pivot;
  wAfter.textContent = after;
}

function renderPosition(pos) {
  if (!bible) return;
  showSectionContextFirst(pos.b);
  const fixed = correctionsAt(pos.b, pos.c, pos.v).length ? ' · ✎ corrected (see ⓘ)' : '';
  el.overlay.textContent = `${bible.label(pos.b, pos.c, pos.v)} · ${bible.meta.abbr ?? bible.meta.name}${fixed}`;
  el.progressBar.style.width = `${pos.total ? ((pos.i + 1) / pos.total) * 100 : 0}%`;
  const where = `${bible.books[pos.b].name} ${bible.chapterNumber(pos.b, pos.c)}`;
  if (el.refBtn.dataset.where !== where) {
    el.refBtn.dataset.where = where;
    el.refBtn.textContent = `${where} ▾`;
    el.refBtn.dir = bible.dir;
  }
}

let saveTimer = null;
let pendingSave = null;
function rememberPosition(pos) {
  pendingSave = { key: `bsr.pos.${bible.meta.posKey ?? bible.meta.id}`, value: { b: pos.b, c: pos.c, v: pos.v, date: bible.meta.date } };
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => flushPosition(true), 400); // debounced: words change several times a second
}
/** With the lock on, a position save re-encrypts all notes and bookmarks too: while reading, at most
 *  every 10 seconds; at once when the app is hidden, closed or locked (efficiency audit 2026-12-28). */
let vaultPosTimer = null;
function flushPosition(reading) {
  clearTimeout(saveTimer);
  const soon = reading === true; // (event listeners pass an event: that's a flush now)
  if (pendingSave) {
    if (!vault.blob) store.set(pendingSave.key, pendingSave.value);
    else if (vault.k) {
      vaultPositions[pendingSave.key] = pendingSave.value;
      if (!soon) savePersonal();
      else vaultPosTimer ??= setTimeout(() => { vaultPosTimer = null; savePersonal(); }, 10000);
    }
    // locked: nothing is saved
  } else if (!soon && vaultPosTimer) savePersonal();
  pendingSave = null;
}

function renderContext() {
  const show = prefs.showContext && reader && !reader.playing && prefs.mode !== 'page';
  el.context.hidden = !show;
  if (!show) return;
  const pos = reader.position();
  const words = splitWords(bible.verseText(pos.b, pos.c, pos.v), bible.meta.lang);
  const firstIdx = bible.wordIndexOfVerse(pos.b, pos.c, pos.v);
  el.context.replaceChildren();
  el.context.dir = bible.dir;
  const ref = document.createElement('span');
  ref.className = 'ref';
  ref.textContent = bible.label(pos.b, pos.c, pos.v);
  el.context.append(ref);
  words.forEach((w, k) => {
    const s = document.createElement('span');
    s.className = 'w' + (firstIdx + k === pos.i ? ' current' : '');
    s.textContent = w;
    s.addEventListener('click', () => reader.seekWord(firstIdx + k));
    el.context.append(s, ' ');
  });
}

function showCurrent() {
  const tok = reader.current;
  if (!tok) return;
  renderWord(tok);
  const pos = reader.position();
  renderPosition(pos);
  rememberPosition(pos);
  renderContext();
  if (prefs.mode === 'page') renderPage(pos);
  markCurrentBookmark();
}

// Drawn icons: Android shows ⏸ ⏪ ⏩ as coloured emoji and ⏮ ▶ ⏭ as plain symbols, which clash.
const icon = (d) => `<svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor" aria-hidden="true"><path d="${d}"/></svg>`;
const ICON_PLAY = icon('M7 4.5v15L19.5 12z');
const ICON_PAUSE = icon('M6 5h4v14H6zM14 5h4v14h-4z');

function renderPlayState() {
  const playing = !!(reader?.playing || narrator?.playing);
  // Paused mid-verse: the word it will go on from stays lit.
  if (!narrator?.playing) { if (narrator?.resumeAt) showPausedWord(narrator.resumeAt); else clearWordHighlight(); }
  // One ▶ for both modes: Speed Read's reader, or (in the sound controls) the voice.
  const listening = !!narrator?.playing;
  const on_ = prefs.mode === 'page' ? listening : !!reader?.playing;
  if (el.play.dataset.state !== (on_ ? 'pause' : 'play')) {
    el.play.dataset.state = on_ ? 'pause' : 'play';
    el.play.innerHTML = on_ ? ICON_PAUSE : ICON_PLAY; // fixed markup, no text from outside
  }
  el.play.setAttribute('aria-label', on_ ? t('Pause') : t('Play'));
  if (!listening) el.listenStatus.textContent = '';
  el.status.textContent = playing ? '' : t('Paused — press Space or tap to read');
  renderContext();
  keepAwake(playing);
  renderBackToReading();
  renderChrome();
}

// ---------- the bars: hidden while reading (Settings → Appearance) ----------
/**
 * In Book Mode the bars get out of the way while you read: the top bars, and at the bottom the
 * sound controls when 🔊 Listen is on. How (Settings → Appearance): 'handles' (the default) with
 * a grip on each, swiped or tapped; 'scroll' hides both when you scroll down; 'doubletap' when you
 * scroll either way, back with a double-tap; 'off' never. They fade out and back in; the text doesn't move.
 */
let barsAway = false;
let dockAway = false;
const BAR_STYLES = ['handles', 'scroll', 'doubletap', 'off'];
const barsStyle = () => (BAR_STYLES.includes(prefs.barsStyle) ? prefs.barsStyle : 'handles');
/** How long the bars take to fade out (0 in the self-test, and with reduced motion). */
const BARS_FADE = 180;
let barsFade = BARS_FADE;
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
/** Speed Read while playing: only the word (tap or Space pauses, which brings the bars back). */
function renderChrome() {
  const rsvpPlaying = prefs.mode === 'rsvp' && !!reader?.playing;
  const page = prefs.mode === 'page' && barsStyle() !== 'off';
  const dock = prefs.mode === 'page' && listenOpen();
  const body = document.body.classList;
  body.toggle('immersive', prefs.autoHide && rsvpPlaying);
  body.toggle('bars-away', page && barsAway);
  body.toggle('dock-away', page && dock && dockAway);
  body.toggle('bar-grips', page && barsStyle() === 'handles');
  // Book Mode without the sound controls (or with them put away): the page reaches the bottom.
  body.toggle('no-bottom', prefs.mode === 'page' && (!dock || (page && dockAway)));
  el.barGrip.setAttribute('aria-expanded', String(!barsAway));
  el.barGrip.title = barsAway ? t('Show the bars (swipe down, or tap)') : t('Hide the bars (swipe up, or tap)');
  el.dockGrip.setAttribute('aria-expanded', String(!dockAway));
  el.dockGrip.title = dockAway ? t('Show the sound controls (swipe up, or tap)') : t('Hide the sound controls (swipe down, or tap)');
  if (!barsAway) requestAnimationFrame(fitBars);
}

/**
 * Make the top two rows fit whatever the screen and text size: first drop the long words
 * ("Speed Read" → "Speed", "Book Mode" → "Book", "⬚ Select" → "⬚"), then put each mode
 * button's icon above its word. Measured, not guessed from the screen width, because Android's
 * font size setting changes how much fits.
 */
function fitBars() {
  // Cut off: anything wider than its box (the mode buttons' box clips them, so it counts too).
  const tight = (bar) => [bar, ...bar.querySelectorAll('.modes, .modes button, .select-btn')]
    .some((x) => x.offsetParent && x.scrollWidth > x.clientWidth + 1)
    || bar.getBoundingClientRect().right < [...bar.children].reduce((r, x) => Math.max(r, x.getBoundingClientRect().right), 0) - 1
    || (bar === el.navbar && el.refBtn.offsetWidth < 72);
  // Top bar: "⬚ Select" → "⬚", then closer buttons, then no logo. Top row: short words, then stacked.
  for (const [bar, steps] of [[el.topbar, ['compact', 'tight', 'tightest']], [el.navbar, ['compact', 'stacked']]]) {
    if (!bar.offsetParent && getComputedStyle(bar).display === 'none') continue;
    bar.classList.remove(...steps);
    for (const step of steps) {
      if (!tight(bar)) break;
      bar.classList.add(step);
    }
  }
}
// Fit again whenever the screen, or anything in the two rows (the chapter name, a label), changes size.
{
  let queued = false;
  const refit = new ResizeObserver(() => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => { queued = false; fitBars(); });
  });
  for (const x of [document.body, el.topbar, el.navbar, ...el.topbar.children, ...el.navbar.children, ...el.navbar.querySelectorAll('.modes button')]) refit.observe(x);
  document.fonts?.ready.then(fitBars);
}
let lastScroll = 0;
/** How far the reader has scrolled in one direction (down +, up −) since it last changed. */
let travel = 0;
/** The bars only move after this much scrolling one way, so a wobbling finger doesn't flick them. */
const BAR_TRAVEL = 48;
/** Scrolling done by the app (a jump, the verse being read) doesn't count as the reader's. */
let appScrollUntil = 0;
const appScroll = () => { appScrollUntil = performance.now() + 900; };
/** Right after the bars move, ignore the scrolling their own move causes. */
let barsSettleUntil = 0;

/** Change the page's scroll position without it counting as the reader's scrolling. */
function shiftPage(dy) {
  if (!dy) return;
  el.page.scrollTop += dy;
  lastScroll = el.page.scrollTop;
}
/**
 * Change the page (`mutate`) while the text on screen stays where it is: `anchor` is an element
 * that stays put on the page, and the scroll position is corrected by however far it moved.
 */
function keepInPlace(anchor, mutate) {
  const before = anchor().getBoundingClientRect().top;
  mutate();
  const after = anchor();
  if (after) shiftPage(after.getBoundingClientRect().top - before);
}

/**
 * Hide or show the top bars (`top`) and the sound controls (`dock`). Going, they fade out first;
 * then they're taken away and the scroll position corrected, so the text doesn't move. Coming
 * back, they fade in (styles.css).
 */
let barsLeaving = 0;
function setBars({ top = barsAway, dock = dockAway }) {
  clearTimeout(barsLeaving);
  const body = document.body.classList;
  const apply = () => {
    body.remove('top-leaving', 'dock-leaving');
    if (top !== barsAway || dock !== dockAway) keepInPlace(() => el.pageText, () => { barsAway = top; dockAway = dock; renderChrome(); });
    travel = 0;
    barsSettleUntil = performance.now() + 250;
  };
  const goingTop = top && !barsAway;
  const goingDock = dock && !dockAway && listenOpen();
  const fade = reduceMotion.matches ? 0 : barsFade;
  if ((goingTop || goingDock) && fade) {
    body.toggle('top-leaving', goingTop);
    body.toggle('dock-leaving', goingDock);
    travel = 0;
    barsSettleUntil = performance.now() + fade + 250;
    barsLeaving = setTimeout(apply, fade);
  } else apply();
}
/** Both bars at once (scrolling, tapping, double-tapping). */
const setBarsAway = (away) => setBars({ top: away, dock: away });
function onPageScroll() {
  const y = el.page.scrollTop;
  const dy = y - lastScroll;
  lastScroll = y;
  if (performance.now() < Math.max(appScrollUntil, barsSettleUntil)) { travel = 0; return; }
  if (!dy) return;
  const style = barsStyle();
  if (style === 'handles' || style === 'off') return; // only the handles move the bars
  if (style === 'scroll' && y <= 2) { setBarsAway(false); return; } // back at the top: show them
  travel = (dy > 0) === (travel > 0) ? travel + dy : dy;
  // Hide only with room to spare above, so the correction above never runs past the top.
  const room = y > el.page.offsetTop + BAR_TRAVEL;
  if (style === 'doubletap') { if (Math.abs(travel) > BAR_TRAVEL && room) setBarsAway(true); return; }
  if (travel > BAR_TRAVEL && room) setBarsAway(true);
  else if (travel < -BAR_TRAVEL) setBarsAway(false);
}

/** Taps on the text: bars back with a tap ('scroll'); a double-tap hides or shows them ('doubletap'). */
let lastTap = null;
function onPageTap(e) {
  const style = barsStyle();
  if (style === 'scroll') { setBarsAway(false); return; }
  if (style !== 'doubletap') return;
  const now = performance.now();
  const double = lastTap && now - lastTap.t < 350 && Math.hypot(e.clientX - lastTap.x, e.clientY - lastTap.y) < 40;
  lastTap = double ? null : { t: now, x: e.clientX, y: e.clientY };
  if (double) setBarsAway(!barsAway);
}

/**
 * The grip handles ('handles', the default), like a window's resize grip. The top one: swipe up
 * to hide the top bars, down to bring them back. The bottom one, on the sound controls: swipe
 * down to hide them, up to bring them back. A tap on either toggles its bar.
 *
 * A swipe counts as soon as the finger has moved far enough, without waiting for it to lift (the
 * phone may take the gesture over before then). A tap acts on the click, which arrives last: the
 * bars then move after the tap is over, so it can't land on a button that slides under the finger.
 */
const GRIP_SWIPE = 18;
for (const [grip, which, hideUp] of [[el.barGrip, 'top', true], [el.dockGrip, 'dock', false]]) {
  let start = null;
  let swipedAt = 0;
  const away = () => (which === 'top' ? barsAway : dockAway);
  const swipe = (dy) => {
    if (!start || start.done || Math.abs(dy) < GRIP_SWIPE) return;
    start.done = true;
    swipedAt = performance.now();
    setBars({ [which]: (dy < 0) === hideUp });
  };
  grip.addEventListener('pointerdown', (e) => {
    start = { id: e.pointerId, y: e.clientY, done: false };
    try { grip.setPointerCapture(e.pointerId); } catch { /* not a live pointer */ }
  });
  grip.addEventListener('pointermove', (e) => { if (start && e.pointerId === start.id) swipe(e.clientY - start.y); });
  grip.addEventListener('pointerup', (e) => {
    if (start && e.pointerId === start.id) swipe(e.clientY - start.y);
    start = null;
  });
  grip.addEventListener('pointercancel', () => { start = null; });
  // Keep the phone from scrolling the page (or pulling down its notifications) with the swipe.
  grip.addEventListener('touchmove', (e) => e.preventDefault(), { passive: false });
  grip.addEventListener('click', () => {
    if (performance.now() - swipedAt < 600) return; // the click a swipe can leave behind
    setBars({ [which]: !away() });
  });
}

// ---------- Book Mode (prefs.mode === 'page'): one continuous scroll ----------
// The page holds a run of chapters, one <section class="chapter"> each: the reader's chapter and
// enough on either side to scroll into. More are added ahead as you scroll, and ones far behind
// are dropped, so reading flows from chapter to chapter and book to book. Each book opens with
// its name; each chapter with a heading.
let pageKey = '';
/** Keep this many screen heights drawn ahead (above and below), and drop what's further than KEEP. */
const PAGE_AHEAD = 1.5;
const PAGE_KEEP = 4;
/** The reader moved because the page was scrolled: show it there, don't scroll back to it. */
let following = false;

const chapterEl = (b, c) => el.pageText.querySelector(`.chapter[data-b="${b}"][data-c="${c}"]`);
const verseEl = (b, c, v) => chapterEl(b, c)?.querySelector(`.verses > .verse[data-v="${v}"]`) ?? null;
/** Which chapter a section on the page is: {b, c}. */
const chapterAt = (sec) => ({ b: Number(sec.dataset.b), c: Number(sec.dataset.c) });
/** Where a verse on the page is: {b, c, v}. */
const verseAt = (span) => ({ ...chapterAt(span.closest('.chapter')), v: Number(span.dataset.v) });
/** Move the reader because of what's on the page (scrolled or selected there): no scrolling back. */
function followTo(b, c, v) {
  following = true;
  try { reader.seek(b, c, v); } finally { following = false; }
}

/** The translation's credit line, repeated at the end of each book. */
function bookCredit() {
  const p = document.createElement('p');
  p.className = 'attribution book-credit';
  p.append(...attributionNodes(bible.meta));
  return p;
}

/** One chapter: the book's name if it opens the book, the chapter heading, then its verses. */
function chapterSection(b, c) {
  const sec = document.createElement('section');
  sec.className = 'chapter';
  sec.dataset.b = String(b);
  sec.dataset.c = String(c);
  sec.setAttribute('aria-label', bible.label(b, c, null));
  const single = bible.chapterCount(b) === 1;
  if (c === 0) {
    sec.classList.add('book-start');
    const h = document.createElement('h2');
    h.className = 'book-head';
    h.textContent = bible.books[b].name;
    sec.append(h);
  }
  if (!single) {
    const h = document.createElement('h3');
    h.className = 'chapter-head';
    h.textContent = bible.label(b, c, null);
    sec.append(h);
  }
  const box = document.createElement('div');
  box.className = 'verses';
  const n = bible.verseCount(b, c);
  for (let v = 0; v < n; v++) {
    // The publisher's headings before this verse (Settings can hide them with CSS).
    for (const h of bible.headings(b, c, v)) {
      const p = document.createElement('p');
      p.className = `sec-head k-${h.k.replace(/[^a-z0-9]/g, '')}`;
      p.textContent = h.t;
      box.append(p);
    }
    const span = document.createElement('span');
    span.className = 'verse';
    span.dataset.v = String(v);
    const num = document.createElement('sup');
    num.className = 'vn';
    num.textContent = String(bible.verseNumber(b, c, v));
    span.append(num, bible.verseText(b, c, v));
    // Markers for the translation's notes on this verse; Settings hide either kind with CSS.
    const fns = bible.notes(b, c, v);
    const xref = fns.filter((n) => n.x ?? isCrossRef(n.t)).length;
    if (fns.length > xref) span.append(noteMark('fn', '†', t('Footnote')));
    if (xref) span.append(noteMark('xref', '⇄', t('Cross-reference')));
    if (correctionsAt(b, c, v).length) {
      span.classList.add('corrected');
      span.append(noteMark('edit', '✎', t('Corrected by the publisher: see the original source text')));
    }
    box.append(span, ' ');
  }
  // Personal notes: underline the verses, 📝 on the last one.
  const spans = box.querySelectorAll('.verse');
  for (const note of notes.inChapter(bible.books[b].id, bible.chapterNumber(b, c))) {
    const a = bible.locate(note.book, note.chapter, note.from);
    const z = bible.locate(note.book, note.chapter, note.to);
    if (!a || !z || a.b !== b || a.c !== c) continue;
    for (let v = a.v; v <= z.v && v < spans.length; v++) spans[v].classList.add('noted');
    const m = noteMark('note', '📝', t('Your note'));
    m.dataset.note = note.id;
    spans[Math.min(z.v, spans.length - 1)]?.append(m);
  }
  sec.append(box);
  if (c === bible.chapterCount(b) - 1) {
    sec.classList.add('book-end');
    sec.append(bookCredit());
  }
  return sec;
}

/** Keep chapters drawn ahead in both directions; drop the ones far behind. */
function fillPage() {
  if (prefs.mode !== 'page' || el.page.hidden || !bible || !el.pageText.firstElementChild) return;
  const h = el.page.clientHeight || 600;
  for (let i = 0; i < 12 && el.page.scrollHeight - el.page.scrollTop - h < h * PAGE_AHEAD; i++) {
    const { b, c } = chapterAt(el.pageText.lastElementChild);
    const n = bible.stepChapter(b, c, 1);
    if (!n) break;
    el.pageText.append(chapterSection(n.b, n.c));
  }
  for (let i = 0; i < 12 && el.page.scrollTop < h * PAGE_AHEAD; i++) {
    const first = el.pageText.firstElementChild;
    const { b, c } = chapterAt(first);
    const p = bible.stepChapter(b, c, -1);
    if (!p) break;
    keepInPlace(() => first, () => el.pageText.prepend(chapterSection(p.b, p.c)));
  }
  const view = el.page.getBoundingClientRect();
  const here = reader?.position();
  const keep = (sec) => here && sameChapter(chapterAt(sec), here);
  // Measured once, then removed together (efficiency audit 2026-12-28: measuring between removals
  // made the browser lay the page out again each time). Removing from the top keeps the rest in
  // place, so the measurements stay true.
  const secs = [...el.pageText.children];
  const rects = secs.map((x) => x.getBoundingClientRect());
  let from = 0, to = secs.length;
  while (to - from > 3 && !keep(secs[from]) && rects[from].bottom <= view.top - h * PAGE_KEEP) from++;
  while (to - from > 3 && !keep(secs[to - 1]) && rects[to - 1].top >= view.bottom + h * PAGE_KEEP) to--;
  if (from) keepInPlace(() => secs[from], () => { for (const x of secs.slice(0, from)) x.remove(); });
  for (const x of secs.slice(to)) x.remove();
}

/**
 * Scrolled into another chapter: the reader follows (the chapter name in the bar, the saved
 * place, where 🔊 Listen starts). Not while listening or selecting, which move it themselves.
 */
function followPage() {
  if (!reader || reader.playing || narrator?.playing || drag || !el.selBar.hidden || el.page.hidden) return;
  const line = el.page.getBoundingClientRect().top + 48;
  for (const sec of el.pageText.children) {
    if (sec.getBoundingClientRect().bottom <= line) continue;
    const { b, c } = chapterAt(sec);
    if (sameChapter(reader.position(), { b, c })) return;
    const spans = sec.querySelectorAll('.verses > .verse');
    let v = 0;
    for (const span of spans) if (span.getBoundingClientRect().bottom > line) { v = Number(span.dataset.v); break; }
    followTo(b, c, v);
    return;
  }
}

let pageFrame = 0;
function onPageMoved() {
  if (pageFrame) return;
  pageFrame = requestAnimationFrame(() => { pageFrame = 0; fillPage(); followPage(); });
}

/** The page's marks as of the last full pass (renderPage); bookmark changes bump marksRev. */
let lastMarks = [];
let marksRev = 0;

/** Mark the current verse (drawing its chapter first if it isn't on the page) and keep it in view. */
function renderPage(pos, scroll = true) {
  showSectionContextFirst(pos.b);
  if (following) scroll = false;
  // Scrolled away while listening: the page stays put, even when the voice moves on to a chapter
  // that isn't drawn (⤓ Back to reading draws it).
  const away = !!narrator?.playing && scrolledAway();
  if (pageKey !== bible.meta.id || (!chapterEl(pos.b, pos.c) && !away)) {
    // A new translation, or a jump to somewhere not drawn: start again from this chapter.
    pageKey = bible.meta.id;
    el.page.dir = bible.dir;
    if (selection && !sameChapter(selection, pos)) el.selBar.hidden = true;
    el.pageText.replaceChildren(chapterSection(pos.b, pos.c));
    appScroll();
    el.page.scrollTop = 0;
    lastScroll = 0;
    fillPage();
    shiftPage(chapterEl(pos.b, pos.c).offsetTop - el.page.scrollTop - 8); // its heading at the top
    fillPage();
  }
  const loop = reader?.loop ?? narrator?.loop;
  // Only the current verse moved (the usual case while reading or listening): move its mark and
  // leave the rest of the page alone (efficiency audit 2026-12-28). Anything else that changes the
  // marks (chapters drawn, bookmarks, selection, repeat loop) changes this signature: full pass.
  const sig = [pageKey, bookmarks.list, marksRev, JSON.stringify(selection ?? null), JSON.stringify(loop ?? null), ...el.pageText.children];
  if (sig.length === lastMarks.length && sig.every((x, i) => x === lastMarks[i])) {
    for (const old of el.pageText.querySelectorAll('.verses > .verse.current')) old.classList.remove('current');
    verseEl(pos.b, pos.c, pos.v)?.classList.add('current');
  } else {
  lastMarks = sig;
  for (const sec of el.pageText.children) {
    const at = chapterAt(sec);
    const here = sameChapter(at, pos);
    const marked = bookmarkedVerses(at);
    const sel = !!selection && sameChapter(selection, at);
    const looping = !!loop && sameChapter(loop, at);
    for (const span of sec.querySelectorAll('.verses > .verse')) {
      const v = Number(span.dataset.v);
      span.classList.toggle('bookmarked', marked.has(v));
      span.classList.toggle('current', here && v === pos.v);
      span.classList.toggle('selected', sel && v >= selection.from && v <= selection.to);
      span.classList.toggle('loop', looping && v >= loop.from && v <= loop.to);
    }
  }
  }
  if (scroll) appScroll();
  const verse = scroll && verseEl(pos.b, pos.c, pos.v);
  if (verse && centering()) followLine(verse);
  else if (verse && !away) verse.scrollIntoView({ block: 'nearest', behavior: narrator?.playing ? 'smooth' : 'auto' });
}

/** Draw the chapters on the page again (notes or settings changed), keeping the text in place. */
function redrawPage() {
  if (!reader || prefs.mode !== 'page') return;
  if (pageKey === bible.meta.id) {
    // The chapter at the top of the screen stays where it is.
    const top = el.page.getBoundingClientRect().top;
    const sec = [...el.pageText.children].find((x) => x.getBoundingClientRect().bottom > top);
    const at = sec && chapterAt(sec);
    if (at) keepInPlace(() => chapterEl(at.b, at.c), () => {
      for (const x of [...el.pageText.children]) { const { b, c } = chapterAt(x); x.replaceWith(chapterSection(b, c)); }
    });
  }
  renderPage(reader.position(), false);
}
const sameChapter = (a, p) => a.b === p.b && a.c === p.c;

// ---------- Listen: the word being read ----------
// Voices that report word timing (the built-in voice) light up each word as it's spoken. Words
// are the verse's whitespace-separated pieces containing a letter or digit, numbered from 0:
// the same numbering the app uses on the Rust side (builtin.rs).
const IS_WORD = /[\p{L}\p{N}]/u;
let wordTimers = [];

const wordHighlightOn = () => on('listen') && (prefs.wordHighlight?.[textLang()] ?? wordHighlightDefault(textLang()));

function stopWordTimers() {
  for (const t of wordTimers) clearTimeout(t);
  wordTimers = [];
}
function clearWordHighlight() {
  stopWordTimers();
  for (const w of el.pageText.querySelectorAll('.word-on')) w.classList.remove('word-on');
}

/** The verse's words as spans (made on first use; the text itself is unchanged). */
function verseWords(pos) {
  const span = verseEl(pos.b, pos.c, pos.v);
  if (!span) return [];
  if (!span.dataset.words) {
    span.dataset.words = '1';
    for (const node of [...span.childNodes]) {
      if (node.nodeType !== Node.TEXT_NODE) continue;
      const frag = document.createDocumentFragment();
      for (const piece of node.textContent.split(/(\s+)/)) {
        if (!piece) continue;
        if (IS_WORD.test(piece) && !/^\s+$/.test(piece)) {
          const w = document.createElement('span');
          w.className = 'w';
          w.textContent = piece;
          frag.append(w);
        } else frag.append(piece);
      }
      node.replaceWith(frag);
    }
  }
  return [...span.querySelectorAll('.w')];
}

/** From the narrator: verse `pos` started; `times` = [[ms, word number], …]. */
/** Paused mid-verse: light the very word ▶ will go on from. */
function showPausedWord(at) {
  clearWordHighlight();
  if (!wordHighlightOn() || prefs.mode !== 'page' || !reader) return;
  const here = reader.position();
  if (here.b === at.b && here.c === at.c && here.v === at.v) verseWords(at)[at.word]?.classList.add('word-on');
}

function highlightWords(pos, times) {
  clearWordHighlight();
  const show = wordHighlightOn();
  if ((!show && !centering()) || prefs.mode !== 'page' || !reader) return;
  const here = reader.position();
  if (here.b !== pos.b || here.c !== pos.c || here.v !== pos.v) return;
  const words = verseWords(pos);
  let lit = null; // the word lit up now: only it needs clearing
  for (const [ms, i] of times) {
    wordTimers.push(setTimeout(() => {
      if (show) {
        lit?.classList.remove('word-on');
        lit = words[i] ?? null;
        lit?.classList.add('word-on');
      }
      followLine(words[i]);
    }, ms));
  }
}

// ---------- Listen: the line being read stays in the middle ----------
// The page glides (never jumps) so the line being read sits mid-screen, with what's coming
// showing below it. Scrolling by hand (ahead or back) takes over: for a few seconds, or until
// ⤓ Back to reading if the reader chose 'stay' (Settings → Listening).
const centering = () => prefs.listenCenter && prefs.mode === 'page' && !!narrator?.playing;
const listenScroll = () => (prefs.listenScroll === 'stay' ? 'stay' : 'return');
const RETURN_MS = 5000;
/** When the reader last scrolled by hand while listening (0: the page follows the reading). */
let handScrollAt = 0;
let returnTimer = 0;
/** Is the reader scrolled away from the reading? ('return': only for a few seconds.) */
function scrolledAway() {
  if (!handScrollAt) return false;
  if (listenScroll() === 'stay' || performance.now() - handScrollAt < RETURN_MS) return true;
  handScrollAt = 0;
  renderBackToReading();
  return false;
}
function markHandScroll() {
  if (prefs.mode !== 'page' || !narrator?.playing) return;
  handScrollAt = performance.now();
  renderBackToReading();
  clearTimeout(returnTimer);
  if (listenScroll() === 'return') returnTimer = setTimeout(() => { if (handScrollAt && !scrolledAway()) backToReading(); }, RETURN_MS + 50);
}
function renderBackToReading() {
  const show = !!handScrollAt && !!narrator?.playing && prefs.mode === 'page';
  const up = show && readingIsAbove();
  el.backToReadingUp.hidden = !up;
  el.backToReading.hidden = !show || up;
}
/** Is the line being read above the middle of the screen (the reader scrolled ahead)? */
function readingIsAbove() {
  if (!reader) return false;
  const pos = reader.position();
  const target = el.pageText.querySelector('.word-on') ?? verseEl(pos.b, pos.c, pos.v);
  if (target) return offCentre(target) < 0;
  // Its chapter isn't drawn any more: is it before the chapters on the page?
  const first = el.pageText.firstElementChild;
  if (!first) return false;
  const f = chapterAt(first);
  return pos.b < f.b || (pos.b === f.b && pos.c < f.c);
}
/** ⤓ Back to reading: the page goes back to the line being read, and follows it again. */
function backToReading() {
  clearTimeout(returnTimer);
  handScrollAt = 0;
  renderBackToReading();
  if (!reader || prefs.mode !== 'page') return;
  const pos = reader.position();
  renderPage(pos, false); // draws its chapter if the page moved far away
  const target = el.pageText.querySelector('.word-on') ?? verseEl(pos.b, pos.c, pos.v);
  if (!target) return;
  if (centering()) followLine(target);
  else { appScroll(); target.scrollIntoView({ block: 'center', behavior: 'smooth' }); }
}
let glideTo = null;
let glideFrame = 0;
let glideLast = 0;
/** Glide so `target` (a word, or a verse's first line) is centred, if its line isn't already. */
function followLine(target) {
  if (!target || !centering() || scrolledAway()) return;
  glideTo = target;
  if (!glideFrame) { glideLast = performance.now(); glideFrame = requestAnimationFrame(glideStep); }
}
/** How far `target`'s (first) line is below the middle of the page, in px. */
function offCentre(target) {
  const view = el.page.getBoundingClientRect();
  const r = target.getClientRects()[0] ?? target.getBoundingClientRect();
  return (r.top + r.bottom) / 2 - (view.top + view.bottom) / 2;
}
function glideStep(t) {
  glideFrame = 0;
  const target = glideTo;
  if (!target?.isConnected || !centering() || scrolledAway()) return;
  const off = offCentre(target);
  if (Math.abs(off) < 2) return;
  const dt = Math.min(50, Math.max(1, t - glideLast));
  glideLast = t;
  // Eases in: most of the way in about half a second, however far.
  let step = off * (1 - Math.exp(-dt / 160));
  if (Math.abs(step) < 1) step = Math.sign(off);
  const before = el.page.scrollTop;
  appScroll();
  shiftPage(Math.round(step));
  if (el.page.scrollTop === before) return; // the very top or end of the text
  glideFrame = requestAnimationFrame(glideStep);
}
for (const ev of ['wheel', 'touchmove']) {
  el.page.addEventListener(ev, markHandScroll, { passive: true });
}
// The scroll bar (a press on the page itself, not its text) and the page keys count too.
el.page.addEventListener('pointerdown', (e) => { if (e.target === el.page) markHandScroll(); });
el.page.addEventListener('keydown', (e) => { if (['PageUp', 'PageDown', 'Home', 'End'].includes(e.key)) markHandScroll(); });

function noteMark(kind, symbol, label) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = `fn-mark ${kind}`;
  b.dataset.kind = kind;
  b.textContent = symbol;
  b.title = label;
  b.setAttribute('aria-label', label);
  return b;
}

/**
 * The footnotes window: floats beside the verse without covering it, can be dragged anywhere by
 * its title, and stays open until its ✕, or "Jump back to …" after following a cross-reference.
 */
let fnFrom = null;   // where "Jump back to …" goes: the verse whose notes these are
let fnVerse = null;  // the verse the window keeps clear of
let fnMoved = false; // dragged by the reader: then it stays where they put it

/** Place the window next to its verse: below it if there's room, else above, else the roomier side. */
function placeNotes() {
  const box = el.fnDialog;
  if (!box.open || fnMoved) return;
  const margin = 8;
  const pageBox = el.page.getBoundingClientRect();
  const verse = fnVerse && verseEl(fnVerse.b, fnVerse.c, fnVerse.v);
  const r = verse?.getBoundingClientRect();
  box.style.maxHeight = '';
  const h = box.offsetHeight;
  const w = box.offsetWidth;
  const lo = Math.max(pageBox.top, 0) + margin;
  const hi = Math.min(pageBox.bottom, innerHeight) - margin;
  let top;
  if (!r || r.bottom < lo || r.top > hi) top = hi - h; // verse not on screen: at the bottom
  else if (hi - r.bottom >= h + margin) top = r.bottom + margin;
  else if (r.top - lo >= h + margin) top = r.top - margin - h;
  else if (hi - r.bottom >= r.top - lo) { top = r.bottom + margin; box.style.maxHeight = `${Math.max(120, hi - top)}px`; }
  else { const room = Math.max(120, r.top - margin - lo); box.style.maxHeight = `${room}px`; top = r.top - margin - Math.min(h, room); }
  box.style.left = `${Math.round(Math.max(margin, (innerWidth - w) / 2))}px`;
  box.style.top = `${Math.round(Math.max(lo, top))}px`;
}

function closeNotes() {
  if (el.fnDialog.open) el.fnDialog.close();
  fnFrom = null;
}
el.fnClose.addEventListener('click', closeNotes);
el.fnBack.addEventListener('click', () => {
  const from = fnFrom;
  closeNotes();
  if (from) move(() => reader.seek(from.b, from.c, from.v));
});
el.fnDialog.addEventListener('close', () => { fnFrom = null; });
/** Drag a floating window by its title bar; it stays inside the screen. */
function draggable(head, box, onMove) {
  let drag = null;
  head.addEventListener('pointerdown', (e) => {
    if (e.target.closest('button')) return;
    const r = box.getBoundingClientRect();
    drag = { id: e.pointerId, dx: e.clientX - r.left, dy: e.clientY - r.top };
    try { head.setPointerCapture(e.pointerId); } catch { /* not a live pointer */ }
    e.preventDefault();
  });
  head.addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.id) return;
    const x = Math.min(Math.max(0, e.clientX - drag.dx), innerWidth - box.offsetWidth);
    const y = Math.min(Math.max(0, e.clientY - drag.dy), innerHeight - 48);
    box.style.left = `${Math.round(x)}px`;
    box.style.top = `${Math.round(y)}px`;
    onMove?.();
  });
  const end = () => { drag = null; };
  head.addEventListener('pointerup', end);
  head.addEventListener('pointercancel', end);
}
draggable(el.fnHead, el.fnDialog, () => { fnMoved = true; });
addEventListener('resize', () => {
  const box = el.fnDialog;
  if (!box.open) return;
  if (!fnMoved) { placeNotes(); return; }
  const r = box.getBoundingClientRect(); // keep a moved window on screen
  box.style.left = `${Math.round(Math.min(Math.max(0, r.left), innerWidth - r.width))}px`;
  box.style.top = `${Math.round(Math.min(Math.max(0, r.top), innerHeight - 48))}px`;
});

/** Show the verse's footnotes and/or cross-references (whichever are switched on). */
function openNotes(pos, kind) {
  if (kind === 'edit') { openCorrections(pos); return; }
  const { v } = pos;
  const all = bible.notes(pos.b, pos.c, v).map((n) => ({ t: n.t, xref: n.x ?? isCrossRef(n.t) }));
  const shown = all.filter((n) => (n.xref ? prefs.showCrossRefs : prefs.showFootnotes) && (!kind || n.xref === (kind === 'xref')));
  const here = { b: pos.b, c: pos.c, v };
  el.fnTitle.textContent = `${bible.label(pos.b, pos.c, v)} — ${kind === 'xref' ? 'cross-references' : kind === 'fn' ? 'footnotes' : 'notes'}`;
  el.fnList.replaceChildren(...shown.map((n) => {
    const li = document.createElement('li');
    const k = document.createElement('span');
    k.className = 'fn-kind';
    k.textContent = n.xref ? `⇄ ${t('Cross-reference')}` : `† ${t('Footnote')}`;
    li.append(k);
    for (const part of noteParts(n.t)) {
      if (!part.ref) { li.append(part.text); continue; }
      const a = document.createElement('button');
      a.type = 'button';
      a.className = 'ref-link';
      a.textContent = part.text;
      a.title = t('Go to {ref}', { ref: part.text });
      a.addEventListener('click', () => followRef(part.ref, here));
      li.append(a);
    }
    return li;
  }));
  el.fnSource.textContent = t('From the official notes of the {bible}.', { bible: bible.meta.abbr ?? bible.meta.name });
  fnFrom = null;
  fnVerse = here;
  fnMoved = false;
  el.fnBack.hidden = true;
  if (!el.fnDialog.open) el.fnDialog.show(); // not modal: the page stays readable and scrollable
  placeNotes();
}

/** Show the publisher's corrections to a verse: the original source text, its source, and why. */
function openCorrections(pos) {
  el.fnTitle.textContent = t('{ref} — corrected', { ref: bible.label(pos.b, pos.c, pos.v) });
  el.fnList.replaceChildren(...correctionsAt(pos.b, pos.c, pos.v).map((e) => {
    const li = document.createElement('li');
    li.className = 'correction';
    // Web addresses (the original source, where it was verified) are links.
    for (const part of correctionText(bible.meta, e).split(/(https?:\/\/\S+)/)) {
      li.append(/^https?:\/\//.test(part) ? link(part, part) : part);
    }
    return li;
  }));
  const report = document.createElement('button');
  report.type = 'button';
  report.className = 'ref-link';
  report.textContent = t('Report it');
  const where = `${bible.label(pos.b, pos.c, pos.v)} (${bible.meta.abbr ?? bible.meta.name})`;
  report.addEventListener('click', () => {
    openBugReport();
    el.bugText.value = `Possible error in the text of ${where}: \n\n${el.bugText.value}`;
    updateBugCount();
  });
  // The sentence around the button: its words before and after {button} (the reports themselves stay in English).
  const [before, after = ''] = t('Corrected by the publisher; all corrections are in ⓘ. See an error? {button}.').split('{button}');
  el.fnSource.replaceChildren(before, report, after);
  fnFrom = null;
  fnVerse = { b: pos.b, c: pos.c, v: pos.v };
  fnMoved = false;
  el.fnBack.hidden = true;
  if (!el.fnDialog.open) el.fnDialog.show();
  placeNotes();
}

/** "John 3:16 is not in the KJV." (or "… in the current translation"). */
function notIn(ref, abbr) {
  return abbr ? t('{ref} is not in the {bible}.', { ref, bible: abbr }) : t('{ref} is not in the current translation.', { ref });
}

/** Go to a cross-referenced verse, with a way back. */
function followRef(ref, from) {
  const at = bible.locate(ref.bookId, ref.chapter, ref.verse);
  if (!at) {
    toast(notIn(`${BOOK_BY_ID.get(ref.bookId)?.name ?? ref.bookId} ${ref.chapter}:${ref.verse}`, bible.meta.abbr), true);
    return;
  }
  // The window stays open, now with the way back; it moves off the verse just jumped to.
  fnFrom ??= from;
  jump(() => reader.seek(at.b, at.c, at.v));
  el.fnBack.textContent = `← ${t('Jump back to {ref}', { ref: bible.label(fnFrom.b, fnFrom.c, fnFrom.v) })}`;
  el.fnBack.hidden = false;
  fnVerse = at;
  placeNotes();
  setTimeout(placeNotes, 500); // again once the page has scrolled there
}

function pickVerse(at, extend) {
  const { v } = at;
  if (extend && canSelect() && selection && sameChapter(selection, at)) {
    const anchor = selection.anchor;
    selection = { ...selection, from: Math.min(anchor, v), to: Math.max(anchor, v) };
    renderPage(reader.position(), false);
    showSelBar();
    return;
  }
  selection = { b: at.b, c: at.c, from: v, to: v, anchor: v };
  el.selBar.hidden = true;
  move(() => reader.seek(at.b, at.c, v));
}

function setMode(mode) {
  if (mode !== 'page' && mode !== 'rsvp') return;
  closeNotes();
  reader?.pause();
  narrator?.pause();
  reader?.setLoop(null);
  narrator?.setLoop(null);
  prefs.mode = mode;
  savePrefs();
  const page = mode === 'page';
  el.modeRsvp.setAttribute('aria-pressed', String(!page));
  el.modePage.setAttribute('aria-pressed', String(page));
  el.stage.hidden = page;
  el.page.hidden = !page;
  if (!page) { setListenOpen(false); setSelectMode(false); el.selBar.hidden = true; }
  barsAway = false;
  // The licence line: under the word in Speed Read; at the end of each book in Book Mode.
  el.attribution.hidden = page; // Book Mode credits each book instead (bookCredit)
  renderDock();
  pageKey = '';
  if (reader) {
    if (page) renderPage(reader.position());
    renderPlayState();
  }
  (page ? el.page : el.stage).focus?.();
}

/** Any navigation the reader asked for. In Book Mode, speech follows the new position. */
/** Places jumped from (search, go to, links, bookmarks, notes, pickers), for the Back button. */
const jumps = [];

/** Move somewhere else in the text, remembering where we were so Back can return there. */
function jump(fn) {
  if (reader && bible) {
    const p = reader.position();
    const last = jumps.at(-1);
    if (!last || last.id !== bible.meta.id || last.b !== p.b || last.c !== p.c || last.v !== p.v) jumps.push({ id: bible.meta.id, b: p.b, c: p.c, v: p.v });
    if (jumps.length > 50) jumps.shift();
  }
  move(fn);
}

function move(fn) {
  if (!reader) return;
  fn();
  if (prefs.mode === 'page') narrator?.restart();
  if (!narrator?.playing) clearWordHighlight(); // the paused word's place is forgotten
  if (handScrollAt) { handScrollAt = 0; renderBackToReading(); } // went somewhere: follow from there
}

// ---------- Listen (Book Mode sound controls) ----------
/** Show or hide the sound controls. Closing them stops listening. */
function setListenOpen(open) {
  if (open) dockAway = false; // 🔊 Listen always brings the sound controls out
  el.listenBar.hidden = !open;
  el.modeListen.setAttribute('aria-pressed', String(open)); // with 📖 Book: both lit
  if (!open) narrator?.pause();
  renderDock();
}

/**
 * The bottom bar. Speed Read: ⏮ ⏪ ▶ ⏩ ⏭ and the speed. Book Mode: none at rest (🔊 Listen and
 * ⬚ Select are at the top); after Listen, the sound controls: ⏮ ⏪ ▶ ⏩ ⏭ ✕, then voice, speed and pitch.
 */
function renderDock() {
  const page = prefs.mode === 'page';
  const open = page && !el.listenBar.hidden;
  el.transport.hidden = page && !open;
  el.listenClose.hidden = !open;
  el.listenTune.hidden = !open;
  el.listenBar.classList.toggle('tuning-hidden', !prefs.dockTuning);
  el.listenTune.setAttribute('aria-pressed', String(prefs.dockTuning));
  el.listenTune.title = prefs.dockTuning ? t('Hide voice, speed and pitch') : t('Show voice, speed and pitch');
  el.speedRsvp.hidden = page;
  el.selectBtn.hidden = !page; // ⬚ Select sits in the top bar, beside the ✓
  // Book Mode without the sound controls: no bottom bar at all, so the page has the whole screen.
  el.controls.hidden = page && !open;
  el.controls.classList.toggle('dock', open);
  document.body.classList.toggle('dock-open', open);
  renderChrome();
  renderPlayState_();
}
/** renderPlayState without its recursion into renderDock (cheap; safe before a text is open). */
function renderPlayState_() { if (reader) renderPlayState(); }
function listenOpen() { return !el.listenBar.hidden; }

/** 🔊 Listen: bring out the sound controls. Reading starts with their ▶. */
function openListening() {
  if (!on('listen')) return;
  if (!speech) { showAudioOff(); return; }
  setListenOpen(true);
  fillVoices();
  // The app's voices: load this one now, so ▶ starts sooner (the first load takes a few seconds).
  speech.warm?.(textLang(), chosenVoice());
}

async function toggleListening() {
  if (!narrator) return;
  if (narrator.playing) { narrator.pause(); return; }
  speech?.unlock?.();
  if (!(await askForVoices())) return;
  const n = narrator;
  el.listenStatus.textContent = t('Starting…');
  const [ok] = await Promise.all([speechReady(), loadVoiceInfo()]);
  if (n === narrator && !n.playing) n.setStyle(voiceStyle());
  // Closed (✕), switched translation or left Book Mode while the voice was being checked: don't start.
  if (ok && n === narrator && prefs.mode === 'page' && listenOpen()) {
    handScrollAt = 0; // ▶ follows the reading again
    n.play();
    rememberWarmVoice();
    // The first time, the voice takes a few seconds to load; say so until the first word is heard.
    if (n.playing) el.listenStatus.textContent = t('Loading the voice…');
  } else el.listenStatus.textContent = '';
}

/** The apps and the regular website: remember the voice listened with, to get it ready next time. */
function rememberWarmVoice() {
  if (!native && site !== 'web') return;
  const w = { lang: textLang(), voice: chosenVoice() };
  if (prefs.warmVoice?.lang === w.lang && prefs.warmVoice?.voice === w.voice) return;
  prefs.warmVoice = w;
  savePrefs();
}

/** The apps and the regular website: a few seconds after start, get the last voice ready (only for
 *  readers who have listened before; on the website only if it's already kept in the browser). */
function warmVoiceSoon() {
  const w = prefs.warmVoice;
  if ((!native && site !== 'web') || !speech?.warm || !on('listen') || !w || typeof w !== 'object') return;
  // From a settings file too: only plain short codes, else nothing is done.
  if (typeof w.lang !== 'string' || !/^[a-z]{2,3}(-[A-Za-z0-9]{1,8})?$/.test(w.lang)) return;
  if (typeof w.voice !== 'string' || !/^[\w.:+-]{0,80}$/.test(w.voice)) return;
  setTimeout(() => { speech.warm(w.lang, w.voice).catch(() => {}); }, 3000);
}

// Without the voices (a browser that blocks WebAssembly, or a page outside the app and sites) there is
// no audio: speech never runs on, or is sent to, a server, and the browser's own speech is never used
// (see speech.js). The app has the voices.
const AUDIO_OFF = !anonNet
  ? t('🔇 Audio isn\'t available here. Download the free app to listen: its voices are built in and work offline.')
  : site === 'onion'
    ? t('🔇 Listening needs WebAssembly, which this browser has turned off (Tor Browser does this at its Safer and Safest security levels). Download the free app to listen: its voices are built in and work offline.')
    : t('🔇 Listening needs WebAssembly, which this browser has turned off. Download the free app to listen: its voices are built in and work offline.');
function showAudioOff() {
  const download = site ? { label: t('Download'), fn: () => { location.href = '../download.html'; } } : null;
  toast(AUDIO_OFF, false, download, 9000);
}

/** No voices here: grey out 🔊 Listen, Settings → Listening and the Listen switch, and say why. */
function greyOutListening() {
  document.body.classList.add('no-audio');
  el.modeListen.setAttribute('aria-disabled', 'true');
  el.modeListen.title = AUDIO_OFF.replace(/^🔇 /, '');
  const pane = document.getElementById('listenSettings');
  for (const c of pane.querySelectorAll('input, select, button')) c.disabled = true;
  const note = document.createElement('p');
  note.className = 'hint warn audio-off-note';
  note.textContent = AUDIO_OFF;
  pane.prepend(note);
  const sw = document.querySelector('[data-feature="listen"]');
  if (sw) { sw.disabled = true; sw.closest('label')?.classList.add('unavailable'); }
  el.setNav.querySelector('[data-sec="listening"]')?.classList.add('unavailable');
}
// Without voices (the onion site, or a page opened outside the app), everything about listening is
// shown greyed out; tapping it explains why (showAudioOff).
if (!speech) greyOutListening();

/** The onion and I2P sites: ask before the first download of this visit. true = go ahead. */
async function askForVoices() {
  if (!speech?.agree || speech.agreed) return true;
  if (!(await speech.agree())) return false;
  fillVoices(); // the voice lists, now that they can be loaded
  return true;
}

/** Is there an offline voice for this text's language? Shows the reason if not. */
async function speechReady(quiet = false) {
  const lang = textLang();
  if (!speech) {
    if (!quiet) showAudioOff();
    return false;
  }
  let r;
  try { r = await speech.check(lang); } catch (e) { r = { ok: false, reason: e?.message ?? String(e) }; }
  if (!r.ok && !quiet) toast(r.reason ?? t('No offline {language} voice is available.', { language: langName(lang) }), true);
  return r.ok ? true : (quiet ? r.reason : false);
}

function primaryToggle() {
  if (prefs.mode !== 'page') reader?.toggle();
  else if (!on('listen')) return;
  else if (!listenOpen()) openListening();
  else toggleListening();
}

// ---------- memorization ----------
function renderLoop(loop, done) {
  if (loop) {
    const label = loopLabel(loop);
    el.loopText.textContent = `🔁 ${label} · ${t('{n} of {total}', { n: Math.min(loop.rep + 1, loop.times), total: loop.times })}`;
    el.loopBar.hidden = false;
  } else {
    el.loopBar.hidden = true;
    if (done?.completed) toast(t('Done: {passage} × {times}. Try saying it from memory.', { passage: loopLabel(done), times: done.times }));
  }
  if (prefs.mode === 'page' && reader) renderPage(reader.position(), false);
}

function loopLabel(l) {
  const first = bible.label(l.b, l.c, l.from);
  return l.to > l.from ? `${first}–${bible.verseNumber(l.b, l.c, l.to)}` : first;
}

async function openMemorize() {
  if (!reader) return;
  reader.pause();
  narrator?.pause();
  const pos = reader.position();
  const n = bible.verseCount(pos.b, pos.c);
  const range = selection && sameChapter(selection, pos) ? selection : { from: pos.v, to: pos.v };
  el.memoChapter.textContent = `${bible.label(pos.b, pos.c, null)} · ${bible.meta.abbr ?? bible.meta.name}`;
  const opts = () => Array.from({ length: n }, (_, v) => new Option(String(bible.verseNumber(pos.b, pos.c, v)), String(v)));
  el.memoFrom.replaceChildren(...opts());
  el.memoTo.replaceChildren(...opts());
  el.memoFrom.value = String(range.from);
  el.memoTo.value = String(range.to);
  el.memoTimes.value = String(prefs.memoTimes);
  const listen = el.memoForm.elements.memoAs;
  listen.value = prefs.mode === 'page' ? 'listen' : 'rsvp';
  el.memoVoice.hidden = true;
  const listenRadio = el.memoForm.querySelector('input[value="listen"]');
  listenRadio.disabled = false;
  listenRadio.closest('label').hidden = !on('listen');
  if (!on('listen')) listen.value = 'rsvp';
  memoPreview();
  el.memoDialog.returnValue = '';
  el.memoDialog.showModal();
  if (!on('listen')) return;
  const ready = await speechReady(true);
  if (ready !== true) {
    listenRadio.disabled = true;
    listen.value = 'rsvp';
    el.memoVoice.textContent = speech ? t('Listening isn\'t available: {reason}', { reason: ready || t('no offline voice.') }) : AUDIO_OFF;
    el.memoVoice.hidden = false;
  }
}

function memoPreview() {
  const { b, c } = reader.position();
  let from = Number(el.memoFrom.value);
  let to = Number(el.memoTo.value);
  if (to < from) { to = from; el.memoTo.value = String(to); }
  el.memoPreview.dir = bible.dir;
  el.memoPreview.replaceChildren(...Array.from({ length: to - from + 1 }, (_, k) => {
    const v = from + k;
    const num = document.createElement('sup');
    num.className = 'vn';
    num.textContent = String(bible.verseNumber(b, c, v));
    const frag = document.createDocumentFragment();
    frag.append(num, bible.verseText(b, c, v), ' ');
    return frag;
  }));
}

function startMemorize({ from, to, times, as }) {
  prefs.memoTimes = times;
  savePrefs();
  const listen = as === 'listen';
  if (listen !== (prefs.mode === 'page')) setMode(listen ? 'page' : 'rsvp');
  const { b, c } = reader.position();
  selection = { b, c, from, to, anchor: from };
  if (listen) { narrator.setLoop({ from, to, times }); openListening(); toggleListening(); } // Start was pressed
  else { reader.setLoop({ from, to, times }); reader.play(); }
}

function stopMemorize() {
  reader?.pause();
  narrator?.pause();
  reader?.setLoop(null);
  narrator?.setLoop(null);
}

// ---------- the book and chapter picker (John 3 ▾) ----------
function gridButton(text, current, onClick, title = '') {
  const b = document.createElement('button');
  b.type = 'button';
  b.textContent = text;
  if (title) b.title = title;
  if (current) { b.classList.add('current'); b.setAttribute('aria-current', 'true'); }
  b.addEventListener('click', onClick);
  return b;
}

/** Open the picker at the list of books (the current one marked), with the Go to box. */
/** 'ot', 'nt', or null for the Apocrypha and other books (they keep their own section line). */
const OT_COUNT = 39, NT_COUNT = 27;
function testamentOf(id) {
  const i = BOOKS.findIndex((b) => b.id === id);
  return i < 0 ? null : i < OT_COUNT ? 'ot' : i < OT_COUNT + NT_COUNT ? 'nt' : null;
}
const TESTAMENT_NAMES = { ot: t('Old Testament'), nt: t('New Testament'), other: t('Other books') };
let refTab = null;

function openRefPicker() {
  if (!bible || !reader) return;
  const here = reader.position();
  const parts = bible.books.map((book) => book.section ?? testamentOf(book.id) ?? 'other');
  const kinds = [...new Set(parts)];
  // Headings and tabs only help when the Bible has both testaments.
  const both = kinds.includes('ot') && kinds.includes('nt');
  const tabs = both && prefs.bookPicker === 'tabs';
  if (!tabs || !kinds.includes(refTab)) refTab = parts[here.b];
  el.refBooks.dir = bible.dir;
  el.refTabs.hidden = !tabs;
  if (tabs) {
    el.refTabs.replaceChildren(...kinds.map((k) => {
      const tab = gridButton(`${TESTAMENT_NAMES[k] ?? sectionName(bible.meta, k)} · ${parts.filter((p) => p === k).length}`, false, () => { refTab = k; openRefPicker(); });
      tab.setAttribute('role', 'tab');
      tab.setAttribute('aria-selected', String(k === refTab));
      return tab;
    }));
  }
  el.refBooks.replaceChildren(...bible.books.flatMap((book, i) => {
    const part = parts[i];
    if (tabs && part !== refTab) return [];
    const english = BOOK_BY_ID.get(book.id)?.name;
    const btn = gridButton(book.name, i === here.b, () => showRefChapters(i), english && english !== book.name ? english : '');
    if (both && part === 'nt') btn.classList.add('nt');
    if (tabs || part === parts[i - 1]) return [btn];
    // A new part: "Old Testament", "New Testament", or the edition's own section (the Apocrypha).
    const name = both && TESTAMENT_NAMES[part] ? TESTAMENT_NAMES[part] : book.section ? sectionName(bible.meta, book.section) : null;
    if (!name) return [btn];
    const label = document.createElement('p');
    label.className = `ref-section${TESTAMENT_NAMES[part] ? ` testament ${part}` : ''}`;
    label.textContent = name;
    return [label, btn];
  }));
  showRefBooks();
  el.goto.value = '';
  if (!el.refDialog.open) el.refDialog.showModal();
  el.refBooks.querySelector('.current')?.scrollIntoView({ block: 'center' });
}
function showRefBooks() {
  el.refTitle.textContent = t('Go to');
  el.refTabs.classList.remove('away');
  el.refBack.hidden = true;
  el.refBooks.hidden = false;
  el.refChapters.hidden = true;
}
/** A book's chapters; a one-chapter book goes straight there. */
function showRefChapters(b) {
  const n = bible.chapterCount(b);
  if (n === 1) { pickChapter(b, 0); return; }
  const here = reader.position();
  el.refTitle.textContent = bible.books[b].name;
  el.refTitle.dir = bible.dir;
  el.refBack.hidden = false;
  el.refTabs.classList.add('away');
  el.refBooks.hidden = true;
  el.refChapters.hidden = false;
  el.refChapters.replaceChildren(...Array.from({ length: n }, (_, c) =>
    gridButton(String(bible.chapterNumber(b, c)), b === here.b && c === here.c, () => pickChapter(b, c))));
}
function pickChapter(b, c) {
  el.refDialog.close();
  jump(() => reader.seek(b, c, 0));
}

// ---------- loading packages ----------
/** The built-in Bibles (library/index.json), shown or not. */
let libraryIndex = [];

async function loadLibrary() {
  try {
    const res = await fetch('library/index.json', { cache: 'no-cache' });
    const index = await res.json();
    libraryIndex = index.packages ?? [];
    const group = optgroup(t('Included — works offline'));
    bibleOptions = bibleOptions.filter((o) => o.added);
    const shown = siteBibleIds();
    // On the websites, the page language's Bibles first, then the Hebrew and Greek, then the rest.
    const rank = (l) => (!site ? 0 : l === (pageLang ?? 'en') ? 0 : l === 'he' || l === 'grc' ? 1 : 2);
    for (const p of [...libraryIndex].sort((a, b) => rank(a.lang) - rank(b.lang))) {
      if (prefs.hiddenLangs.includes(p.lang)) continue;
      if (shown && !shown.has(p.id)) continue;
      const value = `lib:${p.file}`;
      sources.set(value, { kind: 'library', file: p.file, path: p.path });
      bibleOptions.push(bibleOption(`${p.abbr ?? p.id} — ${p.name}${p.encrypted ? ' 🔒' : ''}`, value, p.lang, group));
    }
  } catch (e) {
    console.warn('No library index', e);
  }
  const daily = optgroup(t('Today\'s reading — online via Tor'));
  const licensed = optgroup(t('Copyrighted — get a copy'));
  for (const item of LICENSED) {
    if (item.daily) {
      sources.set(`daily:${item.id}`, { kind: 'daily', item });
      daily.append(new Option(`${item.abbr} — ${t('today\'s reading')}`, `daily:${item.id}`));
    }
    sources.set(`get:${item.id}`, { kind: 'licensed', item });
    licensed.append(new Option(`${item.abbr} — ${item.name}…`, `get:${item.id}`));
  }
  for (const g of [daily, licensed]) if (!g.children.length) g.remove();
  if (site && libraryIndex.length) {
    sources.set('add:bibles', { kind: 'add' });
    optgroup(t('More')).append(new Option(t('➕ Add translations…'), 'add:bibles'));
  }
  await loadAddedBibles();
}

/** The websites' reader: the Bible ids in the menu (the page language's main Bible always), or null in the app. */
function siteBibleIds() {
  if (!site) return null;
  const inLang = (l) => libraryIndex.filter((p) => p.lang === l).map((p) => p.id);
  const own = inLang(pageLang ?? 'en');
  const start = [...(own.length ? own : inLang('en')), ...SITE_ORIGINALS];
  return new Set([...(prefs.siteBibles ?? start), START_BIBLE[pageLang]].filter(Boolean));
}

/** The websites' reader: tick any signed Bible to put it in the translation menu. */
function openSiteBibles() {
  const shown = siteBibleIds();
  const own = START_BIBLE[pageLang];
  const rank = (l) => (l === pageLang ? 0 : l === 'en' ? 1 : l === 'he' || l === 'grc' ? 2 : 3);
  const langs = [...new Set(libraryIndex.map((p) => p.lang))]
    .sort((a, b) => rank(a) - rank(b) || langName(a).localeCompare(langName(b)));
  $('siteBibleChoices').replaceChildren(...langs.map((l) => {
    // One folded group per language, so Cancel and Done stay close; ✓ n = how many are ticked.
    const group = document.createElement('details');
    group.className = 'bible-lang';
    group.open = l === pageLang;
    const summary = document.createElement('summary');
    const label = document.createElement('span');
    label.textContent = languageLabel(l);
    const count = document.createElement('span');
    count.className = 'hint';
    summary.append(label, count);
    const set = document.createElement('fieldset');
    set.className = 'choices';
    group.append(summary, set);
    const recount = () => {
      const n = set.querySelectorAll('input:checked').length;
      count.textContent = n ? ` ✓ ${n}` : '';
    };
    set.addEventListener('change', recount);
    for (const p of libraryIndex.filter((q) => q.lang === l)) {
      const row = document.createElement('label');
      row.className = 'row check';
      const c = document.createElement('input');
      c.type = 'checkbox'; c.value = p.id; c.checked = shown.has(p.id);
      if (p.id === own) c.disabled = true; // this page's language always has its Bible
      const text = document.createElement('span');
      text.textContent = ` ${p.abbr ?? p.id} — ${p.name}`;
      row.append(c, text);
      set.append(row);
    }
    recount();
    return group;
  }));
  $('siteBiblesDialog').showModal();
}

// ---------- the Bible menu by language ----------
// With many languages, two menus: Language, then that language's Bibles. Every Bible's <option>
// is kept here; the menu holds only the chosen language's (menuLang '*' = all of them).
let bibleOptions = [];
let menuLang = '*';
const MANY_LANGUAGES = 4;
function bibleOption(label, value, lang, group, added = false) {
  const o = new Option(label, value);
  Object.assign(o, { lang_: lang || 'und', group_: group, added });
  return o;
}
const languageOf = (value) => bibleOptions.find((o) => o.value === value)?.lang_ ?? null;
/** "Русский (Russian)": the language's own name, then the English one. */
function languageLabel(lang) {
  const en = langName(lang);
  let own = '';
  try { own = new Intl.DisplayNames([lang], { type: 'language' }).of(lang) ?? ''; } catch { /* unknown code */ }
  return own && own !== lang && own.toLowerCase() !== en.toLowerCase() ? `${own[0].toUpperCase()}${own.slice(1)} (${en})` : en;
}
/** Fill both menus for `lang` (null: keep the current choice). The open Bible stays selected. */
function showLanguage(lang = null) {
  const langs = [...new Set(bibleOptions.map((o) => o.lang_))];
  const many = langs.length >= MANY_LANGUAGES && menuLang !== 'all-for-test';
  el.language.hidden = !many;
  if (!many) menuLang = menuLang === 'all-for-test' ? menuLang : '*';
  else {
    const want = lang ?? (menuLang !== '*' ? menuLang : prefs.menuLang);
    menuLang = langs.includes(want) ? want : langs.includes(prefs.menuLang) ? prefs.menuLang : langs[0];
    el.language.replaceChildren(...langs.map((l) => new Option(languageLabel(l), l)).sort((a, b) => a.text.localeCompare(b.text)));
    el.language.value = menuLang;
  }
  const shown = (o) => !many || o.lang_ === menuLang;
  for (const g of new Set(bibleOptions.map((o) => o.group_))) {
    if (!g.isConnected) continue;
    g.replaceChildren(...bibleOptions.filter((o) => o.group_ === g && shown(o)));
    g.hidden = !g.children.length;
  }
  if (el.translation.dataset.current && [...el.translation.options].some((o) => o.value === el.translation.dataset.current)) el.translation.value = el.translation.dataset.current;
}
/** Choosing a language opens its first Bible (its main one first), on the same passage. */
async function pickLanguage(lang) {
  prefs.menuLang = lang;
  savePrefs();
  showLanguage(lang);
  const main = libraryIndex.find((p) => p.lang === lang && p.id === START_BIBLE[lang]);
  const first = (main && el.translation.querySelector(`option[value="lib:${CSS.escape(main.file)}"]`)) ?? bibleOptions.find((o) => o.lang_ === lang);
  if (first && first.value !== el.translation.dataset.current) {
    el.translation.value = first.value;
    await openPackage(first.value, { keepPlace: true });
  }
}

/** Bibles the reader added (Settings → Library), listed after the included ones. */
async function loadAddedBibles() {
  el.translation.querySelector('optgroup[data-added]')?.remove();
  bibleOptions = bibleOptions.filter((o) => !o.added);
  let added = [];
  if (native) try { added = (await native.invoke('addon_list')).bibles ?? []; } catch { /* none */ }
  if (!added.length) { showLanguage(); return; }
  const g = document.createElement('optgroup');
  g.label = t('Added — works offline');
  g.dataset.added = '';
  bibleOptions = bibleOptions.filter((o) => !o.added);
  for (const p of added) {
    const value = `addon:${p.file}`;
    sources.set(value, { kind: 'addon', file: p.file });
    bibleOptions.push(bibleOption(`${p.abbr ?? p.id} — ${p.name}`, value, p.lang, g, true));
  }
  el.translation.querySelector('optgroup')?.after(g);
  showLanguage();
}

/** "KJV" in the closed translation menu (the full names come back while choosing). */
// The closed menu shows just "KJV": a label laid over the box, so the options keep their full
// names. (Swapping the option text showed "KJV — Kin…" in browsers that keep the box visible
// while the list is open, such as Tor Browser.)
function shortTranslationLabels() {
  const o = el.translation.selectedOptions[0];
  el.translationShort.textContent = o ? o.textContent.split(' — ')[0] : '';
}

function optgroup(label) {
  const g = document.createElement('optgroup');
  g.label = label;
  el.translation.append(g);
  return g;
}

/** Fetch today's reading of a licensed translation (via the local server → Tor → relay). */
async function loadDaily(item) {
  const today = utcDate();
  const cacheKey = `bsr.daily.${item.id}`;
  let data = store.get(cacheKey, null);
  if (data?.date !== today && native) {
    el.status.textContent = t('Connecting to Tor… the first time can take a minute.');
    try { data = await native.invoke('daily_reading', { translation: item.id }); }
    catch (e) { throw new Error(e?.message ?? String(e)); }
    store.set(cacheKey, data);
  }
  if (data?.date !== today) {
    el.status.textContent = t('Fetching today\'s reading through Tor…');
    let res;
    try { res = await fetch(`relay/daily/${encodeURIComponent(item.id)}`, { cache: 'no-store' }); }
    catch { throw new Error('the local reader service is not running'); }
    const body = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(body.error ?? `relay unavailable (${res.status})`);
    data = body;
    // Only today's reading is ever kept; this replaces yesterday's (publisher storage limits).
    store.set(cacheKey, data);
  }
  const r = data.reading;
  const verses = [];
  for (const { v, text } of data.verses) verses[v - r.from] = text;
  const meta = {
    id: `${item.id}-daily`, posKey: `${item.id}-daily`, date: data.date, limited: true,
    name: `${item.name} — today's reading`, abbr: item.abbr, lang: 'en', dir: 'ltr',
    license: `© ${item.publisher}. Used under the publisher's free-use terms.`,
    copyright: data.copyright, link: data.link, item,
  };
  return {
    meta,
    content: { books: [{ id: r.book, start: { chapter: r.chapter, verse: r.from }, chapters: [Array.from(verses, (t) => t ?? '')] }] },
    verification: { status: 'daily' },
  };
}

async function bytesFor(value) {
  const src = sources.get(value);
  if (!src) throw new Error('Unknown source');
  if (src.kind === 'file') return src.bytes;
  // The websites' reader: Bibles beyond read/library come from the site's downloads (files/).
  const res = await fetch(src.path ?? `library/${encodeURIComponent(src.file)}`);
  if (!res.ok) throw new Error(`Could not download ${src.file} (${res.status})`);
  return new Uint8Array(await res.arrayBuffer());
}

function askPassphrase(message, { title = t('Encrypted package'), ok = t('Unlock'), autocomplete = 'off' } = {}) {
  return new Promise((resolve) => {
    el.passTitle.textContent = title;
    el.passOk.textContent = ok;
    el.passInput.autocomplete = autocomplete;
    el.passMsg.textContent = message;
    el.passInput.value = '';
    el.passDialog.returnValue = '';
    el.passDialog.addEventListener('close', () => {
      const v = el.passDialog.returnValue === 'ok' ? el.passInput.value : null;
      el.passInput.value = '';
      resolve(v);
    }, { once: true });
    el.passDialog.showModal();
  });
}

/** Read and verify a .bsr package, asking for a passphrase if needed. null = user cancelled. */
async function unlockPackage(value) {
  const src = sources.get(value);
  const bytes = native ? null : await bytesFor(value);
  let passphrase;
  for (;;) {
    try {
      return native
        ? await nativeOpen(src, passphrase)
        : await unpack(bytes, { passphrase, trustedKeys: TRUSTED_KEYS });
    } catch (e) {
      if (!(e instanceof PackageError) || e.code !== 'passphrase') throw e;
      passphrase = await askPassphrase(passphrase === undefined
        ? t('This package is encrypted. Enter the passphrase you were given for it.')
        : t('That passphrase did not work. Try again.'));
      if (passphrase == null) return null;
      el.status.textContent = t('Unlocking…');
    }
  }
}

/** Ask the Rust side to open and verify a package. */
async function nativeOpen(src, passphrase) {
  try {
    if (src.kind === 'library') {
      return await native.invoke('open_library_package', { file: src.file, passphrase: passphrase ?? null });
    }
    if (src.kind === 'addon') return await native.invoke('open_addon_package', { file: src.file });
    const headers = passphrase ? { 'x-bsr-passphrase': utf8ToB64(passphrase) } : {};
    return await native.invoke('open_package_bytes', src.bytes, { headers });
  } catch (e) {
    throw new PackageError(e?.code ?? 'format', e?.message ?? String(e));
  }
}

function utf8ToB64(text) {
  return btoa(String.fromCharCode(...new TextEncoder().encode(text)));
}

/**
 * Open a translation. `keepPlace`: switching translations from the menu keeps you on the same
 * passage (the same book, chapter and verse in the new translation); if the new translation
 * doesn't have it (a New Testament only, say), it opens where you last were in it instead.
 */
async function openPackage(value, { keepPlace = false } = {}) {
  reader?.pause();
  const here = keepPlace && bible && reader ? currentRef() : null;
  flushPosition();
  const src = sources.get(value);
  if (src?.kind === 'licensed') { showGetDialog(src.item); restoreSelection(); return; }
  if (src?.kind === 'add') { restoreSelection(); openSiteBibles(); return; }
  el.status.textContent = t('Loading…');
  let result;
  try {
    result = src?.kind === 'daily' ? await loadDaily(src.item) : await unlockPackage(value);
  } catch (e) {
    const msg = e instanceof PackageError && e.code === 'tampered' ? t('Refused to open: {reason}', { reason: e.message })
      : src?.kind === 'daily' ? t('Could not load today\'s reading: {reason}', { reason: e.message })
      : t('Could not open package: {reason}', { reason: e.message });
    toast(msg, true);
    el.status.textContent = bible ? '' : msg;
    restoreSelection();
    return;
  }
  if (!result) { el.status.textContent = bible ? '' : t('No translation loaded.'); restoreSelection(); return; }

  bible = new Bible(result.meta, result.content);
  el.translation.dataset.current = value;
  if (!el.language.hidden && languageOf(value) && languageOf(value) !== menuLang) showLanguage(languageOf(value));
  else if ([...el.translation.options].some((o) => o.value === value)) el.translation.value = value;
  shortTranslationLabels();
  prefs.lastPackage = ['library', 'addon'].includes(sources.get(value).kind) ? value : prefs.lastPackage;
  savePrefs();

  const v = result.verification;
  currentInfo = { meta: result.meta, verification: v };
  el.verify.hidden = false;
  el.verify.className = `badge ${v.status}`;
  el.verify.textContent = { trusted: `✓ ${t('Verified')}`, untrusted: `⚠ ${t('Unverified publisher')}`, daily: `ⓘ ${t('Today\'s reading')}` }[v.status];
  el.verify.title = {
    trusted: t('Signed by {publisher} ({fingerprint}). The text has not been altered.', v),
    untrusted: t('Validly signed, but by a key this app does not know ({fingerprint}). Only trust it if you know who sent it.', v),
    daily: t('Fetched today through Tor from the publisher\'s free service. Not stored after today.'),
  }[v.status];
  renderAttribution(result.meta);
  showContextFirst(result.meta, v);
  showComplexNotice(result.meta, v);

  el.word.dir = bible.dir;
  // The Bible's language on its text (fonts, hyphenation, screen readers); the page itself keeps
  // the app's own language (i18n.js).
  for (const id of ['word', 'pageText', 'context']) document.getElementById(id).lang = bible.meta.lang || 'en';
  narrator?.pause();
  narrator?.setLoop(null);
  reader?.setLoop(null);
  selection = null;
  pageKey = '';
  reader = new Reader(bible, {
    onWord: () => showCurrent(),
    onState: () => renderPlayState(),
    onEnd: () => toast(t('End of the book reached.')),
    onLoop: renderLoop,
  }, timingFromPrefs());
  narrator = speech && new Narrator(bible, speech, {
    position: () => reader.position(),
    seek: (b, c, v) => reader.seek(b, c, v),
    onState: () => renderPlayState(),
    onLoop: renderLoop,
    onEnd: () => toast(t('End of the book reached.')),
    onError: (e) => toast(t('Audio stopped: {reason}', { reason: e?.message ?? e }), true),
    onWords: (pos, times) => { el.listenStatus.textContent = ''; highlightWords(pos, times); },
  }, voiceStyle());
  renderBookmarks(); // labels use this translation's book names

  const posKey = `bsr.pos.${bible.meta.posKey ?? bible.meta.id}`;
  let saved = vault.blob ? vaultPositions[posKey] ?? null : store.get(posKey, null);
  openedLocked = personalLocked();
  if (!saved || saved.date !== bible.meta.date) saved = { b: 0, c: 0, v: 0 };
  const same = here && bible.locate(here.book, here.chapter, here.verse);
  if (same) reader.seek(same.b, same.c, same.v);
  else {
    reader.seek(saved.b, saved.c, saved.v);
    if (here) toast(notIn(refText(here), bible.meta.abbr), true);
  }
  renderPlayState();
  closeSearch();
}

function restoreSelection() {
  if (el.translation.dataset.current) el.translation.value = el.translation.dataset.current;
  shortTranslationLabels();
}

function timingFromPrefs() {
  return {
    wpm: prefs.wpm,
    punctuationPauses: prefs.punctuationPauses,
    chapterPauseFactor: prefs.chapterPause ? 4 : 1,
  };
}

// ---------- navigation ----------
function goTo(text) {
  if (!bible) return;
  const ref = parseReference(text, bible.bookNames());
  if (!ref) { toast(t('Couldn\'t understand “{text}”. Try e.g. “John 3:16” or “Ps 23”.', { text }), true); return; }
  const at = bible.locate(ref.bookId, ref.chapter, ref.verse);
  if (!at) {
    toast(bible.limited
      ? t('Only today\'s reading ({reading}) is available in the {bible}.', { reading: bible.label(0, 0, null), bible: bible.meta.abbr })
      : t('{book} is not in this translation.', { book: BOOK_BY_ID.get(ref.bookId)?.name ?? ref.bookId }), true);
    return;
  }
  jump(() => reader.seek(at.b, at.c, at.v));
  el.goto.value = '';
  el.goto.blur();
  if (el.refDialog.open) el.refDialog.close();
  (prefs.mode === 'page' ? el.page : el.stage).focus();
}

// ---------- search ----------
function runSearch(q) {
  if (!bible) return;
  const query = q.trim();
  if (!query) return;
  const LIMIT = 500;
  const hits = bible.search(query, LIMIT);
  el.searchSummary.textContent = hits.length === 0 ? t('No results for “{query}”', { query })
    : hits.length >= LIMIT ? t('The first {n} results for “{query}”', { n: LIMIT, query })
    : tn(hits.length, '{n} result for “{query}”', '{n} results for “{query}”', { query });
  el.results.replaceChildren(...hits.map((h) => {
    const li = document.createElement('li');
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.dir = bible.dir;
    const ref = document.createElement('span');
    ref.className = 'ref';
    ref.textContent = bible.label(h.b, h.c, h.v);
    btn.append(ref, ...highlight(h.text, query));
    btn.addEventListener('click', () => { reader.pause(); jump(() => reader.seek(h.b, h.c, h.v)); closeSearch(); (prefs.mode === 'page' ? el.page : el.stage).focus(); });
    li.append(btn);
    return li;
  }));
  el.searchPanel.hidden = false;
  el.results.scrollTop = 0;
}

/** Highlight the first literal (case-insensitive) occurrence; falls back to plain text. */
function highlight(text, query) {
  const at = text.toLocaleLowerCase().indexOf(query.toLocaleLowerCase());
  if (at < 0) return [text];
  const mark = document.createElement('mark');
  mark.textContent = text.slice(at, at + query.length);
  return [text.slice(0, at), mark, text.slice(at + query.length)];
}

function closeSearch() { el.searchPanel.hidden = true; }

/** 🔍: the search panel, ready to type in. */
function openSearch() {
  if (!bible) return;
  reader?.pause();
  el.searchPanel.hidden = false;
  if (!el.results.children.length) el.searchSummary.textContent = t('Type a word or phrase, then press search (Enter).');
  el.search.focus();
  el.search.select();
}

// ---------- settings ----------
function applyPrefs() {
  document.documentElement.style.setProperty('--word-size', `${prefs.fontSize}px`);
  document.documentElement.style.setProperty('--page-size', `${prefs.pageSize}px`);
  el.pageText.classList.toggle('no-fn', !prefs.showFootnotes);
  el.pageText.classList.toggle('no-xref', !prefs.showCrossRefs);
  el.pageText.classList.toggle('no-heads', !prefs.showHeadings);
  el.rate.value = String(prefs.rate);
  el.rateOut.textContent = `${prefs.rate.toFixed(2)}×`;
  el.setPreset.value = prefs.voicePreset;
  el.listenPitch.value = String(prefs.pitch);
  el.listenPitchOut.textContent = `${Math.round(prefs.pitch * 100)}%`;
  el.setRate.value = String(prefs.rate);
  el.setRateOut.textContent = `${prefs.rate.toFixed(2)}×`;
  el.setPitch.value = String(prefs.pitch);
  el.setPitchOut.textContent = `${Math.round(prefs.pitch * 100)}%`;
  el.setPause.value = String(prefs.pause);
  el.setPauseOut.textContent = `${prefs.pause.toFixed(1)} s`;
  if (theme() === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme();
  applyCandle();
  applyIcon();
  el.wpm.value = String(prefs.wpm);
  el.wpmOut.textContent = t('{wpm} wpm', { wpm: prefs.wpm });
  reader?.setTiming(timingFromPrefs());
}

/** Minutes since midnight of "21:00"; null if it isn't a time. */
function minutesOf(t) {
  const m = /^(\d{1,2}):(\d{2})$/.exec(t ?? '');
  return m && +m[1] < 24 && +m[2] < 60 ? +m[1] * 60 + +m[2] : null;
}
/** Is candlelight on now? A schedule can run past midnight (21:00 to 06:00). */
function candleOn(now = new Date()) {
  if (prefs.candle === 'on') return true;
  if (prefs.candle !== 'schedule') return false;
  const from = minutesOf(prefs.candleFrom), to = minutesOf(prefs.candleTo);
  if (from == null || to == null || from === to) return false;
  const m = now.getHours() * 60 + now.getMinutes();
  return from < to ? m >= from && m < to : m >= from || m < to;
}
let candleTimer = null;
/** Candlelight sits over any theme (styles.css: [data-candle]); a schedule is checked each minute. */
function applyCandle() {
  if (candleOn()) document.documentElement.dataset.candle = '';
  else delete document.documentElement.dataset.candle;
  clearInterval(candleTimer);
  candleTimer = prefs.candle === 'schedule' ? setInterval(() => {
    if (candleOn() !== ('candle' in document.documentElement.dataset)) applyCandle();
  }, 60_000) : null;
}

/** Themes besides 'system' (Settings → Appearance); styles.css has one block for each. */
const THEMES = ['light', 'dark', 'light-alt', 'gold-dark'];
const theme = () => (THEMES.includes(prefs.theme) ? prefs.theme : 'system');
/** Every icon the app has had: the bar's picture for each choice ('default' keeps today's). The
 * masters are in icons/; tools/make-icons.sh makes these pictures and the window icons from them. */
const APP_ICONS = {
  default: 'img/mark-dark.webp',
  'bible-dark': 'img/icon-bible-dark.webp',
  'bible-light': 'img/icon-bible-light.webp',
  dove: 'img/icon-dove.webp',
  globe: 'img/icon-globe.webp',
};
const appIcon = () => (APP_ICONS[prefs.appIcon] ? prefs.appIcon : 'default');
/** The icon last shown (applyPrefs runs on every slider move; the window icon needn't). */
let shownIcon = null;
function applyIcon() {
  const icon = appIcon();
  if (icon === shownIcon) return;
  shownIcon = icon;
  el.brandMark.src = APP_ICONS[icon];
  // The window and taskbar icon too, on Linux and Windows ('default' there is the installed one).
  native?.invoke('set_app_icon', { icon }).catch(() => {});
}

function setWpm(v) {
  prefs.wpm = Math.min(1000, Math.max(100, Math.round(Number(v) / 25) * 25 || DEFAULTS.wpm));
  savePrefs();
  applyPrefs();
}

/** Fill every Settings control from prefs (on opening, and after a section is reset). */
function fillSettings() {
  el.setWpm.value = prefs.wpm;
  el.setFont.value = prefs.fontSize;
  el.setPageSize.value = prefs.pageSize;
  for (const box of document.querySelectorAll('[data-feature]')) box.checked = prefs.features[box.dataset.feature] !== false;
  el.setFootnotes.checked = prefs.showFootnotes;
  el.setCrossRefs.checked = prefs.showCrossRefs;
  el.setHeadings.checked = prefs.showHeadings;
  el.setTheme.value = theme();
  el.setBookPicker.value = prefs.bookPicker === 'tabs' ? 'tabs' : 'headings';
  for (const r of el.setCandle.querySelectorAll('input[type=radio]')) r.checked = r.value === (['on', 'schedule'].includes(prefs.candle) ? prefs.candle : 'off');
  el.setCandleFrom.value = prefs.candleFrom;
  el.setCandleTo.value = prefs.candleTo;
  el.setCandle.querySelector('.candle-times').hidden = prefs.candle !== 'schedule';
  el.setAppIcon.value = appIcon();
  el.setPunct.checked = prefs.punctuationPauses;
  el.setChapterPause.checked = prefs.chapterPause;
  el.setContext.checked = prefs.showContext;
  el.setAutoHide.checked = prefs.autoHide;
  for (const r of el.setBarsStyle.querySelectorAll('input')) r.checked = r.value === barsStyle();
  el.setBmBar.checked = prefs.bookmarkBar;
  renderAbout(); // a failure shows in the bug report's error list (unhandledrejection)
  renderPrivacy();
}

function openSettings() {
  fillSettings();
  el.setSearch.value = '';
  filterSettings('');
  el.settings.showModal();
  // Phones: open at the list of sections, or at the one used last on wider screens.
  showSettingsSection(narrowScreen() ? null : prefs.settingsSection);
  fillVoices();
}

const narrowScreen = () => matchMedia('(max-width: 700px)').matches;
const settingsPanes = () => [...el.settings.querySelectorAll('.set-pane')];
/** A section that's switched off (Listen off, or bookmarks and notes off) isn't offered. */
const sectionOffered = (sec) => getComputedStyle(el.setNav.querySelector(`[data-sec="${sec}"]`)).display !== 'none';

/** Show one section (null: on phones, the list of sections). */
function showSettingsSection(sec) {
  if (sec && !sectionOffered(sec)) sec = 'reading';
  const list = !sec;
  el.settings.classList.toggle('at-list', list);
  for (const pane of settingsPanes()) pane.hidden = pane.dataset.sec !== (sec ?? (narrowScreen() ? '' : prefs.settingsSection));
  for (const b of el.setNav.querySelectorAll('button')) b.setAttribute('aria-current', String(b.dataset.sec === sec));
  el.setBack.hidden = list || !narrowScreen();
  const pane = settingsPanes().find((p) => p.dataset.sec === sec);
  setIconText(el.setTitle, narrowScreen() && pane ? pane.dataset.title : t('Settings'));
  if (sec) { prefs.settingsSection = sec; savePrefs(); }
  el.settings.querySelector('.set-panes').scrollTop = 0;
}

/** Find a setting: every section's matching rows at once; nothing else. */
function filterSettings(q) {
  const query = q.trim().toLocaleLowerCase();
  el.settings.classList.toggle('searching', !!query);
  if (!query) { showSettingsSection(narrowScreen() ? null : prefs.settingsSection); for (const x of el.settings.querySelectorAll('.no-match')) x.classList.remove('no-match'); return; }
  el.setBack.hidden = true;
  el.setTitle.textContent = t('Settings');
  for (const pane of settingsPanes()) {
    let any = false;
    for (const row of pane.querySelectorAll('.row, .features .row, details')) {
      // A collapsed part (build notes, shortcuts) is found by its heading, not by everything inside.
      const text = row.tagName === 'DETAILS' ? row.querySelector('summary').textContent : row.textContent;
      const hit = text.toLocaleLowerCase().includes(query) || pane.dataset.title.toLocaleLowerCase().includes(query);
      row.classList.toggle('no-match', !hit);
      any ||= hit;
    }
    pane.hidden = !any || !sectionOffered(pane.dataset.sec);
  }
}

/** "Reset … to defaults" at the foot of a section. */
const RESETS = {
  reading: ['wpm', 'fontSize', 'pageSize', 'punctuationPauses', 'chapterPause', 'showContext', 'showFootnotes', 'showCrossRefs', 'showHeadings'],
  listening: ['voicePreset', 'rate', 'pitch', 'pause', 'langRate', 'wordHighlight', 'listenCenter', 'listenScroll'],
  appearance: ['theme', 'bookPicker', 'candle', 'candleFrom', 'candleTo', 'appIcon', 'autoHide', 'barsStyle'],
};
function resetSection(sec) {
  for (const k of RESETS[sec] ?? []) prefs[k] = structuredClone(DEFAULTS[k]);
  savePrefs();
  applyPrefs();
  renderBookmarks();
  renderChrome();
  fillSettings();
  fillVoices();
  narrator?.setStyle(voiceStyle());
  toast(t('Back to the defaults.'));
}

// ---------- listening: voice style and voice ----------
const textLang = () => bible?.meta.lang || 'en';

/** What the narrator needs: {rate, pitch, pause, voice} for the current text's language. */
function voiceStyle() {
  const style = normalize(prefs);
  return { ...style, rate: spokenRate(style.rate, langSpeed(prefs.langRate, textLang())), voice: chosenVoice() };
}

/** The built-in voices' starting voice per translation and language ({bsb: 'male-american-1', he: …}). */
let voiceDefaults = {};
/** The voices' credits (licences and speakers), for Settings → Listening. */
let voiceCredits = [];
async function loadVoiceInfo() {
  try {
    const info = await speech?.setup();
    voiceDefaults = info?.defaults ?? {};
    voiceCredits = Array.isArray(info?.credits) ? info.credits : [];
  } catch { /* no voices here (a browser) */ }
}

/** Voices are chosen per translation (key 'en:kjv'), so the BSB and the KJV can each keep their own. */
const voiceKey = () => `${textLang()}:${bible?.meta.id ?? ''}`;
/** The voice language of the current text: 'he' for Hebrew and Aramaic, 'grc' for Greek. */
const voiceLangOf = (lang) => (['he', 'hbo', 'arc'].includes(lang) ? 'he' : lang === 'el' ? 'grc' : lang);

/** This translation's chosen voice, else the starting voice for it, else the language's. */
function chosenVoice() {
  const saved = prefs.voices?.[voiceKey()];
  const id = typeof saved === 'string' && saved ? saved.replace(/^kokoro:/, '') : '';
  return id || voiceDefaults[bible?.meta.id] || voiceDefaults[voiceLangOf(textLang())] || '';
}

function chooseVoice(id) {
  prefs.voices = { ...prefs.voices, [voiceKey()]: id };
  savePrefs();
  narrator?.setStyle(voiceStyle());
}

/** Update rate/pitch/pause from a control. `apply` restarts speech now (else on the slider's 'change'). */
function setVoiceStyle(values, apply = true) {
  Object.assign(prefs, normalize({ ...prefs, ...values }));
  prefs.voicePreset = presetOf(prefs);
  savePrefs();
  applyPrefs();
  if (apply) narrator?.setStyle(voiceStyle());
}

/** Fill the voice list for the current text's language (it can change with the translation). */
async function fillVoices() {
  const lang = textLang();
  await loadVoiceInfo();
  const list = speech ? await Promise.resolve(speech.voices(lang)).catch(() => []) : [];
  el.setVoice.replaceChildren(...list.map((v) => new Option(v.name, v.id)));
  el.setVoice.disabled = list.length < 2;
  const chosen = chosenVoice();
  el.setVoice.value = list.some((v) => v.id === chosen) ? chosen : (list[0]?.id ?? '');
  el.listenVoice.replaceChildren(...list.map((v) => new Option(v.name, v.id)));
  el.listenVoice.disabled = list.length < 2;
  el.listenVoice.value = el.setVoice.value;
  // Without voices, the note at the top of the pane says why (greyOutListening).
  el.voiceNote.textContent = !speech ? ''
    : speech.agree && !speech.agreed ? t('Tap ▶ to listen: you\'ll be asked before the voice is downloaded over {net}.', { net: anonNet })
    : list.length ? '' : native ? t('There\'s no {language} voice in the app yet. If you have one (a .bsv file), add it in Settings → 📚 Library.', { language: langName(lang) })
    : t('There\'s no {language} voice yet.', { language: langName(lang) });
  el.voiceNote.hidden = !el.voiceNote.textContent;
  // Hebrew and Greek: their own speed and the word highlight.
  const factor = langSpeed(prefs.langRate, lang);
  el.setLangRateRow.hidden = lang === 'en';
  el.setLangRateLabel.textContent = t('{language} speed', { language: langName(lang) });
  el.setLangRate.value = String(factor);
  el.setLangRateOut.textContent = `${Math.round(factor * 100)}%`;
  el.setWordHighlight.checked = wordHighlightOn();
  el.setWordHighlightLabel.textContent = t('Highlight each {language} word as it\'s read', { language: langName(lang) });
  el.setListenCenter.checked = prefs.listenCenter;
  for (const r of el.setListenScroll.querySelectorAll('input')) r.checked = r.value === listenScroll();
  renderVoiceSetup(el.setVoiceSetup);
}

// ---------- the built-in voices (Settings → Listening, and the walkthrough) ----------
/** Which languages are read aloud, and the voices' credits. Everything is built in and offline. */
async function renderVoiceSetup(box) {
  box.replaceChildren();
  const para = (text, cls) => { const p = document.createElement('p'); p.className = cls ?? 'hint'; p.textContent = text; return p; };
  if (!speech) { box.append(para(AUDIO_OFF, 'hint warn')); return; }
  let info;
  try { info = await speech.setup(); } catch (e) { box.append(para(t('Couldn\'t check the voices: {reason}', { reason: e?.message ?? e }))); return; }
  const list = document.createElement('ul');
  list.className = 'voice-langs';
  for (const l of info.langs ?? []) {
    const li = document.createElement('li');
    li.className = l.ok ? 'ok' : 'missing';
    li.textContent = `${l.ok ? '✓' : '✗'} ${l.name}`;
    list.append(li);
  }
  box.append(list, para(native
    ? t('The voices run on this device: built into the app, or added as voice files (Settings → 📚 Library). Nothing is downloaded, and no other app or online service hears what you read.')
    : anonNet
      ? t('These are the app\'s own voices, running in this browser. Listening is your choice here: when you first tap ▶ on each visit, you\'re asked before the voice for that language is downloaded over {net} (English about 100 MB, Hebrew or Greek about 65 MB). Nothing is saved: the voice is gone when you close this page. What you read is never sent anywhere.', { net: anonNet })
      : t('These are the app\'s own voices, running in this browser. The first time you listen, the voice for that language is downloaded from this website (English about 100 MB, Hebrew or Greek about 65 MB) and kept by the browser. What you read is never sent anywhere.')));
  // The international languages: our apology for the voices' limitations.
  for (const n of await limitsNotice(voiceLangOf(textLang()))) {
    const p = para(n.text, 'hint warn');
    p.lang = n.lang; p.dir = n.dir;
    box.append(p);
  }
  const credits = Array.isArray(info.credits) ? info.credits : [];
  if (credits.length) {
    const d = document.createElement('details');
    const sum = document.createElement('summary');
    sum.textContent = t('Voice credits and licences');
    const ul = document.createElement('ul');
    ul.className = 'credits';
    ul.append(...credits.map((c) => { const li = document.createElement('li'); li.textContent = c; return li; }));
    d.append(sum, ul);
    box.append(d);
  }
}

// ---------- About: version and build notes ----------
// ---------- privacy: the optional lock on notes and bookmarks ----------
let vaultWrite = Promise.resolve();

/** Save notes and bookmarks through the lock. false = there's no lock (save them as usual). */
function savePersonal() {
  if (!vault.blob) return false;
  if (!vault.k) return true; // locked: nothing can change, and nothing is written
  clearTimeout(vaultPosTimer); vaultPosTimer = null; // this write has the positions too
  const value = { notes: notes.list, bookmarks: bookmarks.list, positions: vaultPositions };
  const k = vault.k;
  vaultWrite = vaultWrite.then(async () => {
    vault.blob = await seal(value, k);
    store.set('bsr.vault', vault.blob);
  }).catch((e) => toast(t('Couldn\'t save: {reason}', { reason: e?.message ?? e }), true));
  return true;
}

/** After locking or unlocking: show or hide notes and bookmarks everywhere. */
function personalChanged() {
  applyPrefs();
  applyFeatures();
  renderBookmarks();
  if (prefs.mode === 'page' && reader) renderPage(reader.position(), false);
  if (el.settings.open) renderPrivacy();
}

/** Turn the lock on, or change its passphrase (needs the lock open). */
async function lockWith(passphrase) {
  const k = await deriveVaultKey(passphrase);
  const posKeys = store.keys().filter((key) => key.startsWith('bsr.pos.'));
  if (!vault.blob) for (const key of posKeys) vaultPositions[key] = store.get(key, null);
  const blob = await seal({ notes: notes.list, bookmarks: bookmarks.list, positions: vaultPositions }, k);
  await vaultWrite;
  Object.assign(vault, { blob, k });
  store.set('bsr.vault', blob);
  store.remove('bsr.notes');
  store.remove('bsr.bookmarks');
  for (const key of posKeys) store.remove(key);
}

async function unlockWith(passphrase) {
  const { value, k } = await unseal(vault.blob, passphrase);
  vault.k = k;
  vaultPositions = value?.positions && typeof value.positions === 'object' ? value.positions : {};
  notes.replaceAll(value?.notes ?? []);
  bookmarks.replaceAll(value?.bookmarks ?? []);
  // Opened while locked (at the start): go back to where this translation was being read.
  const saved = openedLocked && bible && reader ? vaultPositions[`bsr.pos.${bible.meta.posKey ?? bible.meta.id}`] : null;
  if (saved && saved.date === bible.meta.date && !reader.playing) reader.seek(saved.b, saved.c, saved.v);
  openedLocked = false;
  personalChanged();
}

/** Close the lock: notes and bookmarks leave memory until the passphrase is entered again. */
async function lockNow() {
  flushPosition();
  await vaultWrite;
  vault.k = null;
  vaultPositions = {};
  notes.replaceAll([]);
  bookmarks.replaceAll([]);
  personalChanged();
}

/** Remove the lock (needs it open): notes and bookmarks are stored unencrypted again. */
async function removeLock() {
  await vaultWrite;
  store.set('bsr.notes', notes.list);
  store.set('bsr.bookmarks', bookmarks.list);
  for (const [key, value] of Object.entries(vaultPositions)) store.set(key, value);
  vaultPositions = {};
  store.remove('bsr.vault');
  Object.assign(vault, { blob: null, k: null });
}

async function askUnlock() {
  for (;;) {
    const pass = await askPassphrase(t('Enter the passphrase for your notes and bookmarks.'), { title: `🔒 ${t('Notes and bookmarks')}`, ok: t('Unlock') });
    if (pass == null) return false;
    try { await unlockWith(pass); toast(t('Notes and bookmarks unlocked.')); return true; } catch (e) { toast(e?.message ?? String(e), true); }
  }
}

async function askNewLock(change) {
  const title = change ? `🔒 ${t('New passphrase')}` : `🔒 ${t('Lock notes and bookmarks')}`;
  const p1 = await askPassphrase(t('Choose a passphrase of at least {n} characters. Write it down somewhere safe: if it\'s forgotten, the notes and bookmarks can\'t be recovered by anyone.', { n: MIN_PASSPHRASE }), { title, ok: t('Next'), autocomplete: 'new-password' });
  if (p1 == null) return;
  if (p1.length < MIN_PASSPHRASE) { toast(t('Use at least {n} characters.', { n: MIN_PASSPHRASE }), true); return; }
  const p2 = await askPassphrase(t('Type the passphrase again.'), { title, ok: change ? t('Change') : t('Lock'), autocomplete: 'new-password' });
  if (p2 == null) return;
  if (p2 !== p1) { toast(t('The passphrases didn\'t match. Nothing was changed.'), true); return; }
  try { await lockWith(p1); toast(change ? t('Passphrase changed.') : t('Notes and bookmarks are now encrypted.')); } catch (e) { toast(e?.message ?? String(e), true); }
  renderPrivacy();
}

/** Does this device have the privacy screen (Android)? Set at startup. */
let privacyScreenSupported = false;

function renderPrivacy() {
  const box = el.privacyBox;
  const para = (text, cls = 'hint') => { const p = document.createElement('p'); p.className = cls; p.textContent = text; return p; };
  const button = (text, fn) => { const b = document.createElement('button'); b.type = 'button'; b.textContent = text; b.addEventListener('click', fn); return b; };
  const row = document.createElement('div');
  row.className = 'buttons';
  if (memoryOnly) {
    box.replaceChildren(para(t('Online reader: notes, bookmarks and settings are kept in this page\'s memory only. Nothing is written to this device, and they are erased when you close or reload the page. Use the app to keep them.'), 'hint ok'));
    box.append(...settingsFileSection());
    return;
  }
  if (!vault.blob) {
    box.replaceChildren(para(t('Notes, bookmarks and where you are reading are stored on this device only, unencrypted. You can lock them with a passphrase, so someone with the device can\'t read them.')), row);
    row.append(button(`🔒 ${t('Lock with a passphrase…')}`, () => askNewLock(false)));
  } else if (!vault.k) {
    box.replaceChildren(para(`🔒 ${t('Notes, bookmarks and reading positions are locked (encrypted). Unlock them to see or change them. While locked, nothing about your reading is saved.')}`, 'hint ok'), row);
    row.append(button(t('Unlock…'), async () => { await askUnlock(); }));
  } else {
    box.replaceChildren(para(`🔓 ${t('Notes, bookmarks and reading positions are encrypted on this device, and unlocked until you lock them, close the app, or are away for the time chosen below.')}`, 'hint ok'), row);
    row.append(
      button(t('Lock now'), () => lockNow().then(() => toast(t('Locked.')))),
      button(t('Change passphrase…'), () => askNewLock(true)),
      button(t('Remove the lock'), async () => {
        if (!confirm(t('Store notes and bookmarks unencrypted again?'))) return;
        await removeLock();
        renderPrivacy();
        toast(t('The lock was removed.'));
      }),
    );
  }
  if (privacyScreenSupported) {
    const label = document.createElement('label');
    label.className = 'row check';
    const box2 = document.createElement('input');
    box2.type = 'checkbox';
    box2.checked = !!prefs.privacyScreen;
    box2.addEventListener('change', async () => {
      prefs.privacyScreen = box2.checked;
      savePrefs();
      await native.invoke('system_secure', { on: prefs.privacyScreen }).catch((e) => toast(e?.message ?? String(e), true));
    });
    label.append(box2, ` ${t('Privacy screen: block screenshots and hide the page in the recent-apps view')}`);
    box.append(label);
  }
  if (vault.blob) {
    const label = document.createElement('label');
    label.className = 'row';
    const sel = document.createElement('select');
    for (const [m, text] of [[1, t('after 1 minute away')], [5, t('after 5 minutes away')], [15, t('after 15 minutes away')], [60, t('after 1 hour away')], [0, t('only when I choose')]]) {
      sel.append(new Option(text, String(m), false, prefs.autoLock === m));
    }
    sel.addEventListener('change', () => { prefs.autoLock = Number(sel.value); savePrefs(); });
    label.append(`${t('Lock again')} `, sel);
    box.append(label);
  }
  box.append(...settingsFileSection());
  const erase = document.createElement('div');
  erase.className = 'buttons';
  erase.append(button(t('Erase everything on this device…'), eraseEverything));
  box.append(para(t('Erase removes all your notes, bookmarks, reading positions and settings from this device at once. The Bibles stay.')), erase);
}

// ---------- settings & bookmarks in a file (the websites' readers) ----------
// The onion and I2P readers forget everything when the page closes: a file keeps the settings
// (toolbars and the translation menu included) and the bookmarks for the next visit. Notes are not in it.
const SETTINGS_FILE = 'bible-speed-reader-settings.json';
// contextSeen stays out: a Bible's or the Apocrypha's statement is shown again, not skipped from a file.
const NOT_IN_FILE = new Set(['ui', 'uiLang', 'settingsSection', 'lastPackage', 'privacyScreen', 'autoLock', 'contextSeen']);

const settingsFileUsable = () => !native && !(vault.blob && !vault.k);
const settingsInput = $('settingsFileInput');
settingsInput.addEventListener('change', async () => {
  const f = settingsInput.files?.[0];
  settingsInput.value = '';
  if (f) await loadSettingsFile(f);
});
// The same two in the ☰ menu (shown when the menu opens: not in the apps, nor while locked).
$('menuSaveSettings').textContent = `💾 ${t('Save settings to file')}`;
$('menuLoadSettings').textContent = `📂 ${t('Load settings from a file')}`;
$('menuSaveSettings').addEventListener('click', saveSettingsFile);
$('menuLoadSettings').addEventListener('click', () => settingsInput.click());

function settingsFileSection() {
  // Not in the apps (they keep everything already, and their windows can't download a file), nor while locked.
  if (!settingsFileUsable()) return [];
  const p = document.createElement('p');
  p.className = 'hint';
  p.textContent = t('Save your settings, toolbars and bookmarks in a file, and load it on your next visit. Notes are not included.');
  const row = document.createElement('div');
  row.className = 'buttons';
  const save = document.createElement('button');
  save.type = 'button';
  save.textContent = `💾 ${t('Save settings to file')}`;
  save.addEventListener('click', saveSettingsFile);
  const load = document.createElement('button');
  load.type = 'button';
  load.textContent = `📂 ${t('Load settings from a file')}`;
  load.addEventListener('click', () => settingsInput.click());
  row.append(save, load);
  return [p, row];
}

/** A settings file with the voice in it (the onion and I2P sites): this line, the settings' length
 *  in bytes and a newline, the settings (JSON, with voice: [{name, size}]), then the voice files. */
const VOICE_SETTINGS_MAGIC = 'BSR-SETTINGS-WITH-VOICE 1\n';

async function saveSettingsFile() {
  const kept = Object.fromEntries(Object.entries(prefs).filter(([k]) => k in DEFAULTS && !NOT_IN_FILE.has(k)));
  const data = { format: 'bible-speed-reader-settings', version: 1, prefs: kept, bookmarks: bookmarks.list };
  // The onion and I2P sites keep nothing: offer to put this visit's voice in the file, so it
  // needn't be downloaded again (the reader is told what that means first).
  const voice = anonNet ? await speech?.savedVoice?.().catch(() => []) ?? [] : [];
  const mb = Math.round(voice.reduce((n, f) => n + f.bytes.byteLength, 0) / 1e6);
  let parts;
  if (voice.length && confirm(`${t('Include the voice (about {size} MB) so it doesn\'t need to be downloaded again?', { size: mb })}\n\n${t('The file will be large, and anyone who finds it on this device can tell you used Bible Speed Reader.')}`)) {
    data.voice = voice.map((f) => ({ name: f.name, size: f.bytes.byteLength }));
    const json = new TextEncoder().encode(JSON.stringify(data));
    parts = [VOICE_SETTINGS_MAGIC, `${json.length}\n`, json, ...voice.map((f) => f.bytes)];
  } else parts = [JSON.stringify(data, null, 1)];
  const url = URL.createObjectURL(new Blob(parts, { type: parts.length > 1 ? 'application/octet-stream' : 'application/json' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = SETTINGS_FILE;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

async function loadSettingsFile(file) {
  let data;
  let voiceFiles = [];
  try {
    const head = new TextDecoder().decode(await file.slice(0, 64).arrayBuffer());
    if (head.startsWith(VOICE_SETTINGS_MAGIC)) {
      // Settings with the voice: the settings part is small; the voice files follow it.
      const rest = head.slice(VOICE_SETTINGS_MAGIC.length);
      const nl = rest.indexOf('\n');
      const len = Number(rest.slice(0, nl));
      if (nl < 1 || !Number.isSafeInteger(len) || len <= 0 || len > 2_000_000) throw new Error('format');
      const at = VOICE_SETTINGS_MAGIC.length + nl + 1;
      data = JSON.parse(new TextDecoder().decode(await file.slice(at, at + len).arrayBuffer()));
      let off = at + len;
      for (const v of Array.isArray(data?.voice) ? data.voice.slice(0, 20) : []) {
        if (typeof v?.name !== 'string' || !Number.isSafeInteger(v.size) || v.size <= 0 || off + v.size > file.size) throw new Error('format');
        voiceFiles.push({ name: v.name, bytes: await file.slice(off, off + v.size).arrayBuffer() });
        off += v.size;
      }
    } else {
      if (file.size > 2_000_000) throw new Error('too big');
      data = JSON.parse(await file.text());
    }
    if (data?.format !== 'bible-speed-reader-settings' || typeof data.prefs !== 'object' || !data.prefs) throw new Error('format');
  } catch {
    toast(t('That isn\'t a Bible Speed Reader settings file.'), true);
    return;
  }
  // Only known settings, each the same kind of value as its default.
  for (const [k, v] of Object.entries(data.prefs)) {
    if (!(k in DEFAULTS) || NOT_IN_FILE.has(k)) continue;
    const d = DEFAULTS[k];
    if (k === 'features') {
      if (v && typeof v === 'object') for (const f of Object.keys(DEFAULTS.features)) if (typeof v[f] === 'boolean') prefs.features[f] = v[f];
    } else if (d === null ? v === null || typeof v !== 'function' : typeof v === typeof d && Array.isArray(v) === Array.isArray(d)) {
      prefs[k] = structuredClone(v);
    }
  }
  savePrefs();
  // The voice (the onion and I2P sites): used only once the reader agrees, and only files that are
  // exactly this website's (webvoice-worker.js importFiles); anything else is ignored.
  if (anonNet && voiceFiles.length) await speech?.loadVoice?.(voiceFiles).catch(() => {});
  // Bookmarks are added to the ones already here; none is replaced.
  let added = 0;
  for (const x of Array.isArray(data.bookmarks) ? data.bookmarks : []) {
    if (!x || !BOOK_BY_ID.has(x.book) || bookmarks.find(x.book, x.chapter, x.verse)) continue; // only real books
    let b;
    try { b = bookmarks.add(x.book, x.chapter, x.verse, x.name); } catch { continue; } // not valid, or the limit
    b.pinned = x.pinned !== false; // on the toolbar or not, as saved
    added++;
  }
  if (added) bookmarks._changed();
  applyPrefs();
  applyFeatures();
  renderBookmarks();
  if (site) await reloadMenu();
  fillSettings();
  toast(tn(added, 'Settings loaded, and {n} bookmark added.', 'Settings loaded, and {n} bookmarks added.'));
}

/** Remove every note, bookmark, position and setting this app has stored, then start fresh. */
async function eraseEverything() {
  if (!confirm(t('Erase all notes, bookmarks, reading positions and settings on this device? This can\'t be undone.'))) return;
  if (!confirm(t('Are you sure? Everything you saved in this app will be gone.'))) return;
  clearTimeout(saveTimer);
  pendingSave = null;
  await vaultWrite;
  for (const key of store.keys()) if (key.startsWith('bsr.')) store.remove(key);
  location.reload();
}

async function renderAbout() {
  el.aboutVersion.textContent = t('version {version}', { version: VERSION });
  const { BUILD_NOTES } = await buildNotesModule();
  el.buildNotes.replaceChildren(...BUILD_NOTES.flatMap((b) => {
    const h = document.createElement('h4');
    h.textContent = `${b.version} · ${b.date}`;
    const ul = document.createElement('ul');
    // This version's notes in the app's language; older ones stay as written (English).
    ul.append(...b.notes.map((n) => { const li = document.createElement('li'); setIconText(li, b.version === VERSION ? t(n) : n); return li; }));
    return [h, ul];
  }));
}

// ---------- first-run walkthrough ----------
let tour = null; // made on first use (openTour)
const tourOptions = () => ({
  isOn: on,
  setFeature: (f, value) => setFeatures({ [f]: value }),
  mode: () => prefs.mode,
  setMode: (m) => setMode(m),
  footnotes: () => ({ fn: prefs.showFootnotes, xref: prefs.showCrossRefs }),
  setFootnotes: (fn, xref) => { prefs.showFootnotes = fn; prefs.showCrossRefs = xref; savePrefs(); applyPrefs(); },
  voiceSetup: (box) => renderVoiceSetup(box),
  findSpeed: () => openSpeedCheck(),
  finish: () => { if (!prefs.tourDone) { prefs.tourDone = true; savePrefs(); } },
  // The terminal mode is in the Linux and Mac apps (cli.rs), not on Windows, Android or the website.
  cli: !!native && /Linux|Mac/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent),
  // No voices here (the onion site): the tour's listening steps say so, and their switch is greyed out.
  audio: !!speech,
  audioOff: AUDIO_OFF,
  web: site === 'web',
  optIn: speech?.agree ? anonNet : null,
  choices: (kind) => ({
    bars: [{ value: 'handles', label: t('Grip handles') }, { value: 'scroll', label: t('Scroll down') },
      { value: 'doubletap', label: t('Scroll, double-tap back') }, { value: 'off', label: t('Always show') }],
    // The same choices, and names, as Settings → Appearance.
    theme: [...el.setTheme.options].map((o) => ({ value: o.value, label: o.textContent.replace(/ \(.*\)$/, '') })),
    icon: [...el.setAppIcon.options].map((o) => ({ value: o.value, label: o.textContent, img: APP_ICONS[o.value] })),
  })[kind],
  chosen: (kind) => ({ bars: barsStyle(), theme: theme(), icon: appIcon() })[kind],
  choose: (kind, value) => {
    if (kind === 'bars') { prefs.barsStyle = value; setBarsAway(false); }
    if (kind === 'theme') prefs.theme = value;
    if (kind === 'icon') prefs.appIcon = value;
    savePrefs();
    applyPrefs();
    renderChrome();
    fillSettings();
  },
});
// ---------- ⚡ Find your speed (the walkthrough, and Settings → Reading) ----------
let speedCheck = null; // made on first use (openSpeedCheck)
async function getSpeedCheck() {
  if (!speedCheck) {
    const { SpeedCheck } = await import('./speedcheck.js');
    speedCheck ??= new SpeedCheck(el.speedCheck, {
      current: () => prefs.wpm,
      use: (wpm) => { setWpm(wpm); fillSettings(); },
      timing: () => ({ punctuationPauses: prefs.punctuationPauses }),
    });
  }
  return speedCheck;
}
async function openSpeedCheck() { (await getSpeedCheck()).open(); }
async function openTour() {
  if (!tour) {
    const { Tour } = await import('./tour.js');
    tour ??= new Tour(el, tourOptions());
  }
  if (el.settings.open) el.settings.close();
  tour.open();
}

let previewing = false;

/** Speak the current verse once with the chosen style (or stop the preview). */
async function previewVoice() {
  if (previewing) { stopPreview(); return; }
  if (narrator?.playing) return; // already listening: changes are heard straight away
  speech?.unlock?.();
  if (!(await askForVoices())) return;
  if (!(await speechReady())) return;
  const pos = reader?.position();
  const text = (bible && pos && bible.verseText(pos.b, pos.c, pos.v).trim()) || 'The Lord is my shepherd; I shall not want.';
  const style = voiceStyle();
  previewing = true;
  el.voicePreview.textContent = `■ ${t('Stop')}`;
  try {
    await speech.speak(text, { lang: style.lang || textLang(), rate: style.rate, pitch: style.pitch, voice: style.voice });
  } catch (e) {
    toast(t('Preview failed: {reason}', { reason: e?.message ?? e }), true);
  } finally {
    previewing = false;
    el.voicePreview.textContent = `▶ ${t('Preview')}`;
  }
}

function stopPreview() {
  if (!previewing) return;
  try { Promise.resolve(speech.stop()).catch(() => {}); } catch { /* already stopped */ }
}

// ---------- drag-to-select in Book Mode ----------
// Touch: tap ⬚ Select, then drag (so a finger otherwise always scrolls the page normally).
// Mouse: just drag. The box selects every verse it touches, as one range.
const SLOP = 8;
let selectMode = false;

/** ⬚ Select: the next drag draws a selection box (for touch screens). Turns itself off after. */
function setSelectMode(onOff) {
  selectMode = !!onOff && canSelect();
  el.selectBtn.setAttribute('aria-pressed', String(selectMode));
  el.pageText.classList.toggle('select-mode', selectMode);
  if (selectMode) toast(t('Drag a box over the verses to select them.'));
}
/** @type {null|{id:number, type:string, cx:number, cy:number, start:{x:number,y:number}, end:{x:number,y:number}, active:boolean, client:{x:number,y:number}, scroll:number}} */
let drag = null;
let suppressClick = false;

/** A pointer position in the page's scrolled content (so the box stays put while scrolling). */
function pagePoint(x, y) {
  const r = el.page.getBoundingClientRect();
  return { x: x - r.left + el.page.scrollLeft, y: y - r.top + el.page.scrollTop };
}

function dragStart(e) {
  if (!reader || prefs.mode !== 'page' || !canSelect() || (e.pointerType === 'mouse' && e.button !== 0) || e.target.closest?.('.fn-mark')) return;
  if (e.pointerType !== 'mouse' && !selectMode) return; // touch scrolls normally unless ⬚ Select is on
  endDrag(false);
  const p = pagePoint(e.clientX, e.clientY);
  // The box selects within the chapter it starts in.
  const startSec = e.target.closest?.('.chapter');
  const at = startSec ? chapterAt(startSec) : reader.position();
  drag = { b: at.b, c: at.c, id: e.pointerId, type: e.pointerType, cx: e.clientX, cy: e.clientY, start: p, end: p, active: false, scroll: 0, client: { x: e.clientX, y: e.clientY } };
  if (selectMode) beginDrag(); // draw from the first touch
}

function beginDrag() {
  drag.active = true;
  try { el.pageText.setPointerCapture(drag.id); } catch { /* synthetic or already released */ }
  el.pageText.classList.add('dragging');
  try { window.getSelection()?.removeAllRanges(); } catch { /* none */ }
  if (drag.type !== 'mouse') navigator.vibrate?.(12);
  el.marquee.classList.remove('done');
  el.marquee.hidden = false;
  drawMarquee();
  requestAnimationFrame(autoScroll);
}

function dragMove(e) {
  if (!drag || e.pointerId !== drag.id) return;
  if (!drag.active) {
    if (Math.hypot(e.clientX - drag.cx, e.clientY - drag.cy) <= SLOP) return;
    beginDrag();
  }
  drag.client = { x: e.clientX, y: e.clientY };
  drag.end = pagePoint(e.clientX, e.clientY);
  // Near the top or bottom edge: scroll so the box can grow past the screen.
  const r = el.page.getBoundingClientRect();
  const edge = 44;
  drag.scroll = e.clientY < r.top + edge ? -1 : e.clientY > r.bottom - edge ? 1 : 0;
  drawMarquee();
}

function autoScroll() {
  if (!drag?.active) return;
  if (drag.scroll) {
    el.page.scrollTop += drag.scroll * 12;
    drag.end = pagePoint(drag.client.x, drag.client.y);
    drawMarquee();
  }
  requestAnimationFrame(autoScroll);
}

/** The box in content coordinates; a press without moving shows a small box at the finger. */
function marqueeRect() {
  const { start: a, end: b } = drag;
  let x = Math.min(a.x, b.x), y = Math.min(a.y, b.y), w = Math.abs(a.x - b.x), h = Math.abs(a.y - b.y);
  if (w < 6 && h < 6) { x = a.x - 14; y = a.y - 14; w = 28; h = 28; }
  return { x, y, w, h };
}

/** Verses touched by the box: {from, to} (0-based) or null. */
function versesInBox(box) {
  const r = el.page.getBoundingClientRect();
  const left = box.x + r.left - el.page.scrollLeft;
  const top = box.y + r.top - el.page.scrollTop;
  const right = left + box.w;
  const bottom = top + box.h;
  let from = Infinity;
  let to = -1;
  [...(chapterEl(drag.b, drag.c)?.querySelectorAll('.verses > .verse') ?? [])].forEach((span) => {
    const v = Number(span.dataset.v);
    for (const q of span.getClientRects()) {
      if (q.right >= left && q.left <= right && q.bottom >= top && q.top <= bottom) { from = Math.min(from, v); to = Math.max(to, v); break; }
    }
  });
  return to < 0 ? null : { from, to };
}

function drawMarquee() {
  const box = marqueeRect();
  Object.assign(el.marquee.style, { left: `${box.x}px`, top: `${box.y}px`, width: `${box.w}px`, height: `${box.h}px` });
  const hit = versesInBox(box);
  const pos = reader.position();
  if (hit) selection = { b: drag.b, c: drag.c, from: hit.from, to: hit.to, anchor: hit.from };
  renderPage(pos, false);
}

/** Finish (or abandon) a drag. A finished one keeps the selection and offers note / memorize. */
function endDrag(commit) {
  if (!drag) return;
  const wasActive = drag.active;
  drag = null;
  if (!wasActive) return;
  el.pageText.classList.remove('dragging');
  el.marquee.classList.add('done');
  setTimeout(() => { if (!drag) el.marquee.hidden = true; }, 300);
  suppressClick = true;              // the click that follows pointerup isn't a tap on a verse
  setTimeout(() => { suppressClick = false; }, 400);
  if (commit && selection && !sameChapter(selection, reader.position())) {
    // Selected in the chapter next door: the reader goes there too (notes and memorize use it).
    followTo(selection.b, selection.c, selection.from);
  }
  if (commit && selection && sameChapter(selection, reader.position())) showSelBar();
  if (commit) setSelectMode(false); // one selection per ⬚ Select, then the page scrolls again
}

function showSelBar() {
  const { b, c, from, to } = selection;
  el.selText.textContent = `${bible.label(b, c, from)}${to > from ? `–${bible.verseNumber(b, c, to)}` : ''}`;
  el.selBar.hidden = false;
}

function clearSelection() {
  selection = null;
  el.selBar.hidden = true;
  if (reader && prefs.mode === 'page') renderPage(reader.position(), false);
}

// ---------- optional features (Settings → Features) ----------
function setFeatures(changes) {
  prefs.features = { ...prefs.features, ...changes };
  savePrefs();
  applyFeatures();
  for (const box of document.querySelectorAll('[data-feature]')) box.checked = prefs.features[box.dataset.feature] !== false;
}

/** Hide switched-off features (CSS classes on <body>) and stop anything they had running. */
function applyFeatures() {
  for (const f of Object.keys(DEFAULTS.features)) document.body.classList.toggle(`no-${f}`, !on(f));
  document.body.classList.toggle('no-select', !canSelect());
  if (!on('listen')) setListenOpen(false);
  if (!canSelect()) { setSelectMode(false); el.selBar.hidden = true; }
  if (!on('memorize') && (reader?.loop || narrator?.loop)) stopMemorize();
}

// ---------- personal notes ----------
const notes = new Notes(vault.blob ? [] : store.get('bsr.notes', []), (list) => { if (!savePersonal()) store.set('bsr.notes', list); });
/** The note being edited: {ref:{book, chapter, from, to}, note: Note|null}. */
let editing = null;

function noteRefLabel(r) {
  const b = bible ? bible.bookIndex(r.book) : -1;
  const name = b >= 0 ? bible.books[b].name : BOOK_BY_ID.get(r.book)?.name ?? r.book;
  return `${name} ${r.chapter}:${r.from}${r.to > r.from ? `–${r.to}` : ''}`;
}

/** 📝 / N: a note on the selected verses (Book Mode), or on the current verse. */
function noteOnSelection() {
  if (!reader || !on('notes')) return;
  const pos = reader.position();
  const sel = selection && !el.selBar.hidden && sameChapter(selection, pos) ? selection : { b: pos.b, c: pos.c, from: pos.v, to: pos.v };
  const ref = {
    book: bible.books[sel.b].id, chapter: bible.chapterNumber(sel.b, sel.c),
    from: bible.verseNumber(sel.b, sel.c, sel.from), to: bible.verseNumber(sel.b, sel.c, sel.to),
  };
  openNoteEditor(ref, null);
}

function openNoteEditor(ref, note) {
  reader?.pause();
  editing = { ref, note };
  el.noteTitle.textContent = `📝 ${noteRefLabel(ref)}`;
  // The passage, in this translation, so you can see what you're writing about.
  el.notePassage.replaceChildren();
  for (let v = ref.from; v <= ref.to; v++) {
    const at = bible?.locate(ref.book, ref.chapter, v);
    if (!at) continue;
    const n = document.createElement('sup');
    n.className = 'vn';
    n.textContent = String(v);
    el.notePassage.append(n, bible.verseText(at.b, at.c, at.v), ' ');
  }
  if (!el.notePassage.childNodes.length) el.notePassage.textContent = `(${bible?.meta.abbr ? t('Not in the {bible}.', { bible: bible.meta.abbr }) : t('Not in the current translation.')})`;
  el.notePassage.dir = bible?.dir ?? 'ltr';
  el.noteText.value = note?.text ?? '';
  el.noteDelete.hidden = !note;
  el.noteDialog.returnValue = '';
  el.noteDialog.showModal();
  el.noteText.focus(); // brings up the on-screen keyboard on phones
}

function saveNoteFromDialog() {
  const how = el.noteDialog.returnValue;
  const ed = editing;
  editing = null;
  if (!ed || (how !== 'save' && how !== 'delete')) return;
  if (how === 'delete' && ed.note) {
    notes.remove(ed.note.id);
    toast(t('Note deleted: {ref}', { ref: noteRefLabel(ed.note) }), false, { label: t('Undo'), fn: () => { notes.restore(ed.note); notesChanged(); } });
  } else if (ed.note) {
    const kept = notes.update(ed.note.id, el.noteText.value);
    toast(kept ? `📝 ${t('Note saved')}` : t('Note deleted: {ref}', { ref: noteRefLabel(ed.note) }), false,
      kept ? null : { label: t('Undo'), fn: () => { notes.restore(ed.note); notesChanged(); } });
  } else {
    try {
      const n = notes.add(ed.ref.book, ed.ref.chapter, ed.ref.from, ed.ref.to, el.noteText.value);
      if (n) { toast(`📝 ${t('Note saved on {ref}', { ref: noteRefLabel(n) })}`); clearSelection(); }
    } catch (e) { toast(e.message, true); return; }
  }
  notesChanged();
}

function notesChanged() {
  redrawPage();
  if (el.notesDialog.open) renderNotesList();
}

function openNotesList() {
  renderNotesList();
  el.notesDialog.showModal();
}

function renderNotesList() {
  const list = notes.sorted();
  el.notesList.replaceChildren(...list.map((n) => {
    const li = document.createElement('li');
    const go = document.createElement('button');
    go.type = 'button';
    go.className = 'bm-go';
    go.textContent = noteRefLabel(n);
    go.title = t('Go to {ref}', { ref: noteRefLabel(n) });
    go.addEventListener('click', () => {
      const at = bible?.locate(n.book, n.chapter, n.from);
      if (!at) { toast(notIn(noteRefLabel(n), bible?.meta.abbr), true); return; }
      el.notesDialog.close();
      jump(() => reader.seek(at.b, at.c, at.v));
    });
    const edit = document.createElement('button');
    edit.type = 'button';
    edit.className = 'icon';
    edit.textContent = '✎';
    edit.title = t('Edit this note');
    edit.setAttribute('aria-label', t('Edit note on {ref}', { ref: noteRefLabel(n) }));
    edit.addEventListener('click', () => { el.notesDialog.close(); openNoteEditor(n, n); });
    const snip = document.createElement('div');
    snip.className = 'snippet';
    snip.textContent = n.text;
    li.append(go, edit, snip);
    return li;
  }));
  el.notesEmpty.hidden = list.length > 0;
}

// ---------- bookmarks ----------
const bookmarks = new Bookmarks(vault.blob ? [] : store.get('bsr.bookmarks', []), (list) => { marksRev++; if (!savePersonal()) store.set('bsr.bookmarks', list); });

/** The printed reference of the reader's verse: {book, chapter, verse}. */
function currentRef() {
  const p = reader.position();
  return { book: bible.books[p.b].id, chapter: bible.chapterNumber(p.b, p.c), verse: bible.verseNumber(p.b, p.c, p.v) };
}

/** "John 3:16" in this translation's book names (English if the book isn't in it). */
function refText(x) {
  const b = bible ? bible.bookIndex(x.book) : -1;
  const name = b >= 0 ? bible.books[b].name : BOOK_BY_ID.get(x.book)?.name ?? x.book;
  return `${name} ${x.chapter}:${x.verse}`;
}
const bmLabel = (x) => x.name || refText(x);

function addCurrentBookmark() {
  if (!reader) return null;
  const r = currentRef();
  try {
    const b = bookmarks.add(r.book, r.chapter, r.verse);
    toast(`{bookmark} ${t('Bookmarked {ref}', { ref: refText(b) })}`);
    renderBookmarks();
    return b;
  } catch (e) {
    toast(e.message, true);
    return null;
  }
}

/** {bookmark} / B: bookmark the current verse, or remove its bookmark (with undo). */
function toggleBookmark() {
  if (!reader) return;
  const r = currentRef();
  const existing = bookmarks.find(r.book, r.chapter, r.verse);
  if (!existing) { addCurrentBookmark(); return; }
  const index = bookmarks.list.indexOf(existing);
  bookmarks.remove(existing.id);
  renderBookmarks();
  toast(t('Bookmark removed: {name}', { name: bmLabel(existing) }), false, {
    label: t('Undo'), fn: () => { bookmarks.restore(existing, index); renderBookmarks(); },
  });
}

function goToBookmark(x) {
  if (!bible) return;
  const at = bible.locate(x.book, x.chapter, x.verse);
  if (!at) { toast(notIn(refText(x), bible.meta.abbr), true); return; }
  jump(() => reader.seek(at.b, at.c, at.v));
}

/** Verse indices (0-based) bookmarked in the chapter at pos. */
function bookmarkedVerses(pos) {
  const out = new Set();
  if (!bible) return out;
  const book = bible.books[pos.b]?.id;
  const ch = bible.chapterNumber(pos.b, pos.c);
  for (const x of bookmarks.list) {
    if (x.book !== book || x.chapter !== ch) continue;
    const at = bible.locate(x.book, x.chapter, x.verse);
    if (at && at.b === pos.b && at.c === pos.c) out.add(at.v);
  }
  return out;
}

/** Redraw the toolbar (and the manager if open) after any change. */
function renderBookmarks() {
  const pinned = bookmarks.pinned();
  el.bmBar.hidden = !prefs.bookmarkBar || bookmarks.list.length === 0;
  el.bmChips.replaceChildren(...pinned.map((x) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.dataset.id = x.id;
    b.textContent = bmLabel(x);
    b.title = x.name ? `${x.name} — ${refText(x)}` : refText(x);
    b.addEventListener('click', () => goToBookmark(x));
    return b;
  }));
  if (!pinned.length) {
    const hint = document.createElement('span');
    hint.className = 'bm-empty';
    hint.textContent = t('No bookmarks on the toolbar: choose some with ☰ Edit.');
    el.bmChips.append(hint);
  }
  bmCurrentKey = '';
  if (reader) markCurrentBookmark();
  if (bible && prefs.mode === 'page' && reader) renderPage(reader.position(), false);
  if (el.bmDialog.open) renderBookmarkList();
}

let bmCurrentKey = '';
/** Highlight the bookmark for the verse being read (cheap: only when the verse changes). */
function markCurrentBookmark() {
  const r = currentRef();
  const key = `${r.book} ${r.chapter}:${r.verse}`;
  if (key === bmCurrentKey) return;
  bmCurrentKey = key;
  const here = bookmarks.find(r.book, r.chapter, r.verse);
  el.bookmarkBtn.setAttribute('aria-pressed', String(!!here));
  el.bookmarkBtn.title = here ? t('Remove this bookmark (B)') : t('Bookmark this verse (B)');
  for (const b of el.bmChips.querySelectorAll('button')) b.classList.toggle('current', b.dataset.id === here?.id);
}

function openBookmarks() {
  el.bmShowBar.checked = prefs.bookmarkBar;
  renderBookmarkList();
  el.bmDialog.showModal();
}

/** The manager: go to, rename, show on toolbar, reorder, delete. */
function renderBookmarkList(focus = null) {
  const here = reader ? currentRef() : null;
  const iconButton = (text, label, fn, disabled = false) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'icon';
    b.textContent = text;
    b.title = label;
    b.setAttribute('aria-label', label);
    b.disabled = disabled;
    b.addEventListener('click', fn);
    return b;
  };
  const n = bookmarks.list.length;
  el.bmList.replaceChildren(...bookmarks.list.map((x, i) => {
    const li = document.createElement('li');
    li.classList.toggle('current', !!here && here.book === x.book && here.chapter === x.chapter && here.verse === x.verse);
    const go = document.createElement('button');
    go.type = 'button';
    go.className = 'bm-go';
    go.textContent = refText(x);
    go.title = t('Go to {ref}', { ref: refText(x) });
    go.addEventListener('click', () => { goToBookmark(x); el.bmDialog.close(); });
    const name = document.createElement('input');
    name.type = 'text';
    name.maxLength = 40;
    name.placeholder = t('Name (optional)');
    name.value = x.name;
    name.setAttribute('aria-label', t('Name for {ref}', { ref: refText(x) }));
    name.addEventListener('change', () => { bookmarks.rename(x.id, name.value); renderBookmarks(); });
    const pin = document.createElement('label');
    pin.className = 'bm-pin';
    pin.title = t('Show on the bookmarks toolbar');
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = x.pinned;
    box.addEventListener('change', () => { bookmarks.setPinned(x.id, box.checked); renderBookmarks(); });
    pin.append(box, t('Toolbar'));
    const moveBy = (d, which) => () => { bookmarks.move(x.id, d); renderBookmarks(); renderBookmarkList({ id: x.id, which }); };
    const up = iconButton('↑', t('Move up'), moveBy(-1, 'up'), i === 0);
    const down = iconButton('↓', t('Move down'), moveBy(1, 'down'), i === n - 1);
    const del = iconButton('🗑', t('Delete {name}', { name: bmLabel(x) }), () => {
      bookmarks.remove(x.id);
      renderBookmarks();
      toast(t('Bookmark removed: {name}', { name: bmLabel(x) }), false, { label: t('Undo'), fn: () => { bookmarks.restore(x, i); renderBookmarks(); } });
    });
    li.dataset.id = x.id;
    up.dataset.which = 'up';
    down.dataset.which = 'down';
    li.append(go, name, pin, up, down, del);
    return li;
  }));
  el.bmEmpty.hidden = n > 0;
  if (focus) {
    const li = el.bmList.querySelector(`li[data-id="${focus.id}"]`);
    const btn = li?.querySelector(`button[data-which="${focus.which}"]`);
    (btn && !btn.disabled ? btn : li?.querySelector('.bm-go'))?.focus();
  }
}

// ---------- translation info, attribution, "get a copy" ----------
// Wording approved by the publisher 2026-12-17 (Docs/wording-for-approval.md).
const LEAVE_APP_WARNING = (host) => t('Open {host} in your web browser?\n\nThis leaves the app. Unless your browser uses Tor, the website can see your internet address. If you need to stay hidden, open it in Tor Browser instead, or don\'t open it.', { host });
function link(href, text) {
  const a = document.createElement('a');
  a.href = href;
  a.textContent = text;
  a.target = '_blank';
  a.rel = 'noopener noreferrer';
  if (native) {
    // The app window never navigates away; links open in the system browser.
    a.addEventListener('click', (e) => {
      e.preventDefault();
      // The system browser may not use Tor: say so before leaving the app (audit 0.3.16, item 6).
      if (href.startsWith('https:') && !confirm(LEAVE_APP_WARNING(new URL(href).hostname))) return;
      native.invoke('open_external', { url: href }).catch((err) => toast(String(err), true));
    });
  }
  return a;
}

/** The translation's credit: under the word in Speed Read, and at the end of each book in Book Mode. */
function attributionNodes(meta) {
  const about = document.createElement('a');
  about.href = '#';
  about.textContent = t('About this text');
  about.addEventListener('click', (e) => { e.preventDefault(); showInfo(); });
  return meta.limited
    ? [`${t('{bible} text © {publisher} — today\'s reading only.', { bible: meta.abbr, publisher: meta.item.publisher })} `, link(meta.link, new URL(meta.link).hostname.replace(/^www\./, '')), ' · ', about]
    : [`${meta.abbr} · ${meta.license} · `, about];
}
function renderAttribution(meta) {
  el.attribution.replaceChildren(...attributionNodes(meta));
}

/**
 * A Bible's context statement: what the reader should know about this text (the Septuagint's
 * history, verses missing from the source, a draft translation…). It is part of the package's
 * signed metadata, written and approved by the publisher, so it is shown only when the package is
 * signed by the publisher key; a package signed by any other key gets no statement.
 */
const contextOf = (meta, v) => (v?.status === 'trusted' && typeof meta.context === 'string' ? meta.context.trim() : '');

/** A short fingerprint of a statement's wording (FNV-1a), so a changed statement is shown again. */
function wordingHash(text) {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193) >>> 0;
  return h.toString(16);
}

/**
 * Before a Bible with a context statement is read for the first time, the statement is shown and
 * must be accepted ("I understand"); Escape doesn't dismiss it. Accepted statements aren't shown
 * again (they stay in ⓘ About this text) unless their wording changes.
 */
/**
 * The publisher's corrections to this verse (meta.edits; ref "BOOK C:V" counts chapters and verses
 * in the order the file stores them). Always marked, signed or not: a changed word is never hidden.
 */
function correctionsAt(b, c, v) {
  const list = bible?.meta?.edits;
  if (!Array.isArray(list) || !list.length) return [];
  // A lookup by verse, made once per Bible (efficiency audit 2026-12-28: this ran for every drawn verse
  // and every Speed Read word, through up to 1,540 corrections each time). Same order as the list.
  let byRef = correctionIndex.get(list);
  if (!byRef) {
    byRef = new Map();
    for (const e of list) {
      if (typeof e?.ref !== 'string') continue;
      if (!byRef.has(e.ref)) byRef.set(e.ref, []);
      byRef.get(e.ref).push(e);
    }
    correctionIndex.set(list, byRef);
  }
  return [...(byRef.get(`${bible.books[b].id} ${c + 1}:${v + 1}`) ?? [])];
}
const correctionIndex = new WeakMap();

/** Where the original wording came from: the source recorded with the correction, else the Bible's. */
const correctionSource = (meta, e) => e.source || meta.source || meta.link || t('the source of this edition');

/** One correction, in full. */
function correctionText(meta, e) {
  const heading = e.kind === 'heading';
  return [
    `✎ ${e.ref}${heading ? ` ${t('(heading)')}` : ''}${e.date ? ` ${t('(corrected {date})', { date: e.date })}` : ''}`,
    ...(e.kind === 'renumber' && e.was ? [t('Numbered in the source as: {was} (the printed verse number is restored)', { was: e.was })] : []),
    `${heading ? t('Original source heading:') : t('Original source text:')} ${e.before || (e.added ? t('(none: this line was added)') : t('(empty)'))}`,
    `${t('Original source:')} ${correctionSource(meta, e)}`,
    // A footnote added to an unchanged verse: no "corrected text" to show.
    ...(!heading && e.note_added && e.before === e.after ? [] : [`${heading ? t('Corrected heading:') : t('Corrected text:')} ${e.after || (heading ? t('(heading removed)') : t('(empty: its words are in another verse)'))}`]),
    ...(e.note_added ? [`${t('Footnote added:')} ${e.note_added}`] : []),
    `${t('Why:')} ${e.reason}`,
    `${t('Correction verified from:')} ${e.verified_from}`,
    ...(e.evidence?.id ? [t('Evidence: copies can be downloaded from our website (Bibles page, “Corrections and their evidence”).')] : []),
  ].join('\n');
}

/**
 * Corrections a person made to this Bible's verse text (signed meta.edits: ref, before, after,
 * reason, evidence), listed in full so the reader can see and accept each one. Trusted packages only.
 */
function editsOf(meta, v) {
  if (v?.status !== 'trusted' || !Array.isArray(meta.edits) || !meta.edits.length) return '';
  // Corrections made together (one statement, one set of evidence) are listed once, with their verses;
  // each verse's original text is shown at its ✎ mark.
  const groups = new Map();
  for (const e of meta.edits) {
    const key = e.proposal ?? e.evidence?.id ?? e.ref;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(e);
  }
  const lines = [...groups.values()].map((g) => {
    if (g.length === 1) return correctionText(meta, g[0]);
    const e = g[0];
    const refs = g.map((x) => x.ref);
    return [
      `✎ ${tn(g.length, '{n} verse', '{n} verses')}${e.date ? ` ${t('(corrected {date})', { date: e.date })}` : ''}: ${refs.slice(0, 12).join(', ')}${refs.length > 12 ? `, ${tn(refs.length - 12, 'and {n} more', 'and {n} more')}` : ''}`,
      `${t('Original source:')} ${correctionSource(meta, e)}`,
      `${t('Why:')} ${e.reason}`,
      `${t('Correction verified from:')} ${e.verified_from}`,
      ...(e.evidence?.id ? [t('Evidence: copies can be downloaded from our website (Bibles page, “Corrections and their evidence”).')] : []),
      t('Each verse\'s original text and correction are shown by tapping its ✎ mark.'),
    ].join('\n');
  });
  return `${tn(meta.edits.length, 'The publisher made one correction to the source text. Corrected verses are marked ✎.', 'The publisher made {n} corrections to the source text. Corrected verses are marked ✎.')}\n\n${lines.join('\n\n')}`;
}

function showContextFirst(meta, v) {
  const text = [contextOf(meta, v), editsOf(meta, v)].filter(Boolean).join('\n\n');
  const key = `${meta.id}:${wordingHash(text)}`;
  if (!text || prefs.contextSeen.includes(key)) return;
  reader?.pause();
  narrator?.pause();
  el.contextTitle.textContent = meta.name;
  el.contextText.textContent = text;
  el.contextDialog.onclose = () => {
    prefs.contextSeen = [...prefs.contextSeen.filter((k) => !k.startsWith(`${meta.id}:`)), key];
    savePrefs();
  };
  if (!el.contextDialog.open) el.contextDialog.showModal();
}
el.contextDialog.addEventListener('cancel', (e) => e.preventDefault());

/**
 * Complex corrections (publisher, 2026-12-27; Docs/complex-corrections.md): the verse is kept as-is and
 * a footnote, marked with a red flag right after the word in question, says what we think it is supposed
 * to say, why, and what we carefully reviewed. Signed meta.complex_corrections:
 * [{ref, word, suggested, why, reviewed, date, evidence}]; no suggested (the Apocrypha): "No input available.".
 * Publisher's packages only.
 */
const complexOf = (meta, v) => (v?.status === 'trusted' && Array.isArray(meta.complex_corrections) ? meta.complex_corrections : []);

/** Text with {flag} shown as the red flag and {about} as a link to ⓘ About this text. */
function flagNodes(text, about) {
  return String(text).split(/(\{flag\}|\{about\})/).filter((p) => p !== '').map((p) => {
    if (p === FLAG) return flagImg();
    if (p === '{about}' && about) {
      const a = document.createElement('a'); a.href = '#'; a.textContent = t('About this text');
      a.addEventListener('click', (e) => { e.preventDefault(); el.ccDialog.close(); showInfo(); });
      return a;
    }
    return document.createTextNode(p);
  });
}

/** One complex correction, in the approved wording (items 1-4). */
function complexText(e) {
  // The Apocrypha (publisher, 2026-12-27): flagged, with no suggested word.
  if (!e.suggested) return [`{flag} ${e.ref}: ${e.word}`, `${t('Complex correction:')} ${t('No input available.')}`].join('\n');
  return [
    `{flag} ${e.ref}${e.date ? ` ${t('({date})', { date: e.date })}` : ''}: ${e.word}`,
    `${t('Complex correction: We keep this verse as-is, as in our source. This is what we think it is supposed to say: "{word}".', { word: e.suggested })}`,
    `${t('Why:')} ${e.why}`,
    `${t('What we carefully reviewed:')} ${e.reviewed}`,
    ...(e.evidence?.id ? [t('Evidence: copies can be downloaded from our website (Bibles page, “Corrections and their evidence”).')] : []),
  ].join('\n');
}

/**
 * When a Bible with complex corrections is opened: a floating notice (the publisher's wording), shown
 * once per Bible until the list changes, after the Bible's own statement if there is one.
 */
function showComplexNotice(meta, v) {
  const list = complexOf(meta, v);
  const key = `${meta.id}#cc:${wordingHash(list.map((e) => e.ref).join(','))}`;
  if (!list.length || prefs.contextSeen.includes(key)) return;
  if (el.contextDialog.open) { el.contextDialog.addEventListener('close', () => showComplexNotice(meta, v), { once: true }); return; }
  el.ccTitle.replaceChildren(flagImg(), ` ${t('Complex corrections')}`);
  el.ccText.replaceChildren(...flagNodes(t('Complex corrections were made in this translation. They are marked clearly with {flag}. Read {about}.'), true));
  const box = el.ccDialog;
  box.show();
  box.style.left = `${Math.round(Math.max(8, (innerWidth - box.offsetWidth) / 2))}px`;
  box.style.top = `${Math.round(Math.max(8, innerHeight * 0.22))}px`;
  prefs.contextSeen = [...prefs.contextSeen.filter((k) => !k.startsWith(`${meta.id}#cc:`)), key];
  savePrefs();
}
el.ccClose.addEventListener('click', () => el.ccDialog.close());
draggable(el.ccHead, el.ccDialog);
// A tap anywhere outside it, or Escape, closes it.
document.addEventListener('pointerdown', (e) => { if (el.ccDialog.open && !el.ccDialog.contains(e.target)) el.ccDialog.close(); }, true);
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && el.ccDialog.open) el.ccDialog.close(); });

/** A section's name (meta.sections[id].name), or its id. */
const sectionName = (meta, sec) => (typeof meta.sections?.[sec]?.name === 'string' ? meta.sections[sec].name : sec);
/** A section's context statement: signed by the publisher, like meta.context, or nothing. */
const sectionContextOf = (meta, v, sec) => {
  const ctx = meta.sections?.[sec]?.context;
  return v?.status === 'trusted' && typeof ctx === 'string' ? ctx.trim() : '';
};

/**
 * The first time a book in a separate section (the Apocrypha) is opened, that section's statement is
 * shown and must be accepted, like a Bible's own statement; accepted once per wording.
 */
function showSectionContextFirst(b) {
  const sec = bible?.books[b]?.section;
  if (!sec || !currentInfo || el.contextDialog.open) return;
  const { meta, verification: v } = currentInfo;
  const text = sectionContextOf(meta, v, sec);
  const key = `${meta.id}/${sec}:${wordingHash(text)}`;
  if (!text || prefs.contextSeen.includes(key)) return;
  reader?.pause();
  narrator?.pause();
  el.contextTitle.textContent = `${meta.name}: ${sectionName(meta, sec)}`;
  el.contextText.textContent = text;
  el.contextDialog.onclose = () => {
    prefs.contextSeen = [...prefs.contextSeen.filter((k) => !k.startsWith(`${meta.id}/${sec}:`)), key];
    savePrefs();
  };
  el.contextDialog.showModal();
}

async function showInfo() {
  if (!currentInfo) return;
  const { meta, verification: v } = currentInfo;
  el.infoTitle.textContent = meta.name;
  const rows = [
    [t('About this text'), contextOf(meta, v)],
    [t('Corrections'), editsOf(meta, v)],
    [t('Complex corrections'), complexOf(meta, v).map(complexText).join('\n\n'), true],
    ...Object.keys(meta.sections ?? {}).map((sec) => [t('About: {section}', { section: sectionName(meta, sec) }), sectionContextOf(meta, v, sec)]),
    [t('Language'), meta.lang],
    [t('Licence'), meta.license],
    [t('Attribution'), meta.attribution],
    [t('Copyright'), meta.copyright],
    [t('Source'), meta.source ?? meta.link],
    [t('Changes'), meta.modifications],
    [t('Signature'), v.status === 'trusted' ? t('Verified — {publisher} ({fingerprint})', v)
      : v.status === 'untrusted' ? t('Valid, unknown publisher key {fingerprint}', v) : t('Not a package (fetched from the publisher\'s service)')],
  ].filter(([, val]) => val);
  el.infoList.replaceChildren(...rows.flatMap(([k, val, flagged]) => {
    const dt = document.createElement('dt'); dt.textContent = k;
    const dd = document.createElement('dd');
    if (/^https?:\/\//.test(val)) dd.append(link(val, val));
    // The red flag only in the complex corrections of the publisher's own (trusted) Bibles; any other
    // text, such as a package's licence, is plain text (security audit 2026-12-28).
    else if (flagged) dd.append(...flagNodes(val));
    else dd.append(document.createTextNode(val));
    return [dt, dd];
  }));
  if (meta.item) {
    const dt = document.createElement('dt'); dt.textContent = t('Full text');
    const dd = document.createElement('dd');
    const b = document.createElement('a'); b.href = '#'; b.textContent = t('Get the {bible}…', { bible: meta.abbr });
    b.addEventListener('click', (e) => { e.preventDefault(); el.infoDialog.close(); showGetDialog(meta.item); });
    dd.append(b);
    el.infoList.append(dt, dd);
  }
  // The international Bibles: our apology for their limitations, and where to send corrections.
  const notice = await limitsNotice(meta.lang);
  if (notice.length) {
    const dt = document.createElement('dt'); dt.textContent = t('Please note');
    const dd = document.createElement('dd');
    dd.append(...notice.map((n) => { const p = document.createElement('p'); p.lang = n.lang; p.dir = n.dir; p.textContent = n.text; return p; }));
    el.infoList.append(dt, dd);
  }
  el.infoDialog.showModal();
}

function showGetDialog(item) {
  reader?.pause();
  el.getTitle.textContent = `${item.abbr} — ${item.name}`;
  el.getWhy.textContent = t('The {bible} is copyrighted by {publisher}, so it can\'t be included here for free.', { bible: item.abbr, publisher: item.publisher })
    + (item.daily ? ` ${t('A daily reading is offered under the publisher\'s free-use terms.')}` : '')
    + (item.note ? ` ${item.note}` : '');
  const links = [link(item.buy, t('Buy the {bible} from {publisher}', { bible: item.abbr, publisher: item.publisher }))];
  if (item.free) links.push(link(item.free.url, item.free.label));
  el.getLinks.replaceChildren(...links.map((a) => { const li = document.createElement('li'); li.append(a); return li; }));
  const contact = [];
  if (CONTACT.signal) contact.push(`Signal: ${CONTACT.signal}`);
  if (CONTACT.email) contact.push(link(`mailto:${CONTACT.email}`, `${t('Email:')} ${CONTACT.email}`));
  if (CONTACT.onion) contact.push(link(CONTACT.onion, t('Contact form (Tor Browser only)')));
  if (!contact.length) contact.push(t('Contact details have not been published yet.'));
  el.getContact.replaceChildren(...contact.map((c) => { const li = document.createElement('li'); li.append(c); return li; }));
  el.getDialog.showModal();
}

// ---------- 🐞 anonymous bug report ----------
function bugReportText(what = '') {
  return buildReport({
    version: VERSION,
    system: systemName(navigator.userAgent, !native),
    mode: prefs.mode === 'page' ? (listenOpen() ? 'Book Mode + Listen' : 'Book Mode') : 'Speed Read',
    translation: bible?.meta?.abbr ?? bible?.meta?.name ?? '',
    screen: screenSize(window.innerWidth, window.innerHeight),
    errors: errLog.list(),
    what,
  });
}
function updateBugCount() {
  const n = el.bugText.value.length;
  el.bugCount.textContent = n > FORM_LIMIT
    ? t('{n} of {limit} characters: too long for the form. Please shorten it.', { n, limit: FORM_LIMIT })
    : t('{n} of {limit} characters.', { n, limit: FORM_LIMIT });
  el.bugCount.classList.toggle('error', n > FORM_LIMIT);
}
function openBugReport() {
  reader?.pause();
  el.bugText.value = bugReportText();
  if (site) {
    const a = document.createElement('a'); a.href = '../request.html'; a.target = '_blank'; a.rel = 'noopener';
    a.textContent = t('Open the request form');
    el.bugWhere.replaceChildren(a, ` ${t('on this site (a new tab, so you don\'t lose your place).')}`);
  } else if (CONTACT.requests) {
    const code = document.createElement('code'); code.textContent = CONTACT.requests; code.className = 'selectable';
    el.bugWhere.replaceChildren(`${t('Open Tor Browser and type this address exactly:')} `, code);
  }
  updateBugCount();
  el.bugDialog.showModal();
}
async function copyBugReport() {
  const text = el.bugText.value;
  let ok = false;
  try { await navigator.clipboard.writeText(text); ok = true; } catch { /* fall back below */ }
  if (!ok) {
    el.bugText.focus(); el.bugText.select();
    try { ok = document.execCommand('copy'); } catch { ok = false; }
  }
  toast(ok ? t('Report copied. Now paste it into the request form.') : t('Couldn\'t copy. The report is selected: copy it yourself.'), !ok);
}

// ---------- misc ----------
let toastTimer = null;
/** Brief message; `action` adds a button such as Undo: {label, fn}. */
function toast(msg, isError = false, action = null, ms = isError ? 6000 : 3000) {
  if (isError) errLog.add(msg);
  setIconText(el.toast, msg);
  if (action) {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = action.label;
    b.addEventListener('click', () => { el.toast.hidden = true; action.fn(); });
    el.toast.append(b);
  }
  el.toast.className = `toast${isError ? ' error' : ''}`;
  el.toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.toast.hidden = true; }, ms);
}

let wakeLock = null;
async function keepAwake(on) {
  try {
    if (on && !wakeLock && 'wakeLock' in navigator) {
      wakeLock = await navigator.wakeLock.request('screen');
      wakeLock.addEventListener('release', () => { wakeLock = null; });
    } else if (!on && wakeLock) {
      await wakeLock.release();
    }
  } catch { /* not supported or denied: harmless */ }
}

function isTyping(e) {
  const tg = e.target;
  return tg instanceof HTMLInputElement || tg instanceof HTMLSelectElement || tg instanceof HTMLTextAreaElement;
}

// ---------- events ----------
el.play.addEventListener('click', primaryToggle);
el.stage.addEventListener('click', () => reader?.toggle());
$('prevVerse').addEventListener('click', () => move(() => reader.stepVerse(-1)));
$('nextVerse').addEventListener('click', () => move(() => reader.stepVerse(1)));
$('prevChapter').addEventListener('click', () => move(() => reader.stepChapter(-1)));
$('nextChapter').addEventListener('click', () => move(() => reader.stepChapter(1)));

el.modeRsvp.addEventListener('click', () => setMode('rsvp'));
// 📖 Book: just the page (Listen closes). 🔊 Listen: Book Mode with the sound controls, both lit;
// pressed again, back to just 📖 Book.
el.modePage.addEventListener('click', () => { if (prefs.mode === 'page') setListenOpen(false); else setMode('page'); });
el.modeListen.addEventListener('click', () => {
  if (prefs.mode === 'page' && listenOpen()) { setListenOpen(false); return; }
  if (prefs.mode !== 'page') setMode('page');
  openListening();
});
el.pageText.addEventListener('click', (e) => {
  const mark = e.target.closest?.('.fn-mark');
  if (suppressClick) { suppressClick = false; return; } // the end of a drag, not a tap
  if (mark?.dataset.note) { const n = notes.get(mark.dataset.note); if (n) openNoteEditor(n, n); return; }
  if (mark) { openNotes(verseAt(mark.closest('.verse')), mark.dataset.kind); return; }
  const span = e.target.closest?.('.verse');
  if (span) pickVerse(verseAt(span), e.shiftKey);
});
el.rate.addEventListener('input', () => setVoiceStyle({ rate: el.rate.value }, false));
el.rate.addEventListener('change', () => narrator?.setStyle(voiceStyle()));
el.setPreset.addEventListener('change', () => setVoiceStyle(presetValues(el.setPreset.value)));
el.listenPitch.addEventListener('input', () => setVoiceStyle({ pitch: el.listenPitch.value }, false));
el.listenPitch.addEventListener('change', () => narrator?.setStyle(voiceStyle()));
el.listenVoice.addEventListener('change', () => { chooseVoice(el.listenVoice.value); el.setVoice.value = el.listenVoice.value; });
// The natural English voice keeps pausing on this device: offer the fast one, once.
const FAST_VOICE = 'fast-male-american-1';
addEventListener('bsr-voice-slow', () => {
  if (prefs.fastVoiceOffered || chosenVoice() === FAST_VOICE) return;
  prefs.fastVoiceOffered = true;
  savePrefs();
  toast(t('The voice keeps pausing because this device is slow for it. The fast English voice sounds less natural but keeps up.'), false, {
    label: t('Use the fast voice'),
    fn: () => {
      chooseVoice(FAST_VOICE);
      for (const s of [el.listenVoice, el.setVoice]) if ([...s.options].some(o => o.value === FAST_VOICE)) s.value = FAST_VOICE;
    },
  }, 15000);
});
el.listenClose.addEventListener('click', () => setListenOpen(false));
el.listenTune.addEventListener('click', () => { prefs.dockTuning = !prefs.dockTuning; savePrefs(); renderDock(); });
el.bookmarkBtn.addEventListener('click', toggleBookmark);
el.notesBtn.addEventListener('click', openNotesList);
el.selectBtn.addEventListener('click', () => setSelectMode(!selectMode));
for (const box of document.querySelectorAll('[data-feature]')) {
  box.addEventListener('change', () => setFeatures({ [box.dataset.feature]: box.checked }));
}
el.featuresOff.addEventListener('click', () => setFeatures(Object.fromEntries(Object.keys(DEFAULTS.features).map((k) => [k, false]))));
el.featuresOn.addEventListener('click', () => setFeatures(Object.fromEntries(Object.keys(DEFAULTS.features).map((k) => [k, true]))));
el.selNote.addEventListener('click', noteOnSelection);
el.selMemo.addEventListener('click', openMemorize);
el.selClear.addEventListener('click', clearSelection);
el.noteDelete.addEventListener('click', () => el.noteDialog.close('delete'));
el.noteText.addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); el.noteDialog.close('save'); } });
el.noteDialog.addEventListener('cancel', (e) => {
  // Esc with unsaved writing: keep it open rather than lose the text.
  if (el.noteText.value.trim() !== (editing?.note?.text ?? '')) { e.preventDefault(); toast(t('Unsaved note: press Save, or Cancel to discard it.')); }
});
el.noteDialog.addEventListener('close', saveNoteFromDialog);
el.pageText.addEventListener('pointerdown', dragStart);
el.pageText.addEventListener('pointermove', dragMove);
el.pageText.addEventListener('pointerup', (e) => { if (drag?.id === e.pointerId) endDrag(drag.active); });
el.pageText.addEventListener('pointercancel', (e) => { if (drag?.id === e.pointerId) endDrag(false); });
// Once a box is being drawn, a moving finger draws instead of scrolling the page.
el.pageText.addEventListener('touchmove', (e) => { if (drag?.active) e.preventDefault(); }, { passive: false });
// Long-press would open the text-selection/context menu on phones: not while drawing.
el.pageText.addEventListener('contextmenu', (e) => { if (drag) e.preventDefault(); });
el.bmManage.addEventListener('click', openBookmarks);
el.setBookmarks.addEventListener('click', () => { el.settings.close(); openBookmarks(); });
el.bmAddHere.addEventListener('click', () => { addCurrentBookmark(); renderBookmarkList(); });
el.bmShowBar.addEventListener('change', () => { prefs.bookmarkBar = el.bmShowBar.checked; el.setBmBar.checked = prefs.bookmarkBar; savePrefs(); renderBookmarks(); });
for (const [input, key] of [[el.setRate, 'rate'], [el.setPitch, 'pitch'], [el.setPause, 'pause']]) {
  input.addEventListener('input', () => setVoiceStyle({ [key]: input.value }, false));
  input.addEventListener('change', () => narrator?.setStyle(voiceStyle()));
}
el.setVoice.addEventListener('change', () => {
  chooseVoice(el.setVoice.value);
  el.listenVoice.value = el.setVoice.value;
});
el.voicePreview.addEventListener('click', previewVoice);
el.setLangRate.addEventListener('input', () => {
  const lang = textLang();
  prefs.langRate = { ...prefs.langRate, [lang]: Number(el.setLangRate.value) };
  el.setLangRateOut.textContent = `${Math.round(langSpeed(prefs.langRate, lang) * 100)}%`;
  savePrefs();
});
el.setLangRate.addEventListener('change', () => narrator?.setStyle(voiceStyle()));
el.setWordHighlight.addEventListener('change', () => {
  prefs.wordHighlight = { ...prefs.wordHighlight, [textLang()]: el.setWordHighlight.checked };
  savePrefs();
  if (!el.setWordHighlight.checked) clearWordHighlight();
});
el.setListenCenter.addEventListener('change', () => { prefs.listenCenter = el.setListenCenter.checked; savePrefs(); });
el.setListenScroll.addEventListener('change', (e) => {
  prefs.listenScroll = e.target.value;
  savePrefs();
  if (handScrollAt && listenScroll() === 'return') handScrollAt = performance.now(); // the few seconds start now
  scrolledAway();
  renderBackToReading();
});
el.backToReading.addEventListener('click', backToReading);
el.backToReadingUp.addEventListener('click', backToReading);
// Which way the reading is changes as the reader scrolls.
let backFrame = 0;
el.page.addEventListener('scroll', () => {
  if (handScrollAt && !backFrame) backFrame = requestAnimationFrame(() => { backFrame = 0; renderBackToReading(); });
}, { passive: true });
el.tourAgain.addEventListener('click', openTour);
el.setFindSpeed.addEventListener('click', () => { reader?.pause(); openSpeedCheck(); });
el.settings.addEventListener('close', stopPreview);
el.memorize.addEventListener('click', openMemorize);
el.loopStop.addEventListener('click', stopMemorize);
el.memoFrom.addEventListener('change', memoPreview);
el.memoTo.addEventListener('change', memoPreview);
el.memoDialog.addEventListener('close', () => {
  if (el.memoDialog.returnValue !== 'ok') return;
  const times = Math.min(999, Math.max(1, Math.floor(Number(el.memoTimes.value)) || 1));
  startMemorize({
    from: Number(el.memoFrom.value),
    to: Math.max(Number(el.memoFrom.value), Number(el.memoTo.value)),
    times,
    as: el.memoForm.elements.memoAs.value,
  });
});
el.setFootnotes.addEventListener('change', () => { prefs.showFootnotes = el.setFootnotes.checked; savePrefs(); applyPrefs(); });
el.setCrossRefs.addEventListener('change', () => { prefs.showCrossRefs = el.setCrossRefs.checked; savePrefs(); applyPrefs(); });
el.setHeadings.addEventListener('change', () => { prefs.showHeadings = el.setHeadings.checked; savePrefs(); applyPrefs(); });
el.setPageSize.addEventListener('input', () => { prefs.pageSize = Number(el.setPageSize.value); savePrefs(); applyPrefs(); });

el.wpm.addEventListener('input', () => setWpm(el.wpm.value));
el.translation.addEventListener('change', () => { shortTranslationLabels(); openPackage(el.translation.value, { keepPlace: true }); });
el.language.addEventListener('change', () => pickLanguage(el.language.value));
el.refBtn.addEventListener('click', openRefPicker);
el.refBack.addEventListener('click', showRefBooks);
el.refClose.addEventListener('click', () => el.refDialog.close());
el.searchBtn.addEventListener('click', openSearch);
el.menuBtn.addEventListener('click', () => {
  $('menuSaveSettings').hidden = $('menuLoadSettings').hidden = !settingsFileUsable();
  el.menuDialog.showModal();
});
// The menu closes on a choice, or a tap outside it.
el.menuDialog.addEventListener('click', (e) => { if (e.target === el.menuDialog || e.target.closest('button')) el.menuDialog.close(); });
el.menuBookmarks.addEventListener('click', openBookmarks);
el.menuInfo.addEventListener('click', showInfo);
el.menuBug.addEventListener('click', openBugReport);
$('menuTour').addEventListener('click', openTour);
el.setBug.addEventListener('click', () => { el.settings.close(); openBugReport(); });
el.bugCopy.addEventListener('click', copyBugReport);
el.bugText.addEventListener('input', updateBugCount);
el.setInfo.addEventListener('click', () => { el.settings.close(); showInfo(); });
el.setOpenFile.addEventListener('click', () => { el.settings.close(); el.fileInput.click(); });
el.setNotes.addEventListener('click', () => { el.settings.close(); openNotesList(); });
el.setDone.addEventListener('click', () => el.settings.close());
el.setBack.addEventListener('click', () => showSettingsSection(null));
for (const b of el.setNav.querySelectorAll('button')) b.addEventListener('click', () => { el.setSearch.value = ''; filterSettings(''); showSettingsSection(b.dataset.sec); });
el.setSearch.addEventListener('input', () => filterSettings(el.setSearch.value));
for (const b of el.settings.querySelectorAll('[data-reset]')) b.addEventListener('click', () => resetSection(b.dataset.reset));
el.setAutoHide.addEventListener('change', () => { prefs.autoHide = el.setAutoHide.checked; savePrefs(); renderChrome(); });
el.setBarsStyle.addEventListener('change', (e) => { prefs.barsStyle = e.target.value; savePrefs(); setBarsAway(false); renderChrome(); });
el.setBmBar.addEventListener('change', () => { prefs.bookmarkBar = el.setBmBar.checked; savePrefs(); renderBookmarks(); });
el.page.addEventListener('scroll', () => { onPageScroll(); onPageMoved(); }, { passive: true });
addEventListener('resize', onPageMoved);
// Bars hidden by scrolling come back with a tap on the text.
el.page.addEventListener('click', onPageTap);
addEventListener('resize', () => { if (el.settings.open && !el.setSearch.value) showSettingsSection(narrowScreen() ? null : prefs.settingsSection); });

el.gotoForm.addEventListener('submit', (e) => { e.preventDefault(); goTo(el.goto.value); });
el.searchForm.addEventListener('submit', (e) => { e.preventDefault(); reader?.pause(); runSearch(el.search.value); });
el.closeSearch.addEventListener('click', closeSearch);

el.openFile.addEventListener('click', () => el.fileInput.click());
el.fileInput.addEventListener('change', async () => {
  const file = el.fileInput.files?.[0];
  el.fileInput.value = '';
  if (!file) return;
  const value = `file:${file.name}:${file.size}:${file.lastModified}`;
  if (!sources.has(value)) {
    sources.set(value, { kind: 'file', bytes: new Uint8Array(await file.arrayBuffer()), name: file.name });
    el.translation.append(new Option(`📄 ${file.name}`, value));
  }
  el.translation.value = value;
  openPackage(value, { keepPlace: true });
});

el.settingsBtn.addEventListener('click', openSettings);
el.verify.addEventListener('click', showInfo);
el.setWpm.addEventListener('change', () => setWpm(el.setWpm.value));
el.setFont.addEventListener('input', () => { prefs.fontSize = Number(el.setFont.value); savePrefs(); applyPrefs(); });
el.setTheme.addEventListener('change', () => { prefs.theme = el.setTheme.value; savePrefs(); applyPrefs(); });
// Settings → 🌐 Language: offered when this copy has other languages. The page
// starts again in the new language (the websites' reader keeps it in its address: read/?ui=fr).
{
  const langs = uiLanguages();
  const sel = $('setUiLang');
  if (Object.keys(langs).length > 1) {
    el.setNav.querySelector('[data-sec="language"]').hidden = false;
    sel.append(new Option(t('Automatic (this device\'s language)'), 'auto'));
    for (const [code, name] of Object.entries(langs)) sel.append(new Option(withEnglishName(code, name), code));
    sel.value = site ? uiLang() : prefs.uiLang;
    $('setUiLangNote').hidden = uiLang() === 'en' || CHECKED.has(uiLang());
    sel.addEventListener('change', () => {
      if (site) {
        const q = new URLSearchParams(location.search);
        if (sel.value === 'auto') q.delete('ui'); else q.set('ui', sel.value);
        location.search = q.toString();
        return;
      }
      prefs.uiLang = sel.value;
      savePrefs();
      location.reload();
    });
  }
}
el.setBookPicker.addEventListener('change', () => { prefs.bookPicker = el.setBookPicker.value; savePrefs(); });
for (const r of el.setCandle.querySelectorAll('input[type=radio]')) r.addEventListener('change', () => {
  prefs.candle = r.value; savePrefs(); applyPrefs();
  el.setCandle.querySelector('.candle-times').hidden = prefs.candle !== 'schedule';
});
for (const [input, key] of [[el.setCandleFrom, 'candleFrom'], [el.setCandleTo, 'candleTo']]) input.addEventListener('change', () => {
  if (minutesOf(input.value) == null) return;
  prefs[key] = input.value; savePrefs(); applyPrefs();
});
el.setAppIcon.addEventListener('change', () => { prefs.appIcon = el.setAppIcon.value; savePrefs(); applyIcon(); });
el.setPunct.addEventListener('change', () => { prefs.punctuationPauses = el.setPunct.checked; savePrefs(); applyPrefs(); });
el.setChapterPause.addEventListener('change', () => { prefs.chapterPause = el.setChapterPause.checked; savePrefs(); applyPrefs(); });
el.setContext.addEventListener('change', () => { prefs.showContext = el.setContext.checked; savePrefs(); reader && renderContext(); });

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !el.searchPanel.hidden) { closeSearch(); return; }
  if (e.key === 'Escape' && (reader?.loop || narrator?.loop)) { stopMemorize(); return; }
  if (e.key === 'Escape' && !el.selBar.hidden && !document.querySelector('dialog:modal')) { clearSelection(); return; }
  if (isTyping(e) || e.ctrlKey || e.metaKey || e.altKey || !reader || document.querySelector('dialog:modal')) return;
  const rtl = bible?.dir === 'rtl';
  const fwd = rtl ? 'ArrowLeft' : 'ArrowRight';
  const back = rtl ? 'ArrowRight' : 'ArrowLeft';
  switch (e.key) {
    case ' ': case 'k': primaryToggle(); break;
    case fwd: move(() => (e.shiftKey ? reader.stepChapter(1) : reader.stepVerse(1))); break;
    case back: move(() => (e.shiftKey ? reader.stepChapter(-1) : reader.stepVerse(-1))); break;
    case 'PageDown': move(() => reader.stepChapter(1)); break;
    case 'PageUp': move(() => reader.stepChapter(-1)); break;
    case 'p': setMode(prefs.mode === 'page' ? 'rsvp' : 'page'); break;
    case 'm': if (on('memorize')) openMemorize(); break;
    case 'b': if (on('bookmarks')) toggleBookmark(); break;
    case 'n': if (on('notes')) noteOnSelection(); break;
    case 'ArrowUp': setWpm(prefs.wpm + 25); break;
    case 'ArrowDown': setWpm(prefs.wpm - 25); break;
    case 'g': openRefPicker(); el.goto.focus(); break;
    case '/': openSearch(); break;
    default: return;
  }
  e.preventDefault();
});

document.addEventListener('visibilitychange', () => {
  // Don't race through text in a background tab. Listening carries on (e.g. with the screen off).
  if (document.hidden) { reader?.pause(); flushPosition(); awayAt = Date.now(); }
  else if (awayAt && vault.k && prefs.autoLock > 0 && Date.now() - awayAt >= prefs.autoLock * 60_000) {
    lockNow().then(() => toast(`🔒 ${t('Locked while you were away.')}`, false, { label: t('Unlock'), fn: askUnlock }));
  }
  if (!document.hidden) awayAt = 0;
});
/** When the app went into the background (auto-lock). */
let awayAt = 0;
addEventListener('pagehide', flushPosition);

// ---------- app self-test (debug builds of the Tauri app only) ----------
// SELF-TEST START
/** Self-test: verse v of the reader's chapter on the page. */
const curVerse = (v) => { const p = reader.position(); return verseEl(p.b, p.c, v); };

async function selfTest() {
  const results = [];
  const check = (name, ok, detail = '') => {
    results.push({ name, ok: !!ok, detail });
    native.invoke('selftest_log', { line: `${ok ? 'ok ' : 'BAD'} ${name}` }).catch(() => {});
  };
  try {
    check('no copyrighted entries', ![...el.translation.options].some((o) => /^(daily|get):/.test(o.value)), el.translation.options.length);
    menuLang = 'all-for-test'; showLanguage();
    for (const o of [...el.translation.options]) {
      await openPackage(o.value);
      check(`open ${o.value}`, el.verify.textContent.includes('Verified') && bible?.meta.id, `${el.verify.textContent} ${bible?.meta.abbr}`);
    }
    menuLang = '*'; showLanguage();
    // Switching translations keeps the passage; the Language menu; candlelight.
    await openPackage('lib:kjv.bsr');
    goTo('John 3:16');
    await openPackage('lib:bsb.bsr', { keepPlace: true });
    const kept = currentRef();
    check('switching translation keeps the passage', bible.meta.id === 'bsb' && kept.book === 'JHN' && kept.chapter === 3 && kept.verse === 16, JSON.stringify(kept));
    const langs = new Set(bibleOptions.map((o) => o.lang_));
    if (langs.size >= MANY_LANGUAGES) {
      check('language menu shown, Bible menu holds one language', !el.language.hidden && [...el.translation.options].filter((o) => o.lang_).every((o) => o.lang_ === 'en'), `${el.language.hidden} ${el.language.value}`);
      const other = [...langs].find((l) => !['en', 'he', 'grc'].includes(l));
      await pickLanguage(other);
      const r = currentRef();
      check('picking a language opens its Bible on the same passage', bible.meta.lang === other && el.language.value === other && r.book === 'JHN' && r.chapter === 3, `${bible.meta.lang} ${JSON.stringify(r)}`);
      await openPackage('lib:kjv.bsr');
      check('opening a Bible of another language switches the Language menu', el.language.value === 'en' && el.translation.value === 'lib:kjv.bsr', `${el.language.value} ${el.translation.value}`);
    }
    const saveCandle = [prefs.candle, prefs.candleFrom, prefs.candleTo];
    prefs.candle = 'on'; applyPrefs();
    const candleBg = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim();
    check('candlelight on', 'candle' in document.documentElement.dataset && candleBg === '#000', candleBg);
    Object.assign(prefs, { candle: 'schedule', candleFrom: '21:00', candleTo: '06:00' });
    check('candlelight schedule past midnight', candleOn(new Date(2026, 0, 1, 23, 30)) && candleOn(new Date(2026, 0, 1, 5, 59)) && !candleOn(new Date(2026, 0, 1, 12, 0)) && !candleOn(new Date(2026, 0, 1, 6, 0)));
    [prefs.candle, prefs.candleFrom, prefs.candleTo] = saveCandle; applyPrefs();
    check('candlelight off by default', DEFAULTS.candle === 'off' && !('candle' in document.documentElement.dataset));
    const leftOpen = [...document.querySelectorAll('dialog[open]')].map((d) => d.id);
    for (const d of document.querySelectorAll('dialog[open]')) d.close();
    if (leftOpen.length) native.invoke('selftest_log', { line: `note: closed ${leftOpen.join(' ')}` }).catch(() => {});
    await openPackage('lib:wlc.bsr');
    goTo('Ps 23:1');
    check('Hebrew go-to', el.overlay.textContent.startsWith('תהלים 23:1'), el.overlay.textContent);
    await openPackage('lib:kjv.bsr');
    goTo('John 3:16');
    check('KJV go-to', wPivot.textContent && el.overlay.textContent.startsWith('John 3:16'), el.overlay.textContent + ' ' + el.word.textContent);
    // Android's Back: closes search, returns from jumps, then asks before leaving.
    jumps.length = 0;
    leaveAsked = 0;
    goTo('Ps 23:1');
    runSearch('shepherd');
    const searchOpen = !el.searchPanel.hidden;
    const b1 = goBack();
    const b2 = goBack();
    const at2 = el.overlay.textContent;
    const b3 = goBack();
    const b4 = goBack();
    check('Back closes search, returns from a jump, asks before leaving', searchOpen && b1 && el.searchPanel.hidden && b2 && at2.startsWith('John 3:16') && b3 && el.toast.textContent.includes('Back again') && b4 === false, `${b1} ${b2} ${at2} ${b3} ${b4}`);
    const ins = await native.invoke('system_insets');
    setInsets({ top: 40, right: 0, bottom: 24, left: 0 });
    const panelTop = (runSearch('shepherd'), el.searchPanel.querySelector('.panel-head').getBoundingClientRect().top);
    closeSearch();
    check('system bars keep room (search ✕ below the status bar)', ins === null && panelTop >= 40 && getComputedStyle(document.querySelector('.topbar')).paddingTop === '48px', `${ins} ${panelTop}`);
    setInsets({ top: 0, right: 0, bottom: 0, left: 0 });
    leaveAsked = 0;
    // With the bars hidden, the text still keeps clear of the status bar.
    setInsets({ top: 40, right: 0, bottom: 24, left: 0 });
    document.body.classList.add('bars-away');
    const clearTop = getComputedStyle(document.body).paddingTop === '40px';
    document.body.classList.remove('bars-away');
    setInsets({ top: 0, right: 0, bottom: 0, left: 0 });
    check('hidden bars: text stays below the status bar', clearTop, getComputedStyle(document.body).paddingTop);
    {
      // Themes: each one sets its own colours; icons: the bar's picture changes and the window
      // icon call succeeds.
      const bgOf = (t) => { prefs.theme = t; applyPrefs(); return getComputedStyle(document.documentElement).getPropertyValue('--bg').trim(); };
      const bgs = ['system', ...THEMES].map(bgOf);
      const themed = document.documentElement.dataset.theme === 'gold-dark' && new Set(bgs.slice(1)).size === 4;
      prefs.theme = 'system'; applyPrefs();
      const marks = [];
      let iconErr = '';
      for (const icon of [...Object.keys(APP_ICONS).reverse()]) { // ends on 'default'
        prefs.appIcon = icon; applyIcon();
        marks.push(el.brandMark.getAttribute('src'));
        await native.invoke('set_app_icon', { icon }).catch((e) => { iconErr = e?.message ?? String(e); });
      }
      check('themes and app icons', themed && new Set(marks).size === 4 && marks[3] === 'img/mark-dark.webp' && !iconErr, `${bgs.join(' ')} ${marks.join(' ')} ${iconErr}`);
    }
    // A tampered package must be refused by the Rust side.
    const bytes = new Uint8Array(await (await fetch('library/byz.bsr')).arrayBuffer());
    bytes[bytes.length - 100] ^= 1;
    let refused = '';
    try { await native.invoke('open_package_bytes', bytes); } catch (e) { refused = e?.code; }
    check('tampered package refused', refused === 'tampered', refused);
    // The page itself must not be able to reach the network (CSP).
    let blocked = false;
    try { await fetch('https://example.org/'); } catch { blocked = true; }
    check('web view has no network access', blocked);
    // The John 3 ▾ picker: books, then chapters; typing a reference works there too.
    el.refBtn.click();
    const books = el.refBooks.querySelectorAll('button').length;
    el.refBooks.querySelector('.current')?.click();
    const chapters = el.refChapters.querySelectorAll('button').length;
    el.refChapters.querySelectorAll('button')[2]?.click();
    check('picker: books, then chapters', books === 66 && chapters === 21 && !el.refDialog.open && el.overlay.textContent.startsWith('John 3:1') && el.refBtn.textContent === 'John 3 ▾',
      `${books} ${chapters} ${el.overlay.textContent} ${el.refBtn.textContent}`);
    // Go to with the Old/New Testament headings (the default), then as two tabs.
    el.refBtn.click();
    const heads = [...el.refBooks.querySelectorAll('.ref-section.testament')].map((p) => p.textContent).join();
    const ntEdge = el.refBooks.querySelectorAll('button.nt').length;
    el.refDialog.close();
    const keepPicker = prefs.bookPicker;
    prefs.bookPicker = 'tabs';
    el.refBtn.click();
    const tabNames = [...el.refTabs.querySelectorAll('button')].map((t) => t.textContent).join();
    const ntBooks = el.refBooks.querySelectorAll('button').length;
    el.refTabs.querySelector('button')?.click();
    const otBooks = el.refBooks.querySelectorAll('button').length;
    el.refDialog.close();
    prefs.bookPicker = keepPicker;
    check('Go to: testament headings and tabs', heads === 'Old Testament,New Testament' && ntEdge === 27 && tabNames === 'Old Testament · 39,New Testament · 27' && ntBooks === 27 && otBooks === 39,
      `${heads} ${ntEdge} ${tabNames} ${ntBooks} ${otBooks}`);
    el.refBtn.click();
    el.goto.value = 'Gen 1:1';
    el.gotoForm.requestSubmit();
    check('picker: typed reference', !el.refDialog.open && el.overlay.textContent.startsWith('Genesis 1:1'), el.overlay.textContent);
    goTo('John 3:16');
    el.searchBtn.click();
    check('🔍 opens search, ready to type', !el.searchPanel.hidden && document.activeElement === el.search);
    closeSearch();
    check('translation menu shows the short name', el.translationShort.textContent === 'KJV' && el.translation.selectedOptions[0].textContent.startsWith('KJV — '), el.translationShort.textContent);
    // Book Mode shows the whole chapter; tapping a verse moves the reader there.
    setMode('page');
    const drawn = chapterEl(reader.b, reader.c)?.querySelectorAll('.verses > .verse').length;
    check('Book Mode renders chapter', drawn === bible.verseCount(reader.b, reader.c) && !el.page.hidden && el.stage.hidden,
      `${drawn} verses, ${el.pageText.children.length} chapters drawn`);
    curVerse(2).click();
    check('tap verse moves reader', el.overlay.textContent.startsWith('John 3:3') && curVerse(2).classList.contains('current'), el.overlay.textContent);
    {
      // Scrolling like a finger: wobbles leave the bars alone; a real scroll hides them, scrolling
      // back shows them, and neither moves the text.
      barsFade = 0; // the fade is checked on its own below
      const style0 = prefs.barsStyle;
      prefs.barsStyle = 'scroll'; renderChrome();
      goTo('Psalm 119:1');
      await new Promise((r) => setTimeout(r, 950)); // past the jump's own scrolling
      const to = (y) => { el.page.scrollTop = y; onPageScroll(); };
      const settle = () => new Promise((r) => setTimeout(r, 300));
      const verse = curVerse(40);
      const base = el.page.scrollTop; // Psalm 119's heading, with Psalm 118 drawn above it
      const top = () => Math.round(verse.getBoundingClientRect().top);
      to(base + 600); setBarsAway(false); await settle();
      for (const y of [610, 603, 612, 606, 615, 604]) to(base + y);
      const wobbleKept = !barsAway;
      to(base + 630);
      const before = top();
      to(base + 660);
      const hid = barsAway && document.body.classList.contains('bars-away');
      const hideStill = top() - before;
      await settle();
      const at = el.page.scrollTop; // corrected by the bars' height when they hid
      to(at - 20);
      const before2 = top();
      to(at - 60);
      const showStill = top() - (before2 + 40);
      const shown = !barsAway;
      // Double-tap style: scrolling up hides too, one tap doesn't bring them back, two do.
      prefs.barsStyle = 'doubletap'; renderChrome();
      await settle();
      const s0 = el.page.scrollTop;
      to(s0 - 30); to(s0 - 60);
      const dtHid = barsAway;
      await settle();
      onPageTap({ clientX: 100, clientY: 300 });
      const oneTap = barsAway;
      onPageTap({ clientX: 102, clientY: 303 });
      const dtShown = !barsAway;
      // Handles: swipe the top grip up (top bars go, bottom stay, text still), the bottom one down.
      prefs.barsStyle = 'handles'; renderChrome(); await settle();
      // Just reading there's no bottom bar, so only the top grip shows.
      const gripsShown = getComputedStyle(el.barGrip).display === 'flex';
      const s1 = el.page.scrollTop;
      for (const y of [s1 + 80, s1 + 160]) to(y); // scrolling doesn't move bars in this style
      const scrollKept = !barsAway;
      const swipe = (g, dy) => {
        g.dispatchEvent(new PointerEvent('pointerdown', { pointerId: 7, clientY: 200, bubbles: true }));
        g.dispatchEvent(new PointerEvent('pointerup', { pointerId: 7, clientY: 200 + dy, bubbles: true }));
      };
      const before3 = top();
      swipe(el.barGrip, -40);
      const topOnly = barsAway && Math.abs(top() - before3) <= 1;
      const bothGone = getComputedStyle(el.barGrip).display === 'flex'; // the grip stays to bring them back
      el.barGrip.click(); // the click a swipe leaves behind: ignored
      const strayIgnored = barsAway;
      await new Promise((r) => setTimeout(r, 650));
      el.barGrip.click(); // a tap (or Enter on the button)
      const tapBack = !barsAway && el.barGrip.getAttribute('aria-expanded') === 'true';
      // A swipe counts while the finger is still moving, before it lifts.
      el.barGrip.dispatchEvent(new PointerEvent('pointerdown', { pointerId: 8, clientY: 200, bubbles: true }));
      el.barGrip.dispatchEvent(new PointerEvent('pointermove', { pointerId: 8, clientY: 175, bubbles: true }));
      const midSwipe = barsAway;
      el.barGrip.dispatchEvent(new PointerEvent('pointercancel', { pointerId: 8, bubbles: true }));
      await new Promise((r) => setTimeout(r, 650));
      el.barGrip.click();
      check('grip: swipe counts mid-move, its stray click is ignored, a tap toggles', strayIgnored && midSwipe && !barsAway, `${strayIgnored} ${midSwipe} ${!barsAway}`);
      // With 🔊 Listen out, the bottom grip: swipe down hides the sound controls, up brings them back.
      setListenOpen(true);
      const dockGripShown = getComputedStyle(el.dockGrip).display === 'flex';
      swipe(el.dockGrip, 40);
      const dockHid = dockAway && getComputedStyle(el.controls).display === 'none' && !barsAway;
      swipe(el.dockGrip, -40);
      const dockBack = !dockAway && getComputedStyle(el.controls).display !== 'none';
      setListenOpen(false);
      check('bottom grip: swipe down hides the sound controls, up brings them back', dockGripShown && dockHid && dockBack, `${dockGripShown} ${dockHid} ${dockBack}`);
      // Always show: scrolling leaves them.
      prefs.barsStyle = 'off'; renderChrome(); await settle();
      const s2 = el.page.scrollTop;
      for (const y of [s2 + 80, s2 + 160, s2 + 240]) to(y);
      const offKept = !document.body.classList.contains('bars-away');
      // The fade: going, the bars fade out first, then go.
      prefs.barsStyle = 'scroll'; barsFade = BARS_FADE; renderChrome(); await settle();
      setBarsAway(true);
      const fading = document.body.classList.contains('top-leaving') && !document.body.classList.contains('bars-away');
      await new Promise((r) => setTimeout(r, BARS_FADE + 60));
      const gone = document.body.classList.contains('bars-away') && !document.body.classList.contains('top-leaving');
      check('bars: "Always show" keeps them; going, they fade out first', offKept && (reduceMotion.matches || fading) && gone, `${offKept} ${fading} ${gone}`);
      setBarsAway(false);
      prefs.barsStyle = style0; renderChrome();
      check('grip handles are the default', barsStyle() === 'handles' && DEFAULTS.barsStyle === 'handles', barsStyle());
      check('double-tap style: scrolling hides, a double-tap brings them back', dtHid && oneTap && dtShown, `${dtHid} ${oneTap} ${dtShown}`);
      check('grip handles: swipe hides each bar, tap brings it back, text stays still',
        gripsShown && scrollKept && topOnly && bothGone && tapBack, `${gripsShown} ${scrollKept} ${topOnly} ${bothGone} ${tapBack}`);
      check('scrolling: wobbles keep the bars, real scrolls hide and show them, text stays still',
        wobbleKept && hid && shown && Math.abs(hideStill + 30) <= 1 && Math.abs(showStill) <= 1,
        `wobble ${wobbleKept} hid ${hid} moved ${hideStill + 30} shown ${shown} moved ${showStill}`);
      goTo('John 3:3');
    }
    {
      // One continuous page: scroll on into the next chapter and the next book, and back.
      goTo('John 3:1');
      const settleP = () => new Promise((r) => setTimeout(r, 950));
      await settleP();
      const john3 = chapterEl(reader.b, reader.c);
      el.page.scrollTop = john3.offsetTop + john3.offsetHeight - el.page.clientHeight; // near its end
      fillPage();
      const john4 = chapterEl(reader.b, reader.c + 1);
      const john2 = chapterEl(reader.b, reader.c - 1);
      el.page.scrollTop = john4.offsetTop + 200;
      fillPage(); followPage();
      const followed = el.overlay.textContent.startsWith('John 4:') || reader.position().c === 3;
      const flowed = !!john4 && !!john2 && followed;
      // Back up near the top: earlier chapters are added above without the text moving.
      el.page.scrollTop = 40;
      const first = el.pageText.firstElementChild;
      const y0 = Math.round(first.getBoundingClientRect().top);
      fillPage();
      const still = Math.abs(Math.round(first.getBoundingClientRect().top) - y0) <= 1 && el.pageText.firstElementChild !== first;
      // A tap on a verse in another chapter moves the reader there.
      const nextSec = [...el.pageText.children].find((sec) => chapterAt(sec).c !== reader.position().c);
      nextSec?.querySelectorAll('.verses > .verse')[4]?.click();
      const tapped = reader.position().c === Number(nextSec?.dataset.c) && reader.position().v === 4;
      // Malachi runs straight into Matthew, with Matthew's name and Malachi's credit between.
      goTo('Malachi 4:1');
      await settleP();
      const mal = chapterEl(reader.b, reader.c);
      el.page.scrollTop = mal.offsetTop + mal.offsetHeight - el.page.clientHeight;
      fillPage();
      const mat = chapterEl(reader.b + 1, 0);
      const between = mal?.classList.contains('book-end') && !!mal.querySelector('.book-credit')
        && mat?.classList.contains('book-start') && mat.querySelector('.book-head')?.textContent === 'Matthew'
        && mat.querySelector('.chapter-head')?.textContent === 'Matthew 1';
      el.page.scrollTop = mat.offsetTop + 100;
      fillPage(); followPage();
      const intoMatthew = el.overlay.textContent.startsWith('Matthew 1:');
      check('continuous page: on into the next chapter and back, text still', flowed && still && tapped, `${flowed} ${still} ${tapped} ${el.overlay.textContent}`);
      check('continuous page: Malachi into Matthew with a book heading', between && intoMatthew, `${between} ${intoMatthew} ${el.overlay.textContent}`);
      goTo('John 3:3');
    }
    const sc = await native.invoke('speech_check', { lang: 'en' });
    const sd = await native.invoke('speech_check', { lang: 'de' });
    check('speech_check: English yes, others not yet', sc.ok === true && sd.ok === false && sd.reason, JSON.stringify([sc, sd]));
    // Add-ons (addons.js / addons.rs): a 9 MB file goes over in pieces and is refused, and nothing is kept.
    const addonsBefore = await native.invoke('addon_list');
    let refusedAddon = '';
    try { await addFile(native, new Blob([new Uint8Array(9 * 1024 * 1024).fill(7)])); } catch (e) { refusedAddon = e?.message ?? String(e); }
    const addonsAfter = await native.invoke('addon_list');
    check('add-ons: a strange file is refused after arriving in pieces', /isn't a Bible/.test(refusedAddon) && Array.isArray(addonsAfter.voices) && addonsAfter.voices.length === addonsBefore.voices.length && addonsAfter.bibles.length === addonsBefore.bibles.length, `${refusedAddon} ${JSON.stringify(addonsAfter)}`);
    const sa = await native.invoke('speech_check', { lang: 'ar' });
    check('Arabic needs a voice pack, and says where to add one', sa.ok === false && /Add Bibles and voices/.test(sa.reason), JSON.stringify(sa));
    const sv = await native.invoke('speech_voices', { lang: 'en' });
    check('speech_voices lists [{id, name}]', Array.isArray(sv) && sv.every((v) => v.id && v.name), JSON.stringify(sv).slice(0, 200));
    check('voice settings populated', el.setRate.max === String(LIMITS.rate.max) && el.setPreset.value === prefs.voicePreset, `${el.setRate.max} ${el.setPreset.value}`);
    // Book Mode at rest: 🔊 Listen and ⬚ Select at the top, no bottom bar. Listen brings out the sound controls,
    // ⏮ ⏪ ▶ ⏩ ⏭ included; ✕ hides them again.
    check('Book Mode at rest: Select in the top bar, no bottom bar', !el.modeListen.hidden && !el.selectBtn.hidden && el.selectBtn.closest('.topbar') && el.controls.hidden && el.listenBar.hidden
      && el.modePage.textContent.includes('📖 Book') && el.modeListen.getAttribute('aria-pressed') === 'false', el.modePage.textContent);
    el.modeListen.click();
    check('Listen opens sound controls with ⏮ ⏪ ▶ ⏩ ⏭', !el.listenBar.hidden && !el.transport.hidden && !el.controls.hidden && !el.listenClose.hidden && el.modeListen.getAttribute('aria-pressed') === 'true');
    await new Promise((r) => setTimeout(r, 300));
    check('Listen only opens the controls; ▶ starts reading', !narrator.playing && el.play.getAttribute('aria-label') === 'Play', `${narrator.playing} ${el.play.getAttribute('aria-label')}`);
    $('nextVerse').click();
    check('⏩ in the dock moves a verse', el.overlay.textContent.startsWith('John 3:4'), el.overlay.textContent);
    check('the dock has voice, speed and pitch', el.listenVoice.options.length > 0 && !el.listenBar.querySelector('#listenPreset') && el.listenPitch.max === String(LIMITS.pitch.max),
      `${el.listenVoice.options.length} ${el.listenPitch.max}`);
    // 🎚️ hides voice, speed and pitch, keeps ⏮ ⏪ ▶ ⏩ ⏭, is remembered, and shows them again.
    const tuningShown = () => getComputedStyle(el.listenVoice.closest('.dock-voice')).display !== 'none' && getComputedStyle(el.rate.closest('.speed')).display !== 'none';
    const tuneBefore = prefs.dockTuning;
    if (!prefs.dockTuning) el.listenTune.click();
    const wasShown = !el.listenTune.hidden && tuningShown();
    el.listenTune.click();
    const hid = !tuningShown() && !el.transport.hidden && prefs.dockTuning === false && el.listenTune.getAttribute('aria-pressed') === 'false';
    el.listenTune.click();
    check('🎚️ hides and shows voice, speed and pitch', wasShown && hid && tuningShown() && prefs.dockTuning === true, `${wasShown} ${hid} ${tuningShown()}`);
    if (prefs.dockTuning !== tuneBefore) el.listenTune.click();
    el.listenClose.click();
    await new Promise((r) => setTimeout(r, 50));
    check('✕ closes them and stops', el.listenBar.hidden && !narrator.playing);
    {
      // The top buttons: 🔊 Listen lights up with 📖 Book and brings the sound controls; pressed
      // again, just 📖 Book. From Speed Read, Listen goes straight to Book Mode with them.
      const lit = () => [el.modeRsvp, el.modePage, el.modeListen].map((b) => b.getAttribute('aria-pressed') === 'true' ? 1 : 0).join('');
      el.modeListen.click();
      const both = lit() === '011' && listenOpen();
      el.modeListen.click();
      const bookOnly = lit() === '010' && !listenOpen() && !el.page.hidden;
      el.modeListen.click();
      el.modePage.click();
      const bookCloses = lit() === '010' && !listenOpen();
      setMode('rsvp');
      el.modeListen.click();
      const fromSpeed = lit() === '011' && listenOpen() && prefs.mode === 'page';
      el.modeListen.click();
      check('📖 Book and 🔊 Listen buttons', both && bookOnly && bookCloses && fromSpeed, `${both} ${bookOnly} ${bookCloses} ${fromSpeed} ${lit()}`);
    }
    // Official notes: two in-memory notes on John 3:16 (the bundled KJV has none until re-signed with them).
    goTo('John 3:16');
    const { b: jb, c: jc } = reader.position();
    bible._notes.set(`${jb}:${jc}:15`, [{ t: 'Cited in Genesis 1:1' }, { t: 'Or only begotten' }]);
    pageKey = '';
    renderPage(reader.position());
    const marks = curVerse(15).querySelectorAll('.fn-mark');
    check('footnote and cross-ref markers', marks.length === 2 && [...marks].map((m) => m.textContent).join('') === '†⇄', [...marks].map((m) => m.textContent).join(''));
    prefs.showCrossRefs = false; applyPrefs();
    const xrefHidden = getComputedStyle(marks[1]).display === 'none' && getComputedStyle(marks[0]).display !== 'none';
    prefs.showCrossRefs = true; applyPrefs();
    check('cross-ref switch hides only ⇄', xrefHidden);
    marks[1].click();
    const link = el.fnList.querySelector('.ref-link');
    check('cross-ref dialog links the verse', el.fnDialog.open && link?.textContent === 'Genesis 1:1' && !el.fnList.textContent.includes('only begotten'), el.fnList.textContent);
    {
      // The window floats clear of its verse, isn't modal, and moves when dragged.
      const v = curVerse(15).getBoundingClientRect();
      const w = el.fnDialog.getBoundingClientRect();
      const clear = w.bottom <= v.top + 1 || w.top >= v.bottom - 1;
      const modeless = !el.fnDialog.matches(':modal');
      const drag = (type, x, y) => el.fnHead.dispatchEvent(new PointerEvent(type, { pointerId: 9, clientX: x, clientY: y, bubbles: true }));
      drag('pointerdown', w.left + 20, w.top + 10); drag('pointermove', w.left + 20, w.top + 70); drag('pointerup', w.left + 20, w.top + 70);
      const moved = Math.round(el.fnDialog.getBoundingClientRect().top - w.top);
      check('footnotes window: beside the verse, not modal, can be dragged', clear && modeless && Math.abs(moved - 60) <= 1, `${clear} ${modeless} ${moved}`);
    }
    link?.click();
    await new Promise((r) => setTimeout(r, 50));
    check('link goes there; the window stays, with a way back', el.fnDialog.open && el.overlay.textContent.startsWith('Genesis 1:1') && !el.fnBack.hidden && el.fnBack.textContent === '← Jump back to John 3:16', `${el.overlay.textContent} | ${el.fnBack.textContent}`);
    el.fnBack.click();
    check('Jump back returns and closes the window', el.overlay.textContent.startsWith('John 3:16') && !el.fnDialog.open, el.overlay.textContent);
    curVerse(15).querySelector('.fn-mark.fn').click(); // the page was drawn again: a fresh marker
    const reopened = el.fnDialog.open && el.fnBack.hidden;
    el.fnClose.click();
    check('✕ closes the footnotes window', reopened && !el.fnDialog.open);
    bible._notes.delete(`${jb}:${jc}:15`);
    pageKey = '';
    goTo('John 3:3');
    // Drag-to-select: press on verse 3:2, drag to 3:4, release → 3:2–4 selected, then a note on it.
    for (const n of notes.list.filter((x) => x.text === 'Self-test note')) notes.remove(n.id); // leftovers of an aborted run
    notesChanged();
    const centre = (v) => { const q = curVerse(v).getClientRects()[0]; return { clientX: q.left + q.width / 2, clientY: q.top + q.height / 2 }; };
    const ptr = (type, at) => curVerse(1).dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 7, pointerType: 'mouse', button: 0, ...at }));
    ptr('pointerdown', centre(1));
    ptr('pointermove', centre(2));
    ptr('pointermove', centre(3));
    const boxShown = !el.marquee.hidden && el.marquee.offsetWidth > 0;
    ptr('pointerup', centre(3));
    curVerse(3).click(); // the click after a drag must not move the reader
    check('drag draws a box and selects 3:2–4', boxShown && selection?.from === 1 && selection?.to === 3 && !el.selBar.hidden
      && el.selText.textContent.startsWith('John 3:2–4') && curVerse(2).classList.contains('selected'), `${el.selText.textContent} box=${boxShown}`);
    check('releasing the drag does not move the reader', el.overlay.textContent.startsWith('John 3:3'), el.overlay.textContent);
    el.selNote.click();
    check('Add note opens the editor with the passage', el.noteDialog.open && el.noteTitle.textContent.includes('John 3:2–4') && el.notePassage.textContent.includes('Nicodemus') && document.activeElement === el.noteText,
      el.noteTitle.textContent);
    el.noteText.value = 'Self-test note';
    el.noteDialog.close('save');
    await new Promise((r) => setTimeout(r, 30)); // 'close' fires asynchronously
    const saved = notes.list.find((n) => n.text === 'Self-test note');
    check('note saved and marked on the page', saved && saved.from === 2 && saved.to === 4 && el.pageText.querySelector('.fn-mark.note') && curVerse(2).classList.contains('noted') && el.selBar.hidden,
      JSON.stringify(saved));
    el.menuBtn.click();
    const menuOpen = el.menuDialog.open;
    el.notesBtn.click();
    check('☰ → My notes lists it', menuOpen && !el.menuDialog.open && el.notesDialog.open && el.notesList.textContent.includes('John 3:2–4') && el.notesList.textContent.includes('Self-test note'));
    el.notesDialog.close();
    el.pageText.querySelector('.fn-mark.note').click();
    check('📝 marker opens the note', el.noteDialog.open && el.noteText.value === 'Self-test note' && !el.noteDelete.hidden, `open=${el.noteDialog.open} editing=${JSON.stringify(editing)?.slice(0, 80)} sc=${suppressClick}`);
    el.noteDialog.close('delete');
    await new Promise((r) => setTimeout(r, 30));
    check('note deleted', !notes.get(saved?.id) && !el.pageText.querySelector('.fn-mark.note'),
      `left=${notes.list.filter((n) => n.text === 'Self-test note').length} mark=${!!el.pageText.querySelector('.fn-mark.note')} rv=${el.noteDialog.returnValue} open=${el.noteDialog.open}`);
    // The optional lock: notes and bookmarks encrypted at rest, hidden while locked.
    {
      const n = notes.add('JHN', 3, 16, 16, 'Lock test note');
      await lockWith('selftest passphrase');
      const raw = localStorage.getItem('bsr.vault') ?? '';
      check('lock encrypts notes and bookmarks', !raw.includes('Lock test') && localStorage.getItem('bsr.notes') === null && isVault(JSON.parse(raw)), raw.slice(0, 60));
      const posKey = `bsr.pos.${bible.meta.posKey ?? bible.meta.id}`;
      const was = reader.position();
      reader.seek(42, 2, 15); // a remembered position goes into the lock, not plain storage
      rememberPosition(reader.position());
      flushPosition();
      await vaultWrite;
      check('lock keeps reading positions encrypted', !Object.keys(localStorage).some((key) => key.startsWith('bsr.pos.')) && vaultPositions[posKey]?.c === 2,
        Object.keys(localStorage).join(','));
      await lockNow();
      check('locked: positions leave memory', Object.keys(vaultPositions).length === 0);
      reader.seek(was.b, was.c, was.v); // back where the other checks expect to be
      check('locked: notes and bookmarks hidden', !on('notes') && !on('bookmarks') && notes.list.length === 0 && document.body.classList.contains('no-notes'), `${on('notes')} ${notes.list.length}`);
      let wrong = '';
      try { await unlockWith('not the passphrase'); } catch (e) { wrong = e?.message ?? String(e); }
      await unlockWith('selftest passphrase');
      check('unlock brings them back (wrong passphrase refused)', wrong.includes('Wrong') && on('notes') && notes.get(n.id)?.text === 'Lock test note', wrong);
      check('unlock brings positions back', vaultPositions[posKey]?.b === 42 && vaultPositions[posKey]?.v === 15, JSON.stringify(vaultPositions[posKey]));
      notes.remove(n.id);
      await vaultWrite;
      await removeLock();
      personalChanged();
      check('lock removed: stored as before', localStorage.getItem('bsr.vault') === null && Array.isArray(JSON.parse(localStorage.getItem('bsr.notes') ?? 'null')) && !notes.get(n.id)
        && store.get(posKey, null)?.v === 15, '');
    }
    // Touch: without ⬚ Select a finger drag is a scroll (no box); with it, it draws, then Select turns off.
    clearSelection();
    const touch = (type, at) => curVerse(1).dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 9, pointerType: 'touch', ...at }));
    touch('pointerdown', centre(1)); touch('pointermove', centre(3));
    const scrolled = drag === null && !selection && !el.pageText.classList.contains('dragging');
    touch('pointerup', centre(3));
    check('finger drag scrolls when Select is off', scrolled && el.selBar.hidden);
    el.selectBtn.click();
    check('⬚ Select turns on select mode', el.selectBtn.getAttribute('aria-pressed') === 'true' && getComputedStyle(el.pageText).touchAction === 'none', getComputedStyle(el.pageText).touchAction);
    touch('pointerdown', centre(4)); touch('pointermove', centre(6));
    const drew = !el.marquee.hidden;
    touch('pointerup', centre(6));
    check('with Select a finger draws, then Select turns off', drew && selection?.from === 4 && selection?.to === 6 && !el.selBar.hidden
      && el.selectBtn.getAttribute('aria-pressed') === 'false' && getComputedStyle(el.pageText).touchAction !== 'none', `${el.selText.textContent}`);
    clearSelection();
    // Features can be switched off for a simpler screen (and back on).
    // (Some are in the ☰ menu, closed now: their own display style says whether they're offered.)
    const shown = (x) => getComputedStyle(x).display !== 'none';
    setFeatures({ notes: false, listen: false, memorize: false });
    check('switched-off features are hidden', !shown(el.notesBtn) && !shown(el.modeListen) && !shown(el.memorize) && !shown(el.selectBtn) && shown(el.bookmarkBtn),
      `notes=${shown(el.notesBtn)} listen=${shown(el.modeListen)} memo=${shown(el.memorize)} select=${shown(el.selectBtn)}`);
    setFeatures({ notes: true, listen: true, memorize: true });
    check('and come back', shown(el.notesBtn) && shown(el.modeListen) && shown(el.memorize) && shown(el.selectBtn));
    // Bookmarks: add at John 3:3, go elsewhere, come back from the toolbar chip, then remove.
    const barBefore = prefs.bookmarkBar;
    prefs.bookmarkBar = true;
    const before = bookmarks.list.length;
    if (bookmarks.find('JHN', 3, 3)) toggleBookmark();
    toggleBookmark();
    const chip = [...el.bmChips.querySelectorAll('button')].find((b) => b.textContent === 'John 3:3');
    check('bookmark adds a toolbar chip', chip && !el.bmBar.hidden && el.bookmarkBtn.getAttribute('aria-pressed') === 'true'
      && curVerse(2).classList.contains('bookmarked'), `${el.bmChips.textContent} hidden=${el.bmBar.hidden}`);
    goTo('Genesis 1:1');
    chip?.click();
    check('chip goes to the verse', el.overlay.textContent.startsWith('John 3:3') && chip.classList.contains('current'), el.overlay.textContent);
    toggleBookmark();
    check('B again removes it', !bookmarks.find('JHN', 3, 3) && bookmarks.list.length === before && el.bookmarkBtn.getAttribute('aria-pressed') === 'false');
    prefs.bookmarkBar = barBefore;
    renderBookmarks();
    // Memorization in speed mode: John 3:16 twice at top speed, then it pauses at 3:16.
    setMode('rsvp');
    reader.seek(reader.b, reader.c, 15);
    setWpm(1000);
    startMemorize({ from: 15, to: 15, times: 2, as: 'rsvp' });
    check('loop bar shown', !el.loopBar.hidden && el.loopText.textContent.includes('1 of 2'), el.loopText.textContent);
    const t0 = performance.now();
    await new Promise((resolve) => { const t = setInterval(() => { if (!reader.playing) { clearInterval(t); resolve(); } }, 100); setTimeout(resolve, 60000); });
    check('memorize loop completes', !reader.loop && el.loopBar.hidden && el.overlay.textContent.startsWith('John 3:16'),
      `${el.overlay.textContent} loop=${JSON.stringify(reader.loop)} bar=${!el.loopBar.hidden} playing=${reader.playing} ${Math.round(performance.now() - t0)}ms hidden=${document.hidden}`);
    // Walkthrough: every step renders; a switch there changes the real feature setting.
    const featuresBefore = { ...prefs.features };
    await openTour();
    check('tour opens', el.tour.open && el.tourTitle.textContent === 'Welcome', el.tourTitle.textContent);
    let steps = 1;
    let tourThemed = false;
    while (el.tourNext.textContent !== 'Done' && steps < 30) {
      el.tourNext.click();
      steps++;
      if (el.tourTitle.textContent.trim() === 'Bookmarks') el.tourControls.querySelector('input').click();
      if (el.tourTitle.textContent === 'Theme and icon') {
        const pick = (text) => [...el.tourControls.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent) === text)?.click();
        pick('Gold Dark');
        tourThemed = document.documentElement.dataset.theme === 'gold-dark' && el.setTheme.value === 'gold-dark';
        pick('System');
      }
    }
    check('tour has every step', steps === tour.steps.length && tour.steps.some((s) => s.id === 'braille') && tourThemed, `${steps} ${tourThemed}`);
    check('tour switch changes the feature', !on('bookmarks') && document.body.classList.contains('no-bookmarks'), JSON.stringify(prefs.features));
    el.tourNext.click(); // Done
    await new Promise((r) => setTimeout(r, 30));
    check('tour done is remembered', !el.tour.open && prefs.tourDone === true);
    setFeatures(featuresBefore);
    // Voices on this device, the About notes and the version.
    openSettings();
    await new Promise((r) => setTimeout(r, 300));
    check('voice setup lists the languages', el.setVoiceSetup.querySelectorAll('.voice-langs li').length >= 7 && el.setVoiceSetup.querySelectorAll('.voice-langs li.ok').length === 3, el.setVoiceSetup.textContent);
    check('voice credits shown', [...el.setVoiceSetup.querySelectorAll('.credits li')].some((li) => li.textContent.includes('Kokoro')), el.setVoiceSetup.textContent.slice(0, 120));
    const { BUILD_NOTES } = await buildNotesModule();
    check('build notes version is the newest', BUILD_NOTES[0].version === VERSION, `${BUILD_NOTES[0].version} ${VERSION}`);
    check('build notes shown', el.aboutVersion.textContent.includes(VERSION) && el.buildNotes.querySelectorAll('li').length >= 5, el.aboutVersion.textContent);
    // 🐞 Bug report: built locally, holds the version, no personal folder names, fits the form.
    errLog.add('test failure in /home/someone/.local/share/x');
    openBugReport();
    const rep = el.bugText.value;
    check('bug report', el.bugDialog.open && rep.includes(VERSION) && rep.includes('Mode: ') && !rep.includes('someone')
      && rep.length < FORM_LIMIT && el.bugCount.textContent.includes(String(rep.length)), rep.slice(0, 120));
    el.bugDialog.close();
    // Settings: one section at a time from the sidebar; the search finds rows in any section.
    el.setNav.querySelector('[data-sec="appearance"]').click();
    const visible = settingsPanes().filter((p) => !p.hidden).map((p) => p.dataset.sec);
    check('settings: one section at a time', visible.join() === 'appearance' && prefs.settingsSection === 'appearance', visible.join());
    // 🌐 Language: its own section, first in the list, holding the menu of the app's languages.
    const langNav = el.setNav.querySelector('[data-sec="language"]');
    langNav.click();
    check('settings: 🌐 Language section, first, with the language menu',
      sectionOffered('language') && el.setNav.querySelector('button') === langNav && !$('setUiLang').closest('.set-pane').hidden
      && $('setUiLang').options.length === Object.keys(uiLanguages()).length + 1, `${$('setUiLang').options.length}`);
    el.setSearch.value = 'pitch';
    filterSettings('pitch');
    const found = settingsPanes().filter((p) => !p.hidden).map((p) => p.dataset.sec);
    const pitchRow = el.setPitch.closest('.row');
    check('settings search finds pitch', found.join() === 'listening' && !pitchRow.classList.contains('no-match') && el.setWpm.closest('.row').classList.contains('no-match'), found.join());
    el.setSearch.value = '';
    filterSettings('');
    const wpmBefore = prefs.wpm;
    setWpm(700);
    el.settings.querySelector('[data-reset="reading"]').click();
    check('reset a section to its defaults', prefs.wpm === DEFAULTS.wpm && el.setWpm.value === String(DEFAULTS.wpm), `${prefs.wpm}`);
    setWpm(wpmBefore);
    el.settings.close();
    // The built-in voices: each language's list, each translation's starting voice, and every
    // word lighting up in order as it's read (silent in the self-test).
    const voicesBefore = { voices: prefs.voices, wordHighlight: prefs.wordHighlight };
    prefs.voices = {};
    prefs.wordHighlight = { ...prefs.wordHighlight, en: true, he: true, grc: true };
    /** Read verse 1 of `ref` and return the words that lit up, and the words expected. */
    const readVerse1 = async (ref) => {
      setMode('page');
      goTo(ref);
      openListening();
      await toggleListening(); // ▶ in the dock
      const want = bible.verseText(reader.position().b, reader.position().c, 0).split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w));
      const v1 = curVerse(0);
      const lit = [];
      // A hidden window throttles timers, so watch the changes rather than poll.
      const seen = new MutationObserver((records) => {
        for (const r of records) if (r.target.classList.contains('word-on') && v1.contains(r.target)) lit.push(r.target.textContent);
      });
      seen.observe(v1, { subtree: true, attributes: true, attributeFilter: ['class'] });
      // A clock deadline: timers in a hidden window can be slowed to one a second or less.
      const until = Date.now() + 30_000;
      while (lit.length < want.length && Date.now() < until) await new Promise((r) => setTimeout(r, 50));
      seen.disconnect();
      setListenOpen(false);
      return { lit: lit.join(' '), want: want.join(' ') };
    };
    await openPackage('lib:kjv.bsr');
    await fillVoices();
    const enIds = [...el.setVoice.options].map((o) => o.value);
    check('22 English voices (21 natural, 1 fast), KJV starts with male-british-1', enIds.length === 22 && !el.setVoice.querySelector('optgroup') && el.setVoice.value === 'male-british-1' && voiceStyle().voice === 'male-british-1', `${enIds.length} ${el.setVoice.value}`);
    const en = await readVerse1('Ps 23:1');
    check('English read word by word', en.lit === en.want, `${en.lit} / ${en.want}`);
    {
      // ⏸ stops on a word and ▶ goes on from that word; the line being read glides to mid-screen.
      setMode('page');
      goTo('Esther 8:9'); // the longest verse: many lines
      openListening();
      const v = curVerse(8);
      const words = () => [...v.querySelectorAll('.w')];
      const lit = [];
      const seen = new MutationObserver((records) => {
        for (const r of records) if (r.target.classList.contains('word-on')) lit.push(words().indexOf(r.target));
      });
      seen.observe(v, { subtree: true, attributes: true, attributeFilter: ['class'] });
      const waitFor = async (ok) => { const t = Date.now() + 30_000; while (!ok() && Date.now() < t) await new Promise((r) => setTimeout(r, 50)); };
      await toggleListening();
      await waitFor(() => lit.length && lit.at(-1) >= 30);
      // The glide, frame by frame (a hidden window, like the self-test's, gets no animation frames).
      seen.disconnect();
      for (let f = 1; f <= 90; f++) { glideTo = v.querySelector('.word-on'); glideStep(performance.now() + f * 16); }
      seen.observe(v, { subtree: true, attributes: true, attributeFilter: ['class'] });
      const litNow = v.querySelector('.word-on');
      const line = litNow ? parseFloat(getComputedStyle(litNow).lineHeight) || 30 : 30;
      const off = litNow ? Math.abs(offCentre(litNow)) : 1e9;
      check('listening: the line being read is in the middle of the screen', off < line * 1.5, `${Math.round(off)}px off, line ${line}`);
      {
        // Scrolling away while listening, ahead or back: 'stay' leaves the page there, even as the
        // voice moves on, until ⤓ Back to reading; 'return' goes back after a few seconds.
        const scroll0 = prefs.listenScroll;
        prefs.listenScroll = 'stay';
        el.page.dispatchEvent(new WheelEvent('wheel', { deltaY: -600 }));
        shiftPage(-2500); // far back
        const far = el.page.scrollTop;
        renderPage(reader.position()); // the voice moves on
        for (let f = 1; f <= 60; f++) { followLine(v.querySelector('.word-on') ?? v); glideStep(performance.now() + f * 16); }
        const stayed = Math.abs(el.page.scrollTop - far) < 2;
        renderBackToReading();
        const pill = !el.backToReading.hidden && el.backToReadingUp.hidden; // scrolled back: the reading is below
        shiftPage(5000); // now far ahead: the reading is above
        renderBackToReading();
        const pillUp = !el.backToReadingUp.hidden && el.backToReading.hidden && el.backToReadingUp.getBoundingClientRect().top < el.page.getBoundingClientRect().top + 60;
        el.backToReadingUp.click();
        for (let f = 1; f <= 90; f++) { glideTo = v.querySelector('.word-on') ?? v; glideStep(performance.now() + f * 16); }
        const back = Math.abs(offCentre(v.querySelector('.word-on') ?? v)) < 60 && el.backToReading.hidden && el.backToReadingUp.hidden;
        check('stay where I scroll: the page stays put; Back to reading at the bottom when scrolled back, at the top when ahead, and it returns', stayed && pill && pillUp && back, `${stayed} ${pill} ${pillUp} ${back}`);
        prefs.listenScroll = 'return';
        el.page.dispatchEvent(new WheelEvent('wheel', { deltaY: 600 }));
        const awayNow = scrolledAway();
        handScrollAt = performance.now() - RETURN_MS - 1; // a few seconds later
        check('scrolling away returns after a few seconds (the default)', awayNow && !scrolledAway() && el.backToReading.hidden, `${awayNow}`);
        prefs.listenScroll = scroll0;
      }
      await toggleListening(); // ⏸
      const at = narrator.resumeAt?.word;
      const stillLit = v.querySelector('.word-on');
      check('⏸ stops on a word, and it stays lit', at >= 30 && stillLit && words().indexOf(stillLit) === at, `${at} ${words().indexOf(stillLit)}`);
      lit.length = 0;
      await toggleListening(); // ▶
      await waitFor(() => lit.length >= 2);
      check('▶ goes on from that word, not the verse\'s start', lit[0] === at && lit[1] === at + 1, `${lit.slice(0, 3)} from ${at}`);
      seen.disconnect();
      setListenOpen(false);
    }
    {
      // The fast English voice reads word by word too.
      const was = chosenVoice();
      chooseVoice(FAST_VOICE);
      const fast = await readVerse1('Ps 23:1');
      check('the fast English voice reads word by word', fast.lit === fast.want, `${fast.lit} / ${fast.want}`);
      // When the natural voice can't keep up, the fast one is offered, once, and the button switches.
      chooseVoice(was);
      const offered0 = prefs.fastVoiceOffered;
      prefs.fastVoiceOffered = false;
      dispatchEvent(new Event('bsr-voice-slow'));
      const btn = el.toast.querySelector('button');
      const shown = !el.toast.hidden && /fast/i.test(el.toast.textContent) && btn;
      btn?.click();
      const switched = chosenVoice() === FAST_VOICE && el.setVoice.value === FAST_VOICE;
      chooseVoice(was);
      el.setVoice.value = was;
      dispatchEvent(new Event('bsr-voice-slow'));
      check('too slow: the fast voice is offered once, and its button switches to it', shown && switched && el.toast.hidden, `${!!shown} ${switched} ${el.toast.hidden}`);
      prefs.fastVoiceOffered = offered0;
    }
    chooseVoice('female-american-1');
    await openPackage('lib:bsb.bsr');
    const bsbVoice = voiceStyle().voice;
    await openPackage('lib:kjv.bsr');
    check('BSB starts with male-american-1; KJV keeps its choice', bsbVoice === 'male-american-1' && voiceStyle().voice === 'female-american-1', `${bsbVoice}, ${voiceStyle().voice}`);
    await openPackage('lib:wlc.bsr');
    await fillVoices();
    check('Hebrew: male-hebrew-1 at its own pace', el.setVoice.value === 'male-hebrew-1' && voiceStyle().rate === normalize(prefs).rate, `${el.setVoice.value} ${voiceStyle().rate}`);
    const he = await readVerse1('Ps 23:1');
    check('Hebrew read word by word', he.lit === he.want, `${he.lit} / ${he.want}`);
    await openPackage('lib:sblgnt.bsr');
    await fillVoices();
    check('Greek: female-greek-1', el.setVoice.value === 'female-greek-1', el.setVoice.value);
    const gr = await readVerse1('John 1:1');
    check('Greek read word by word', gr.lit === gr.want, `${gr.lit} / ${gr.want}`);
    Object.assign(prefs, voicesBefore);
    savePrefs();
    await openPackage('lib:kjv.bsr');
    setMode('rsvp');
    {
      // ⚡ Find your speed: a part plays, the question, then its speed is kept.
      const wpm0 = prefs.wpm;
      await getSpeedCheck();
      speedCheck.api.fast = 40;
      speedCheck.open();
      const btn = (t) => [...el.speedCheck.querySelectorAll('button')].find((b) => b.textContent.startsWith(t));
      btn('▶ Begin at 200').click();
      // Timers in a hidden window are slowed to about one a second: check the part starts, then skip to its question.
      const playing = !!el.speedCheck.querySelector('.sc-word') && el.speedCheck.textContent.includes('Part 1 of 7 · 200 wpm');
      speedCheck._ask(0);
      const asked = playing && !!el.speedCheck.querySelector('.sc-answers');
      const feelings = [...el.speedCheck.querySelectorAll('.sc-answers > button')].length;
      btn('🙂 Comfortable')?.click();
      btn('✓ Use 200 wpm')?.click();
      check('find your speed: read a part, say how it felt, choose its speed', feelings === 3 && asked && prefs.wpm === 200 && el.setWpm.value === '200' && el.speedCheck.textContent.includes('set to 200'), `${asked} ${feelings} ${prefs.wpm}`);
      btn('Done')?.click();
      check('find your speed closes', !el.speedCheck.open);
      speedCheck.api.fast = undefined;
      setWpm(wpm0);
    }
    let badLink = '';
    try { await native.invoke('open_external', { url: 'file:///etc/passwd' }); } catch (e) { badLink = String(e); }
    check('non-https links refused', badLink.includes('Only https'), badLink);
    // Pictures of each screen at phone size (debug builds, BSR_SNAPSHOT_DIR set), plus layout checks.
    const snap = (name, w = 393, h = 852) => native.invoke('selftest_snapshot', { name, width: w, height: h });
    if (await snap('phone-speed-read')) {
      const wide = () => document.documentElement.scrollWidth > innerWidth + 1;
      const rows = (x) => Math.round(x.getBoundingClientRect().height);
      check('phone: no sideways scrolling, one-row top bar', !wide() && rows(document.querySelector('.topbar')) < 64, `${document.documentElement.scrollWidth}/${innerWidth} top=${rows(document.querySelector('.topbar'))}`);
      setMode('page');
      goTo('John 3:16');
      await snap('phone-book-rest');
      fitBars();
      const cut = [...document.querySelectorAll('.topbar, .navbar, .topbar button, .modes button')]
        .filter((x) => x.offsetParent && x.scrollWidth > x.clientWidth + 1).map((x) => x.id || x.className);
      check('phone: Book Mode at rest has no bottom bar, nothing in the top rows cut off', !wide() && el.controls.hidden && !cut.length, `${document.documentElement.scrollWidth}/${innerWidth} cut: ${cut.join(', ')}`);
      openListening();
      await snap('phone-book-dock');
      check('phone: the dock fits', !wide() && rows(el.controls) < 200, `dock=${rows(el.controls)}`);
      setListenOpen(false);
      openRefPicker();
      await snap('phone-picker-books');
      showRefChapters(reader.position().b);
      await snap('phone-picker-chapters');
      el.refDialog.close();
      el.menuDialog.showModal();
      await snap('phone-menu');
      el.menuDialog.close();
      openSearch();
      runSearch('love');
      await snap('phone-search');
      closeSearch();
      openSettings();
      await snap('phone-settings-list');
      showSettingsSection('listening');
      await snap('phone-settings-listening');
      el.setSearch.value = 'speed';
      filterSettings('speed');
      await snap('phone-settings-search');
      el.setSearch.value = '';
      filterSettings('');
      el.settings.close();
      openSettings();
      await snap('desktop-settings', 1100, 760);
      el.settings.close();
      await snap('desktop-book', 1100, 760);
      setMode('rsvp');
      await snap('desktop-speed-read', 1100, 760);
    }
  } catch (e) {
    check('exception', false, String(e?.message ?? e));
  }
  await native.invoke('selftest_report', { report: { ok: results.every((r) => r.ok), results } });
}
// SELF-TEST END (tools/build-site.py leaves the self-test out of the websites)

// ---------- Back (Android's back button and gesture) ----------
let leaveAsked = 0;

/**
 * One step back: close what's open (newest first), else return to where the last jump came from.
 * Returns false when there's nothing left, so the app may leave (a second Back within 3 s).
 */
function goBack() {
  const dialogs = [...document.querySelectorAll('dialog[open]')];
  const top = dialogs.at(-1);
  if (top === el.tour && tour?.i > 0) { tour.go(tour.i - 1); return true; }
  // Settings and the picker go up a level first.
  if (top === el.settings && el.setSearch.value) { el.setSearch.value = ''; filterSettings(''); return true; }
  if (top === el.settings && narrowScreen() && !el.settings.classList.contains('at-list')) { showSettingsSection(null); return true; }
  if (top === el.refDialog && !el.refBack.hidden) { showRefBooks(); return true; }
  if (top) { top.close(); return true; }
  if (!el.searchPanel.hidden) { closeSearch(); return true; }
  if (!el.selBar.hidden || selectMode) { setSelectMode(false); el.selBar.hidden = true; return true; }
  if (prefs.mode === 'page' && listenOpen()) { setListenOpen(false); return true; }
  while (jumps.length) {
    const p = jumps.pop();
    if (p.id !== bible?.meta.id) continue;
    move(() => reader.seek(p.b, p.c, p.v));
    return true;
  }
  if (Date.now() - leaveAsked < 3000) return false;
  leaveAsked = Date.now();
  toast(t('Press Back again to leave.'));
  return true;
}
window.__bsrBack = goBack;

/** System bar sizes in CSS px (Android, edge to edge): MainActivity.kt sends them on every change. */
function setInsets(i) {
  if (!i) return;
  for (const k of ['top', 'right', 'bottom', 'left']) if (Number.isFinite(i[k])) document.documentElement.style.setProperty(`--inset-${k}`, `${i[k]}px`);
}
window.__bsrInsets = setInsets;
native?.invoke('system_insets').then(setInsets, () => {});
native?.invoke('system_secure', { on: !!prefs.privacyScreen }).then((ok) => { privacyScreenSupported = ok === true; }, () => {});

// ---------- start ----------
Object.assign(prefs, normalize(prefs));
for (const [input, key] of [[el.setRate, 'rate'], [el.setPitch, 'pitch'], [el.listenPitch, 'pitch'], [el.setPause, 'pause']]) Object.assign(input, LIMITS[key]);
Object.assign(el.setLangRate, LANG_SPEED_LIMITS);
for (const o of el.setPreset.options) if (PRESETS[o.value]) o.textContent = PRESETS[o.value].name;
applyPrefs();
applyFeatures();
setMode(prefs.mode);
await loadVoiceInfo();
await loadLibrary();
// Settings → Library: add Bibles and voices from a file; share the app (Android).
const addons = initAddons({
  native, toast, langName,
  changed: async (r) => {
    if (r.kind === 'bible') {
      const keep = el.translation.value;
      await loadAddedBibles();
      if ([...el.translation.options].some((o) => o.value === keep)) el.translation.value = keep;
      shortTranslationLabels();
    } else {
      await fillVoices();
    }
  },
});
/** The translation menu again (after choosing languages or Bibles); stay on the current Bible if it's still there. */
async function reloadMenu() {
  const keep = el.translation.value;
  el.translation.replaceChildren();
  await loadLibrary();
  if ([...el.translation.options].some((o) => o.value === keep)) el.translation.value = keep;
  else if (el.translation.options.length) { el.translation.value = el.translation.options[0].value; await openPackage(el.translation.value); }
  shortTranslationLabels();
}
if (site) {
  $('siteBiblesRow').hidden = false;
  $('siteBiblesKept').textContent = memoryOnly
    ? t('This list is forgotten when you close this page, like your other settings.')
    : t('This list is kept and saved in your browser.');
  $('setSiteBibles').addEventListener('click', () => { el.settings.close(); openSiteBibles(); });
  $('siteBiblesSave').addEventListener('click', async (e) => {
    e.preventDefault();
    const ids = [...$('siteBibleChoices').querySelectorAll('input:checked')].map((c) => c.value);
    if (!ids.length) { toast(t('Choose at least one Bible.'), true); return; }
    prefs.siteBibles = ids;
    savePrefs();
    $('siteBiblesDialog').close();
    await reloadMenu();
  });
}
const storage = initStorage({
  // The websites' reader chooses Bibles, not languages (openSiteBibles): no language question.
  native, prefs, savePrefs, langName, toast, index: site ? [] : libraryIndex,
  // Language packs were added from beside the app: the menus and the Library list again.
  added: async () => { await addons.refresh(); await loadAddedBibles(); await fillVoices(); shortTranslationLabels(); },
  // The menu again with only the chosen languages.
  reload: reloadMenu,
});
/** The website's reader, opened from a site page (read/?lang=fr): the best Bible for the page's
 * language, unless the last one read is already in that language. Never the Hebrew or Greek texts
 * when the language has a translation. null in the app, or when the link names no language. */
function siteStart() {
  if (native) return null;
  const lang = new URLSearchParams(location.search).get('lang');
  if (!lang) return null;
  const pkgOf = (value) => libraryIndex.find((p) => `lib:${p.file}` === value);
  if (pkgOf(prefs.lastPackage)?.lang === lang && sources.has(prefs.lastPackage)) return prefs.lastPackage;
  const best = libraryIndex.find((p) => p.id === START_BIBLE[lang]) ?? libraryIndex.find((p) => p.lang === lang);
  const value = best && `lib:${best.file}`;
  return value && sources.has(value) ? value : null;
}
if (el.translation.options.length === 0) {
  el.status.textContent = t('No translations installed. Use “Open file…” to load a .bsr package.');
} else {
  // A reader page can name the Bible a first visit opens (<meta name="bsr-start" content="web">: the
  // testers' site, tools/build-testers-reader.py).
  // Then the English start Bible (START_BIBLE.en, the WEB) where this copy has it; else the menu's first.
  const first = native ? null : document.querySelector('meta[name="bsr-start"]')?.content;
  const valueOf = (id) => { const p = libraryIndex.find((q) => q.id === id); return p && `lib:${p.file}`; };
  const firstValue = valueOf(first);
  const englishValue = valueOf(START_BIBLE.en);
  const start = siteStart() ?? (sources.has(prefs.lastPackage) ? prefs.lastPackage
    : sources.has(firstValue) ? firstValue : sources.has(englishValue) ? englishValue : el.translation.options[0].value);
  if (languageOf(start)) showLanguage(languageOf(start));
  el.translation.value = start;
  await openPackage(start);
}
if (native && await native.invoke('selftest_mode').catch(() => false)) await selfTest();
else if (await storage.askAtStart()) $('langDialog').addEventListener('close', () => { if (!prefs.tourDone) openTour(); }, { once: true });
else if (!prefs.tourDone) openTour();
else if (personalLocked()) toast(`🔒 ${t('Your notes and bookmarks are locked.')}`, false, { label: t('Unlock'), fn: askUnlock });
warmVoiceSoon();
if (memoryOnly) toast(t('Nothing is saved on this device: notes, bookmarks and settings are erased when you close this page.'), false, { label: t('OK'), fn: () => {} }, 12000);
