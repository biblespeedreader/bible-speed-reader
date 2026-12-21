import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Bible } from '../app/js/bible.js';
import { Narrator } from '../app/js/narrator.js';
import { nativeEngine } from '../app/js/speech.js';

const bible = new Bible({ id: 't', name: 'T', lang: 'grc' }, { books: [
  { id: 'JHN', chapters: [['A one.', 'B two.', 'C three.'], ['D four.']] },
] });

/** Fake engine: records what it's asked to say; each utterance finishes when the test says so. */
function setup(opts = {}) {
  const said = [];
  const pending = [];
  const engine = {
    speak: (text, o) => { said.push(text); return new Promise((res, rej) => pending.push({ res, rej, o })); },
    stop: () => { while (pending.length) pending.shift().res(); },
  };
  let pos = { b: 0, c: 0, v: 0 };
  const events = [];
  const n = new Narrator(bible, engine, {
    position: () => pos,
    seek: (b, c, v) => { pos = { b, c, v }; },
    onState: (s) => events.push(s.playing ? 'play' : 'stop'),
    onLoop: (l, d) => events.push(l ? `rep${l.rep}` : `loopend:${d.completed}`),
    onEnd: () => events.push('end'),
    onError: (e) => events.push(`error:${e.message}`),
    sleep: async () => {},
  }, opts);
  const finish = async () => { await Promise.resolve(); pending.shift()?.res(); await new Promise((r) => setTimeout(r, 0)); };
  return { n, said, pending, events, finish, pos: () => pos, setPos: (p) => { pos = p; } };
}

test('reads verse by verse across chapters, then ends', async () => {
  const t = setup({ rate: 1.25 });
  t.n.play();
  for (let k = 0; k < 4; k++) await t.finish();
  assert.deepEqual(t.said, ['A one.', 'B two.', 'C three.', 'D four.']);
  assert.deepEqual(t.events, ['play', 'stop', 'end']);
  assert.equal(t.n.playing, false);
});

test('passes language and voice style to the engine', async () => {
  const t = setup({ rate: 1.5 });
  t.n.play();
  await Promise.resolve();
  const { onWords, ...o } = t.pending[0].o;
  assert.deepEqual(o, { lang: 'grc', rate: 1.5, pitch: 1, voice: '', next: 'B two.', ahead: ['B two.', 'C three.', 'D four.'] });
  assert.equal(typeof onWords, 'function');
  t.n.setStyle({ rate: 0.8, pitch: 0.9, voice: 'espeak:f2' }); // restarts the current verse
  await Promise.resolve();
  const { onWords: _, ...o2 } = t.pending.at(-1).o;
  assert.deepEqual(o2, { lang: 'grc', rate: 0.8, pitch: 0.9, voice: 'espeak:f2', next: 'B two.', ahead: ['B two.', 'C three.', 'D four.'] });
  assert.deepEqual(t.said, ['A one.', 'A one.']);
  t.n.pause();
});

test('tells the engine the verses that follow, into the next chapter (none after the last)', async () => {
  const t = setup();
  t.n.play();
  await Promise.resolve();
  assert.deepEqual(t.pending[0].o.ahead, ['B two.', 'C three.', 'D four.']);
  await t.finish();
  await t.finish();
  await Promise.resolve();
  assert.deepEqual(t.pending.map((p) => p.o.ahead), [['D four.']]); // C three. ends its chapter
  await t.finish();
  await Promise.resolve();
  assert.deepEqual(t.pending.map((p) => [p.o.next, p.o.ahead]), [['', []]]); // D four. ends the Bible
  t.n.pause();
});

test('waits the chosen pause between verses, longer between chapters', async () => {
  const slept = [];
  const t = setup({ pause: 1.5 });
  t.n.hooks.sleep = undefined;
  t.n._sleep = async (ms) => { slept.push(ms); };
  t.n.play();
  for (let k = 0; k < 4; k++) await t.finish();
  assert.deepEqual(t.said, ['A one.', 'B two.', 'C three.', 'D four.']);
  assert.deepEqual(slept, [1500, 1500, 2250]); // A→B, B→C, then the chapter break
});

test('pause stops the engine and nothing more is said', async () => {
  const t = setup();
  t.n.play();
  await t.finish();            // A
  t.n.pause();                 // during B
  await t.finish();
  assert.deepEqual(t.said, ['A one.', 'B two.']);
  assert.equal(t.pos().v, 1);  // resumes from the interrupted verse
});

test('restart after a tap reads from the new verse', async () => {
  const t = setup();
  t.n.play();
  await Promise.resolve();
  t.setPos({ b: 0, c: 0, v: 2 });
  t.n.restart();
  await t.finish();
  assert.deepEqual(t.said.slice(0, 2), ['A one.', 'C three.']);
  t.n.pause();
});

test('memorization: repeats the range N times then stops at its start', async () => {
  const t = setup();
  t.n.setLoop({ from: 0, to: 1, times: 2 });
  t.n.play();
  for (let k = 0; k < 4; k++) await t.finish();
  assert.deepEqual(t.said, ['A one.', 'B two.', 'A one.', 'B two.']);
  assert.deepEqual(t.events, ['rep0', 'play', 'rep1', 'loopend:true', 'stop']);
  assert.equal(t.pos().v, 0);
  assert.equal(t.n.playing, false);
});

test('moving outside the loop ends it', async () => {
  const t = setup();
  t.n.setLoop({ from: 0, to: 0, times: 5 });
  t.setPos({ b: 0, c: 1, v: 0 });
  t.n.restart();
  assert.equal(t.n.loop, null);
  assert.ok(t.events.includes('loopend:false'));
});

test('engine errors stop playback and are reported', async () => {
  const t = setup();
  t.n.play();
  await Promise.resolve();
  t.pending.shift().rej(new Error('no voice'));
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(t.events, ['play', 'stop', 'error:no voice']);
});

test('the app speaks only through its own voices (no system or browser speech)', async () => {
  const calls = [];
  const native = { invoke: async (cmd, args) => { calls.push(cmd); return cmd === 'speech_voices' ? [{ id: 'male-hebrew-1', name: 'male-hebrew-1' }] : null; }, Channel: class {} };
  const e = nativeEngine(native);
  assert.deepEqual(await e.voices('he'), [{ id: 'male-hebrew-1', name: 'male-hebrew-1' }]);
  await e.speak('x', { lang: 'he', rate: 1, next: 'y' });
  await e.stop();
  await e.check('he');
  await e.setup();
  assert.deepEqual(calls, ['speech_voices', 'speak', 'speech_stop', 'speech_check', 'speech_setup']);
  assert.equal(globalThis.speechSynthesis, undefined);
});

test('a voice language can replace the text language (Greek read as modern Greek)', async () => {
  const said = [];
  const engine = { speak: async (text, o) => { said.push(o.lang); }, stop() {} };
  const bible = { meta: { lang: 'grc' } };
  const n = new Narrator(bible, engine, { position: () => ({}), seek() {} }, { lang: 'el' });
  assert.equal(n.lang, 'el');
  n.setStyle({ lang: '' });
  assert.equal(n.lang, 'grc');
});

test('word timings reach the UI only for the verse being read', async () => {
  const words = [];
  const t = setup({});
  t.n.hooks.onWords = (pos, times) => words.push([pos.v, times]);
  t.n.play();
  await Promise.resolve();
  const { onWords } = t.pending[0].o;
  onWords([[0, 0], [300, 1]]);
  assert.deepEqual(words, [[0, [[0, 0], [300, 1]]]]);
  t.n.pause();
  onWords([[0, 0]]); // late, after pausing: ignored
  assert.equal(words.length, 1);
});

test('fromWord: the verse from a word number on (numbered like the page)', async () => {
  const { fromWord } = await import('../app/js/narrator.js');
  assert.equal(fromWord('In the beginning — God created', 0), 'In the beginning — God created');
  assert.equal(fromWord('In the beginning — God created', 3), 'God created');
  assert.equal(fromWord('In the beginning', 3), null);
});

test('⏸ then ▶ goes on from the word it paused on, numbered as in the whole verse', async () => {
  let now = 0;
  const said = [];
  const pending = [];
  const heard = [];
  const engine = {
    speak: (text, o) => { said.push(text); return new Promise((res) => pending.push({ res, o })); },
    stop: () => { while (pending.length) pending.shift().res(); },
  };
  const b2 = new Bible({ id: 't', name: 'T', lang: 'en' }, { books: [{ id: 'JHN', chapters: [['For God so loved the world.', 'Next.']] }] });
  let pos = { b: 0, c: 0, v: 0 };
  const n = new Narrator(b2, engine, {
    position: () => pos, seek: (b, c, v) => { pos = { b, c, v }; }, sleep: async () => {}, now: () => now,
    onWords: (p, t) => heard.push(t),
  });
  n.play();
  await Promise.resolve();
  pending[0].o.onWords([[0, 0], [300, 1], [500, 2], [700, 3], [900, 4], [1100, 5]]);
  now = 750; // during "loved"
  n.pause();
  assert.deepEqual(n.resumeAt, { b: 0, c: 0, v: 0, word: 3 });
  await new Promise((r) => setTimeout(r, 0));
  n.setStyle({ rate: 1.2 }); // ▶ sets the voice first: that keeps the place
  n.play();
  await Promise.resolve();
  assert.equal(said.at(-1), 'loved the world.');
  pending.at(-1).o.onWords([[0, 0], [200, 1], [400, 2]]);
  assert.deepEqual(heard.at(-1), [[0, 3], [200, 4], [400, 5]]);
  // Moving elsewhere forgets the place: ▶ then starts that verse from its start.
  n.pause();
  n.restart();
  assert.equal(n.resumeAt, null);
});
