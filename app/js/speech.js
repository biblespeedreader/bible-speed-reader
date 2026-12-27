// Reading aloud with the app's own built-in voices (Rust: voices.rs). Each call speaks one verse
// and resolves when it has been read.
// Interface: check(lang) → {ok, engine?, reason?}; voices(lang) → [{id, name}];
// setup() → {langs, defaults, credits}; speak(text, {lang, rate, pitch, voice, next, onWords}); stop().
//
// Privacy rule: no system or browser speech service is ever used (not Google's, not the
// browser's Web Speech API, which can send the text to a server). In a plain browser there's no
// reading aloud at all.

import { uiLang } from './i18n.js';

const LANG_NAMES = { en: 'English', am: 'Amharic', grc: 'Greek', el: 'Greek', he: 'Hebrew', hbo: 'Hebrew', ar: 'Arabic', fa: 'Persian', fr: 'French', ko: 'Korean', es: 'Spanish', zh: 'Chinese', ru: 'Russian', uk: 'Ukrainian', sr: 'Serbian', cs: 'Czech', de: 'German', pl: 'Polish', sk: 'Slovak', hr: 'Croatian', pt: 'Portuguese', hi: 'Hindi', sw: 'Swahili', id: 'Indonesian', tl: 'Tagalog', vi: 'Vietnamese', it: 'Italian', bn: 'Bengali', yo: 'Yoruba', ig: 'Igbo', ha: 'Hausa', ny: 'Chichewa', sn: 'Shona', ln: 'Lingala', so: 'Somali', ta: 'Tamil', te: 'Telugu', ml: 'Malayalam', mr: 'Marathi', gu: 'Gujarati', pa: 'Punjabi', kn: 'Kannada', or: 'Odia', ur: 'Urdu', my: 'Burmese', nl: 'Dutch', ht: 'Haitian Creole', ne: 'Nepali', ckb: 'Sorani Kurdish', th: 'Thai', tr: 'Turkish', hu: 'Hungarian', da: 'Danish', ja: 'Japanese', sv: 'Swedish', fi: 'Finnish', la: 'Latin', eo: 'Esperanto', ceb: 'Cebuano', om: 'Oromo', gmv: 'Gamo', gof: 'Gofa', dwr: 'Dawro', et: 'Estonian', cop: 'Coptic' };
/** A language's name, in the app's own language (English names as before; others from the system's list). */
/** A language's own name with its English name after it: "Deutsch (German)". English stays "English". */
export function withEnglishName(lang, own) {
  const en = LANG_NAMES[lang];
  const plain = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase(); // Yorùbá = Yoruba
  return en && plain(en) !== plain(own) ? `${own} (${en})` : own;
}

export function langName(lang) {
  const ui = uiLang();
  if (ui !== 'en') {
    try {
      const name = new Intl.DisplayNames([ui], { type: 'language' }).of(lang === 'grc' ? 'el' : lang === 'hbo' ? 'he' : lang);
      if (name && name !== lang) return name;
    } catch { /* an old browser, or an unknown code: the English name */ }
  }
  return LANG_NAMES[lang] ?? lang;
}

/** The app's speech engine: its built-in voices, through Tauri's IPC. */
export function nativeEngine(native) {
  let id = 0;
  return {
    name: 'native',
    check: (lang) => native.invoke('speech_check', { lang }),
    voices: (lang) => native.invoke('speech_voices', { lang }).catch(() => []),
    setup: () => native.invoke('speech_setup'),
    speak: (text, { lang, rate, pitch = 1, voice = '', next = '', ahead, onWords }) => {
      // The voices say when each word starts ({words: [[ms, word number], …]}).
      // `ahead`: the following verses (or `next`, just one), prepared while this one plays.
      const onEvent = new native.Channel();
      onEvent.onmessage = (m) => {
        if (Array.isArray(m?.words)) onWords?.(m.words);
        // The natural English voice can't keep up on this device (main.js offers the fast one).
        if (m?.slow) globalThis.dispatchEvent?.(new Event('bsr-voice-slow'));
      };
      return native.invoke('speak', { id: ++id, text, lang, rate, pitch, voice, next: next || null, ahead: ahead ?? null, onEvent });
    },
    // Load a language's voice in the background, so Listen starts sooner.
    warm: (lang, voice = '') => native.invoke('speech_warm', { lang, voice }).catch(() => {}),
    // Only stops what was started before this call, so a quick stop-then-speak can't cut off the new one.
    stop: () => native.invoke('speech_stop', { upTo: id }),
  };
}
