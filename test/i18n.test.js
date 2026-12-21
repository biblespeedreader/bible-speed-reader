import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { pickLanguage, tagsOf, norm, RTL } from '../app/js/i18n.js';

test('every translation passes the checker (tags, placeholders, plurals, en.json up to date)', () => {
  const out = execFileSync('python3', ['-I', 'tools/i18n-extract.py', 'check'], { encoding: 'utf-8' });
  assert.match(out, /^OK: \d+ entries/);
});

test('every listed language has a complete file', () => {
  const en = JSON.parse(readFileSync('app/i18n/en.json', 'utf-8'));
  const index = JSON.parse(readFileSync('app/i18n/index.json', 'utf-8'));
  assert.ok(Object.keys(index).length >= 14);
  for (const lang of Object.keys(index)) {
    const tr = JSON.parse(readFileSync(`app/i18n/${lang}.json`, 'utf-8'));
    const missing = Object.keys(en).filter((k) => !(k in tr));
    assert.deepEqual(missing, [], lang);
  }
});

test('the language is chosen: saved, then the page, then the device, then English', () => {
  const have = { en: 'English', es: 'Español', fa: 'فارسی', zh: '中文' };
  assert.equal(pickLanguage('fa', 'es', ['zh'], have), 'fa');
  assert.equal(pickLanguage('auto', 'es', ['zh'], have), 'es');
  assert.equal(pickLanguage('auto', null, ['de-DE', 'zh-Hans-CN'], have), 'zh');
  assert.equal(pickLanguage('auto', null, ['de'], have), 'en');
  assert.equal(pickLanguage('xx', null, [], have), 'en');
});

test('helpers', () => {
  assert.equal(tagsOf('a <strong>b</strong> c'), '<strong></strong>');
  assert.equal(norm('  a \n  b '), 'a b');
  for (const l of ['ar', 'fa', 'ur']) assert.ok(RTL.has(l), l);
});
