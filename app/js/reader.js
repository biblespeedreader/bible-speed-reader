// Playback engine: walks the word stream chapter by chapter and drives a timer.
// UI-agnostic — reports through callbacks so any front end (web, Tauri, mobile) can render it.
import { wordDuration, DEFAULT_TIMING } from './rsvp.js';

export class Reader {
  /**
   * @param {import('./bible.js').Bible} bible
   * @param {{onWord?:Function, onState?:Function, onEnd?:Function, onLoop?:Function}} hooks
   */
  constructor(bible, hooks = {}, timing = {}) {
    this.bible = bible;
    this.hooks = hooks;
    this.timing = { ...DEFAULT_TIMING, chapterPauseFactor: 4, ...timing };
    this.b = 0; this.c = 0; this.i = 0;
    this.playing = false;
    /** Memorization loop: {b, c, from, to, times, rep} (0-based verses, rep = finished passes). */
    this.loop = null;
    this._timer = null;
    this._setTimeout = hooks.setTimeout ?? ((fn, ms) => setTimeout(fn, ms));
    this._clearTimeout = hooks.clearTimeout ?? ((t) => clearTimeout(t));
  }

  get words() { return this.bible.chapterWords(this.b, this.c); }
  get current() { return this.words[this.i] ?? null; }

  position() {
    const t = this.current;
    return { b: this.b, c: this.c, v: t ? t.v : 0, i: this.i, total: this.words.length };
  }

  setTiming(patch) { Object.assign(this.timing, patch); }

  /**
   * Repeat verses `from`..`to` of the current chapter `times` times, then pause.
   * Moving outside the range (or calling setLoop(null)) ends the loop.
   */
  setLoop(loop) {
    if (!loop) { this._endLoop(false); return; }
    const n = this.bible.verseCount(this.b, this.c);
    const from = Math.max(0, Math.min(loop.from, n - 1));
    const to = Math.max(from, Math.min(loop.to ?? from, n - 1));
    const times = Math.max(1, Math.min(999, Math.floor(loop.times) || 1));
    this.loop = { b: this.b, c: this.c, from, to, times, rep: 0 };
    this.i = this.bible.wordIndexOfVerse(this.b, this.c, from);
    this.hooks.onLoop?.({ ...this.loop });
    this._reschedule();
  }

  _endLoop(completed) {
    if (!this.loop) return;
    const l = this.loop;
    this.loop = null;
    this.hooks.onLoop?.(null, { ...l, completed });
  }

  _inLoop(b, c, v) {
    const l = this.loop;
    return l && l.b === b && l.c === c && v >= l.from && v <= l.to;
  }

  /** Jump to a 0-based book/chapter/verse (clamped). Keeps play state. */
  seek(b, c = 0, v = 0) {
    const p = this.bible.clamp(b, c, v);
    if (this.loop && !this._inLoop(p.b, p.c, p.v)) this._endLoop(false);
    this.b = p.b; this.c = p.c;
    this.i = this.bible.wordIndexOfVerse(p.b, p.c, p.v);
    this._reschedule();
  }

  /** Jump to word index `i` within the current chapter. */
  seekWord(i) {
    this.i = Math.min(Math.max(0, i), Math.max(0, this.words.length - 1));
    this._reschedule();
  }

  /** Move to the start of the next/previous verse. Back from mid-verse restarts the verse. */
  stepVerse(dir) {
    const cur = this.current;
    if (!cur) return;
    let v = cur.v + dir;
    if (dir < 0) {
      const start = this.bible.wordIndexOfVerse(this.b, this.c, cur.v);
      if (this.i > start) v = cur.v; // restart current verse first
    }
    if (v < 0) {
      const prev = this.bible.stepChapter(this.b, this.c, -1);
      if (!prev) return this.seek(this.b, this.c, 0);
      return this.seek(prev.b, prev.c, this.bible.verseCount(prev.b, prev.c) - 1);
    }
    if (v >= this.bible.verseCount(this.b, this.c)) return this.stepChapter(1);
    this.seek(this.b, this.c, v);
  }

  stepChapter(dir) {
    const n = this.bible.stepChapter(this.b, this.c, dir);
    if (n) this.seek(n.b, n.c, 0);
  }

  play() {
    if (this.playing) return;
    this.playing = true;
    this._emitState();
    this._show(false);
  }

  pause() {
    if (!this.playing) return;
    this.playing = false;
    this._clear();
    this._emitState();
  }

  toggle() { this.playing ? this.pause() : this.play(); }

  /** Render current word now; if playing, schedule the next one. */
  _show(chapterStart) {
    const t = this.current;
    if (!t) return;
    this.hooks.onWord?.(t, this.position());
    if (!this.playing) return;
    let ms = wordDuration(t.w, this.timing, t.last);
    if (chapterStart) ms = Math.max(ms, (60000 / this.timing.wpm) * this.timing.chapterPauseFactor);
    this._clear();
    this._timer = this._setTimeout(() => this._advance(), ms);
  }

  _advance() {
    this._timer = null;
    const l = this.loop;
    const t = this.current;
    if (l && t && t.last && t.v === l.to && this.b === l.b && this.c === l.c) {
      l.rep += 1;
      if (l.rep >= l.times) {
        this.playing = false;
        this._endLoop(true);
        this.i = this.bible.wordIndexOfVerse(l.b, l.c, l.from); // ready to recite again
        this.hooks.onWord?.(this.current, this.position());
        this._emitState();
        return;
      }
      this.hooks.onLoop?.({ ...l });
      this.i = this.bible.wordIndexOfVerse(l.b, l.c, l.from);
      return this._show(true); // a breath between repetitions
    }
    if (this.i + 1 < this.words.length) {
      this.i += 1;
      return this._show(false);
    }
    const n = this.bible.stepChapter(this.b, this.c, 1);
    if (!n) {
      this.playing = false;
      this._emitState();
      this.hooks.onEnd?.();
      return;
    }
    this.b = n.b; this.c = n.c; this.i = 0;
    this._show(true);
  }

  _reschedule() {
    this._clear();
    this._show(false);
  }

  _clear() {
    if (this._timer != null) this._clearTimeout(this._timer);
    this._timer = null;
  }

  _emitState() { this.hooks.onState?.({ playing: this.playing }); }
}
