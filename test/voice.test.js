import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PRESETS, DEFAULT_PRESET, LIMITS, normalize, presetOf, presetValues, describe } from '../app/js/voice.js';

test('presets are within the limits and recognised', () => {
  for (const key of Object.keys(PRESETS)) {
    const v = presetValues(key);
    assert.deepEqual(normalize(v), v, key);
    assert.equal(presetOf(v), key);
  }
  assert.equal(DEFAULT_PRESET, 'natural');
  // Calm is slower and lower than Natural, and leaves longer pauses. There are just these two.
  const [n, c] = ['natural', 'calm'].map(presetValues);
  assert.ok(n.rate > c.rate && n.pitch > c.pitch && n.pause < c.pause);
  assert.deepEqual(Object.keys(PRESETS), ['natural', 'calm']);
});

test('any change makes it custom; moving back matches again', () => {
  assert.equal(presetOf({ ...presetValues('calm'), pitch: 0.95 }), 'custom');
  assert.equal(presetOf({ ...presetValues('calm'), rate: '0.85' }), 'calm'); // slider values are strings
});

test('normalize clamps and repairs bad stored values', () => {
  assert.deepEqual(normalize({ rate: 9, pitch: 0.1, pause: -3 }), { rate: LIMITS.rate.max, pitch: LIMITS.pitch.min, pause: 0 });
  assert.deepEqual(normalize({ rate: 'x', pitch: null, pause: undefined }), presetValues(DEFAULT_PRESET));
  assert.deepEqual(normalize({}), presetValues(DEFAULT_PRESET));
  assert.equal(describe(presetValues('calm')), '0.85× · pitch 92% · 1.0 s');
});

test('each language has its own adjustable speed', async () => {
  const { langSpeed, spokenRate, wordHighlightDefault, LANG_SPEED_LIMITS } = await import('../app/js/voice.js');
  assert.equal(langSpeed({}, 'he'), 1); // the Hebrew voice itself is set slower
  assert.equal(langSpeed({}, 'grc'), 1);
  assert.equal(langSpeed({}, 'en'), 1);
  assert.equal(langSpeed({ he: 1.1 }, 'he'), 1.1);
  assert.equal(langSpeed({ he: 99 }, 'he'), LANG_SPEED_LIMITS.max);
  assert.equal(langSpeed({ he: 'x' }, 'he'), 1);
  assert.equal(spokenRate(0.85, 0.8), 0.68);
  assert.equal(spokenRate(0.5, 0.5), 0.4);
  assert.ok(wordHighlightDefault('he') && wordHighlightDefault('grc') && !wordHighlightDefault('en'));
});
