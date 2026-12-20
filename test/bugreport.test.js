import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildReport, errorLog, scrub, screenSize, systemName, FORM_LIMIT } from '../app/js/bugreport.js';

test('system names are coarse', () => {
  assert.equal(systemName('Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UQ1A) AppleWebKit'), 'Android');
  assert.equal(systemName('Mozilla/5.0 (Windows NT 10.0; Win64; x64)'), 'Windows');
  assert.equal(systemName('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)'), 'macOS');
  assert.equal(systemName('Mozilla/5.0 (X11; Linux x86_64)'), 'Linux');
  assert.equal(systemName('Mozilla/5.0 (Windows NT 10.0; rv:128.0) Gecko/20100101 Firefox/128.0', true), 'online reader (Windows)');
});

test('personal details are removed from error messages', () => {
  const s = scrub('open /home/maria/.local/share/x.bsr failed; C:\\Users\\Ahmad\\AppData\\x; /Users/li/Library; '
    + '/data/user/0/org.x/files/a; mail me a.b@example.org; 192.168.1.20; '
    + 'abcdefghijklmnopqrstuvwxyz234567abcdefghijklmnopqrstuvwx.onion; phone 09121234567; '
    + 'http://zyxwvutsrqponmlkjihgfedcba765432zyxwvutsrqponmlkjihg.b32.i2p/x; bibleplace.i2p');
  for (const bad of ['maria', 'Ahmad', '/Users/li', 'org.x', 'a.b@example.org', '192.168', '0912', 'abcdefghij', 'zyxwvuts', 'bibleplace']) {
    assert.ok(!s.includes(bad), `${bad} left in: ${s}`);
  }
  assert.match(s, /~\/\.local\/share/);
});

test('error log keeps only the last few, shortened', () => {
  const log = errorLog(3, 20);
  for (const m of ['a', 'b', 'b', 'c', 'd', 'x'.repeat(50)]) log.add(m);
  assert.deepEqual(log.list(), ['c', 'd', 'x'.repeat(20)]);
});

test('report holds the details and fits the form', () => {
  const r = buildReport({ version: '0.3.6', system: 'Android', mode: 'Book & Audio', translation: 'BSB',
    screen: screenSize(400, 800), errors: ['e1', 'e2'], what: 'Audio stops.' });
  assert.match(r, /Bible Speed Reader 0\.3\.6/);
  assert.match(r, /System: Android/);
  assert.match(r, /Screen: phone-size/);
  assert.match(r, /Recent errors: e1 \| e2/);
  assert.match(r, /What happened:\nAudio stops\.$/);
  assert.ok(r.length < FORM_LIMIT);
  // Worst case: three long errors still leave room for the user's own words.
  const long = buildReport({ version: '10.10.10', system: 'online reader (Windows)', mode: 'Speed Read',
    translation: 'SBLGNT', screen: 'tablet-size', errors: ['x'.repeat(160), 'y'.repeat(160), 'z'.repeat(160)] });
  assert.ok(FORM_LIMIT - long.length > 300, `${long.length}`);
});
