import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { BUILD_NOTES, VERSION } from '../app/js/build-notes.js';

const pkg = JSON.parse(readFileSync(new URL('../package.json', import.meta.url)));
const conf = JSON.parse(readFileSync(new URL('../rust/crates/bsr-app/tauri.conf.json', import.meta.url)));

test('every build says what is new in it', () => {
  assert.equal(VERSION, pkg.version, 'tools/bump-version.sh adds the entry; write its notes');
  assert.equal(VERSION, conf.version);
  for (const b of BUILD_NOTES) {
    assert.match(b.version, /^\d+\.\d+\.\d+$/);
    assert.match(b.date, /^\d{4}-\d{2}-\d{2}$/);
    assert.ok(b.notes.length > 0 && b.notes.every((n) => typeof n === 'string' && n.trim()), `notes for ${b.version}`);
  }
  assert.equal(new Set(BUILD_NOTES.map((b) => b.version)).size, BUILD_NOTES.length);
});
