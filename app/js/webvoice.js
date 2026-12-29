// The app's voices on the websites (not in the app, which has its own): the same speech
// interface as nativeEngine (speech.js), made in a worker (webvoice-worker.js) and played with the
// Web Audio API. It follows the app's voices.rs: a verse is spoken piece by piece, the next piece
// is made while one plays, and the following verses' pieces are made ahead (up to AHEAD_SECS).
//
// The voice files are downloaded from the website (English about 100 MB, Hebrew or Greek about
// 65 MB each) and checked. On the regular website they're kept in the browser's cache; on the onion
// and I2P sites (persist: false) nothing is kept, so they're downloaded again each visit. What is
// read is never sent anywhere.
import { t } from './i18n.js';

const LANGS = [['en', 'English'], ['he', 'Hebrew'], ['grc', 'Greek'], ['ar', 'Arabic'], ['fa', 'Persian'], ['fr', 'French'], ['ko', 'Korean']];

/** The voice language for a text language (speech.rs voice_lang). */
export function voiceLang(lang) {
  if (['hbo', 'arc', 'he'].includes(lang)) return 'he';
  if (['grc', 'el'].includes(lang)) return 'grc';
  if (lang.startsWith('en')) return 'en';
  return lang;
}

const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
/** How much of the following verses to have ready while one is read (seconds of sound). */
const AHEAD_SECS = 20;

/**
 * @param {string} base  where the voices are, e.g. new URL('webvoice/', location.href).href
 * @param {{progress?(what:string, done:number, total:number):void, persist?:boolean}} hooks
 *   persist false: keep nothing on the device (the onion and I2P sites).
 */
export function webEngine(base, hooks = {}) {
  const persist = hooks.persist !== false;
  let worker = null;
  let ready = null;
  let manifest = null;
  let seq = 0;
  const waiting = new Map();
  let ctx = null;
  /** The verse being read: {id, cancel(), done} */
  let current = null;
  let speakId = 0;
  /** Pieces of the following verses, made (or being made) ahead: key → Promise<spoken|null>. */
  const madeAhead = new Map();
  /** Voice files from a settings file, waiting for the engine to start (the onion and I2P sites). */
  let pendingFiles = null;

  function ask(msg, transfer = []) {
    const id = ++seq;
    return new Promise((resolve, reject) => {
      waiting.set(id, { resolve, reject });
      worker.postMessage({ ...msg, id }, transfer);
    });
  }

  /** voices.json alone (a small file): enough for the voice lists, defaults and credits. The engine
   *  (worker, 2.6 MB wasm) starts only when a voice is needed (efficiency audit 2026-12-28). */
  let manifestReady = null;
  let engineUp = false; // the worker has finished init
  function loadManifest() {
    manifestReady ??= fetch(new URL('voices.json', base), persist ? {} : { cache: 'no-store' })
      .then((r) => r.json()).then((m) => (manifest = m));
    manifestReady.catch(() => { manifestReady = null; });
    return manifestReady;
  }

  function start() {
    ready ??= (async () => {
      worker = new Worker(new URL('webvoice-worker.js', import.meta.url), { type: 'module' });
      worker.onmessage = ({ data: m }) => {
        if (m.op === 'progress') { hooks.progress?.(m.what, m.done, m.total); return; }
        const w = waiting.get(m.id);
        if (!w) return;
        waiting.delete(m.id);
        if (m.ok) w.resolve(m.result); else w.reject(new Error(m.error));
      };
      worker.onerror = (e) => { for (const w of waiting.values()) w.reject(new Error(e.message || t('The voice engine stopped.'))); waiting.clear(); };
      await Promise.all([loadManifest(), ask({ op: 'init', base, persist })]);
      engineUp = true;
      if (pendingFiles) { const list = pendingFiles; pendingFiles = null; await ask({ op: 'import', list }); }
      return manifest;
    })();
    ready.catch(() => { ready = null; engineUp = false; worker?.terminate(); worker = null; });
    return ready;
  }

  function list(lang) {
    const vl = voiceLang(lang);
    const pick = (p) => ({ id: p.id, name: p.name });
    if (vl === 'en') return (manifest?.english?.presets ?? []).map(pick);
    return (manifest?.piper ?? []).filter((p) => p.lang === vl).map(pick);
  }

  /** What `voice` means for `lang` (voices.rs engine): an unknown id gets the language's default. */
  function engineFor(voice, lang) {
    const vl = voiceLang(lang);
    const known = list(lang).some((v) => v.id === voice);
    const id = known ? voice : manifest.defaults?.[vl];
    if (!id) throw new Error(t('There\'s no voice for this language yet.'));
    if (vl === 'en') {
      const p = manifest.english.presets.find((x) => x.id === id);
      if (!p) throw new Error('Unknown voice.');
      return { kind: 'kokoro', recipe: p.recipe ?? '', pitch: p.pitch ?? 1, speed: p.speed ?? 1, british: (p.recipe ?? '').trimStart().startsWith('b') };
    }
    const p = manifest.piper.find((x) => x.id === id);
    if (!p) throw new Error('Unknown voice.');
    return { kind: 'piper', voice: id, lengthScale: p.lengthScale ?? 1, lang: vl };
  }

  function audio() {
    ctx ??= new AudioContext();
    if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    return ctx;
  }

  return {
    name: 'web',
    async check(lang) {
      try { await start(); } catch (e) { return { ok: false, reason: t('Couldn\'t start the voices: {reason}', { reason: e.message }) }; }
      return list(lang).length ? { ok: true, engine: 'built-in voices', lang: voiceLang(lang) }
        : { ok: false, reason: t('There\'s no voice for this language yet.') };
    },
    async voices(lang) {
      try { await loadManifest(); } catch { return []; }
      return list(lang);
    },
    async setup() {
      await loadManifest();
      return {
        langs: LANGS.map(([lang, name]) => ({ lang, name, ok: list(lang).length > 0 })),
        defaults: manifest.defaults,
        credits: manifest.credits,
      };
    },
    /** Read one verse aloud; resolves when it has been read (or stopped). */
    async speak(text, { lang, rate = 1, pitch = 1, voice = '', next = '', ahead = null, onWords } = {}) {
      // Start the sound now, while this is still the tap that asked for it (browsers require it).
      const ac = audio();
      // Registered at once, so a stop() pressed while this verse is still being prepared stops it.
      const id = ++speakId;
      current?.cancel();
      let cancelled = false;
      const sources = [];
      const timers = [];
      let finish;
      const done = new Promise((r) => { finish = r; });
      const me = {
        id,
        cancel(all = false) {
          if (cancelled) return;
          cancelled = true;
          // The pieces still waiting in the worker aren't made (nor, on stop(), the next verse's).
          worker?.postMessage({ op: 'cancel', upTo: id, all });
          for (const s of sources) { try { s.stop(); } catch { /* not started */ } }
          for (const t of timers) clearTimeout(t);
          finish();
        },
      };
      current = me;
      // Until this verse is read or stopped, whichever comes first.
      const unlessStopped = (p) => Promise.race([p, done.then(() => null)]);
      await unlessStopped(start());
      if (cancelled) return;
      const e = engineFor(voice, lang);
      const vl = voiceLang(lang);
      let p, eng;
      if (e.kind === 'kokoro') {
        p = clamp(e.pitch * pitch, 0.8, 1.25);
        // A higher pitch is played faster, so make it slower to keep the pace.
        eng = { ...e, speed: clamp(rate * e.speed / p, 0.5, 2) };
      } else {
        p = clamp(pitch, 0.8, 1.25);
        eng = { ...e, lengthScale: clamp(e.lengthScale * p / rate, 0.3, 4) };
      }
      const key = JSON.stringify([eng, p]);
      const pieces = await unlessStopped(ask({ op: 'pieces', lang: vl, text }));
      if (cancelled) return;
      const following = (ahead ?? (next ? [next] : [])).slice(0, 50);
      // Nothing made ahead for this verse (▶, a jump, other settings): what's kept is useless.
      if (!madeAhead.has(key + (pieces[0]?.say ?? ''))) madeAhead.clear();
      const make = async (piece, isAhead = false) => {
        const k = key + piece.say;
        if (!isAhead && madeAhead.has(k)) {
          const s = await madeAhead.get(k);
          madeAhead.delete(k);
          if (s) return s;
        }
        const r = await ask({ op: 'make', job: id, ahead: isAhead, engine: eng, piece });
        if (r.skipped) return null;
        const { samples, sampleRate } = r;
        const playRate = Math.round(sampleRate * p);
        const ms = Math.floor(samples.length * 1000 / Math.max(1, playRate));
        const times = await ask({ op: 'times', ms, words: piece.words });
        return { samples, playRate, times };
      };
      // Play each piece as soon as it's made, right after the one before.
      let at = 0;
      let made = make(pieces[0] ?? { say: '', words: [] });
      made.catch(() => {}); // a stopped verse's piece may fail unseen
      try {
        for (let n = 0; n < pieces.length && !cancelled; n++) {
          const spoken = await unlessStopped(made);
          if (cancelled || !spoken) break;
          if (n + 1 < pieces.length) { made = make(pieces[n + 1]); made.catch(() => {}); }
          const pause = Math.floor(spoken.playRate * pieces[n].pause);
          const total = spoken.samples.length + pause;
          if (total > 0) {
            const buf = ac.createBuffer(1, total, spoken.playRate);
            buf.copyToChannel(spoken.samples, 0);
            const src = ac.createBufferSource();
            src.buffer = buf;
            src.connect(ac.destination);
            at = Math.max(at, ac.currentTime + 0.05);
            src.start(at);
            sources.push(src);
            const startsIn = (at - ac.currentTime) * 1000;
            timers.push(setTimeout(() => { if (!cancelled) onWords?.(spoken.times); }, Math.max(0, startsIn)));
            at += buf.duration;
          }
        }
        // Make the following verses' pieces while this one finishes playing, until there's
        // enough ready, or the next verse (or a stop) takes over.
        if (!cancelled && following.length) {
          (async () => {
            let secs = 0;
            for (const text of following) {
              const ps = await ask({ op: 'pieces', lang: vl, text });
              for (const pc of ps) {
                if (secs >= AHEAD_SECS || speakId !== id) return;
                const k = key + pc.say;
                if (!madeAhead.has(k)) madeAhead.set(k, make(pc, true).catch(() => null));
                const s = await madeAhead.get(k);
                if (!s) return; // stopped
                secs += s.samples.length / s.playRate;
              }
            }
          })().catch(() => {});
        }
        if (!cancelled) timers.push(setTimeout(() => me.cancel(), Math.max(0, (at - ac.currentTime) * 1000)));
      } catch (err) {
        me.cancel();
        if (current === me) current = null;
        throw err;
      }
      await done;
      if (current === me) current = null;
    },
    /** Call from the tap that starts listening: browsers only allow sound to start from a tap. */
    unlock() { audio(); },
    /** Stop what was started before this call. */
    async stop() {
      const upTo = speakId;
      if (current && current.id <= upTo) current.cancel(true);
      else worker?.postMessage({ op: 'cancel', upTo, all: true });
    },
    /**
     * Get a voice ready ahead of ▶. The regular website: only if its files are already kept in
     * this browser, so it never starts a download. The onion and I2P sites keep nothing, so there
     * it's only with `download` (voicesOptIn passes it once the reader has agreed). true = ready.
     */
    async warm(lang, voice = '', { download = false } = {}) {
      if (!persist && !download) return false;
      try {
        if (!download) {
          // Cheap check first: no voice kept at all → don't even start the engine.
          const c = await caches.open('bsr-voices-v1');
          if (!(await c.keys()).length) return false;
        }
        await start();
        const e = engineFor(voice, lang);
        const vl = voiceLang(lang);
        if (!download && !(await ask({ op: 'kept', lang: vl, voice: e.voice }))) return false;
        const eng = e.kind === 'kokoro' ? { ...e, speed: clamp(e.speed, 0.5, 2) } : e;
        return await ask({ op: 'warm', lang: vl, engine: eng });
      } catch { return false; }
    },
    /** The onion and I2P sites: the voice files got this visit, to save with the settings ([] if none). */
    async savedVoice() {
      if (persist || !worker) return [];
      try { await ready; return await ask({ op: 'export' }); } catch { return []; }
    },
    /** The onion and I2P sites: voice files from a settings file. Kept in memory until the engine
     *  starts (after the reader agrees), then each is checked against this website's own list. */
    async loadVoice(list) {
      if (persist || !Array.isArray(list) || !list.length) return;
      if (worker && engineUp) await ask({ op: 'import', list });
      else pendingFiles = [...(pendingFiles ?? []), ...list];
    },
    /** Download and load a language's voice in advance (Settings: "Get the voices"). */
    async preload(lang, voice = '') {
      await start();
      const e = engineFor(voice, lang);
      return ask({ op: 'load', lang: voiceLang(lang), voice: e.voice });
    },
  };
}
