import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cleanVerse } from '../tools/clean-text.js';

test('KJV: pilcrows and italics brackets removed, words kept', () => {
  assert.equal(cleanVerse('¶ And God saw the light, that [it was] good', 'en'), 'And God saw the light, that it was good');
});

test('spaces before punctuation and stand-alone dashes are folded into words', () => {
  assert.equal(cleanVerse('son of Jerubbesheth ? Was it', 'en'), 'son of Jerubbesheth? Was it');
  assert.equal(cleanVerse('curse the day — those prepared', 'en'), 'curse the day— those prepared');
  assert.equal(cleanVerse('εἶπεν πρὸς αὐτόν · Ἄφες', 'grc'), 'εἶπεν πρὸς αὐτόν· Ἄφες');
});

test('SBLGNT sigla and stray markup removed', () => {
  assert.equal(cleanVerse('ἐν τῷ ἱερῷ ⸀εὐλογοῦντες τὸν ⸀θεόν ‘p /’ ‘/book’', 'grc'), 'ἐν τῷ ἱερῷ εὐλογοῦντες τὸν θεόν');
  assert.equal(cleanVerse('⟦καὶ ἐπορεύθη ⸂ὁ πειράζων⸃', 'grc'), 'καὶ ἐπορεύθη ὁ πειράζων');
});

test('Hebrew: qere replaces ketiv; written-not-read dropped; layout markers removed', () => {
  assert.equal(cleanVerse('וְהָיָה *וְהָיָה (וְהָי֣וּ ׀) גְּבוּל', 'he'), 'וְהָיָה וְהָי֣וּ גְּבוּל');
  assert.equal(cleanVerse('כִּ֥י *אִם () גֹאֵ֖ל', 'he'), 'כִּ֥י גֹאֵ֖ל');
  assert.equal(cleanVerse('הַמָּֽיִם׃ ס', 'he'), 'הַמָּֽיִם׃');
  assert.equal(cleanVerse('אֶל ׀ פְּנֵי פ', 'he'), 'אֶל פְּנֵי');
  // ס / פ inside words are untouched
  assert.equal(cleanVerse('סְדֹ֔ם פְּנֵי', 'he'), 'סְדֹ֔ם פְּנֵי');
});
