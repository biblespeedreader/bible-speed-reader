// Audio narration for Book Mode (🔊 Listen): reads the text aloud verse by verse through a speech engine.
// UI-agnostic and engine-agnostic (see speech.js), so it can be tested with a fake engine.
//
// The position lives outside (in the Reader), reached through hooks.position()/seek(): the Book Mode
// highlight, saved position and verse navigation all keep working unchanged while it speaks.

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const IS_WORD = /[\p{L}\p{N}]/u;

/**
 * The verse from its word number `k` on (words: whitespace-separated pieces with a letter or digit,
 * numbered from 0, as on the page and in the voices), or null if it has no such word.
 */
export function fromWord(text, k) {
  let n = 0;
  for (const m of text.matchAll(/\S+/gu)) {
    if (!IS_WORD.test(m[0])) continue;
    if (n === k) return text.slice(m.index);
    n++;
  }
  return null;
}

export class Narrator {
  /**
   * @param {import('./bible.js').Bible} bible
   * @param {{speak(text:string, o:{lang:string, rate:number}):Promise<void>, stop():void|Promise<void>}} engine
   * @param {{position():{b:number,c:number,v:number}, seek(b:number,c:number,v:number):void,
   *          onState?:Function, onLoop?:Function, onEnd?:Function, onError?:Function, sleep?:Function}} hooks
   */
  constructor(bible, engine, hooks, options = {}) {
    this.bible = bible;
    this.engine = engine;
    this.hooks = hooks;
    this.rate = options.rate ?? 1;
    this.pitch = options.pitch ?? 1;
    /** Seconds of silence between verses (options.pause). */
    this.verseGap = options.pause ?? 0;
    /** Voice id for this text's language ("" = default). */
    this.voice = options.voice ?? '';
    /** Language to speak in when it differs from the text's: Greek read with a modern Greek voice ("el"). */
    this.voiceLang = options.lang ?? '';
    this.playing = false;
    /** Memorization loop: {b, c, from, to, times, rep} — same shape as Reader.loop. */
    this.loop = null;
    this._gen = 0;
    this._sleep = hooks.sleep ?? sleep;
    this._now = hooks.now ?? (() => performance.now());
    /** The words being heard: {b, c, v, start, times: [[ms, word number], …]} (voices that time words). */
    this._heard = null;
    /** Where ⏸ stopped: {b, c, v, word}. ▶ goes on from that word rather than the verse's start. */
    this.resumeAt = null;
  }

  get lang() { return this.voiceLang || this.bible.meta.lang || 'en'; }

  play() {
    if (this.playing) return;
    this.playing = true;
    this.hooks.onState?.({ playing: true });
    this._run(++this._gen);
  }

  pause() {
    if (!this.playing) return;
    this.resumeAt = this._wordNow();
    this.playing = false;
    this._gen++;
    this._stopEngine();
    this.hooks.onState?.({ playing: false });
  }

  toggle() { this.playing ? this.pause() : this.play(); }

  /** After the reader moved (verse tapped, arrows): start speaking from the new verse. */
  restart() {
    this.resumeAt = null;
    this._again();
  }

  /** The word being said now ({b, c, v, word}), if the voice times its words. */
  _wordNow() {
    const h = this._heard;
    const p = this.hooks.position();
    if (!h || !h.times.length || h.b !== p.b || h.c !== p.c || h.v !== p.v) return null;
    const t = this._now() - h.start;
    let word = h.times[0][1];
    for (const [ms, i] of h.times) if (ms <= t) word = i;
    return { b: p.b, c: p.c, v: p.v, word };
  }

  /** Speak again from where we are (the word set in resumeAt, or the verse's start). */
  _again() {
    if (!this.playing) { this._checkLoopPosition(); return; }
    this._gen++;
    this._stopEngine();
    this._run(this._gen);
  }

  setRate(rate) { this.setStyle({ rate }); }

  /** Change any of {rate, pitch, pause, voice}; takes effect from the current verse. */
  setStyle(style) {
    for (const k of ['rate', 'pitch', 'voice']) if (style[k] !== undefined) this[k] = style[k];
    if (style.pause !== undefined) this.verseGap = style.pause;
    if (style.lang !== undefined) this.voiceLang = style.lang;
    // Heard straight away, from the word being said (and kept for ▶ when paused).
    if (this.playing) this.resumeAt = this._wordNow();
    this._again();
  }

  /** Repeat verses from..to of the current chapter `times` times (null ends the loop). */
  setLoop(loop) {
    if (!loop) { this._endLoop(false); return; }
    const { b, c } = this.hooks.position();
    const n = this.bible.verseCount(b, c);
    const from = Math.max(0, Math.min(loop.from, n - 1));
    const to = Math.max(from, Math.min(loop.to ?? from, n - 1));
    const times = Math.max(1, Math.min(999, Math.floor(loop.times) || 1));
    this.loop = { b, c, from, to, times, rep: 0 };
    this.resumeAt = null;
    this.hooks.seek(b, c, from);
    this.hooks.onLoop?.({ ...this.loop });
  }

  _endLoop(completed) {
    if (!this.loop) return;
    const l = this.loop;
    this.loop = null;
    this.hooks.onLoop?.(null, { ...l, completed });
  }

  _checkLoopPosition() {
    const l = this.loop;
    if (!l) return;
    const { b, c, v } = this.hooks.position();
    if (b !== l.b || c !== l.c || v < l.from || v > l.to) this._endLoop(false);
  }

  _stopEngine() {
    try { Promise.resolve(this.engine.stop()).catch(() => {}); } catch { /* already stopped */ }
  }

  async _run(gen) {
    const live = () => gen === this._gen;
    try {
      this._checkLoopPosition();
      for (;;) {
        const { b, c, v } = this.hooks.position();
        let text = this.bible.verseText(b, c, v);
        // Paused mid-verse: go on from the word it stopped on (numbered as in the whole verse).
        const r = this.resumeAt;
        this.resumeAt = null;
        let first = 0;
        const rest = r && r.b === b && r.c === c && r.v === v && r.word > 0 ? fromWord(text, r.word) : null;
        if (rest) { text = rest; first = r.word; }
        // onWords: [[ms, word number], …] as each part's sound starts (voices that report word timing).
        const onWords = (times) => {
          if (!live()) return;
          const t = first ? times.map(([ms, i]) => [ms, i + first]) : times;
          this._heard = { b, c, v, start: this._now(), times: t };
          this.hooks.onWords?.({ b, c, v }, t);
        };
        // What comes next, so voices that take a moment can prepare it meanwhile.
        const ahead = this._ahead(b, c, v);
        if (text.trim()) await this.engine.speak(text, { lang: this.lang, rate: this.rate, pitch: this.pitch, voice: this.voice, next: ahead[0] ?? '', ahead, onWords });
        if (!live()) return;
        this._heard = null; // said in full: a pause from here starts the next verse

        const l = this.loop;
        if (l && l.b === b && l.c === c && v === l.to) {
          l.rep += 1;
          if (l.rep >= l.times) {
            this._endLoop(true);
            this.hooks.seek(b, c, l.from);
            return this._finish();
          }
          this.hooks.onLoop?.({ ...l });
          await this._sleep(Math.max(900, this._gap())); // a breath between repetitions
          if (!live()) return;
          this.hooks.seek(b, c, l.from);
          continue;
        }

        if (v + 1 < this.bible.verseCount(b, c)) {
          if (this.verseGap > 0) {
            await this._sleep(this._gap());
            if (!live()) return;
          }
          this.hooks.seek(b, c, v + 1);
          continue;
        }
        const next = this.bible.stepChapter(b, c, 1);
        if (!next) { this._finish(); this.hooks.onEnd?.(); return; }
        this.hooks.seek(next.b, next.c, 0);
        await this._sleep(Math.max(1200, this._gap() * 1.5));
        if (!live()) return;
      }
    } catch (e) {
      if (!live()) return;
      this._finish();
      this.hooks.onError?.(e);
    }
  }

  _gap() { return Math.round(this.verseGap * 1000); }

  /** The verses after b c v (into the next chapter), up to about a minute of reading. */
  _ahead(b, c, v) {
    const out = [];
    let chars = 0;
    for (let at = { b, c }, i = v + 1; out.length < 12 && chars < 1200;) {
      if (i >= this.bible.verseCount(at.b, at.c)) {
        at = this.bible.stepChapter(at.b, at.c, 1);
        if (!at) break;
        i = 0;
        continue;
      }
      const t = this.bible.verseText(at.b, at.c, i++);
      if (t.trim()) { out.push(t); chars += t.length; }
    }
    return out;
  }

  _finish() {
    this._gen++;
    this.playing = false;
    this.hooks.onState?.({ playing: false });
  }
}
