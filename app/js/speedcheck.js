// ⚡ Find your speed: a short lesson about reading this way, shown one word at a time at rising
// speeds. After each part the reader says how it felt and chooses their own speed: no score, no quiz.
// It's in the walkthrough and in Settings → Reading, to come back to whenever they like: the
// comfortable pace changes from day to day.
//
// All text here is fixed (never from a package), and is set with textContent.

import { splitAtPivot, splitWords, wordDuration } from './rsvp.js';
import { t, N_, uiLang } from './i18n.js';

/** The lesson, part by part: each faster than the last. */
export const LESSON = [
  { wpm: 200,
    text: N_('Welcome. Keep your eyes resting on the red letter. Each word appears right where you are already looking, so your eyes never have to travel along a line. Relax and let the words come to you.') },
  { wpm: 250,
    text: N_('On a printed page your eyes jump along each line in small leaps, and every leap costs a moment. Here the words come to you instead, so that time goes into understanding.') },
  { wpm: 300,
    text: N_('Try not to say each word aloud in your head. Hearing every word holds you near the pace of speech. Let the meaning arrive the way a picture does, all at once.') },
  { wpm: 375,
    text: N_('The words pause a little at commas and at the end of each sentence, so a thought has time to settle. Long words stay on the screen a little longer, too.') },
  { wpm: 450,
    text: N_('If you miss something, that is fine. Tap to pause, step back a word or a verse, and go on. Understanding matters far more than speed.') },
  { wpm: 550,
    text: N_('Faster is not always better. Scripture rewards slow and careful reading as much as quick reading. Choose a pace for today that lets you follow every thought.') },
  { wpm: 700,
    text: N_('At this speed most readers catch the shape of a passage more than every word. That helps for review and for finding your place, but less for study.') },
];

const READY_MS = 1200;

/** How a part felt, in the reader's own judgement. */
export const FEELINGS = [
  { id: 'easy', label: N_('😌 Easy: I followed every thought') },
  { id: 'good', label: N_('🙂 Comfortable: some effort, but I followed') },
  { id: 'fast', label: N_('😵 Too fast: I lost the thread') },
];

export class SpeedCheck {
  /**
   * @param {HTMLDialogElement} dialog  empty; the lesson draws itself inside
   * @param {{current():number, use(wpm:number):void, timing():{punctuationPauses:boolean},
   *          fast?:number}} api  `fast`: a factor on the speed (the self-test)
   */
  constructor(dialog, api) {
    this.dialog = dialog;
    this.api = api;
    this.timer = 0;
    this.part = 0;
    /** How each part felt this time: {wpm: 'easy'|'good'|'fast'}. */
    this.felt = {};
    dialog.addEventListener('close', () => this._stop());
  }

  open() {
    this._stop();
    this.part = 0;
    this.felt = {};
    this._intro();
    if (!this.dialog.open) this.dialog.showModal();
  }

  close() { if (this.dialog.open) this.dialog.close(); }

  _stop() { clearTimeout(this.timer); this.timer = 0; }

  _el(tag, cls, text) {
    const x = document.createElement(tag);
    if (cls) x.className = cls;
    if (text != null) x.textContent = text;
    return x;
  }

  _button(label, onClick, primary = false) {
    const b = this._el('button', primary ? 'primary' : '', label);
    b.type = 'button';
    b.addEventListener('click', onClick);
    return b;
  }

  /** Title, paragraphs, a body element (optional) and buttons, with Close on the left. */
  _screen(title, paras, body, buttons) {
    const wrap = this._el('div', 'dialog-body sc');
    const h = this._el('h2', '', title);
    h.id = 'scTitle';
    wrap.append(h, ...paras.map((p) => this._el('p', '', p)));
    if (body) wrap.append(body);
    const actions = this._el('div', 'actions');
    actions.append(this._button(t('Close'), () => this.close()), this._el('span', 'spacer'), ...buttons);
    wrap.append(actions);
    this.dialog.replaceChildren(wrap);
    (buttons.find((b) => b.classList.contains('primary')) ?? buttons[0])?.focus();
  }

  _intro() {
    const now = this.api.current();
    const near = LESSON.reduce((k, p, i) => (p.wpm <= now ? i : k), 0);
    const buttons = [this._button(`▶ ${t('Begin at {wpm}', { wpm: LESSON[0].wpm })}`, () => this._play(0), near === 0)];
    if (near > 0) buttons.push(this._button(`▶ ${t('Begin at {wpm}', { wpm: LESSON[near].wpm })}`, () => this._play(near), true));
    this._screen(`⚡ ${t('Find your speed')}`, [
      t('A short lesson in reading one word at a time, in {n} parts. Each part is a little faster than the last, from {from} to {to} words a minute.', { n: LESSON.length, from: LESSON[0].wpm, to: LESSON.at(-1).wpm }),
      t('After each part, you say how it felt and choose what to do next: there\'s no test and no score, because only you know how well you followed. Pick the speed that suits you today. It changes from day to day, so come back any time: ⚙ Settings → Reading → Find my speed.'),
      t('Your speed now: {wpm} words a minute.', { wpm: now }),
    ], null, buttons);
  }

  /** Show part `k` one word at a time. */
  _play(k) {
    this._stop();
    this.part = k;
    const p = LESSON[k];
    const stage = this._el('div', 'sc-stage');
    const meter = this._el('div', 'sc-meter', t('Part {n} of {total} · {wpm} wpm', { n: k + 1, total: LESSON.length, wpm: p.wpm }));
    const word = this._el('div', 'word sc-word');
    const [before, pivot, after] = ['before', 'pivot', 'after'].map((c) => this._el('span', c));
    word.append(before, pivot, after);
    const bar = this._el('div', 'sc-progress');
    const fill = this._el('div');
    bar.append(fill);
    stage.append(meter, this._el('div', 'guide top'), word, this._el('div', 'guide bottom'), bar);
    let paused = false;
    const pauseBtn = this._button(`⏸ ${t('Pause')}`, () => {
      paused = !paused;
      pauseBtn.textContent = paused ? `▶ ${t('Go on')}` : `⏸ ${t('Pause')}`;
      if (!paused) step();
      else this._stop();
    });
    this._screen(`⚡ ${t('Find your speed')}`, [], stage, [this._button(`↻ ${t('Restart part')}`, () => this._play(k)), pauseBtn]);
    stage.addEventListener('click', () => pauseBtn.click());

    // In the app's language, split as that language is (Chinese has no spaces between words).
    const words = splitWords(t(p.text), uiLang());
    const timing = { ...this.api.timing(), wpm: p.wpm * (this.api.fast ?? 1) };
    let i = 0;
    before.textContent = '';
    pivot.textContent = '•';
    after.textContent = '';
    const step = () => {
      if (!this.dialog.open) return;
      if (i >= words.length) { this._ask(k); return; }
      const w = splitAtPivot(words[i]);
      before.textContent = w.before;
      pivot.textContent = w.pivot;
      after.textContent = w.after;
      fill.style.width = `${((i + 1) / words.length) * 100}%`;
      const ms = wordDuration(words[i], timing, i === words.length - 1);
      i++;
      this.timer = setTimeout(step, ms);
    };
    this.timer = setTimeout(step, READY_MS / (this.api.fast ?? 1));
  }

  /** After part `k`: how did it feel? The reader can look back at what it said first. */
  _ask(k) {
    const p = LESSON[k];
    const list = this._el('div', 'sc-answers');
    list.setAttribute('role', 'group');
    list.setAttribute('aria-label', t('How did that feel?'));
    for (const f of FEELINGS) list.append(this._button(t(f.label), () => this._felt(k, f.id)));
    const said = this._el('details', 'sc-said');
    said.append(this._el('summary', '', t('What it said')), this._el('p', '', t(p.text)));
    list.append(said);
    this._screen(t('Part {n}: {wpm} wpm', { n: k + 1, wpm: p.wpm }), [t('How did that feel?')], list, [this._button(`↻ ${t('Read it again')}`, () => this._play(k))]);
  }

  /** The reader's judgement of part `k`; they choose what's next. */
  _felt(k, how) {
    const p = LESSON[k];
    this.felt[p.wpm] = how;
    const next = LESSON[k + 1];
    const prev = LESSON[k - 1];
    // The fastest part they've called easy or comfortable this time, for a "Use" button after a too-fast one.
    const followed = LESSON.filter((x) => x.wpm < p.wpm && ['easy', 'good'].includes(this.felt[x.wpm])).at(-1);
    const lines = [];
    const again = this._button(`↻ ${t('Again')}`, () => this._play(k));
    const faster = next && this._button(`${t('Faster: {wpm}', { wpm: next.wpm })} ›`, () => this._play(k + 1), how === 'easy');
    const slower = prev && this._button(`‹ ${t('Slower: {wpm}', { wpm: prev.wpm })}`, () => this._play(k - 1), how === 'fast' && !followed);
    const use = this._button(`✓ ${t('Use {wpm} wpm', { wpm: p.wpm })}`, () => this._use(p.wpm), how === 'good' || (how === 'easy' && !next));
    let buttons;
    if (how === 'easy') {
      lines.push(next ? t('{wpm} words a minute felt easy. Try {next}, or keep this speed if easy is how you like it.', { wpm: p.wpm, next: next.wpm }) : t('Even {wpm} words a minute felt easy.', { wpm: p.wpm }));
      buttons = [again, use, faster];
    } else if (how === 'good') {
      lines.push(t('{wpm} words a minute: comfortable, with some effort. Good for reading with full attention. Keep it, or try another speed.', { wpm: p.wpm }));
      buttons = [again, slower, faster, use];
    } else {
      lines.push(t('{wpm} words a minute felt too fast today. That\'s useful to know: choose a pace where you follow every thought.', { wpm: p.wpm }));
      const back = followed && this._button(`✓ ${t('Use {wpm} wpm', { wpm: followed.wpm })}`, () => this._use(followed.wpm), true);
      buttons = [again, faster && this._button(`${t('Faster anyway: {wpm}', { wpm: next.wpm })} ›`, () => this._play(k + 1)), slower, back];
    }
    this._screen(t('Part {n}: {wpm} wpm', { n: k + 1, wpm: p.wpm }), lines, null, buttons.filter(Boolean));
  }

  _use(wpm) {
    this.api.use(wpm);
    this._screen(`⚡ ${t('Your speed')}`, [
      `⚡ ${t('Speed Read is set to {wpm} words a minute.', { wpm })}`,
      t('You can still change it any time with the speed slider, or ↑ and ↓ on a keyboard. Come back to this lesson whenever you like: ⚙ Settings → Reading → Find my speed.'),
    ], null, [this._button(t('Done'), () => this.close(), true)]);
  }
}
