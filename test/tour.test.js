import { test } from 'node:test';
import assert from 'node:assert/strict';
import { tourSteps } from '../app/js/tour.js';

test('the walkthrough covers every optional feature, voices and footnotes', () => {
  const steps = tourSteps();
  const features = steps.filter((s) => s.feature).map((s) => s.feature).sort();
  assert.deepEqual(features, ['bookmarks', 'listen', 'memorize', 'notes', 'select']);
  for (const id of ['welcome', 'modes', 'bars', 'voices', 'footnotes', 'look', 'done']) assert.ok(steps.some((s) => s.id === id), id);
  // The terminal (Braille) step only where the app has it.
  assert.ok(!steps.some((s) => s.id === 'braille'));
  assert.ok(tourSteps({ cli: true }).some((s) => s.id === 'braille'));
  // Languages and Slim down in the app, not on the website reader (it has no Library).
  assert.match(steps.find((s) => s.id === 'languages').text, /Slim down/);
  assert.ok(!tourSteps({ web: true }).some((s) => s.id === 'languages'));
  assert.equal(new Set(steps.map((s) => s.id)).size, steps.length);
  // The last step says where to change things later and how to see the tour again.
  assert.match(steps.at(-1).text, /Settings/);
  assert.match(steps.at(-1).text, /About/);
  // The voices are built in: nothing to download, nobody else hears what's read.
  const voices = steps.find((s) => s.id === 'voices').text;
  assert.match(voices, /built into the app/);
  assert.match(voices, /Nothing is downloaded/);
});

test('the onion and I2P sites say the voices are opt-in and downloaded over their network', () => {
  for (const net of ['Tor', 'I2P']) {
    const v = tourSteps({ optIn: net }).find((s) => s.id === 'voices');
    assert.match(v.text, new RegExp(`asked before the voice is downloaded over ${net}`));
    assert.ok(!v.unavailable);
  }
  const off = tourSteps({ audio: false, audioOff: 'x', optIn: null }).find((s) => s.id === 'voices');
  assert.ok(off.unavailable);
});
