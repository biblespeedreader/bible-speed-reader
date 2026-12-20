import test from 'node:test';
import assert from 'node:assert/strict';
import { voiceLang } from '../app/js/webvoice.js';

test('the website\'s voices use the app\'s language mapping (speech.rs voice_lang)', () => {
  assert.deepEqual(['hbo', 'arc', 'he', 'grc', 'el', 'en', 'en-US', 'de'].map(voiceLang), ['he', 'he', 'he', 'grc', 'grc', 'en', 'en', 'de']);
});
