import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { BUILD_NOTES } from '../app/js/build-notes.js';
import { VERSION } from '../app/js/version.js';

// One version everywhere: tauri.conf.json is the source (tools/bump-version.sh sets all of these).
const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), 'utf8');
const one = (text, re, where) => { const m = text.match(re); assert.ok(m, `no version found in ${where}`); return m[1]; };

test('every file records the same version as tauri.conf.json', () => {
  const v = JSON.parse(read('rust/crates/bsr-app/tauri.conf.json')).version;
  assert.match(v, /^\d+\.\d+\.\d+$/);
  const found = {
    'package.json': JSON.parse(read('package.json')).version,
    'rust/Cargo.toml': one(read('rust/Cargo.toml'), /^version = "([\d.]+)"$/m, 'rust/Cargo.toml'),
    'rust/crates/bsr-net/Cargo.toml (bsr-core)': one(read('rust/crates/bsr-net/Cargo.toml'), /^bsr-core = \{ version = "([\d.]+)"/m, 'bsr-net'),
    'packaging/aur/PKGBUILD': one(read('packaging/aur/PKGBUILD'), /^pkgver=([\d.]+)$/m, 'PKGBUILD'),
    'app/js/build-notes.js (newest notes)': BUILD_NOTES[0].version,
    'app/js/version.js': VERSION,
  };
  for (const [where, got] of Object.entries(found)) assert.equal(got, v, `${where} says ${got}, tauri.conf.json says ${v}: run tools/bump-version.sh ${v}`);
});
