// First-run walkthrough: one animated step per feature, each with its on/off switch, so a reader
// can set the app up the way they like from the start. Everything chosen here can be changed later
// in ⚙ Settings, and the walkthrough can be replayed from Settings → About.
//
// The pictures are fixed markup from this file (never text from a package), so innerHTML is safe.

import { setIconText, appendIconText } from './icons.js';
import { t } from './i18n.js';

const LINES = '<i></i><i></i><i></i><i></i>';
const ART = {
  speed: '<div class="art-speed"><span>200</span><span>300</span><span>450</span><span>700</span><b></b></div>',
  welcome: '<div class="art-rsvp"><span>In</span><span>the</span><span>beg<b>i</b>nning</span><span>was</span></div>',
  modes: '<div class="art-page"><i></i><i class="hl"></i><i></i><i></i></div>',
  listen: '<div class="art-wave"><span class="big">🔊</span>' + '<i></i>'.repeat(9) + '</div>',
  voices: '<div class="art-wave"><span class="big">🗣️</span>' + '<i></i>'.repeat(7) + '</div><div class="art-langs">English · עברית · Ἑλληνική</div>',
  bookmarks: '<div class="art-bookmark"><img class="big" src="img/bookmark.webp" alt=""></div>',
  notes: `<div class="art-page">${LINES}<span class="pen">✏️</span></div>`,
  select: `<div class="art-page">${LINES}<span class="box"></span><span class="finger">☝️</span></div>`,
  memorize: '<div class="art-loop"><span class="big">🔁</span></div>',
  footnotes: '<div class="art-fn"><span>†</span><span>⇄</span></div>',
  bars: `<div class="art-bars"><b></b><span class="grip"></span><div class="art-page">${LINES}</div><span class="finger">☝️</span></div>`,
  look: '<div class="art-swatches"><i></i><i></i><i></i><i></i><i></i></div>',
  braille: '<div class="art-term"><span>$ bible-speed-reader read John 3:16</span><span>16 For God so loved the world…</span></div>',
  languages: '<div class="art-wave"><span class="big">🌐</span></div><div class="art-langs">English · Español · Kiswahili · हिन्दी · 中文</div>',
  done: '<div class="art-done"><span class="big">✅</span></div>',
};

// Read when shown (t() needs the language loaded first).
const later = () => t('Change this any time in ⚙ Settings → Features.');

/**
 * The walkthrough's steps. `feature`: the Settings → Features switch shown on that step.
 * `cli`: the app has the terminal mode (Linux and Mac), so the Braille step is shown.
 * @returns {{id:string, title:string, text:string, art:string, feature?:string, label?:string, later?:string}[]}
 */
export function tourSteps({ cli = false, audio = true, audioOff = '', web = false, optIn = null } = {}) {
  const steps = [
    { id: 'welcome', art: ART.welcome, title: t('Welcome'),
      text: t('A quick tour of what this app can do. Switch off anything you don\'t want as you go: you can turn it back on later.') },
    { id: 'modes', art: ART.modes, title: t('⚡ Speed Read, 📖 Book and 🔊 Listen'),
      text: t('⚡ Speed Read shows one word at a time in the same place, so your eyes don\'t move. 📖 Book shows the Bible like a printed page: keep scrolling and it flows on into the next chapter and book, with a heading at each. 🔊 Listen reads it aloud: it lights up next to 📖 Book, and pressing it again stops it. Tap the chapter name (e.g. John 3 ▾) to go anywhere.') },
    { id: 'speed', art: ART.speed, title: t('⚡ Find your speed'),
      text: t('A short lesson in reading one word at a time. It starts slowly and gets a little faster each part. After each one you say how it felt, and choose the speed that suits you: no test, no score. Try it now, or later.'),
      later: t('Come back any time: ⚙ Settings → Reading → Find my speed. Your comfortable pace changes from day to day.') },
    { id: 'bars', art: ART.bars, title: t('More room to read'),
      text: t('In 📖 Book the bars get out of the way while you read, and the words stay where they are. Under the bars at the top is a grip handle (the dotted strip): swipe it up to hide them, down to bring them back, or just tap it. With 🔊 Listen on, the sound controls at the bottom have one too: swipe it down to hide them, up to bring them back. Or choose to have the bars hide when you scroll, or always show them.'),
      later: t('Change this any time in ⚙ Settings → Appearance.') },
    { id: 'listen', art: ART.listen, feature: 'listen', label: t('🔊 Listen (read aloud)'), title: t('🔊 Listen'),
      text: t('🔊 Listen at the top brings up the sound controls; ▶ reads the chapter aloud and highlights each verse. Choose a calm voice style, speed, pitch and pause between verses.') },
    { id: 'voices', art: ART.voices, title: t('Voices'),
      text: t('The voices are built into the app: 22 English voices (one of them fast, for older devices), a Hebrew voice and a Greek voice, all running on this device. Nothing is downloaded, and no other app or online service hears what you read. Hebrew and Greek light up word by word. Tap 🔊 Listen for the sound controls, then ▶ to start; the voice, speed and pitch are right there.') },
    { id: 'bookmarks', art: ART.bookmarks, feature: 'bookmarks', label: t('{bookmark} Bookmarks'), title: t('{bookmark} Bookmarks'),
      text: t('Tap {bookmark} (or B) to mark a verse. Your bookmarks sit in a toolbar for one-tap jumps; rename, pin and reorder them in ☰ Edit.') },
    { id: 'notes', art: ART.notes, feature: 'notes', label: t('📝 Personal notes'), title: t('📝 Personal notes'),
      text: t('Write your own notes on a verse or several verses, with the on-screen or a regular keyboard. Notes are kept on this device only.') },
    { id: 'select', art: ART.select, feature: 'select', label: t('⬚ Select verses'), title: t('⬚ Select verses'),
      text: t('In Book Mode, tap ⬚ Select at the top and drag a box over verses to add a note or memorize them. Until you tap Select, your finger just scrolls. With a mouse, simply drag.') },
    { id: 'memorize', art: ART.memorize, feature: 'memorize', label: t('🔁 Memorize'), title: t('🔁 Memorize'),
      text: t('Repeat a verse or a passage as many times as you like, in Speed Read or read aloud, to learn it by heart.') },
    { id: 'footnotes', art: ART.footnotes, title: t('† Footnotes and ⇄ cross-references'),
      text: t('Where a translation has official notes, Book Mode marks them: † for the translators\' footnotes, ⇄ for links to other verses. Tap a mark to read it.'),
      later: t('Change these any time in ⚙ Settings → Reading (Show footnotes, Show cross-references, Show section headings).') },
    // Languages and storage (not on the website reader, which has no Library).
    ...(web ? [] : [{ id: 'languages', art: ART.languages, title: t('🌐 Your languages, and the space they take'),
      text: t('Choose which languages\' Bibles appear in the menu: the others are kept out of the way, not deleted. On a computer, add or remove languages with language packs, and removing one frees its space. On Android, Full International comes with every Bible and voice: 🪶 Slim down saves the ones you need as files for the small Speed Reader Lite app, and then you can uninstall the big one.'),
      later: t('Any time: ⚙ Settings → 📚 Library → 🌐 Choose languages, and 🪶 Slim down.') }]),
    { id: 'look', art: ART.look, title: t('Theme and icon'),
      text: t('Pick the look you like: System (follows your device), Light, Dark, Light Alt (warm paper) or Gold Dark. And the app\'s icon: any of the icons it has had. For reading at night, 🕯 Candlelight turns everything a dim red, easier on your eyes and your sleep: switch it on yourself, or set the hours it comes on. It is off until you choose it.'),
      later: t('Change these any time in ⚙ Settings → Appearance.') },
    ...(cli ? [{ id: 'braille', art: ART.braille, title: t('Braille and screen readers'),
      text: t('The app also works in a terminal, without a window: plain text, one verse per line, no symbols, so it reads well on a Braille display and with screen readers. Try: bible-speed-reader read John 3:16, or bible-speed-reader --help for everything. On a Mac the program is inside the app, in Contents/MacOS.') }] : []),
    { id: 'done', art: ART.done, title: t('You\'re ready'),
      text: t('Everything you chose can be changed in ⚙ Settings: Features for the switches, Listening for voices, Appearance for the theme, icon and bars. To see this tour again: ⚙ Settings → About.') },
  ].filter(Boolean);
  // The regular website runs the app's voices in the browser, downloading each once.
  if (web) {
    const v = steps.find((st) => st.id === 'voices');
    v.text = t('These are the app\'s own voices: 21 English voices, a Hebrew voice and a Greek voice, running in this browser. The first time you listen, the voice is downloaded from this website once and kept by the browser; what you read is never sent anywhere. Hebrew and Greek light up word by word. Tap 🔊 Listen for the sound controls, then ▶ to start.');
  }
  // The onion and I2P sites (optIn 'Tor' or 'I2P'): the same voices, only if the reader agrees.
  if (optIn) {
    const v = steps.find((st) => st.id === 'voices');
    v.text = t('These are the app\'s own voices: 21 English voices, a Hebrew voice and a Greek voice, running in this browser. Listening is your choice here: when you first tap ▶ on each visit, you\'re asked before the voice is downloaded over {net} (English about 100 MB). Nothing is saved, and what you read is never sent anywhere. The app is faster, with the voices built in.', { net: optIn });
  }
  if (audio) return steps;
  // Without voices (a browser that blocks WebAssembly), the listening steps are greyed out and say why.
  for (const st of steps) if (st.id === 'listen' || st.id === 'voices') Object.assign(st, { unavailable: true, later: audioOff });
  return steps;
}

export class Tour {
  /**
   * @param {Record<string, HTMLElement>} el  tour, tourArt, tourTitle, tourText, tourControls, tourLater, tourDots, tourSkip, tourBack, tourNext
   * @param {{isOn(f:string):boolean, setFeature(f:string, on:boolean):void, mode():string, setMode(m:string):void,
   *          footnotes():{fn:boolean, xref:boolean}, setFootnotes(fn:boolean, xref:boolean):void,
   *          voiceSetup(box:HTMLElement):void, finish():void, cli:boolean, findSpeed():void,
   *          choices(kind:'bars'|'theme'|'icon'):{value:string, label:string, img?:string}[],
   *          chosen(kind):string, choose(kind, value):void}} api
   */
  constructor(el, api) {
    this.el = el;
    this.api = api;
    this.steps = tourSteps({ cli: api.cli, audio: api.audio !== false, audioOff: api.audioOff, web: !!api.web, optIn: api.optIn ?? null });
    this.i = 0;
    el.tourNext.addEventListener('click', () => (this.i === this.steps.length - 1 ? this.close() : this.go(this.i + 1)));
    el.tourBack.addEventListener('click', () => this.go(this.i - 1));
    el.tourSkip.addEventListener('click', () => this.close());
    // Esc, or closing any other way, counts as done: the tour isn't forced on anyone twice.
    el.tour.addEventListener('close', () => this.api.finish());
    el.tour.addEventListener('keydown', (e) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLButtonElement) return;
      if (e.key === 'ArrowRight') this.go(this.i + 1);
      if (e.key === 'ArrowLeft') this.go(this.i - 1);
    });
  }

  open() {
    this.go(0);
    if (!this.el.tour.open) this.el.tour.showModal();
    this.el.tourNext.focus();
  }

  close() { if (this.el.tour.open) this.el.tour.close(); }

  go(i) {
    if (i < 0 || i >= this.steps.length) return;
    this.i = i;
    const s = this.steps[i];
    const { el } = this;
    el.tourArt.innerHTML = s.art;
    setIconText(el.tourTitle, s.title);
    setIconText(el.tourText, s.text);
    el.tourLater.textContent = s.feature && !s.unavailable ? later() : s.later ?? '';
    el.tourLater.classList.toggle('warn', !!s.unavailable);
    // Greyed out (no voices on the onion site): no switch or voice list, only the reason.
    el.tourControls.replaceChildren(...(s.unavailable ? [] : this._controls(s)));
    el.tourLater.hidden = !el.tourLater.textContent;
    el.tourDots.replaceChildren(...this.steps.map((_, k) => {
      const d = document.createElement('span');
      if (k === i) d.className = 'on';
      return d;
    }));
    el.tourBack.hidden = i === 0;
    el.tourSkip.hidden = i === this.steps.length - 1;
    el.tourNext.textContent = i === 0 ? t('Start →') : i === this.steps.length - 1 ? t('Done') : t('Next →');
    this._fadeArt(s);
    // Restart the title animation.
    el.tourTitle.style.animation = 'none';
    void el.tourTitle.offsetWidth;
    el.tourTitle.style.animation = '';
  }

  _fadeArt(s) {
    let off = !!s.unavailable;
    if (s.feature && !off) off = !this.api.isOn(s.feature);
    if (s.id === 'footnotes') { const f = this.api.footnotes(); off = !f.fn && !f.xref; }
    this.el.tourArt.classList.toggle('off', off);
  }

  _switch(label, checked, onChange) {
    const row = document.createElement('label');
    row.className = 'switch';
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = checked;
    box.addEventListener('change', () => { onChange(box.checked); this._fadeArt(this.steps[this.i]); });
    row.append(box);
    appendIconText(row, ` ${label}`);
    return row;
  }

  /** A row of buttons, one pressed: Start in, Bars, Theme, Icon. */
  _choice(title, options, current, onPick) {
    const row = document.createElement('div');
    row.className = 'choice';
    row.setAttribute('role', 'group');
    row.setAttribute('aria-label', title.replace(':', ''));
    const label = document.createElement('span');
    label.className = 'hint';
    label.textContent = title;
    row.append(label);
    for (const o of options) {
      const b = document.createElement('button');
      b.type = 'button';
      if (o.img) {
        const img = document.createElement('img');
        img.src = o.img;
        img.alt = '';
        img.className = 'choice-icon';
        b.append(img);
        b.setAttribute('aria-label', o.label);
        b.title = o.label;
      } else b.textContent = o.label;
      b.setAttribute('aria-pressed', String(current === o.value));
      b.addEventListener('click', () => {
        onPick(o.value);
        for (const x of row.querySelectorAll('button')) x.setAttribute('aria-pressed', String(x === b));
      });
      row.append(b);
    }
    return row;
  }

  _controls(s) {
    const out = [];
    if (s.feature) {
      out.push(this._switch(s.label, this.api.isOn(s.feature), (on) => this.api.setFeature(s.feature, on)));
    } else if (s.id === 'modes') {
      const modes = [{ value: 'rsvp', label: t('⚡ Speed Read') }, { value: 'page', label: t('📖 Book') }];
      out.push(this._choice(t('Start in:'), modes, this.api.mode(), (m) => this.api.setMode(m)));
    } else if (s.id === 'speed') {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'primary';
      b.textContent = t('⚡ Find my speed now');
      b.addEventListener('click', () => this.api.findSpeed());
      out.push(b);
    } else if (s.id === 'bars') {
      out.push(this._choice(t('Bars:'), this.api.choices('bars'), this.api.chosen('bars'), (v) => this.api.choose('bars', v)));
    } else if (s.id === 'look') {
      out.push(this._choice(t('Theme:'), this.api.choices('theme'), this.api.chosen('theme'), (v) => this.api.choose('theme', v)));
      out.push(this._choice(t('Icon:'), this.api.choices('icon'), this.api.chosen('icon'), (v) => this.api.choose('icon', v)));
    } else if (s.id === 'footnotes') {
      const f = this.api.footnotes();
      out.push(this._switch(t('† Footnotes'), f.fn, (on) => this.api.setFootnotes(on, this.api.footnotes().xref)));
      out.push(this._switch(t('⇄ Cross-references'), f.xref, (on) => this.api.setFootnotes(this.api.footnotes().fn, on)));
    } else if (s.id === 'voices') {
      const box = document.createElement('div');
      box.className = 'voice-setup';
      this.api.voiceSetup(box);
      out.push(box);
    }
    return out;
  }
}
