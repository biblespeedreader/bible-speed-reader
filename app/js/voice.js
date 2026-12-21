// Voice style for audio mode: speed, pitch and the pause between verses, plus named presets.
// Engine-independent: every engine (browser, Linux, Android) understands rate and pitch, and the
// pauses are timed by the Narrator. Kept separate so finer controls can be added in one place.

/** Allowed ranges. rate/pitch: 1 = the voice's normal; pause: seconds between verses. */
export const LIMITS = {
  rate: { min: 0.5, max: 2, step: 0.05 },
  pitch: { min: 0.7, max: 1.3, step: 0.01 },
  pause: { min: 0, max: 4, step: 0.1 },
};

export const PRESETS = {
  natural: { name: 'Natural', rate: 1, pitch: 1, pause: 0.3 },
  calm: { name: 'Calm', rate: 0.85, pitch: 0.92, pause: 1 },
};
export const DEFAULT_PRESET = 'natural';

const clamp = (v, { min, max }, fallback) => {
  if (v == null || v === '') return fallback;
  const n = Number(v);
  return Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : fallback;
};

/** A valid style from anything (stored prefs, slider values): {rate, pitch, pause}. */
export function normalize(s = {}) {
  const d = PRESETS[DEFAULT_PRESET];
  return {
    rate: clamp(s.rate, LIMITS.rate, d.rate),
    pitch: clamp(s.pitch, LIMITS.pitch, d.pitch),
    pause: clamp(s.pause, LIMITS.pause, d.pause),
  };
}

/** The preset these values match, or 'custom'. */
export function presetOf(s) {
  const n = normalize(s);
  const near = (a, b, step) => Math.abs(a - b) < step / 2;
  for (const [key, p] of Object.entries(PRESETS)) {
    if (near(n.rate, p.rate, LIMITS.rate.step) && near(n.pitch, p.pitch, LIMITS.pitch.step) && near(n.pause, p.pause, LIMITS.pause.step)) return key;
  }
  return 'custom';
}

/** The values of a preset: {rate, pitch, pause}. */
export function presetValues(key) {
  const { rate, pitch, pause } = PRESETS[key] ?? PRESETS[DEFAULT_PRESET];
  return { rate, pitch, pause };
}

/** "0.85× · pitch 92% · 1.0 s" — for labels. */
export function describe(s) {
  const n = normalize(s);
  return `${n.rate.toFixed(2)}× · pitch ${Math.round(n.pitch * 100)}% · ${n.pause.toFixed(1)} s`;
}

// ---------- per language ----------

/**
 * A factor on the voice speed per text language, which the reader can change in Settings →
 * Listening. All start at 1: the Hebrew voice is already set slower (voices/voices.json).
 */
export const LANG_SPEED = {};
export const LANG_SPEED_LIMITS = { min: 0.5, max: 1.25, step: 0.05 };

/** The speed factor for a text language, from the stored {lang: factor} (bad values → default). */
export function langSpeed(stored, lang) {
  const d = LANG_SPEED[lang] ?? 1;
  return clamp(stored?.[lang], LANG_SPEED_LIMITS, d);
}

/** The rate actually spoken: the voice speed times the language's factor (never below 0.4). */
export const spokenRate = (rate, factor) => Math.max(0.4, Math.round(rate * factor * 100) / 100);

/** Highlight each word as it's read? On by default for Hebrew and Greek, where it's easy to lose your place. */
export const wordHighlightDefault = (lang) => lang !== 'en';
