import test from 'node:test';
import assert from 'node:assert/strict';
import { voiceLang } from '../app/js/webvoice.js';

test('the website\'s voices use the app\'s language mapping (speech.rs voice_lang)', () => {
  assert.deepEqual(['hbo', 'arc', 'he', 'grc', 'el', 'en', 'en-US', 'de'].map(voiceLang), ['he', 'he', 'he', 'grc', 'grc', 'en', 'en', 'de']);
});

// A stand-in voice worker (each word is a piece, 1 s of sound) and sound output, to see what
// is made ahead and what is made again.
function fakeWeb() {
  const makes = [];
  let clock = 0;
  globalThis.AudioContext = class {
    state = 'running';
    get currentTime() { return clock; }
    createBuffer(_c, n, rate) { return { duration: n / rate, copyToChannel() {} }; }
    createBufferSource() { return { connect() {}, start() {}, stop() {} }; }
    resume() { return Promise.resolve(); }
  };
  globalThis.fetch = async () => ({ json: async () => ({ english: { presets: [{ id: 'v', name: 'v', recipe: 'af_x' }] }, defaults: { en: 'v' } }) });
  globalThis.Worker = class {
    postMessage(m) {
      let result = null;
      if (m.op === 'pieces') result = m.text.split(' ').map((w) => ({ say: w, words: [], pause: 0 }));
      else if (m.op === 'make') { makes.push({ say: m.piece.say, ahead: m.ahead }); result = { samples: new Float32Array(1000), sampleRate: 1000 }; }
      else if (m.op === 'times') result = [];
      if (m.op !== 'cancel') setTimeout(() => this.onmessage({ data: { id: m.id, ok: true, result } }), 1);
    }
    terminate() {}
  };
  return { makes, advance: (s) => { clock += s; } };
}

test('the website\'s voice makes the following verses ahead, and doesn\'t make them again', async () => {
  const { makes, advance } = fakeWeb();
  const { webEngine } = await import('../app/js/webvoice.js');
  const eng = webEngine('http://localhost/webvoice/');
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const v1 = eng.speak('a1 a2', { lang: 'en', ahead: ['b1 b2', 'c1 c2'] });
  await sleep(100);
  assert.deepEqual(makes.filter((m) => m.ahead).map((m) => m.say), ['b1', 'b2', 'c1', 'c2'], 'the following verses, ahead');
  advance(5);
  await eng.stop().then(() => sleep(10)); // the verse ends (as if heard)
  await v1;
  const before = makes.length;
  const v2 = eng.speak('b1 b2', { lang: 'en', ahead: ['c1 c2'] });
  await sleep(100);
  assert.deepEqual(makes.slice(before).filter((m) => !m.ahead).map((m) => m.say), [], 'b1, b2 and c1, c2 were ready');
  await eng.stop();
  await v2;
  makes.length = 0;
  eng.speak('z1', { lang: 'en' }); // a jump: what was ready is dropped
  await sleep(50);
  assert.deepEqual(makes.map((m) => m.say), ['z1']);
  await eng.stop();
});
